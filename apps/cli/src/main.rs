//! Cutora CLI: same brain as desktop/MCP, headless.
//!
//! Exit codes: 0 ok, 2 usage, 3 media-missing, 4 export-failed.

use clap::{Parser, Subcommand};
use image::ImageEncoder;
use std::path::PathBuf;

#[derive(Debug, Parser)]
#[command(name = "cutora", version)]
struct Cli {
    /// Job folder.
    #[arg(long, default_value = ".")]
    dir: PathBuf,
    /// Machine-readable output.
    #[arg(long, default_value_t = false)]
    json: bool,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Debug, Subcommand)]
enum Cmd {
    /// Create fresh job folder.
    New {
        name: String,
        #[arg(long, default_value = "9:16")]
        shape: String,
        #[arg(long, default_value_t = 30.0)]
        fps: f32,
    },
    /// Show summary.
    Open {},
    /// List lanes + clips.
    List {
        #[arg(long, default_value_t = true)]
        tracks: bool,
    },
    /// Copy media into assets/ + register material.
    Import { path: PathBuf },
    /// Trim clip edge.
    Trim {
        id: String,
        #[arg(long)] start: Option<String>,
        #[arg(long)] end: Option<String>,
    },
    /// Split clip.
    Split { id: String, #[arg(long)] at: String },
    /// Move clip.
    Move { id: String, #[arg(long)] to: String, #[arg(long)] track: Option<String> },
    /// Delete clip.
    Delete { id: String, #[arg(long, default_value_t = false)] ripple: bool },
    /// Keyframe set.
    KeyframeSet {
        #[arg(long)] clip: String,
        #[arg(long)] prop: String,
        #[arg(long)] at: String,
        #[arg(long)] value: f64,
    },
    /// Undo / redo.
    Undo {},
    Redo {},
    /// Environment + project checks.
    Doctor {},
    /// Import a timeline draft file (draft_content.json) from another editor.
    DraftImport { draft: PathBuf },
    /// Decode + composite a single frame to PNG (Phase 2 preview).
    Preview {
        #[arg(long)] at: String,
        #[arg(long, default_value_t = 540)] width: u32,
        #[arg(long)] out: PathBuf,
    },
    /// Export timeline to MP4/WebM (Phase 2 export).
    Export {
        #[arg(long)] out: PathBuf,
        #[arg(long, default_value = "mp4")] format: String,
        #[arg(long, default_value = "high")] quality: String,
        #[arg(long, default_value_t = 30)] fps: u32,
        #[arg(long, default_value_t = true)] include_audio: bool,
        /// Wait for completion and stream NDJSON progress.
        #[arg(long, default_value_t = false)] wait: bool,
    },
}

/// Classify an import source into `(dest_rel, kind)`.
///
/// # Security
/// Only the final path component is used (`file_name`), so `../../etc/x.mp4`
/// maps to `assets/video/x.mp4` inside the job folder — traversal impossible.
fn classify_import(path: &std::path::Path) -> (String, cutora_model::MaterialKind) {
    let fname = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("media")
        .to_owned();
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_lowercase();
    let (sub, kind) = if ["wav", "mp3", "aac", "ogg", "flac"].contains(&ext.as_str()) {
        ("audio", cutora_model::MaterialKind::Audio)
    } else if ["png", "jpg", "jpeg", "webp"].contains(&ext.as_str()) {
        ("image", cutora_model::MaterialKind::Image)
    } else {
        ("video", cutora_model::MaterialKind::Video)
    };
    (format!("assets/{sub}/{fname}"), kind)
}

fn out_json(json: bool, v: serde_json::Value, human: String) {
    if json {
        println!("{}", serde_json::to_string(&v).unwrap_or_default());
    } else {
        println!("{human}");
    }
}

fn parse_user_time(s: &str) -> Result<i64, String> {
    cutora_time::parse_time(s, cutora_time::Fps::F30)
        .map(|t| t.0)
        .map_err(|e| e.to_string())
}

fn main() {
    let code = run();
    std::process::exit(code);
}

fn run() -> i32 {
    let cli = Cli::try_parse();
    let cli = match cli {
        Ok(c) => c,
        Err(e) => {
            e.print().ok();
            return 2;
        }
    };
    match dispatch(cli) {
        Ok(()) => 0,
        Err((code, msg)) => {
            eprintln!("error: {msg}");
            code
        }
    }
}

fn dispatch(cli: Cli) -> Result<(), (i32, String)> {
    match cli.cmd {
        Cmd::New { name, shape, fps } => {
            let (w, h) = match shape.as_str() {
                "16:9" => (1920, 1080),
                "1:1" => (1080, 1080),
                _ => (1080, 1920),
            };
            let bundle = cutora_persist::new_job(&cli.dir, &name, w, h, &shape, fps)
                .map_err(|e| (4, e.to_string()))?;
            out_json(
                cli.json,
                serde_json::json!({"id": bundle.project.id, "name": bundle.project.name}),
                format!("created {} {}", bundle.project.id, bundle.project.name),
            );
            Ok(())
        }
        Cmd::Open {} => {
            let b = cutora_persist::load_bundle(&cli.dir).map_err(|e| (4, e.to_string()))?;
            let clips: usize = b.scenes.iter().flat_map(|s| &s.tracks).map(|t| t.segments.len()).sum();
            out_json(
                cli.json,
                serde_json::json!({"id": b.project.id, "tracks": b.scenes.iter().map(|s| s.tracks.len()).sum::<usize>(), "clips": clips, "duration_us": b.project.duration_us}),
                format!("{} tracks clips={clips} duration={}us", b.project.name, b.project.duration_us),
            );
            Ok(())
        }
        Cmd::List { tracks: _ } => {
            let b = cutora_persist::load_bundle(&cli.dir).map_err(|e| (4, e.to_string()))?;
            if cli.json {
                println!("{}", serde_json::to_string_pretty(&b.scenes).unwrap_or_default());
            } else {
                for scene in &b.scenes {
                    println!("scene {} {}", scene.id, scene.name);
                    for t in &scene.tracks {
                        println!("  track {} {:?} {}", t.id, t.track_type, t.name);
                        for s in &t.segments {
                            println!(
                                "    clip {} mat={} target={}+{}us",
                                s.id, s.material_id, s.target.start, s.target.duration
                            );
                        }
                    }
                }
            }
            Ok(())
        }
        Cmd::Import { path } => {
            if !path.exists() {
                return Err((3, format!("media missing: {} (fix: check the path and retry)", path.display())));
            }
            let mut b = cutora_persist::load_bundle(&cli.dir).map_err(|e| (4, e.to_string()))?;
            let (dest_rel, kind) = classify_import(&path);
            let fname = dest_rel.rsplit('/').next().unwrap_or("media").to_owned();
            let dest = cli.dir.join(&dest_rel);
            if let Some(p) = dest.parent() {
                std::fs::create_dir_all(p).map_err(|e| (4, e.to_string()))?;
            }
            std::fs::copy(&path, &dest).map_err(|e| (3, format!("copy failed: {e}")))?;
            let id = uuid::Uuid::new_v4().to_string();
            // Real probe: resolve duration/fps via FFmpeg when available.
            // Missing ffmpeg is not fatal — the clip imports with duration 0
            // and resolves on the next machine with ffmpeg installed.
            let (duration_us, fps) = probe_import(&dest).unwrap_or((0, None));
            b.materials.push(cutora_model::Material {
                id: id.clone(),
                kind,
                path: dest_rel,
                duration_us,
                name: fname,
                fps,
                ..Default::default()
            });
            cutora_persist::save_bundle_atomic(&cli.dir, &b).map_err(|e| (4, e.to_string()))?;
            out_json(cli.json, serde_json::json!({"mediaId": id}), format!("imported {id}"));
            Ok(())
        }
        Cmd::Trim { id, start, end } => {
            let mut ed = cutora_editor::Editor::open(&cli.dir).map_err(|e| (4, e.to_string()))?;
            let seg: cutora_model::SegmentId =
                id.parse().map_err(|_| (2, "bad segment id (fix: run `list --json` for valid ids)".to_owned()))?;
            if let Some(s) = start {
                let to_us = parse_user_time(&s).map_err(|e| (2, e))?;
                ed.dispatch(cutora_editor::Command::Trim {
                    seg, edge: cutora_editor::Edge::Head, to_us,
                }).map_err(|e| (4, e.to_string()))?;
            }
            if let Some(s) = end {
                let to_us = parse_user_time(&s).map_err(|e| (2, e))?;
                ed.dispatch(cutora_editor::Command::Trim {
                    seg, edge: cutora_editor::Edge::Tail, to_us,
                }).map_err(|e| (4, e.to_string()))?;
            }
            out_json(cli.json, serde_json::json!({"ok": true}), "trimmed".to_owned());
            Ok(())
        }
        Cmd::Split { id, at } => {
            let mut ed = cutora_editor::Editor::open(&cli.dir).map_err(|e| (4, e.to_string()))?;
            let seg: cutora_model::SegmentId =
                id.parse().map_err(|_| (2, "bad segment id (fix: run `list --json` for valid ids)".to_owned()))?;
            let at_us = parse_user_time(&at).map_err(|e| (2, e))?;
            ed.dispatch(cutora_editor::Command::Split { seg, at_us })
                .map_err(|e| (4, e.to_string()))?;
            out_json(cli.json, serde_json::json!({"ok": true}), "split".to_owned());
            Ok(())
        }
        Cmd::Move { id, to, track } => {
            let mut ed = cutora_editor::Editor::open(&cli.dir).map_err(|e| (4, e.to_string()))?;
            let seg: cutora_model::SegmentId =
                id.parse().map_err(|_| (2, "bad segment id (fix: run `list --json` for valid ids)".to_owned()))?;
            let to_us = parse_user_time(&to).map_err(|e| (2, e))?;
            let to_track = track.map(|t| t.parse().map(|u| cutora_model::TrackId(u))).transpose()
                .map_err(|_| (2, "bad track id (fix: run `list --json` for valid ids)".to_owned()))?;
            ed.dispatch(cutora_editor::Command::Move { seg, to_us, to_track })
                .map_err(|e| (4, e.to_string()))?;
            out_json(cli.json, serde_json::json!({"ok": true}), "moved".to_owned());
            Ok(())
        }
        Cmd::Delete { id, ripple } => {
            let mut ed = cutora_editor::Editor::open(&cli.dir).map_err(|e| (4, e.to_string()))?;
            let seg: cutora_model::SegmentId =
                id.parse().map_err(|_| (2, "bad segment id (fix: run `list --json` for valid ids)".to_owned()))?;
            ed.dispatch(cutora_editor::Command::Delete { seg, ripple })
                .map_err(|e| (4, e.to_string()))?;
            out_json(cli.json, serde_json::json!({"ok": true}), "deleted".to_owned());
            Ok(())
        }
        Cmd::KeyframeSet { clip, prop, at, value } => {
            let mut ed = cutora_editor::Editor::open(&cli.dir).map_err(|e| (4, e.to_string()))?;
            let seg: cutora_model::SegmentId =
                clip.parse().map_err(|_| (2, "bad segment id (fix: run `list --json` for valid ids)".to_owned()))?;
            let at_us = parse_user_time(&at).map_err(|e| (2, e))?;
            ed.dispatch(cutora_editor::Command::KeyframeSet {
                seg, property: prop, at_us, values: vec![value],
            }).map_err(|e| (4, e.to_string()))?;
            out_json(cli.json, serde_json::json!({"ok": true}), "keyframed".to_owned());
            Ok(())
        }
        Cmd::Undo {} => {
            let mut ed = cutora_editor::Editor::open(&cli.dir).map_err(|e| (4, e.to_string()))?;
            ed.undo().map_err(|e| (4, e.to_string()))?;
            out_json(cli.json, serde_json::json!({"ok": true}), "undone".to_owned());
            Ok(())
        }
        Cmd::Redo {} => {
            let mut ed = cutora_editor::Editor::open(&cli.dir).map_err(|e| (4, e.to_string()))?;
            ed.redo().map_err(|e| (4, e.to_string()))?;
            out_json(cli.json, serde_json::json!({"ok": true}), "redone".to_owned());
            Ok(())
        }
        Cmd::Doctor {} => {
            let checks = vec![
                ("project", cli.dir.join("project.json").exists()),
                ("tracks", cli.dir.join("tracks.json").exists()),
                ("ffmpeg", which_ffmpeg().is_some()),
                ("gpu", cutora_gpu::gpu_available()),
            ];
            let ok = checks.iter().all(|(_, v)| *v);
            if cli.json {
                println!("{}", serde_json::json!({"checks": checks.iter().map(|(k, v)| (*k, *v)).collect::<serde_json::Value>()}));
            } else {
                for (k, v) in &checks {
                    println!("{k}: {}", if *v { "ok" } else { "MISSING" });
                }
                println!("ffmpeg: run `moon run media:setup` or install ffmpeg if missing");
            }
            if ok { Ok(()) } else { Err((4, "doctor: job incomplete".to_owned())) }
        }
        Cmd::DraftImport { draft } => {
            let report = cutora_persist::legacy_import(&draft).map_err(|e| (3, e.to_string()))?;
            cutora_persist::save_bundle_atomic(&cli.dir, &report.bundle).map_err(|e| (4, e.to_string()))?;
            out_json(cli.json, serde_json::json!({"warnings": report.warnings}),
                format!("imported, {} warnings", report.warnings.len()));
            Ok(())
        }
        Cmd::Preview { at, width, out } => {
            let at_us = parse_user_time(&at).map_err(|e| (2, e))?;
            let b = cutora_persist::load_bundle(&cli.dir).map_err(|e| (4, e.to_string()))?;
            let scene = b.scenes.iter().find(|s| s.is_main).ok_or((4, "no main scene".to_owned()))?;
            let nodes = cutora_compositor::build_scene(&b, &scene.id, cutora_time::MediaTime(at_us));
            let height = (width as f64 * b.project.canvas.height as f64 / b.project.canvas.width as f64) as u32;
            let rgba = cutora_compositor::compose_frame(&nodes, width, height)
                .map_err(|e| (4, e.to_string()))?;
            save_png(&out, width, height, &rgba).map_err(|e| (4, e.to_string()))?;
            out_json(cli.json, serde_json::json!({"ok": true, "out": out.display().to_string()}), format!("preview {at}s -> {}", out.display()));
            Ok(())
        }
        Cmd::Export { out, format, quality, fps, include_audio, wait } => {
            let b = cutora_persist::load_bundle(&cli.dir).map_err(|e| (4, e.to_string()))?;
            let fmt = match format.as_str() { "webm" => cutora_export::ExportFormat::WebM, _ => cutora_export::ExportFormat::Mp4 };
            let qual = match quality.as_str() { "low" => cutora_export::ExportQuality::Low, "medium" => cutora_export::ExportQuality::Medium, "very_high" => cutora_export::ExportQuality::VeryHigh, _ => cutora_export::ExportQuality::High };
            let width = b.project.canvas.width;
            let height = b.project.canvas.height;
            let opts = cutora_export::ExportOptions { format: fmt, quality: qual, fps, include_audio, width, height, out: out.clone() };
            let duration = b.project.duration_us.max(1);
            let scene = b.scenes.iter().find(|s| s.is_main).ok_or((4, "no main scene".to_owned()))?;
            let step_us = 1_000_000i64 / fps.max(1) as i64;
            // Stream frames one at a time (never buffer the whole timeline).
            let scene_id = scene.id.clone();
            let n_frames = ((duration + step_us - 1) / step_us).max(1) as usize;
            let black = vec![0u8; width as usize * height as usize * 3];
            let frames = (0..n_frames).map(move |i| {
                let t = i as i64 * step_us;
                let nodes = cutora_compositor::build_scene(&b, &scene_id, cutora_time::MediaTime(t));
                let rgb = match cutora_compositor::compose_frame(&nodes, width, height) {
                    Ok(rgba) => rgba.chunks(4).flat_map(|c| [c[0], c[1], c[2]]).collect(),
                    Err(e) => {
                        eprintln!("export warning: frame at {t}us failed to compose ({e}), using black");
                        black.clone()
                    }
                };
                (cutora_time::MediaTime(t), rgb)
            });
            let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let mut last_pct = 0.0f32;
            let result = cutora_export::encode_rawvideo(frames, duration, opts, cancel, |pct, eta| {
                if wait && (pct - last_pct).abs() >= 1.0 {
                    last_pct = pct;
                    println!("{}", serde_json::json!({"pct": pct, "eta_s": eta}));
                }
            });
            out_json(
                cli.json,
                serde_json::json!({"success": result.success, "output": result.output.map(|p| p.display().to_string()), "error": result.error, "cancelled": result.cancelled}),
                if result.success { format!("exported {}", out.display()) } else { format!("export failed: {:?}", result.error) },
            );
            if result.success { Ok(()) } else { Err((4, result.error.unwrap_or_else(|| "export failed".to_owned()))) }
        }
    }
}

/// Probe an imported file for duration/fps. Returns `(0, None)` when ffmpeg
/// is absent or the probe fails (import still succeeds; duration resolves later).
fn probe_import(path: &std::path::Path) -> Option<(i64, Option<f32>)> {
    let bins = cutora_media::FfmpegBins::resolve().ok()?;
    let info = cutora_media::probe_with(&bins, path).ok()?;
    let fps = info.video_stream().and_then(|s| s.fps).map(|f| f as f32);
    Some((info.duration_us, fps))
}

/// Locate ffmpeg binary (PATH or CUTORA_FFMPEG_BIN).
fn which_ffmpeg() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("CUTORA_FFMPEG_BIN") {
        let p = PathBuf::from(p);
        if p.exists() { return Some(p); }
    }
    // `which` equivalent: check PATH.
    if let Ok(paths) = std::env::var("PATH") {
        for dir in std::env::split_paths(&paths) {
            let cand = if cfg!(target_os = "windows") { dir.join("ffmpeg.exe") } else { dir.join("ffmpeg") };
            if cand.exists() { return Some(cand); }
        }
    }
    None
}

fn save_png(path: &PathBuf, width: u32, height: u32, rgba: &[u8]) -> std::io::Result<()> {
    let file = std::fs::File::create(path)?;
    let mut encoder = image::codecs::png::PngEncoder::new(file);
    encoder.write_image(rgba, width, height, image::ColorType::Rgba8.into())
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn import_traversal_stays_inside_job() {
        // `../../etc/x.mp4` must collapse to just `x.mp4` inside assets/.
        let (rel, kind) = classify_import(std::path::Path::new("../../etc/x.mp4"));
        assert_eq!(rel, "assets/video/x.mp4");
        assert!(!rel.contains(".."));
        assert_eq!(kind, cutora_model::MaterialKind::Video);
    }

    #[test]
    fn import_absolute_path_stays_inside_job() {
        let (rel, _) = classify_import(std::path::Path::new("C:\\Users\\Victim\\secret.mp4"));
        assert!(!rel.contains(':'));
        assert!(!rel.contains("Victim"));
        assert!(rel.starts_with("assets/"));
    }

    #[test]
    fn import_classifies_audio_and_image() {
        let (rel, kind) = classify_import(std::path::Path::new("song.MP3"));
        assert_eq!(rel, "assets/audio/song.MP3");
        assert_eq!(kind, cutora_model::MaterialKind::Audio);
        let (rel, kind) = classify_import(std::path::Path::new("pic.PNG"));
        assert_eq!(rel, "assets/image/pic.PNG");
        assert_eq!(kind, cutora_model::MaterialKind::Image);
    }

    #[test]
    fn import_unknown_extension_defaults_to_video() {
        let (rel, kind) = classify_import(std::path::Path::new("clip.mov"));
        assert_eq!(rel, "assets/video/clip.mov");
        assert_eq!(kind, cutora_model::MaterialKind::Video);
    }

    #[test]
    fn time_parser_rejects_garbage() {
        assert!(parse_user_time("").is_err());
        assert!(parse_user_time("abc").is_err());
        assert!(parse_user_time("00:00:07").is_err());
    }

    #[test]
    fn time_parser_accepts_all_formats() {
        assert_eq!(parse_user_time("6.5s").unwrap(), 6_500_000);
        assert_eq!(parse_user_time("250ms").unwrap(), 250_000);
        assert_eq!(parse_user_time("12f@30").unwrap(), 400_000);
    }
}
