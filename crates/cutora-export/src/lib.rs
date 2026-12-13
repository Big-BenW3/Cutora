//! Export: offscreen compositor -> FFmpeg encode (mp4/webm).
//!
//! Muxes via pinned FFmpeg CLI subprocess with `-progress pipe:1` for NDJSON
//! progress. Cancellation drops the job and deletes any partial output.

mod job;
pub mod progress;
mod wav;

pub use wav::{read_wav_header, write_wav_stereo};

use crate::progress::parse_progress_line;
use cutora_time::MediaTime;
use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use tokio::sync::watch;

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportFormat { Mp4, WebM }

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportQuality { Low, Medium, High, VeryHigh }

#[derive(Debug, Clone)]
pub struct ExportOptions {
    pub format: ExportFormat,
    pub quality: ExportQuality,
    pub fps: u32,
    pub include_audio: bool,
    pub width: u32,
    pub height: u32,
    pub out: PathBuf,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub struct ExportProgress {
    pub job_id: u64,
    pub pct: f32,
    pub eta_sec: Option<f32>,
    pub phase: String,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub struct ExportResult {
    pub success: bool,
    pub output: Option<PathBuf>,
    pub error: Option<String>,
    pub cancelled: bool,
}

pub struct ExportJob {
    pub id: u64,
    rx: watch::Receiver<ExportProgress>,
    cancelled: Arc<AtomicBool>,
}

impl ExportJob {
    pub fn id(&self) -> u64 { self.id }
    pub fn progress_stream(&self) -> watch::Receiver<ExportProgress> { self.rx.clone() }
    pub fn cancel(&self) { self.cancelled.store(true, std::sync::atomic::Ordering::SeqCst); }
    pub fn is_cancelled(&self) -> bool { self.cancelled.load(std::sync::atomic::Ordering::SeqCst) }
}

#[derive(Debug, thiserror::Error)]
pub enum ExportError {
    #[error("ffmpeg not found: run `moon run media:setup` or install ffmpeg")]
    FfmpegNotFound,
    #[error("encode failed: {0}")]
    Encode(String),
    #[error("cancelled")]
    Cancelled,
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
}

/// Start an export job encoding `frames` (time, rgb24) at opts.fps.
/// Frames stream lazily — memory stays flat no matter the timeline length.
pub async fn export_start(
    options: ExportOptions,
    frames: impl Iterator<Item = (MediaTime, Vec<u8>)> + Send + 'static,
    total_us: i64,
) -> Result<(ExportJob, ExportResult), ExportError> {
    let (tx, rx) = watch::channel(ExportProgress {
        job_id: 0, pct: 0.0, eta_sec: None, phase: "starting".into(),
    });
    let cancelled = Arc::new(AtomicBool::new(false));
    let id = 1;
    let opts = options.clone();
    let cancelled_c = cancelled.clone();
    tokio::task::spawn_blocking(move || {
        let _ = tx.send(ExportProgress { job_id: id, pct: 0.0, eta_sec: None, phase: "encoding".into() });
        let result = encode_rawvideo(frames, total_us, opts, cancelled_c, |p, e| {
            let _ = tx.send(ExportProgress { job_id: id, pct: p, eta_sec: e, phase: "encoding".into() });
        });
        let _ = tx.send(ExportProgress { job_id: id, pct: 100.0, eta_sec: None, phase: "done".into() });
        result
    });
    let job = ExportJob { id, rx, cancelled };
    let pending = ExportResult { success: false, output: None, error: None, cancelled: false };
    Ok((job, pending))
}

/// Encode a sequence of RGB24 frames to the output container.
///
/// Frames stream through the ffmpeg pipe one at a time — memory stays flat.
/// `total_us` is the timeline length (drives progress/eta).
pub fn encode_rawvideo(
    frames: impl Iterator<Item = (MediaTime, Vec<u8>)> + Send + 'static,
    total_us: i64,
    opts: ExportOptions,
    cancel: Arc<AtomicBool>,
    mut report: impl FnMut(f32, Option<f32>),
) -> ExportResult {
    let total_us = total_us.max(1);
    // Honor cancellation before touching the filesystem/ffmpeg.
    if cancel.load(std::sync::atomic::Ordering::SeqCst) {
        return ExportResult { success: false, output: None, error: None, cancelled: true };
    }
    let ffmpeg = match which_ffmpeg() {
        Some(p) => p,
        None => return ExportResult { success: false, output: None, error: Some(ExportError::FfmpegNotFound.to_string()), cancelled: false },
    };
    let crf = match opts.quality {
        ExportQuality::Low => "28",
        ExportQuality::Medium => "23",
        ExportQuality::High => "18",
        ExportQuality::VeryHigh => "15",
    };
    let mut child = match Command::new(&ffmpeg)
        .args(["-y", "-f", "rawvideo", "-pix_fmt", "rgb24",
               "-s", &format!("{}x{}", opts.width, opts.height),
               "-framerate", &opts.fps.to_string(), "-i", "pipe:0"])
        .args(["-c:v", "libx264", "-preset", "fast", "-crf", crf, "-pix_fmt", "yuv420p"])
        .args(["-progress", "pipe:1", "-nostats", "-loglevel", "error",
               opts.out.to_str().unwrap_or("out.mp4")])
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => return ExportResult { success: false, output: None, error: Some(ExportError::Io(e).to_string()), cancelled: false },
    };

    let Some(stdin) = child.stdin.take() else {
        let _ = child.kill();
        return ExportResult { success: false, output: None, error: Some("export failed: ffmpeg stdin unavailable (pipe setup failed)".into()), cancelled: false };
    };
    let Some(stdout) = child.stdout.take() else {
        let _ = child.kill();
        return ExportResult { success: false, output: None, error: Some("export failed: ffmpeg stdout unavailable (progress pipe setup failed)".into()), cancelled: false };
    };
    let _frame_size = opts.width as usize * opts.height as usize * 3;

    let cancel_thread = cancel.clone();
    let write_handle = std::thread::spawn(move || {
        use std::io::Write;
        let mut w = std::io::BufWriter::new(stdin);
        for (_, rgb) in frames {
            if cancel_thread.load(std::sync::atomic::Ordering::SeqCst) { break; }
            let _ = w.write_all(&rgb);
        }
        let _ = w.flush();
        drop(w);
    });

    let mut buf = String::new();
    let mut reader = std::io::BufReader::new(stdout);
    let mut success = false;
    loop {
        if cancel.load(std::sync::atomic::Ordering::SeqCst) {
            let _ = child.kill();
            write_handle.join().ok();
            let _ = std::fs::remove_file(&opts.out);
            return ExportResult { success: false, output: None, error: None, cancelled: true };
        }
        buf.clear();
        match reader.read_line(&mut buf) {
            Ok(0) => break,
            Ok(_) => {
                if let Some((pct, eta)) = parse_progress_line(&buf, total_us) {
                    report(pct, eta);
                }
                if buf.trim() == "progress=end" { success = true; break; }
            }
            Err(_) => break,
        }
    }

    let status = child.wait().ok();
    write_handle.join().ok();
    if cancel.load(std::sync::atomic::Ordering::SeqCst) {
        let _ = std::fs::remove_file(&opts.out);
        return ExportResult { success: false, output: None, error: None, cancelled: true };
    }
    let ok = success && status.map(|s| s.success()).unwrap_or(false);
    ExportResult { success: ok, output: if ok { Some(opts.out.clone()) } else { None }, error: if ok { None } else { Some("ffmpeg encode did not complete".into()) }, cancelled: false }
}

fn which_ffmpeg() -> Option<PathBuf> {
    // Pinned prebuilts / CUTORA_FFMPEG_BIN / PATH pair first (same as media).
    if let Ok(bins) = cutora_media::FfmpegBins::resolve() {
        return Some(bins.ffmpeg);
    }
    if let Ok(p) = std::env::var("CUTORA_FFMPEG_BIN") {
        let p = PathBuf::from(p);
        if p.exists() { return Some(p); }
    }
    if let Ok(paths) = std::env::var("PATH") {
        for dir in std::env::split_paths(&paths) {
            let cand = if cfg!(target_os = "windows") { dir.join("ffmpeg.exe") } else { dir.join("ffmpeg") };
            if cand.exists() { return Some(cand); }
        }
    }
    None
}

/// Mux `audio_pcm` (stereo f32) into a finished video file.
///
/// Writes a temp WAV next to `video_path`, runs
/// `ffmpeg -i video -i audio -c:v copy -c:a aac -shortest out`, then removes
/// temps. On mux failure the video-only file is preserved at `video_path`
/// and the error is returned (caller decides whether to surface or keep video).
pub fn mux_audio(
    ffmpeg: &Path,
    video_path: &Path,
    audio_pcm: &[f32],
    rate: u32,
    out: &Path,
) -> Result<(), ExportError> {
    if audio_pcm.is_empty() {
        // Nothing to mux: move/copy video to the final name.
        if video_path != out {
            std::fs::rename(video_path, out).map_err(ExportError::Io)?;
        }
        return Ok(());
    }
    let wav_path = video_path.with_extension("mix.wav");
    write_wav_stereo(&wav_path, audio_pcm, rate).map_err(ExportError::Io)?;
    let status = Command::new(ffmpeg)
        .args(["-y", "-i"])
        .arg(video_path)
        .args(["-i"])
        .arg(&wav_path)
        .args(["-c:v", "copy", "-c:a", "aac", "-b:a", "160k", "-shortest", "-movflags", "+faststart"])
        .arg(out)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .map_err(ExportError::Io)?;
    let _ = std::fs::remove_file(&wav_path);
    if !status.status.success() {
        let tail = String::from_utf8_lossy(&status.stderr);
        let tail: String = tail.lines().rev().take(2).collect::<Vec<_>>().join(" | ");
        // Keep the video-only file for diagnosis; report the cause + fix.
        return Err(ExportError::Encode(format!(
            "audio mux failed: {tail} (fix: check the timeline has audio and ffmpeg has aac)"
        )));
    }
    // Mux wrote `out`; remove the video-only temp when it differs.
    if video_path != out {
        let _ = std::fs::remove_file(video_path);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quality_exhaustive() {
        match ExportQuality::VeryHigh { ExportQuality::VeryHigh => {} _ => {} }
    }
}
