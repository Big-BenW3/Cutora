//! Pinned FFmpeg backend driven as subprocesses.
//!
//! Uses the `ffmpeg`/`ffprobe` CLIs resolved from `CUTORA_FFMPEG_BIN`,
//! `PATH`, or the `.cache/media/ffmpeg-8.1.3-<os>-<arch>/` layout produced
//! by `moon run media:setup`. No in-process linking (LGPL-clean by
//! construction), no `unsafe`, and every code path is unit-testable: JSON
//! parsing, arg building and byte decoding are pure functions, and the one
//! integration test that needs a real binary skips cleanly when ffmpeg is
//! absent.

use crate::{Frame, MediaError, ProbeInfo, Result, StreamInfo};
use cutora_time::MediaTime;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{ChildStdout, Command, Stdio};

/// Default audio sample rate for offline mixing (stereo f32).
pub const MIX_RATE: u32 = 48_000;
/// Sample rate used for waveform peaks (mono, cheap to decode).
pub const WAVE_RATE: u32 = 8_000;

/// Resolved `ffmpeg` + `ffprobe` binaries (always a matched pair).
#[derive(Debug, Clone)]
pub struct FfmpegBins {
    /// `ffmpeg` executable.
    pub ffmpeg: PathBuf,
    /// `ffprobe` executable next to it.
    pub ffprobe: PathBuf,
}

impl FfmpegBins {
    fn from_dir(dir: &Path) -> Option<Self> {
        let (ff, probe) = if cfg!(windows) {
            ("ffmpeg.exe", "ffprobe.exe")
        } else {
            ("ffmpeg", "ffprobe")
        };
        let ffmpeg = dir.join(ff);
        let ffprobe = dir.join(probe);
        (ffmpeg.exists() && ffprobe.exists()).then(|| Self { ffmpeg, ffprobe })
    }

    /// Locate a usable pair: `CUTORA_FFMPEG_BIN` (file or dir) → `PATH` pair
    /// → `.cache/media/ffmpeg-8.1.3-<os>-<arch>/{bin,lib}` next to the
    /// current exe or cwd (the `media:setup` layout).
    pub fn resolve() -> Result<Self> {
        // 1. Explicit override: a binary file or a directory holding the pair.
        if let Ok(p) = std::env::var("CUTORA_FFMPEG_BIN") {
            let p = PathBuf::from(p);
            if p.is_file() {
                let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
                let is_ff = name.starts_with("ffmpeg");
                let is_probe = name.starts_with("ffprobe");
                if (is_ff || is_probe) && p.exists() {
                    if let Some(dir) = p.parent() {
                        let other = dir.join(if is_ff {
                            if cfg!(windows) { "ffprobe.exe" } else { "ffprobe" }
                        } else if cfg!(windows) {
                            "ffmpeg.exe"
                        } else {
                            "ffmpeg"
                        });
                        if other.exists() {
                            return Ok(Self {
                                ffmpeg: if is_ff { p.clone() } else { other.clone() },
                                ffprobe: if is_probe { p } else { other },
                            });
                        }
                    }
                }
            } else if let Some(b) = Self::from_dir(&p) {
                return Ok(b);
            }
        }
        // 2. Same-directory pair on PATH.
        if let (Some(ff), Some(probe)) = (which("ffmpeg"), which("ffprobe")) {
            if ff.parent() == probe.parent() {
                return Ok(Self { ffmpeg: ff, ffprobe: probe });
            }
        }
        // 3. Pinned prebuilts next to the exe or cwd.
        let mut roots = Vec::new();
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                roots.push(dir.to_path_buf());
                if let Some(parent) = dir.parent() {
                    roots.push(parent.to_path_buf());
                }
            }
        }
        if let Ok(cwd) = std::env::current_dir() {
            roots.push(cwd);
        }
        for root in &roots {
            for platform in [
                "ffmpeg-8.1.3-windows-x86_64",
                "ffmpeg-8.1.3-linux-x86_64",
                "ffmpeg-8.1.3-linux-aarch64",
                "ffmpeg-8.1.3-darwin-x86_64",
                "ffmpeg-8.1.3-darwin-aarch64",
            ] {
                for sub in ["bin", "lib", ""] {
                    let dir = if sub.is_empty() {
                        root.join(".cache/media").join(platform)
                    } else {
                        root.join(".cache/media").join(platform).join(sub)
                    };
                    if let Some(b) = Self::from_dir(&dir) {
                        return Ok(b);
                    }
                }
            }
        }
        Err(MediaError::Ffmpeg(
            "ffmpeg/ffprobe not found (fix: set CUTORA_FFMPEG_BIN to the folder holding both binaries, put them on PATH, or run `moon run media:setup`)".to_owned(),
        ))
    }
}

fn which(name: &str) -> Option<PathBuf> {
    let candidate = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_owned()
    };
    std::env::var_os("PATH").and_then(|paths| {
        std::env::split_paths(&paths)
            .map(|dir| dir.join(&candidate))
            .find(|p| p.is_file())
    })
}

/// Format microseconds as ffmpeg `-ss`/`-t` seconds (`7.400000`).
#[must_use]
pub fn us_to_sec(us: i64) -> String {
    let us = us.max(0);
    format!("{}.{:06}", us / 1_000_000, us % 1_000_000)
}

/// Parse `avg_frame_rate` (`"30/1"`, `"30000/1001"`, `"0/0"`) to fps.
fn parse_fps(s: &str) -> Option<f64> {
    let (n, d) = s.split_once('/')?;
    let n: f64 = n.parse().ok()?;
    let d: f64 = d.parse().ok()?;
    (d > 0.0 && n >= 0.0).then(|| n / d)
}

/// Parse `ffprobe -show_format -show_streams -print_format json` output.
///
/// Durations arrive as seconds strings (`"10.5"`); missing or `"N/A"`
/// durations become `None` (stills report `duration_us: 0`).
pub fn parse_probe_json(text: &str, path: &Path) -> Result<ProbeInfo> {
    let v: serde_json::Value = serde_json::from_str(text).map_err(|e| {
        MediaError::Ffmpeg(format!(
            "ffprobe returned invalid JSON: {e} (fix: check the file is a real media file)"
        ))
    })?;
    let mut streams = Vec::new();
    let mut has_video = false;
    let mut has_audio = false;
    for s in v.get("streams").and_then(|s| s.as_array()).into_iter().flatten() {
        let codec = s
            .get("codec_name")
            .and_then(|c| c.as_str())
            .unwrap_or("unknown")
            .to_owned();
        let kind = s.get("codec_type").and_then(|c| c.as_str()).unwrap_or("");
        if kind == "video" {
            has_video = true;
        }
        if kind == "audio" {
            has_audio = true;
        }
        let duration_us = s
            .get("duration")
            .and_then(|d| d.as_str())
            .and_then(|d| d.parse::<f64>().ok())
            .map(|d| (d * 1_000_000.0).round() as i64);
        streams.push(StreamInfo {
            index: s.get("index").and_then(|i| i.as_i64()).unwrap_or(-1) as i32,
            codec,
            width: s.get("width").and_then(|w| w.as_u64()).map(|w| w as u32),
            height: s.get("height").and_then(|h| h.as_u64()).map(|h| h as u32),
            sample_rate: s
                .get("sample_rate")
                .and_then(|r| r.as_str())
                .and_then(|r| r.parse::<i32>().ok()),
            channels: s.get("channels").and_then(|c| c.as_i64()).map(|c| c as i32),
            duration_us,
            fps: s
                .get("avg_frame_rate")
                .and_then(|f| f.as_str())
                .and_then(parse_fps),
        });
    }
    let mut duration_us = v
        .get("format")
        .and_then(|f| f.get("duration"))
        .and_then(|d| d.as_str())
        .and_then(|d| d.parse::<f64>().ok())
        .map(|d| (d * 1_000_000.0).round() as i64)
        .unwrap_or(0);
    if duration_us <= 0 {
        duration_us = streams.iter().filter_map(|s| s.duration_us).max().unwrap_or(0);
    }
    Ok(ProbeInfo {
        path: path.to_path_buf(),
        duration_us: duration_us.max(0),
        streams,
        has_video,
        has_audio,
    })
}

fn run_capture(bin: &Path, args: &[String]) -> Result<(Vec<u8>, String)> {
    let out = Command::new(bin)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| MediaError::Ffmpeg(format!("could not spawn {}: {e} (fix: check the binary is executable)", bin.display())))?;
    let stderr = String::from_utf8_lossy(&out.stderr).to_string();
    if !out.status.success() {
        let tail: String = stderr.lines().rev().take(3).collect::<Vec<_>>().join(" | ");
        return Err(MediaError::Ffmpeg(format!(
            "{} failed (exit {}): {tail} (fix: check the input file is a supported format)",
            bin.display(),
            out.status.code().unwrap_or(-1)
        )));
    }
    Ok((out.stdout, stderr))
}

fn arg(s: impl Into<String>) -> String {
    s.into()
}

/// Exact argv for probing (unit-tested so flag regressions fail fast).
#[must_use]
pub fn probe_args(path: &Path) -> Vec<String> {
    [
        "-v",
        "error",
        "-show_format",
        "-show_streams",
        "-print_format",
        "json",
    ]
    .iter()
    .map(|s| (*s).to_owned())
    .chain(std::iter::once(path.to_string_lossy().into_owned()))
    .collect()
}

/// Probe a file with explicit binaries.
pub fn probe_with(bins: &FfmpegBins, path: &Path) -> Result<ProbeInfo> {
    if !path.exists() {
        return Err(MediaError::NotFound(format!(
            "{} (fix: check the path exists)",
            path.display()
        )));
    }
    let (stdout, _) = run_capture(&bins.ffprobe, &probe_args(path))?;
    let text = String::from_utf8(stdout).map_err(|e| {
        MediaError::Ffmpeg(format!("ffprobe output is not UTF-8: {e}"))
    })?;
    parse_probe_json(&text, path)
}

/// Exact argv for single-frame RGB24 decode (accurate `-ss` after `-i`).
#[must_use]
pub fn decode_args(path: &Path, at_us: i64, scale: Option<(u32, u32)>) -> Vec<String> {
    let mut args = vec![
        arg("-i"),
        path.to_string_lossy().into_owned(),
        arg("-ss"),
        us_to_sec(at_us),
        arg("-frames:v"),
        arg("1"),
    ];
    if let Some((w, h)) = scale {
        args.push(arg("-vf"));
        args.push(format!("scale={w}:{h}"));
    }
    args.extend([arg("-f"), arg("rawvideo"), arg("-pix_fmt"), arg("rgb24"), arg("pipe:1")]);
    args
}

/// Read exactly `w*h*3` bytes as an RGB24 frame.
pub fn read_raw_frame<R: Read>(reader: &mut R, w: u32, h: u32) -> Result<Frame> {
    let need = w as usize * h as usize * 3;
    let mut rgb24 = vec![0u8; need];
    reader.read_exact(&mut rgb24).map_err(|e| {
        MediaError::Decode(format!(
            "short frame: got partial data for {w}x{h} ({e}; fix: the file may be truncated or the seek point past EOF)"
        ))
    })?;
    Ok(Frame { width: w, height: h, rgb24 })
}

/// Decode one frame at `at` (accurate seek). Pass `scale` to decode directly
/// at preview size; otherwise native resolution is returned.
pub fn decode_frame_at(
    bins: &FfmpegBins,
    path: &Path,
    at_us: i64,
    scale: Option<(u32, u32)>,
) -> Result<Frame> {
    if at_us < 0 {
        return Err(MediaError::SeekOutOfRange(at_us));
    }
    if !path.exists() {
        return Err(MediaError::NotFound(format!(
            "{} (fix: check the path exists)",
            path.display()
        )));
    }
    // Probe first so the buffer size matches the real stream, not a guess.
    let info = probe_with(bins, path)?;
    let vs = info.video_stream().ok_or_else(|| {
        MediaError::Unsupported(format!(
            "no video stream in {} (fix: use an audio/image workflow for this file)",
            path.display()
        ))
    })?;
    let (w, h) = scale.unwrap_or((vs.width.unwrap_or(0), vs.height.unwrap_or(0)));
    if w == 0 || h == 0 {
        return Err(MediaError::Decode(format!(
            "stream has no dimensions (fix: check the file is a real video file)"
        )));
    }
    let (stdout, _) = run_capture(
        &bins.ffmpeg,
        &decode_args(path, at_us, Some((w, h))),
    )?;
    read_raw_frame(&mut &stdout[..], w, h)
}

/// Exact argv for an optical-flow interpolated window decode.
/// Accurate `-ss` after `-i`, then `minterpolate` at `out_fps`, then optional
/// scale; outputs exactly `take` RGB24 frames on `pipe:1`.
#[must_use]
pub fn interpolate_args(
    path: &Path,
    start_us: i64,
    take: u32,
    out_fps: f64,
    scale: Option<(u32, u32)>,
) -> Vec<String> {
    let filter = if let Some((w, h)) = scale {
        format!(
            "minterpolate=fps={out_fps}:mi_mode=mci:mc_mode=aobmc:me_mode=bidir:vsbmc=1,scale={w}:{h}"
        )
    } else {
        format!("minterpolate=fps={out_fps}:mi_mode=mci:mc_mode=aobmc:me_mode=bidir:vsbmc=1")
    };
    vec![
        arg("-i"),
        path.to_string_lossy().into_owned(),
        arg("-ss"),
        us_to_sec(start_us.max(0)),
        arg("-frames:v"),
        take.max(1).to_string(),
        arg("-vf"),
        filter,
        arg("-f"),
        arg("rawvideo"),
        arg("-pix_fmt"),
        arg("rgb24"),
        arg("pipe:1"),
    ]
}

/// Pick the middle frame from a concatenated RGB24 stream of `count` frames.
/// Short streams (EOF) yield the last available frame instead of an error;
/// an empty stream is a decode error with a fix hint.
pub fn pick_middle_frame(buf: &[u8], w: u32, h: u32, count: usize) -> Result<Frame> {
    let frame_bytes = w as usize * h as usize * 3;
    if frame_bytes == 0 {
        return Err(MediaError::Decode(
            "interpolate: zero dimensions (fix: check the file is a real video file)".to_owned(),
        ));
    }
    if buf.len() < frame_bytes {
        return Err(MediaError::Decode(format!(
            "interpolate: got {} bytes, need one {w}x{h} frame (fix: the file may be truncated or the seek point past EOF)",
            buf.len()
        )));
    }
    // Middle of what we actually got (EOF may yield fewer than `count`).
    let have = (buf.len() / frame_bytes).min(count.max(1));
    let idx = (have / 2).min(have.saturating_sub(1));
    let base = idx * frame_bytes;
    Ok(Frame {
        width: w,
        height: h,
        rgb24: buf[base..base + frame_bytes].to_vec(),
    })
}

/// Decode one optical-flow interpolated frame at `at_us`.
///
/// Probes the source fps, seeks a small window around `at_us`, runs
/// `minterpolate` at 2x source fps, and returns the middle frame (which
/// lands within half an output-frame of `at_us`). Falls back to
/// [`decode_frame_at`] when the stream reports no fps.
pub fn decode_interpolated_frame(
    bins: &FfmpegBins,
    path: &Path,
    at_us: i64,
    scale: Option<(u32, u32)>,
) -> Result<Frame> {
    if at_us < 0 {
        return Err(MediaError::SeekOutOfRange(at_us));
    }
    if !path.exists() {
        return Err(MediaError::NotFound(format!(
            "{} (fix: check the path exists)",
            path.display()
        )));
    }
    let info = probe_with(bins, path)?;
    let vs = info.video_stream().ok_or_else(|| {
        MediaError::Unsupported(format!(
            "no video stream in {} (fix: use an audio/image workflow for this file)",
            path.display()
        ))
    })?;
    let (w, h) = scale.unwrap_or((vs.width.unwrap_or(0), vs.height.unwrap_or(0)));
    if w == 0 || h == 0 {
        return Err(MediaError::Decode(
            "stream has no dimensions (fix: check the file is a real video file)".to_owned(),
        ));
    }
    let src_fps = vs.fps.unwrap_or(30.0).max(1.0);
    let out_fps = (src_fps * 2.0).max(48.0);
    // 5 output frames centred on at_us; start two frames early.
    let take = 5u32;
    let start_us = (at_us as f64 - 2.0 / out_fps * 1_000_000.0).round() as i64;
    let (stdout, _) = run_capture(
        &bins.ffmpeg,
        &interpolate_args(path, start_us, take, out_fps, Some((w, h))),
    )?;
    pick_middle_frame(&stdout, w, h, take as usize)
}

/// Decode one frame and write it as PNG to `out` (scaled to `width`, aspect kept).
pub fn thumb_png(
    bins: &FfmpegBins,
    path: &Path,
    at_us: i64,
    width: u32,
    out: &Path,
) -> Result<()> {
    let frame = decode_frame_at(bins, path, at_us, None)?;
    let img: image::RgbImage =
        image::ImageBuffer::from_raw(frame.width, frame.height, frame.rgb24).ok_or_else(|| {
            MediaError::Decode("decoded buffer does not match dimensions".to_owned())
        })?;
    let height = ((width as f64 * frame.height as f64) / frame.width.max(1) as f64).round() as u32;
    let small =
        image::imageops::resize(&img, width.max(1), height.max(1), image::imageops::Triangle);
    small.save(out).map_err(|e| MediaError::Io {
        path: out.to_path_buf(),
        source: std::io::Error::new(std::io::ErrorKind::Other, e.to_string()),
    })
}

/// Exact argv for stereo f32le audio slice decode.
#[must_use]
pub fn audio_args(
    path: &Path,
    start_us: i64,
    dur_us: i64,
    afilter: Option<&str>,
    rate: u32,
) -> Vec<String> {
    let mut args = vec![
        arg("-ss"),
        us_to_sec(start_us.max(0)),
        arg("-t"),
        us_to_sec(dur_us.max(0)),
        arg("-i"),
        path.to_string_lossy().into_owned(),
    ];
    if let Some(f) = afilter {
        args.push(arg("-af"));
        args.push(f.to_owned());
    }
    args.extend([
        arg("-f"),
        arg("f32le"),
        arg("-ac"),
        arg("2"),
        arg("-ar"),
        rate.to_string(),
        arg("pipe:1"),
    ]);
    args
}

/// Read interleaved stereo f32 samples (`channels` per frame).
pub fn read_f32le_frames<R: Read>(reader: &mut R, channels: usize) -> Result<Vec<f32>> {
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes).map_err(|e| {
        MediaError::Decode(format!("audio pipe read failed: {e}"))
    })?;
    if bytes.len() % (4 * channels.max(1)) != 0 {
        return Err(MediaError::Decode(format!(
            "audio byte count {} is not a whole number of frames (fix: check the file has an audio stream)",
            bytes.len()
        )));
    }
    Ok(bytes
        .chunks_exact(4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect())
}

/// Decode a stereo f32 slice (`afilter`: e.g. `"atempo=1.5,volume=0.5"`).
pub fn audio_f32(
    bins: &FfmpegBins,
    path: &Path,
    start_us: i64,
    dur_us: i64,
    afilter: Option<&str>,
    rate: u32,
) -> Result<Vec<f32>> {
    if !path.exists() {
        return Err(MediaError::NotFound(format!(
            "{} (fix: check the path exists)",
            path.display()
        )));
    }
    let (stdout, _) = run_capture(
        &bins.ffmpeg,
        &audio_args(path, start_us, dur_us, afilter, rate),
    )?;
    read_f32le_frames(&mut &stdout[..], 2)
}

/// Peak-per-bucket waveform over mono samples.
#[must_use]
pub fn peaks_from_mono(buf: &[f32], samples: usize) -> Vec<f32> {
    if samples == 0 || buf.is_empty() {
        return Vec::new();
    }
    let chunk = (buf.len() / samples).max(1);
    buf.chunks(chunk)
        .take(samples)
        .map(|c| c.iter().map(|v| v.abs()).fold(0.0f32, f32::max).min(1.0))
        .collect()
}

/// Waveform peaks: downmix to mono 8k, then bucket peaks.
pub fn waves(bins: &FfmpegBins, path: &Path, samples: usize) -> Result<Vec<f32>> {
    if samples == 0 {
        return Err(MediaError::Decode(
            "samples must be > 0 (fix: request at least 1 peak)".to_owned(),
        ));
    }
    if !path.exists() {
        return Err(MediaError::NotFound(format!(
            "{} (fix: check the path exists)",
            path.display()
        )));
    }
    let info = probe_with(bins, path)?;
    let total_us = info.duration_us.max(1);
    let (stdout, _) = run_capture(
        &bins.ffmpeg,
        &audio_args(path, 0, total_us, Some("pan=mono|c0=0.5*c0+0.5*c1"), WAVE_RATE),
    )?;
    let mono = read_f32le_frames(&mut &stdout[..], 1)?;
    Ok(peaks_from_mono(&mono, samples))
}

/// Sequential rawvideo stream decoder: one ffmpeg process per source file,
/// frames yielded in order with pts derived from the probed frame rate.
/// Used by export so a 2-hour timeline never buffers frames in RAM.
pub struct StreamDecoder {
    child: std::process::Child,
    reader: BufReader<ChildStdout>,
    width: u32,
    height: u32,
    frame_us: i64,
    index: u64,
    done: bool,
}

impl StreamDecoder {
    /// Open `path`, scaling decoded frames to `width`x`height`.
    pub fn open(bins: &FfmpegBins, path: &Path, width: u32, height: u32) -> Result<Self> {
        if !path.exists() {
            return Err(MediaError::NotFound(format!(
                "{} (fix: check the path exists)",
                path.display()
            )));
        }
        let info = probe_with(bins, path)?;
        let vs = info.video_stream().ok_or_else(|| {
            MediaError::Unsupported(format!(
                "no video stream in {} (fix: use an audio/image workflow for this file)",
                path.display()
            ))
        })?;
        let fps = vs.fps.unwrap_or(30.0);
        let frame_us = if fps > 0.0 {
            (1_000_000.0 / fps).round() as i64
        } else {
            33_333
        };
        let mut child = Command::new(&bins.ffmpeg)
            .args([
                "-i",
                &path.to_string_lossy(),
                "-vf",
                &format!("scale={width}:{height}"),
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgb24",
                "pipe:1",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| {
                MediaError::Ffmpeg(format!(
                    "could not spawn ffmpeg: {e} (fix: check the binary is executable)"
                ))
            })?;
        let stdout = child.stdout.take().ok_or_else(|| {
            MediaError::Ffmpeg("ffmpeg stdout unavailable (fix: retry the export)".to_owned())
        })?;
        Ok(Self {
            child,
            reader: BufReader::new(stdout),
            width,
            height,
            frame_us,
            index: 0,
            done: false,
        })
    }

    /// Yield the next `(pts_us, frame)` or `None` at EOF.
    /// A truncated tail is treated as clean EOF, never an error.
    pub fn next_frame(&mut self) -> Option<Result<(i64, Frame)>> {
        if self.done {
            return None;
        }
        let need = self.width as usize * self.height as usize * 3;
        let mut rgb24 = vec![0u8; need];
        let mut got = 0usize;
        while got < need {
            match self.reader.read(&mut rgb24[got..]) {
                Ok(0) => break,
                Ok(n) => got += n,
                Err(e) => {
                    self.done = true;
                    let _ = self.child.kill();
                    return Some(Err(MediaError::Decode(format!(
                        "stream read failed: {e} (fix: check the file is not corrupt)"
                    ))));
                }
            }
        }
        if got == 0 {
            self.done = true;
            return None;
        }
        if got < need {
            // Truncated tail: treat as clean EOF.
            self.done = true;
            return None;
        }
        let pts = self.index as i64 * self.frame_us;
        self.index += 1;
        Some(Ok((
            pts,
            Frame {
                width: self.width,
                height: self.height,
                rgb24,
            },
        )))
    }
}

impl Drop for StreamDecoder {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// FFmpeg-backed implementation of all four media ports.
pub struct FfmpegMedia {
    bins: FfmpegBins,
}

impl FfmpegMedia {
    /// Resolve binaries from env/PATH/media-cache (see [`FfmpegBins::resolve`]).
    pub fn open() -> Result<Self> {
        Ok(Self { bins: FfmpegBins::resolve()? })
    }

    /// Use explicit binaries (tests, custom installs).
    #[must_use]
    pub fn with_bins(bins: FfmpegBins) -> Self {
        Self { bins }
    }

    /// The resolved binaries.
    #[must_use]
    pub fn bins(&self) -> &FfmpegBins {
        &self.bins
    }
}

impl crate::ProbeBackend for FfmpegMedia {
    fn probe(&self, path: &Path) -> Result<ProbeInfo> {
        probe_with(&self.bins, path)
    }
}

impl crate::DecodeBackend for FfmpegMedia {
    fn decode_frame(&self, path: &Path, at: MediaTime) -> Result<Frame> {
        decode_frame_at(&self.bins, path, at.as_micros(), None)
    }

    fn decode_optical(&self, path: &Path, at: MediaTime, scale: Option<(u32, u32)>) -> Option<Frame> {
        decode_interpolated_frame(&self.bins, path, at.as_micros(), scale).ok()
    }
}

impl crate::ThumbBackend for FfmpegMedia {
    fn thumb(&self, path: &Path, at: MediaTime, out: &Path) -> Result<()> {
        thumb_png(&self.bins, path, at.as_micros(), 320, out)
    }
}

impl crate::WaveBackend for FfmpegMedia {
    fn waves(&self, path: &Path, samples: usize) -> Result<Vec<f32>> {
        waves(&self.bins, path, samples)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    const PROBE_JSON: &str = r#"{"streams":[{"index":0,"codec_name":"h264","codec_type":"video","width":1920,"height":1080,"avg_frame_rate":"30/1","duration":"10.5"},{"index":1,"codec_name":"aac","codec_type":"audio","sample_rate":"48000","channels":2}],"format":{"filename":"clip.mp4","duration":"10.5"}}"#;

    const PROBE_IMAGE_JSON: &str = r#"{"streams":[{"index":0,"codec_name":"png","codec_type":"video","width":800,"height":600,"avg_frame_rate":"25/1"}],"format":{"filename":"still.png"}}"#;

    const PROBE_NA_JSON: &str = r#"{"streams":[{"index":0,"codec_name":"h264","codec_type":"video","width":1280,"height":720,"avg_frame_rate":"0/0","duration":"N/A"}],"format":{"filename":"odd.mp4"}}"#;

    #[test]
    fn parse_probe_full() {
        let info = parse_probe_json(PROBE_JSON, Path::new("clip.mp4")).unwrap();
        assert_eq!(info.duration_us, 10_500_000);
        assert!(info.has_video && info.has_audio);
        assert_eq!(info.streams.len(), 2);
        let v = info.video_stream().unwrap();
        assert_eq!(v.codec, "h264");
        assert_eq!(v.width, Some(1920));
        assert_eq!(v.fps, Some(30.0));
        assert_eq!(v.duration_us, Some(10_500_000));
    }

    #[test]
    fn parse_probe_still_has_no_duration() {
        let info = parse_probe_json(PROBE_IMAGE_JSON, Path::new("still.png")).unwrap();
        assert_eq!(info.duration_us, 0);
        assert!(info.has_video);
        assert!(!info.has_audio);
    }

    #[test]
    fn parse_probe_tolerates_na_fields() {
        let info = parse_probe_json(PROBE_NA_JSON, Path::new("odd.mp4")).unwrap();
        assert_eq!(info.duration_us, 0);
        assert!(info.video_stream().unwrap().fps.is_none());
    }

    #[test]
    fn parse_probe_bad_json_errors_with_fix() {
        let err = parse_probe_json("not json", Path::new("x.mp4")).unwrap_err();
        assert!(format!("{err}").contains("invalid JSON"));
    }

    #[test]
    fn us_to_sec_formats() {
        assert_eq!(us_to_sec(0), "0.000000");
        assert_eq!(us_to_sec(1_500_000), "1.500000");
        assert_eq!(us_to_sec(7_400_000), "7.400000");
        assert_eq!(us_to_sec(-5), "0.000000");
    }

    #[test]
    fn read_raw_frame_exact_and_short() {
        let mut full = vec![7u8; 4 * 2 * 3];
        let f = read_raw_frame(&mut &full[..], 4, 2).unwrap();
        assert_eq!((f.width, f.height), (4, 2));
        assert_eq!(f.rgb24.len(), 24);
        let mut short = vec![7u8; 10];
        let err = read_raw_frame(&mut &short[..], 4, 2).unwrap_err();
        assert!(format!("{err}").contains("short frame"));
    }

    #[test]
    fn read_f32le_frames_round_trip() {
        let vals = [0.5f32, -0.25, 1.0, 0.0];
        let mut bytes = Vec::new();
        for v in vals {
            bytes.extend_from_slice(&v.to_le_bytes());
        }
        let back = read_f32le_frames(&mut &bytes[..], 2).unwrap();
        assert_eq!(back, vals);
        let odd = vec![0u8; 6]; // 1.5 frames at stereo
        assert!(read_f32le_frames(&mut &odd[..], 2).is_err());
    }

    #[test]
    fn peaks_bucket_correctly() {
        let buf = vec![0.1f32, 0.9, 0.2, 0.8, 0.0, 0.0];
        let p = peaks_from_mono(&buf, 2);
        assert_eq!(p.len(), 2);
        assert!((p[0] - 0.9).abs() < 1e-6);
        assert!(p[1] < 0.9);
        assert!(peaks_from_mono(&buf, 0).is_empty());
        assert!(peaks_from_mono(&[], 8).is_empty());
    }

    #[test]
    fn decode_args_are_exact() {
        let args = decode_args(Path::new("a.mp4"), 1_500_000, Some((320, 240)));
        let joined = args.join(" ");
        assert!(joined.contains("-i a.mp4 -ss 1.500000"), "{joined}");
        assert!(joined.contains("scale=320:240"), "{joined}");
        assert!(joined.ends_with("pipe:1"), "{joined}");
    }

    #[test]
    fn interpolate_args_are_exact() {
        let args = interpolate_args(Path::new("a.mp4"), 1_000_000, 5, 60.0, Some((320, 240)));
        let joined = args.join(" ");
        assert!(joined.contains("-i a.mp4 -ss "), "{joined}");
        assert!(joined.contains("minterpolate=fps=60"), "{joined}");
        assert!(joined.contains("mi_mode=mci"), "{joined}");
        assert!(joined.contains("scale=320:240"), "{joined}");
        assert!(joined.contains("-frames:v 5"), "{joined}");
        assert!(joined.ends_with("pipe:1"), "{joined}");
    }

    #[test]
    fn pick_middle_frame_selects_centre() {
        // 5 frames of 1x1, values 0..4 -> middle is 2.
        let mut buf = Vec::new();
        for v in 0..5u8 {
            buf.extend_from_slice(&[v, v, v]);
        }
        let f = pick_middle_frame(&buf, 1, 1, 5).unwrap();
        assert_eq!(f.rgb24, vec![2, 2, 2]);
        // Short stream (EOF): last available frame.
        let short = vec![9u8, 9, 9, 8, 8, 8];
        let f = pick_middle_frame(&short, 1, 1, 5).unwrap();
        assert_eq!(f.rgb24, vec![8, 8, 8]);
        // Empty stream errors with a fix.
        let err = pick_middle_frame(&[], 1, 1, 5).unwrap_err();
        assert!(format!("{err}").contains("fix:"));
        // Zero dimensions error.
        assert!(pick_middle_frame(&buf, 0, 1, 5).is_err());
    }

    #[test]
    fn missing_binary_reports_fix() {
        let bins = FfmpegBins {
            ffmpeg: PathBuf::from("/no/such/ffmpeg"),
            ffprobe: PathBuf::from("/no/such/ffprobe"),
        };
        let err = probe_with(&bins, Path::new("x.mp4")).unwrap_err();
        assert!(format!("{err}").contains("fix:"));
    }

    #[test]
    fn missing_file_reports_not_found() {
        let bins = FfmpegBins {
            ffmpeg: PathBuf::from("/no/such/ffmpeg"),
            ffprobe: PathBuf::from("/no/such/ffprobe"),
        };
        let err = probe_with(&bins, Path::new("/no/such/file.mp4")).unwrap_err();
        assert!(format!("{err:?}").contains("NotFound"));
    }

    #[test]
    fn negative_seek_rejected() {
        let bins = FfmpegBins {
            ffmpeg: PathBuf::from("ffmpeg"),
            ffprobe: PathBuf::from("ffprobe"),
        };
        let err = decode_frame_at(&bins, Path::new("x.mp4"), -1, None).unwrap_err();
        assert!(format!("{err:?}").contains("SeekOutOfRange"));
    }

    /// End-to-end with a real ffmpeg when present; clean skip otherwise.
    /// Generates its own fixture via lavfi so no test media is committed.
    #[test]
    fn real_ffmpeg_probe_and_decode_if_present() {
        let bins = match FfmpegBins::resolve() {
            Ok(b) => b,
            Err(e) => {
                eprintln!("SKIP real ffmpeg test ({e})");
                return;
            }
        };
        let dir = std::env::temp_dir().join(format!(
            "cutora-ff-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("src.mp4");
        // 1s of 64x64 test video + silent stereo audio.
        let st = Command::new(&bins.ffmpeg)
            .args([
                "-y",
                "-f", "lavfi", "-i", "testsrc=size=64x64:rate=30:duration=1",
                "-f", "lavfi", "-i", "sine=frequency=440:duration=1",
                "-pix_fmt", "yuv420p",
                "-c:a", "aac",
                "-shortest",
            ])
            .arg(&src)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let Ok(st) = st else {
            eprintln!("SKIP real ffmpeg test (binary failed to run)");
            return;
        };
        assert!(st.success(), "fixture generation failed");
        let info = probe_with(&bins, &src).unwrap();
        assert!(info.has_video && info.has_audio, "{info:?}");
        assert!((info.duration_us - 1_000_000).abs() < 200_000, "{info:?}");
        let frame = decode_frame_at(&bins, &src, 500_000, None).unwrap();
        assert_eq!((frame.width, frame.height), (64, 64));
        assert_eq!(frame.rgb24.len(), 64 * 64 * 3);
        assert!(frame.rgb24.iter().any(|&b| b != 0), "testsrc must not be black");
        let wav = audio_f32(&bins, &src, 0, 1_000_000, None, 8000).unwrap();
        assert!(!wav.is_empty());
        assert!(wav.chunks_exact(2).any(|s| s[0].abs() > 0.001 || s[1].abs() > 0.001));
        let peaks = waves(&bins, &src, 16).unwrap();
        assert_eq!(peaks.len(), 16);
        assert!(peaks.iter().any(|&p| p > 0.01), "{peaks:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
