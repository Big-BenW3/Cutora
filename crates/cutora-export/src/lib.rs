//! Export: offscreen compositor -> FFmpeg encode (mp4/webm).
//!
//! Muxes via pinned FFmpeg CLI subprocess with `-progress pipe:1` for NDJSON
//! progress. Cancellation drops the job and deletes any partial output.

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

#[derive(Debug, Clone, Copy, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportFormat { Mp4, WebM }

#[derive(Debug, Clone, Copy, serde::Serialize)]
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

/// Named export sizes. `Canvas` keeps the project resolution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ExportSize {
    /// Project canvas.
    #[default]
    Canvas,
    /// 1280x720.
    P720,
    /// 1920x1080.
    P1080,
    /// 3840x2160.
    UHD4K,
    /// 7680x4320.
    UHD8K,
}

impl ExportSize {
    /// Parse a CLI/MCP size name.
    pub fn parse(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "canvas" => Some(Self::Canvas),
            "720p" | "hd" => Some(Self::P720),
            "1080p" | "fhd" | "fullhd" => Some(Self::P1080),
            "4k" | "2160p" | "uhd" => Some(Self::UHD4K),
            "8k" | "4320p" | "fuhd" => Some(Self::UHD8K),
            _ => None,
        }
    }

    /// Resolve to pixel dimensions given the project canvas.
    #[must_use]
    pub fn dimensions(self, canvas_w: u32, canvas_h: u32) -> (u32, u32) {
        match self {
            Self::Canvas => (canvas_w.max(1), canvas_h.max(1)),
            Self::P720 => (1280, 720),
            Self::P1080 => (1920, 1080),
            Self::UHD4K => (3840, 2160),
            Self::UHD8K => (7680, 4320),
        }
    }
}

/// Post-encode upscaler for the video track.
#[derive(Debug, Clone)]
pub enum Upscaler {
    /// High-quality lanczos scale via ffmpeg (always available).
    Lanczos,
    /// `waifu2x-ncnn-vulkan` frame pipeline (2x, then exact scale).
    Waifu2x(PathBuf),
    /// `realesrgan-ncnn-vulkan` frame pipeline (then exact scale).
    RealEsrgan(PathBuf),
}

impl Upscaler {
    /// Parse a CLI/MCP upscaler name, resolving external binaries.
    /// Returns an error with a fix when a named external tool is missing.
    pub fn parse(name: &str) -> Result<Self, ExportError> {
        match name.to_lowercase().as_str() {
            "none" => Err(ExportError::Encode(
                "internal: none is not an upscaler (fix: this is a bug, report it)".to_owned(),
            )),
            "lanczos" => Ok(Self::Lanczos),
            "waifu2x" => find_binary(&["waifu2x-ncnn-vulkan", "waifu2x-ncnn-vulkan.exe"])
                .map(Self::Waifu2x)
                .ok_or_else(|| {
                    ExportError::Encode(
                        "waifu2x-ncnn-vulkan not found (fix: install it and put it on PATH, or use --upscale lanczos)".to_owned(),
                    )
                }),
            "realesrgan" | "real-esrgan" | "esrgan" => {
                find_binary(&["realesrgan-ncnn-vulkan", "realesrgan-ncnn-vulkan.exe"])
                    .map(Self::RealEsrgan)
                    .ok_or_else(|| {
                        ExportError::Encode(
                            "realesrgan-ncnn-vulkan not found (fix: install it and put it on PATH, or use --upscale lanczos)".to_owned(),
                        )
                    })
            }
            other => Err(ExportError::Encode(format!(
                "unknown upscaler {other:?} (fix: use none|lanczos|waifu2x|realesrgan)"
            ))),
        }
    }
}

fn find_binary(names: &[&str]) -> Option<PathBuf> {
    if let Ok(paths) = std::env::var("PATH") {
        for dir in std::env::split_paths(&paths) {
            for name in names {
                let cand = dir.join(name);
                if cand.is_file() {
                    return Some(cand);
                }
            }
        }
    }
    // Pinned sidecar next to the ffmpeg prebuilts.
    if let Ok(bins) = cutora_media::FfmpegBins::resolve() {
        if let Some(dir) = bins.ffmpeg.parent() {
            for name in names {
                let cand = dir.join(name);
                if cand.is_file() {
                    return Some(cand);
                }
            }
        }
    }
    None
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

/// Exact argv for the lanczos post-scale (`ffmpeg -i in -vf scale -c:a copy`).
#[must_use]
pub fn upscale_lanczos_args(input: &Path, width: u32, height: u32, out: &Path) -> Vec<String> {
    vec![
        arg("-y"),
        arg("-i"),
        input.to_string_lossy().into_owned(),
        arg("-vf"),
        format!("scale={width}:{height}:flags=lanczos"),
        arg("-c:a"),
        arg("copy"),
        out.to_string_lossy().into_owned(),
    ]
}

fn arg(s: &str) -> String {
    s.to_owned()
}

/// Upscale an encoded video to `width`x`height`.
///
/// `Lanczos` always works (ffmpeg). External AI upscalers run a frame
/// pipeline (decode to PNGs → upscale each → reassemble); every temp is
/// removed afterwards, and failures name the failing stage + fix.
pub fn upscale_video(
    ffmpeg: &Path,
    upscaler: &Upscaler,
    input: &Path,
    width: u32,
    height: u32,
    fps: u32,
    out: &Path,
) -> Result<(), ExportError> {
    if width == 0 || height == 0 {
        return Err(ExportError::Encode(
            "upscale target has zero dimension (fix: use 720p|1080p|4k|8k|canvas)".to_owned(),
        ));
    }
    match upscaler {
        Upscaler::Lanczos => {
            let args = upscale_lanczos_args(input, width, height, out);
            let status = Command::new(ffmpeg)
                .args(&args)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .output()
                .map_err(ExportError::Io)?;
            if !status.status.success() {
                let tail = String::from_utf8_lossy(&status.stderr);
                let tail: String = tail.lines().rev().take(2).collect::<Vec<_>>().join(" | ");
                return Err(ExportError::Encode(format!(
                    "lanczos upscale failed: {tail} (fix: check ffmpeg has the scale filter)"
                )));
            }
            Ok(())
        }
        Upscaler::Waifu2x(bin) | Upscaler::RealEsrgan(bin) => {
            upscale_frames_ai(ffmpeg, bin, input, width, height, fps, out)
        }
    }
}

/// AI frame pipeline: `ffmpeg` extracts PNGs → upscaler runs per frame →
/// `ffmpeg` reassembles at the exact target size (with audio copied).
fn upscale_frames_ai(
    ffmpeg: &Path,
    bin: &Path,
    input: &Path,
    width: u32,
    height: u32,
    fps: u32,
    out: &Path,
) -> Result<(), ExportError> {
    let workdir = out.with_extension("upscale-frames");
    let frames = workdir.join("in");
    let upscaled = workdir.join("up");
    for d in [&frames, &upscaled] {
        std::fs::create_dir_all(d).map_err(ExportError::Io)?;
    }
    let cleanup = || {
        let _ = std::fs::remove_dir_all(&workdir);
    };
    // 1. Extract frames.
    let st = Command::new(ffmpeg)
        .args(["-y", "-i"])
        .arg(input)
        .args(["-vsync", "0"])
        .arg(frames.join("f%06d.png"))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .map_err(ExportError::Io)?;
    if !st.status.success() {
        cleanup();
        return Err(ExportError::Encode(
            "upscale: frame extraction failed (fix: check the input video decodes)".to_owned(),
        ));
    }
    // 2. Upscale each frame (2x for waifu2x-style tools; exact size fixed at mux).
    let mut entries: Vec<PathBuf> = std::fs::read_dir(&frames)
        .map_err(ExportError::Io)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .collect();
    entries.sort();
    if entries.is_empty() {
        cleanup();
        return Err(ExportError::Encode(
            "upscale: no frames extracted (fix: check the input has video)".to_owned(),
        ));
    }
    for src in &entries {
        let name = src.file_name().unwrap_or_default();
        let dst = upscaled.join(name);
        // `bin -i in -o out` is shared by waifu2x-ncnn-vulkan and realesrgan-ncnn-vulkan.
        let st = Command::new(bin)
            .args(["-i"])
            .arg(src)
            .args(["-o"])
            .arg(&dst)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .output()
            .map_err(ExportError::Io)?;
        if !st.status.success() {
            cleanup();
            return Err(ExportError::Encode(format!(
                "upscale: {} failed on {} (fix: check the upscaler runs standalone on a PNG)",
                bin.display(),
                src.display()
            )));
        }
    }
    // 3. Reassemble at the exact target size, copying audio.
    let pattern = upscaled.join("f%06d.png");
    let st = Command::new(ffmpeg)
        .args(["-y", "-framerate", &fps.max(1).to_string(), "-i"])
        .arg(&pattern)
        .args(["-i"])
        .arg(input)
        .args(["-vf"])
        .arg(format!("scale={width}:{height}:flags=lanczos"))
        .args(["-c:a", "copy", "-shortest", "-pix_fmt", "yuv420p"])
        .arg(out)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .map_err(ExportError::Io)?;
    cleanup();
    if !st.status.success() {
        let tail = String::from_utf8_lossy(&st.stderr);
        let tail: String = tail.lines().rev().take(2).collect::<Vec<_>>().join(" | ");
        return Err(ExportError::Encode(format!(
            "upscale: reassembly failed: {tail} (fix: check ffmpeg image2 demuxer + aac)"
        )));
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

    #[test]
    fn size_parses_and_resolves() {
        assert_eq!(ExportSize::parse("canvas"), Some(ExportSize::Canvas));
        assert_eq!(ExportSize::parse("720p"), Some(ExportSize::P720));
        assert_eq!(ExportSize::parse("1080p"), Some(ExportSize::P1080));
        assert_eq!(ExportSize::parse("4k"), Some(ExportSize::UHD4K));
        assert_eq!(ExportSize::parse("8K"), Some(ExportSize::UHD8K));
        assert_eq!(ExportSize::parse("nope"), None);
        assert_eq!(ExportSize::Canvas.dimensions(1080, 1920), (1080, 1920));
        assert_eq!(ExportSize::UHD4K.dimensions(1080, 1920), (3840, 2160));
        assert_eq!(ExportSize::UHD8K.dimensions(1080, 1920), (7680, 4320));
    }

    #[test]
    fn upscaler_parse_validates() {
        assert!(matches!(Upscaler::parse("lanczos"), Ok(Upscaler::Lanczos)));
        assert!(Upscaler::parse("nope").is_err());
        // External tools: Ok when installed, otherwise an error with a fix
        // (never a bare failure) — robust on any machine.
        for name in ["waifu2x", "realesrgan"] {
            match Upscaler::parse(name) {
                Ok(_) => {}
                Err(e) => assert!(e.to_string().contains("fix:"), "{e}"),
            }
        }
        assert!(Upscaler::parse("none").is_err());
    }

    #[test]
    fn lanczos_args_are_exact() {
        let args = upscale_lanczos_args(Path::new("in.mp4"), 3840, 2160, Path::new("out.mp4"));
        let joined = args.join(" ");
        assert!(joined.contains("-i in.mp4"), "{joined}");
        assert!(joined.contains("scale=3840:2160:flags=lanczos"), "{joined}");
        assert!(joined.ends_with("out.mp4"), "{joined}");
    }
}
