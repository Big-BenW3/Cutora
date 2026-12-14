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
    Import {
        path: PathBuf,
        /// Override kind: video|audio|music|sfx|image (default: by extension).
        #[arg(long)] kind: Option<String>,
    },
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
    /// Add an empty lane.
    TrackAdd {
        #[arg(long, default_value = "video_overlay")] lane: String,
        #[arg(long, default_value = "Overlay")] name: String,
    },
    /// Remove a lane (main lane protected).
    TrackRemove { id: String },
    /// Set lane flags.
    TrackSet {
        id: String,
        #[arg(long)] muted: Option<bool>,
        #[arg(long)] hidden: Option<bool>,
        #[arg(long)] locked: Option<bool>,
        #[arg(long)] name: Option<String>,
    },
    /// Append a clip to a lane.
    ClipAdd {
        #[arg(long)] track: String,
        #[arg(long, default_value = "")] material_id: String,
        #[arg(long, default_value = "0s")] at: String,
        #[arg(long, default_value = "4s")] duration: String,
    },
    /// Set a head transition (dissolve/wipe/fade_black/fade_white).
    TransitionAdd {
        #[arg(long)] clip: String,
        #[arg(long, default_value = "dissolve")] kind: String,
        #[arg(long)] duration: String,
    },
    /// Clear a clip's head transition (hard cut).
    TransitionClear { #[arg(long)] clip: String },
    /// Create an empty multicam group.
    MulticamCreate {
        #[arg(long)] group: String,
        #[arg(long, default_value = "Multicam")] name: String,
    },
    /// Add a camera angle to a group.
    MulticamAddAngle {
        #[arg(long)] group: String,
        #[arg(long, default_value_t = 0)] index: u32,
        #[arg(long, default_value = "")] name: String,
        #[arg(long)] material: String,
        #[arg(long, default_value_t = 0)] offset_us: i64,
    },
    /// Program a multicam switch (angle goes live at time).
    MulticamSwitch {
        #[arg(long)] group: String,
        #[arg(long)] angle: u32,
        #[arg(long)] at: String,
    },
    /// Set an angle's sync offset (us).
    MulticamSetOffset {
        #[arg(long)] group: String,
        #[arg(long)] angle: u32,
        #[arg(long)] offset_us: i64,
    },
    /// Sync two materials by audio correlation, print offset_us to add to target.
    MulticamSync {
        #[arg(long)] reference: String,
        #[arg(long)] target: String,
        #[arg(long, default_value_t = 2000000)] max_lag_us: i64,
    },
    /// Link a clip to a multicam group (empty clears).
    ClipSetGroup {
        #[arg(long)] clip: String,
        #[arg(long, default_value = "")] group: String,
    },
    /// Attach a named effect (e.g. chroma-key, background-blur, grade).
    EffectAttach {
        #[arg(long)] clip: String,
        #[arg(long)] effect: String,
    },
    /// Upsert effect params (validated + clamped). Params as JSON object.
    EffectSet {
        #[arg(long)] clip: String,
        #[arg(long)] effect: String,
        #[arg(long, default_value = "{}")] params: String,
        #[arg(long, default_value = "{}")] curves: String,
        #[arg(long)] lut: Option<String>,
        #[arg(long, default_value_t = true)] enabled: bool,
    },
    /// Detach a named effect.
    EffectDetach {
        #[arg(long)] clip: String,
        #[arg(long)] effect: String,
    },
    /// Set static transform (any subset).
    Transform {
        #[arg(long)] clip: String,
        #[arg(long)] x: Option<f32>,
        #[arg(long)] y: Option<f32>,
        #[arg(long)] scale_x: Option<f32>,
        #[arg(long)] scale_y: Option<f32>,
        #[arg(long)] rotation: Option<f32>,
        #[arg(long)] alpha: Option<f32>,
        #[arg(long)] flip_h: Option<bool>,
        #[arg(long)] flip_v: Option<bool>,
    },
    /// Set playback speed 0.25..4.
    Speed { #[arg(long)] clip: String, #[arg(long)] speed: f32, #[arg(long, default_value_t = false)] optical_flow: bool },
    /// Set reverse playback.
    Reverse { #[arg(long)] clip: String, #[arg(long)] reverse: bool },
    /// Set volume gain 0..4.
    Volume { #[arg(long)] clip: String, #[arg(long)] volume: f32 },
    /// Set fades (us).
    Fade {
        #[arg(long)] clip: String,
        #[arg(long)] fade_in_us: Option<i64>,
        #[arg(long)] fade_out_us: Option<i64>,
    },
    /// Show/hide a clip.
    Visible { #[arg(long)] clip: String, #[arg(long)] visible: bool },
    /// Set/clear text content (empty string clears).
    Text {
        #[arg(long)] clip: String,
        #[arg(long, default_value = "")] text: String,
        #[arg(long, default_value_t = 64.0)] size: f32,
        /// Entrance template: static|pop|fade|slide-up|slide-left|bounce|typewriter.
        #[arg(long, default_value = "")] template: String,
    },
    /// List animated text templates.
    TextTemplates {},
    /// Add a shape mask (circle|rect|linear|mirror|heart|star).
    MaskAdd {
        #[arg(long)] clip: String,
        #[arg(long, default_value = "rect")] shape: String,
        #[arg(long, default_value_t = 0.0)] feather: f32,
        #[arg(long, default_value_t = false)] invert: bool,
    },
    /// Remove all masks from a clip.
    MaskClear { #[arg(long)] clip: String },
    /// Import SRT captions onto a lane (creates one clip per cue).
    CaptionsImport { #[arg(long)] track: String, srt: PathBuf },
    /// Generate captions from audio via whisper (word timestamps -> text_auto clips).
    CaptionsGenerate {
        #[arg(long)] material: String,
        #[arg(long)] track: String,
        #[arg(long, default_value = "base.en")] model: String,
        #[arg(long, default_value = "en")] language: String,
    },
    /// Extract audio from a video material to WAV + register it.
    AudioExtract {
        #[arg(long)] material: String,
        #[arg(long, default_value = "extracted.wav")] out_name: String,
    },
    /// Denoise an audio material offline (afftdn) + register enhanced copy.
    AudioEnhance {
        #[arg(long)] material: String,
        #[arg(long, default_value_t = 0.6)] strength: f32,
    },
    /// Synthesize speech to WAV via espeak-ng/piper + register it.
    Tts {
        text: String,
        #[arg(long, default_value = "en")] voice: String,
        #[arg(long, default_value_t = 175)] wpm: u32,
        #[arg(long, default_value = "tts.wav")] out_name: String,
    },
    /// Pitch/speed shift an audio material + register the result.
    VoiceChange {
        #[arg(long)] material: String,
        #[arg(long, default_value_t = 0.0)] pitch_semi: f32,
        #[arg(long, default_value_t = 1.0)] rate: f32,
    },
    /// Isolate vocals or instrumental (pure DSP) + register the result.
    VocalIsolate {
        #[arg(long)] material: String,
        #[arg(long, default_value = "vocals")] mode: String,
    },
    /// Remove an asset from the store-room pool.
    MediaRemove { id: String },
    /// Remove a keyframe property from a clip.
    KeyframeClear {
        #[arg(long)] clip: String,
        #[arg(long)] prop: String,
    },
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
        /// Render size: canvas|720p|1080p|4k|8k (compositor renders directly).
        #[arg(long, default_value = "canvas")] size: String,
        /// Post-encode upscale when size > canvas: none|lanczos|waifu2x|realesrgan.
        #[arg(long, default_value = "none")] upscale: String,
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

fn parse_seg(id: &str) -> Result<cutora_model::SegmentId, (i32, String)> {
    id.parse()
        .map_err(|_| (2, "bad segment id (fix: run `list --json` for valid ids)".to_owned()))
}

fn parse_track(id: &str) -> Result<cutora_model::TrackId, (i32, String)> {
    id.parse()
        .map(|u| cutora_model::TrackId(u))
        .map_err(|_| (2, "bad track id (fix: run `list --json` for valid ids)".to_owned()))
}

fn parse_lane_type(s: &str) -> Result<cutora_model::scene::TrackType, (i32, String)> {
    use cutora_model::scene::TrackType;
    match s.to_lowercase().as_str() {
        "video_main" | "main" => Ok(TrackType::VideoMain),
        "video_overlay" | "overlay" => Ok(TrackType::VideoOverlay),
        "multicam" | "multicam_program" | "cam" => Ok(TrackType::MultiCam),
        "text_manual" | "text" => Ok(TrackType::TextManual),
        "text_auto" | "captions" => Ok(TrackType::TextAuto),
        "audio" => Ok(TrackType::Audio),
        "sticker" => Ok(TrackType::Sticker),
        "effect" => Ok(TrackType::Effect),
        _ => Err((2, "bad lane type (fix: video_main|video_overlay|multicam|text_manual|text_auto|audio|sticker|effect)".to_owned())),
    }
}

fn parse_transition_kind(s: &str) -> Result<cutora_model::TransitionKind, (i32, String)> {
    use cutora_model::TransitionKind;
    match s.to_lowercase().as_str() {
        "dissolve" | "cross-dissolve" | "cross_dissolve" => Ok(TransitionKind::Dissolve),
        "wipe-left" | "wipe_left" => Ok(TransitionKind::WipeLeft),
        "wipe-right" | "wipe_right" => Ok(TransitionKind::WipeRight),
        "wipe-up" | "wipe_up" => Ok(TransitionKind::WipeUp),
        "wipe-down" | "wipe_down" => Ok(TransitionKind::WipeDown),
        "fade-black" | "fade_black" | "fade-to-black" => Ok(TransitionKind::FadeBlack),
        "fade-white" | "fade_white" | "fade-to-white" => Ok(TransitionKind::FadeWhite),
        _ => Err((2, "bad transition kind (fix: use dissolve|wipe-left|wipe-right|wipe-up|wipe-down|fade-black|fade-white)".to_owned())),
    }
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
        Cmd::Import { path, kind } => {
            if !path.exists() {
                return Err((3, format!("media missing: {} (fix: check the path and retry)", path.display())));
            }
            let mut b = cutora_persist::load_bundle(&cli.dir).map_err(|e| (4, e.to_string()))?;
            let (mut dest_rel, mut mat_kind) = classify_import(&path);
            if let Some(k) = kind {
                mat_kind = match k.to_lowercase().as_str() {
                    "video" => cutora_model::MaterialKind::Video,
                    "audio" => cutora_model::MaterialKind::Audio,
                    "music" => cutora_model::MaterialKind::Music,
                    "sfx" => cutora_model::MaterialKind::Sfx,
                    "image" => cutora_model::MaterialKind::Image,
                    "text" => cutora_model::MaterialKind::Text,
                    _ => return Err((2, "bad --kind (fix: use video|audio|music|sfx|image|text)".to_owned())),
                };
                // Redirect into the kind's folder: music/sfx live under audio/.
                let fname = dest_rel.rsplit('/').next().unwrap_or("media").to_owned();
                let sub = match mat_kind {
                    cutora_model::MaterialKind::Music => "audio/music",
                    cutora_model::MaterialKind::Sfx => "audio/sfx",
                    cutora_model::MaterialKind::Audio => "audio",
                    cutora_model::MaterialKind::Image => "image",
                    cutora_model::MaterialKind::Video => "video",
                    _ => "video",
                };
                dest_rel = format!("assets/{sub}/{fname}");
            }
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
                kind: mat_kind,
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
        Cmd::KeyframeClear { clip, prop } => {
            let mut ed = cutora_editor::Editor::open(&cli.dir).map_err(|e| (4, e.to_string()))?;
            let seg = parse_seg(&clip)?;
            ed.dispatch(cutora_editor::Command::KeyframeClear { seg, property: prop })
                .map_err(|e| (4, e.to_string()))?;
            out_json(cli.json, serde_json::json!({"ok": true}), "keyframe cleared".to_owned());
            Ok(())
        }
        Cmd::TrackAdd { lane, name } => {
            let mut ed = cutora_editor::Editor::open(&cli.dir).map_err(|e| (4, e.to_string()))?;
            let track = cutora_model::TrackId::new();
            let track_type = parse_lane_type(&lane)?;
            ed.dispatch(cutora_editor::Command::TrackAdd { track, track_type, name })
                .map_err(|e| (4, e.to_string()))?;
            out_json(cli.json, serde_json::json!({"id": track.to_string()}), format!("track added {track}"));
            Ok(())
        }
        Cmd::TrackRemove { id } => {
            let mut ed = cutora_editor::Editor::open(&cli.dir).map_err(|e| (4, e.to_string()))?;
            let track = parse_track(&id)?;
            ed.dispatch(cutora_editor::Command::TrackRemove { track })
                .map_err(|e| (4, e.to_string()))?;
            out_json(cli.json, serde_json::json!({"ok": true}), "track removed".to_owned());
            Ok(())
        }
        Cmd::TrackSet { id, muted, hidden, locked, name } => {
            let mut ed = cutora_editor::Editor::open(&cli.dir).map_err(|e| (4, e.to_string()))?;
            let track = parse_track(&id)?;
            ed.dispatch(cutora_editor::Command::TrackSet { track, muted, hidden, locked, name })
                .map_err(|e| (4, e.to_string()))?;
            out_json(cli.json, serde_json::json!({"ok": true}), "track updated".to_owned());
            Ok(())
        }
        Cmd::ClipAdd { track, material_id, at, duration } => {
            let mut ed = cutora_editor::Editor::open(&cli.dir).map_err(|e| (4, e.to_string()))?;
            let track = parse_track(&track)?;
            let at_us = parse_user_time(&at).map_err(|e| (2, e))?;
            let dur_us = parse_user_time(&duration).map_err(|e| (2, e))?;
            let seg = cutora_model::scene::Segment {
                target: cutora_model::scene::TimeRange { start: at_us, duration: dur_us },
                material_id,
                ..Default::default()
            };
            let id = seg.id.to_string();
            ed.dispatch(cutora_editor::Command::Add { track, seg })
                .map_err(|e| (4, e.to_string()))?;
            out_json(cli.json, serde_json::json!({"id": id}), format!("clip added {id}"));
            Ok(())
        }
        Cmd::TransitionAdd { clip, kind, duration } => {
            let mut ed = cutora_editor::Editor::open(&cli.dir).map_err(|e| (4, e.to_string()))?;
            let seg = parse_seg(&clip)?;
            let kind = parse_transition_kind(&kind)?;
            let dur_us = parse_user_time(&duration).map_err(|e| (2, e))?;
            ed.dispatch(cutora_editor::Command::SetTransition {
                seg,
                transition: Some(cutora_model::TransitionSpec { kind, duration_us: dur_us }),
            })
            .map_err(|e| (4, e.to_string()))?;
            out_json(cli.json, serde_json::json!({"ok": true}), "transition set".to_owned());
            Ok(())
        }
        Cmd::TransitionClear { clip } => {
            let mut ed = cutora_editor::Editor::open(&cli.dir).map_err(|e| (4, e.to_string()))?;
            let seg = parse_seg(&clip)?;
            ed.dispatch(cutora_editor::Command::SetTransition { seg, transition: None })
                .map_err(|e| (4, e.to_string()))?;
            out_json(cli.json, serde_json::json!({"ok": true}), "transition cleared".to_owned());
            Ok(())
        }
        Cmd::MulticamCreate { group, name } => {
            let mut ed = cutora_editor::Editor::open(&cli.dir).map_err(|e| (4, e.to_string()))?;
            ed.dispatch(cutora_editor::Command::MultiCamCreate { group_id: group, name })
                .map_err(|e| (4, e.to_string()))?;
            out_json(cli.json, serde_json::json!({"ok": true}), "multicam group created".to_owned());
            Ok(())
        }
        Cmd::MulticamAddAngle { group, index, name, material, offset_us } => {
            let mut ed = cutora_editor::Editor::open(&cli.dir).map_err(|e| (4, e.to_string()))?;
            ed.dispatch(cutora_editor::Command::MultiCamAddAngle {
                group_id: group,
                index,
                name,
                material_id: material,
                offset_us,
            })
            .map_err(|e| (4, e.to_string()))?;
            out_json(cli.json, serde_json::json!({"ok": true}), "angle added".to_owned());
            Ok(())
        }
        Cmd::MulticamSwitch { group, angle, at } => {
            let mut ed = cutora_editor::Editor::open(&cli.dir).map_err(|e| (4, e.to_string()))?;
            let at_us = parse_user_time(&at).map_err(|e| (2, e))?;
            ed.dispatch(cutora_editor::Command::MultiCamSwitch { group_id: group, angle, at_us })
                .map_err(|e| (4, e.to_string()))?;
            out_json(cli.json, serde_json::json!({"ok": true}), "switch programmed".to_owned());
            Ok(())
        }
        Cmd::MulticamSetOffset { group, angle, offset_us } => {
            let mut ed = cutora_editor::Editor::open(&cli.dir).map_err(|e| (4, e.to_string()))?;
            ed.dispatch(cutora_editor::Command::MultiCamSetOffset { group_id: group, angle, offset_us })
                .map_err(|e| (4, e.to_string()))?;
            out_json(cli.json, serde_json::json!({"ok": true}), "offset set".to_owned());
            Ok(())
        }
        Cmd::MulticamSync { reference, target, max_lag_us } => {
            let b = cutora_persist::load_bundle(&cli.dir).map_err(|e| (4, e.to_string()))?;
            let find_path = |id: &str| -> Result<std::path::PathBuf, (i32, String)> {
                let m = b.materials.iter().find(|m| m.id == id).ok_or((2, format!("unknown material {id:?} (fix: check media_list)")))?;
                let p = cli.dir.join(&m.path);
                if !p.exists() {
                    return Err((3, format!("media file missing: {} (fix: re-import)", p.display())));
                }
                Ok(p)
            };
            let ref_path = find_path(&reference)?;
            let tgt_path = find_path(&target)?;
            let bins = cutora_media::FfmpegBins::resolve()
                .map_err(|e| (4, format!("ffmpeg missing: {e} (fix: install ffmpeg)")))?;
            // Decode mono 8k peaks for correlation (cheap, robust).
            let decode_mono = |p: &std::path::Path| -> Result<Vec<f32>, (i32, String)> {
                cutora_media::audio_f32(&bins, p, 0, 30_000_000, None, 8000)
                    .map(|stereo| stereo.chunks_exact(2).map(|c| (c[0] + c[1]) / 2.0).collect())
                    .map_err(|e| (4, format!("audio decode failed: {e}")))
            };
            let a = decode_mono(&ref_path)?;
            let bb = decode_mono(&tgt_path)?;
            let off = cutora_audio::sync_offset_samples(&a, &bb, 8000, max_lag_us);
            out_json(cli.json, serde_json::json!({"offset_us": off}), format!("sync offset {off}us (add to target via multicam-set-offset)"));
            Ok(())
        }
        Cmd::ClipSetGroup { clip, group } => {
            let mut ed = cutora_editor::Editor::open(&cli.dir).map_err(|e| (4, e.to_string()))?;
            let seg = parse_seg(&clip)?;
            ed.dispatch(cutora_editor::Command::SetGroup { seg, group_id: group })
                .map_err(|e| (4, e.to_string()))?;
            out_json(cli.json, serde_json::json!({"ok": true}), "group set".to_owned());
            Ok(())
        }
        Cmd::EffectAttach { clip, effect } => {
            let mut ed = cutora_editor::Editor::open(&cli.dir).map_err(|e| (4, e.to_string()))?;
            let seg = parse_seg(&clip)?;
            ed.dispatch(cutora_editor::Command::EffectAttach { seg, effect_id: effect })
                .map_err(|e| (4, e.to_string()))?;
            out_json(cli.json, serde_json::json!({"ok": true}), "effect attached".to_owned());
            Ok(())
        }
        Cmd::EffectSet { clip, effect, params, curves, lut, enabled } => {
            let mut ed = cutora_editor::Editor::open(&cli.dir).map_err(|e| (4, e.to_string()))?;
            let seg = parse_seg(&clip)?;
            let map: std::collections::HashMap<String, f64> =
                serde_json::from_str(&params).map_err(|e| (2, format!("bad --params JSON: {e} (fix: pass '{{\"sigma\": 8.0}}')")))?;
            let curve_map: std::collections::HashMap<String, Vec<f64>> =
                serde_json::from_str(&curves).map_err(|e| (2, format!("bad --curves JSON: {e} (fix: pass '{{\"sat\": [0,0,1,1]}}')")))?;
            if let Some(lut) = &lut {
                // Existence is checked here (ops only validates the name).
                let path = cli.dir.join("assets/luts").join(
                    std::path::Path::new(lut).file_name().unwrap_or_default(),
                );
                if !path.exists() {
                    return Err((3, format!("LUT missing: {} (fix: place the .cube in assets/luts/)", path.display())));
                }
            }
            ed.dispatch(cutora_editor::Command::EffectSet { seg, effect_id: effect, params: map, curves: curve_map, lut, enabled })
                .map_err(|e| (4, e.to_string()))?;
            out_json(cli.json, serde_json::json!({"ok": true}), "effect set".to_owned());
            Ok(())
        }
        Cmd::EffectDetach { clip, effect } => {
            let mut ed = cutora_editor::Editor::open(&cli.dir).map_err(|e| (4, e.to_string()))?;
            let seg = parse_seg(&clip)?;
            ed.dispatch(cutora_editor::Command::EffectDetach { seg, effect_id: effect })
                .map_err(|e| (4, e.to_string()))?;
            out_json(cli.json, serde_json::json!({"ok": true}), "effect detached".to_owned());
            Ok(())
        }
        Cmd::Transform { clip, x, y, scale_x, scale_y, rotation, alpha, flip_h, flip_v } => {
            let mut ed = cutora_editor::Editor::open(&cli.dir).map_err(|e| (4, e.to_string()))?;
            let seg = parse_seg(&clip)?;
            ed.dispatch(cutora_editor::Command::SetTransform {
                seg, x, y, scale_x, scale_y, rotation_deg: rotation, alpha, flip_h, flip_v,
            }).map_err(|e| (4, e.to_string()))?;
            out_json(cli.json, serde_json::json!({"ok": true}), "transform set".to_owned());
            Ok(())
        }
        Cmd::Speed { clip, speed, optical_flow } => {
            let mut ed = cutora_editor::Editor::open(&cli.dir).map_err(|e| (4, e.to_string()))?;
            let seg = parse_seg(&clip)?;
            // One undo step: batch speed + optical-flow flag together.
            let cmd = if optical_flow {
                cutora_editor::Command::Batch(vec![
                    cutora_editor::Command::SetSpeed { seg, speed },
                    cutora_editor::Command::SetOpticalFlow { seg, optical_flow: true },
                ])
            } else {
                cutora_editor::Command::SetSpeed { seg, speed }
            };
            ed.dispatch(cmd).map_err(|e| (4, e.to_string()))?;
            out_json(cli.json, serde_json::json!({"ok": true}), "speed set".to_owned());
            Ok(())
        }
        Cmd::Reverse { clip, reverse } => {
            let mut ed = cutora_editor::Editor::open(&cli.dir).map_err(|e| (4, e.to_string()))?;
            let seg = parse_seg(&clip)?;
            ed.dispatch(cutora_editor::Command::SetReverse { seg, reverse })
                .map_err(|e| (4, e.to_string()))?;
            out_json(cli.json, serde_json::json!({"ok": true}), "reverse set".to_owned());
            Ok(())
        }
        Cmd::Volume { clip, volume } => {
            let mut ed = cutora_editor::Editor::open(&cli.dir).map_err(|e| (4, e.to_string()))?;
            let seg = parse_seg(&clip)?;
            ed.dispatch(cutora_editor::Command::SetVolume { seg, volume })
                .map_err(|e| (4, e.to_string()))?;
            out_json(cli.json, serde_json::json!({"ok": true}), "volume set".to_owned());
            Ok(())
        }
        Cmd::Fade { clip, fade_in_us, fade_out_us } => {
            let mut ed = cutora_editor::Editor::open(&cli.dir).map_err(|e| (4, e.to_string()))?;
            let seg = parse_seg(&clip)?;
            ed.dispatch(cutora_editor::Command::SetFade { seg, fade_in_us, fade_out_us })
                .map_err(|e| (4, e.to_string()))?;
            out_json(cli.json, serde_json::json!({"ok": true}), "fades set".to_owned());
            Ok(())
        }
        Cmd::Visible { clip, visible } => {
            let mut ed = cutora_editor::Editor::open(&cli.dir).map_err(|e| (4, e.to_string()))?;
            let seg = parse_seg(&clip)?;
            ed.dispatch(cutora_editor::Command::SetVisible { seg, visible })
                .map_err(|e| (4, e.to_string()))?;
            out_json(cli.json, serde_json::json!({"ok": true}), "visibility set".to_owned());
            Ok(())
        }
        Cmd::Text { clip, text, size, template } => {
            let mut ed = cutora_editor::Editor::open(&cli.dir).map_err(|e| (4, e.to_string()))?;
            let seg = parse_seg(&clip)?;
            if !template.is_empty() && !cutora_textgfx::is_known_template(&template) {
                return Err((2, "bad --template (fix: use static|pop|fade|slide-up|slide-left|bounce|typewriter)".to_owned()));
            }
            let text = if text.is_empty() && template.is_empty() {
                None
            } else {
                Some(cutora_model::TextContent { text, size_px: size, template, ..Default::default() })
            };
            ed.dispatch(cutora_editor::Command::SetText { seg, text })
                .map_err(|e| (4, e.to_string()))?;
            out_json(cli.json, serde_json::json!({"ok": true}), "text set".to_owned());
            Ok(())
        }
        Cmd::TextTemplates {} => {
            let list: Vec<_> = cutora_textgfx::list_templates()
                .iter()
                .map(|(id, desc)| serde_json::json!({"id": id, "description": desc}))
                .collect();
            out_json(cli.json, serde_json::json!({"templates": list}), "pop|fade|slide-up|slide-left|bounce|typewriter (+ static)".to_owned());
            Ok(())
        }
        Cmd::MaskAdd { clip, shape, feather, invert } => {
            let mut ed = cutora_editor::Editor::open(&cli.dir).map_err(|e| (4, e.to_string()))?;
            let seg = parse_seg(&clip)?;
            match shape.to_lowercase().as_str() {
                "circle" | "rect" | "linear" | "mirror" | "heart" | "star" => {}
                _ => return Err((2, "bad shape (fix: circle|rect|linear|mirror|heart|star)".to_owned())),
            }
            let mask = cutora_model::MaskInstance {
                shape, feather, invert, ..Default::default()
            };
            ed.dispatch(cutora_editor::Command::MaskAdd { seg, mask })
                .map_err(|e| (4, e.to_string()))?;
            out_json(cli.json, serde_json::json!({"ok": true}), "mask added".to_owned());
            Ok(())
        }
        Cmd::MaskClear { clip } => {
            let mut ed = cutora_editor::Editor::open(&cli.dir).map_err(|e| (4, e.to_string()))?;
            let seg = parse_seg(&clip)?;
            ed.dispatch(cutora_editor::Command::MaskClear { seg })
                .map_err(|e| (4, e.to_string()))?;
            out_json(cli.json, serde_json::json!({"ok": true}), "masks cleared".to_owned());
            Ok(())
        }
        Cmd::CaptionsImport { track, srt } => {
            let content = std::fs::read_to_string(&srt).map_err(|e| (3, format!("cannot read SRT {}: {e}", srt.display())))?;
            let sub = cutora_textgfx::parse_srt(&content).map_err(|e| (2, e.to_string()))?;
            if sub.words.is_empty() {
                return Err((2, "SRT contained no words (fix: check cues and timestamps)".to_owned()));
            }
            let mut ed = cutora_editor::Editor::open(&cli.dir).map_err(|e| (4, e.to_string()))?;
            let track = parse_track(&track)?;
            let mut cmds = Vec::new();
            let mut i = 0;
            while i < sub.words.len() {
                let (cs, ce) = (sub.words[i].start_ms, sub.words[i].end_ms);
                let mut text = sub.words[i].text.clone();
                let mut j = i + 1;
                while j < sub.words.len() && sub.words[j].start_ms == cs && sub.words[j].end_ms == ce {
                    text.push(' ');
                    text.push_str(&sub.words[j].text);
                    j += 1;
                }
                cmds.push(cutora_editor::Command::Add {
                    track,
                    seg: cutora_model::scene::Segment {
                        target: cutora_model::scene::TimeRange {
                            start: cs * 1000,
                            duration: ((ce - cs) * 1000).max(100_000),
                        },
                        material_id: String::new(),
                        text: Some(cutora_model::TextContent { text, ..Default::default() }),
                        ..Default::default()
                    },
                });
                i = j;
            }
            let n = cmds.len();
            ed.dispatch(cutora_editor::Command::Batch(cmds)).map_err(|e| (4, e.to_string()))?;
            out_json(cli.json, serde_json::json!({"clips": n}), format!("imported {n} caption clips"));
            Ok(())
        }
        Cmd::CaptionsGenerate { material, track, model, language } => {
            let _ = language;
            let b = cutora_persist::load_bundle(&cli.dir).map_err(|e| (4, e.to_string()))?;
            let mat = b.materials.iter().find(|m| m.id == material).ok_or((2, format!("unknown material {material:?} (fix: check media_list)")))?;
            let src = cli.dir.join(&mat.path);
            if !src.exists() {
                return Err((3, format!("media file missing: {} (fix: re-import)", src.display())));
            }
            let whisper = cutora_textgfx::find_whisper().ok_or((4, "whisper not found (fix: install whisper.cpp and put it on PATH, or use captions-import with an SRT)".to_owned()))?;
            let bins = cutora_media::FfmpegBins::resolve().map_err(|e| (4, format!("ffmpeg missing: {e} (fix: install ffmpeg)")))?;
            // Extract mono 16k WAV for whisper.
            let workdir = cli.dir.join(format!(".whisper-{}.tmp", std::process::id()));
            std::fs::create_dir_all(&workdir).map_err(|e| (4, e.to_string()))?;
            let wav = workdir.join("speech.wav");
            let st = std::process::Command::new(&bins.ffmpeg)
                .args(["-y", "-i"]).arg(&src)
                .args(["-ac", "1", "-ar", "16000", "-c:a", "pcm_s16le"])
                .arg(&wav)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::piped())
                .output().map_err(|e| (4, format!("ffmpeg failed: {e}")))?;
            if !st.status.success() {
                let _ = std::fs::remove_dir_all(&workdir);
                return Err((4, "speech extraction failed (fix: check the file has audio)".to_owned()));
            }
            let prefix = workdir.join("out");
            let mut args = cutora_textgfx::whisper_args(whisper.to_str().unwrap_or("whisper"), &model, &wav, &prefix);
            let prog = args.remove(0);
            let st = std::process::Command::new(&prog)
                .args(&args)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::piped())
                .output().map_err(|e| (4, format!("whisper failed: {e}")))?;
            // whisper.cpp writes <prefix>.json
            let json_path = prefix.with_extension("json");
            let words = if st.status.success() {
                let text = std::fs::read_to_string(&json_path)
                    .map_err(|e| (4, format!("whisper output missing: {e} (fix: check the model path)")))?;
                cutora_textgfx::parse_whisper_json(&text).map_err(|e| (4, e.to_string()))?
            } else {
                let _ = std::fs::remove_dir_all(&workdir);
                return Err((4, "whisper transcription failed (fix: check the model file and audio)".to_owned()));
            };
            let _ = std::fs::remove_dir_all(&workdir);
            if words.is_empty() {
                return Err((4, "whisper found no speech (fix: check the audio has speech)".to_owned()));
            }
            let mut ed = cutora_editor::Editor::open(&cli.dir).map_err(|e| (4, e.to_string()))?;
            let track = parse_track(&track)?;
            let cmds: Vec<_> = words.into_iter().map(|w| {
                cutora_editor::Command::Add {
                    track,
                    seg: cutora_model::scene::Segment {
                        target: cutora_model::scene::TimeRange {
                            start: w.start_ms * 1000,
                            duration: ((w.end_ms - w.start_ms) * 1000).max(100_000),
                        },
                        material_id: String::new(),
                        text: Some(cutora_model::TextContent { text: w.text, ..Default::default() }),
                        ..Default::default()
                    },
                }
            }).collect();
            let n = cmds.len();
            ed.dispatch(cutora_editor::Command::Batch(cmds)).map_err(|e| (4, e.to_string()))?;
            out_json(cli.json, serde_json::json!({"clips": n}), format!("generated {n} caption clips"));
            Ok(())
        }
        Cmd::AudioExtract { material, out_name } => {
            let b = cutora_persist::load_bundle(&cli.dir).map_err(|e| (4, e.to_string()))?;
            let mat = b.materials.iter().find(|m| m.id == material).ok_or((2, format!("unknown material {material:?} (fix: check media_list)")))?;
            let src = cli.dir.join(&mat.path);
            if !src.exists() {
                return Err((3, format!("media file missing: {} (fix: re-import)", src.display())));
            }
            let bins = cutora_media::FfmpegBins::resolve().map_err(|e| (4, format!("ffmpeg missing: {e} (fix: install ffmpeg)")))?;
            let file = std::path::Path::new(&out_name).file_name().and_then(|s| s.to_str()).unwrap_or("extracted.wav");
            let dest_rel = format!("assets/audio/{file}");
            let dest = cli.dir.join(&dest_rel);
            if let Some(p) = dest.parent() { std::fs::create_dir_all(p).map_err(|e| (4, e.to_string()))?; }
            let st = std::process::Command::new(&bins.ffmpeg)
                .args(cutora_audio::extract_args(&src, &dest))
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::piped())
                .output().map_err(|e| (4, e.to_string()))?;
            if !st.status.success() {
                return Err((4, "audio extraction failed (fix: check the video has an audio stream)".to_owned()));
            }
            let mut ed = cutora_editor::Editor::open(&cli.dir).map_err(|e| (4, e.to_string()))?;
            let id = uuid::Uuid::new_v4().to_string();
            let (duration_us, _) = probe_import(&dest).unwrap_or((0, None));
            ed.dispatch(cutora_editor::Command::MaterialAdd {
                material: cutora_model::Material {
                    id: id.clone(), kind: cutora_model::MaterialKind::Audio,
                    path: dest_rel, duration_us, name: file.to_owned(), ..Default::default()
                },
            }).map_err(|e| (4, e.to_string()))?;
            out_json(cli.json, serde_json::json!({"mediaId": id}), format!("extracted {id}"));
            Ok(())
        }
        Cmd::AudioEnhance { material, strength } => {
            if !(0.0..=1.0).contains(&strength) {
                return Err((2, "bad --strength (fix: use 0..1)".to_owned()));
            }
            let b = cutora_persist::load_bundle(&cli.dir).map_err(|e| (4, e.to_string()))?;
            let mat = b.materials.iter().find(|m| m.id == material).ok_or((2, format!("unknown material {material:?}")))?;
            let src = cli.dir.join(&mat.path);
            if !src.exists() {
                return Err((3, format!("media file missing: {} (fix: re-import)", src.display())));
            }
            let bins = cutora_media::FfmpegBins::resolve().map_err(|e| (4, format!("ffmpeg missing: {e} (fix: install ffmpeg)")))?;
            let stem = std::path::Path::new(&mat.name).file_stem().and_then(|s| s.to_str()).unwrap_or("audio");
            let dest_rel = format!("assets/audio/{stem}-enhanced.wav");
            let dest = cli.dir.join(&dest_rel);
            if let Some(p) = dest.parent() { std::fs::create_dir_all(p).map_err(|e| (4, e.to_string()))?; }
            let st = std::process::Command::new(&bins.ffmpeg)
                .args(cutora_audio::denoise_args(&src, strength, &dest))
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::piped())
                .output().map_err(|e| (4, e.to_string()))?;
            if !st.status.success() {
                return Err((4, "denoise failed (fix: check ffmpeg afftdn filter)".to_owned()));
            }
            let mut ed = cutora_editor::Editor::open(&cli.dir).map_err(|e| (4, e.to_string()))?;
            let id = uuid::Uuid::new_v4().to_string();
            let (duration_us, _) = probe_import(&dest).unwrap_or((0, None));
            ed.dispatch(cutora_editor::Command::MaterialAdd {
                material: cutora_model::Material {
                    id: id.clone(), kind: cutora_model::MaterialKind::Audio,
                    path: dest_rel, duration_us, name: format!("{stem}-enhanced.wav"), ..Default::default()
                },
            }).map_err(|e| (4, e.to_string()))?;
            out_json(cli.json, serde_json::json!({"mediaId": id}), format!("enhanced {id}"));
            Ok(())
        }
        Cmd::Tts { text, voice, wpm, out_name } => {
            if text.trim().is_empty() {
                return Err((2, "empty text (fix: pass words to speak)".to_owned()));
            }
            let bin = cutora_audio::find_tts().ok_or((4, "no TTS engine found (fix: install espeak-ng or piper and put it on PATH)".to_owned()))?;
            let file = std::path::Path::new(&out_name).file_name().and_then(|s| s.to_str()).unwrap_or("tts.wav");
            let dest_rel = format!("assets/audio/{file}");
            let dest = cli.dir.join(&dest_rel);
            if let Some(p) = dest.parent() { std::fs::create_dir_all(p).map_err(|e| (4, e.to_string()))?; }
            let args = cutora_audio::tts_args(&bin, &voice, wpm, &text, &dest);
            // piper reads text on stdin.
            let is_piper = bin.file_name().and_then(|s| s.to_str()).unwrap_or("").contains("piper");
            let mut cmd = std::process::Command::new(&bin);
            cmd.args(&args[1..]);
            if is_piper {
                use std::io::Write;
                let mut child = cmd.stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::piped()).spawn().map_err(|e| (4, e.to_string()))?;
                if let Some(mut stdin) = child.stdin.take() {
                    let _ = stdin.write_all(text.as_bytes());
                }
                let out = child.wait_with_output().map_err(|e| (4, e.to_string()))?;
                if !out.status.success() {
                    return Err((4, "piper synthesis failed (fix: check the voice model)".to_owned()));
                }
            } else {
                let st = cmd.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::piped()).output().map_err(|e| (4, e.to_string()))?;
                if !st.status.success() {
                    return Err((4, "espeak-ng synthesis failed (fix: check the voice name)".to_owned()));
                }
            }
            let mut ed = cutora_editor::Editor::open(&cli.dir).map_err(|e| (4, e.to_string()))?;
            let id = uuid::Uuid::new_v4().to_string();
            let (duration_us, _) = probe_import(&dest).unwrap_or((0, None));
            ed.dispatch(cutora_editor::Command::MaterialAdd {
                material: cutora_model::Material {
                    id: id.clone(), kind: cutora_model::MaterialKind::Audio,
                    path: dest_rel, duration_us, name: file.to_owned(), ..Default::default()
                },
            }).map_err(|e| (4, e.to_string()))?;
            out_json(cli.json, serde_json::json!({"mediaId": id}), format!("synthesized {id}"));
            Ok(())
        }
        Cmd::VoiceChange { material, pitch_semi, rate } => {
            if !(-12.0..=12.0).contains(&pitch_semi) {
                return Err((2, "bad --pitch-semi (fix: use -12..12)".to_owned()));
            }
            if !(0.5..=2.0).contains(&rate) {
                return Err((2, "bad --rate (fix: use 0.5..2)".to_owned()));
            }
            let b = cutora_persist::load_bundle(&cli.dir).map_err(|e| (4, e.to_string()))?;
            let mat = b.materials.iter().find(|m| m.id == material).ok_or((2, format!("unknown material {material:?}")))?;
            let src = cli.dir.join(&mat.path);
            if !src.exists() {
                return Err((3, format!("media file missing: {} (fix: re-import)", src.display())));
            }
            let bins = cutora_media::FfmpegBins::resolve().map_err(|e| (4, format!("ffmpeg missing: {e} (fix: install ffmpeg)")))?;
            let stem = std::path::Path::new(&mat.name).file_stem().and_then(|s| s.to_str()).unwrap_or("audio");
            let dest_rel = format!("assets/audio/{stem}-voice.wav");
            let dest = cli.dir.join(&dest_rel);
            if let Some(p) = dest.parent() { std::fs::create_dir_all(p).map_err(|e| (4, e.to_string()))?; }
            let st = std::process::Command::new(&bins.ffmpeg)
                .args(cutora_audio::voice_args(&src, pitch_semi, rate, &dest))
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::piped())
                .output().map_err(|e| (4, e.to_string()))?;
            if !st.status.success() {
                return Err((4, "voice change failed (fix: check ffmpeg asetrate/aresample/atempo)".to_owned()));
            }
            let mut ed = cutora_editor::Editor::open(&cli.dir).map_err(|e| (4, e.to_string()))?;
            let id = uuid::Uuid::new_v4().to_string();
            let (duration_us, _) = probe_import(&dest).unwrap_or((0, None));
            ed.dispatch(cutora_editor::Command::MaterialAdd {
                material: cutora_model::Material {
                    id: id.clone(), kind: cutora_model::MaterialKind::Audio,
                    path: dest_rel, duration_us, name: format!("{stem}-voice.wav"), ..Default::default()
                },
            }).map_err(|e| (4, e.to_string()))?;
            out_json(cli.json, serde_json::json!({"mediaId": id}), format!("voice-changed {id}"));
            Ok(())
        }
        Cmd::VocalIsolate { material, mode } => {
            let m = match mode.to_lowercase().as_str() {
                "vocals" => cutora_audio::IsolateMode::Vocals,
                "instrumental" | "karaoke" | "backing" => cutora_audio::IsolateMode::Instrumental,
                _ => return Err((2, "bad --mode (fix: use vocals|instrumental)".to_owned())),
            };
            let b = cutora_persist::load_bundle(&cli.dir).map_err(|e| (4, e.to_string()))?;
            let mat = b.materials.iter().find(|m| m.id == material).ok_or((2, format!("unknown material {material:?}")))?;
            let src = cli.dir.join(&mat.path);
            if !src.exists() {
                return Err((3, format!("media file missing: {} (fix: re-import)", src.display())));
            }
            let bins = cutora_media::FfmpegBins::resolve().map_err(|e| (4, format!("ffmpeg missing: {e} (fix: install ffmpeg)")))?;
            // Decode full stereo at mix rate, isolate, write WAV.
            let stereo = cutora_media::audio_f32(&bins, &src, 0, mat.duration_us.max(0).max(60_000_000), None, cutora_media::MIX_RATE)
                .map_err(|e| (4, format!("audio decode failed: {e}")))?;
            let out_pcm = cutora_audio::vocal_isolate(&stereo, m);
            let stem = std::path::Path::new(&mat.name).file_stem().and_then(|s| s.to_str()).unwrap_or("audio");
            let fname = format!("{stem}-{}.wav", if m == cutora_audio::IsolateMode::Vocals { "vocals" } else { "instrumental" });
            let dest_rel = format!("assets/audio/{fname}");
            let dest = cli.dir.join(&dest_rel);
            if let Some(p) = dest.parent() { std::fs::create_dir_all(p).map_err(|e| (4, e.to_string()))?; }
            cutora_export::write_wav_stereo(&dest, &out_pcm, cutora_media::MIX_RATE).map_err(|e| (4, e.to_string()))?;
            let mut ed = cutora_editor::Editor::open(&cli.dir).map_err(|e| (4, e.to_string()))?;
            let id = uuid::Uuid::new_v4().to_string();
            ed.dispatch(cutora_editor::Command::MaterialAdd {
                material: cutora_model::Material {
                    id: id.clone(), kind: cutora_model::MaterialKind::Audio,
                    path: dest_rel, duration_us: mat.duration_us, name: fname, ..Default::default()
                },
            }).map_err(|e| (4, e.to_string()))?;
            out_json(cli.json, serde_json::json!({"mediaId": id}), format!("isolated {id}"));
            Ok(())
        }
        Cmd::MediaRemove { id } => {
            let mut ed = cutora_editor::Editor::open(&cli.dir).map_err(|e| (4, e.to_string()))?;
            ed.dispatch(cutora_editor::Command::MaterialRemove { id })
                .map_err(|e| (4, e.to_string()))?;
            out_json(cli.json, serde_json::json!({"ok": true}), "media removed".to_owned());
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
            let height = (width as f64 * b.project.canvas.height as f64 / b.project.canvas.width as f64) as u32;
            let height = height.max(1);
            // Real decode: FFmpeg when present, stub only as an explicit fallback.
            let (lib, backend) = real_backend(&cli.dir, &b);
            let scene_id = scene.id.clone();
            let nodes = cutora_compositor::build_scene_with_luts(
                &b,
                &scene_id,
                cutora_time::MediaTime(at_us),
                &|seg, mat, src_us| {
                    decode_for_preview(&lib, backend.as_ref(), seg, mat, src_us, width, height)
                },
                &|name| lib.lut(name),
            );
            let rgba = cutora_compositor::compose_frame(&nodes, width, height)
                .map_err(|e| (4, e.to_string()))?;
            save_png(&out, width, height, &rgba).map_err(|e| (4, e.to_string()))?;
            out_json(cli.json, serde_json::json!({"ok": true, "out": out.display().to_string()}), format!("preview {at}s -> {}", out.display()));
            Ok(())
        }
        Cmd::Export { out, format, quality, fps, include_audio, size, upscale, wait } => {
            let b = cutora_persist::load_bundle(&cli.dir).map_err(|e| (4, e.to_string()))?;
            let fmt = match format.as_str() { "webm" => cutora_export::ExportFormat::WebM, _ => cutora_export::ExportFormat::Mp4 };
            let qual = match quality.as_str() { "low" => cutora_export::ExportQuality::Low, "medium" => cutora_export::ExportQuality::Medium, "very_high" => cutora_export::ExportQuality::VeryHigh, _ => cutora_export::ExportQuality::High };
            let target_size = cutora_export::ExportSize::parse(&size)
                .ok_or((2, "bad --size (fix: use canvas|720p|1080p|4k|8k)".to_owned()))?;
            let (target_w, target_h) = target_size.dimensions(b.project.canvas.width, b.project.canvas.height);
            let upscaler = if upscale.eq_ignore_ascii_case("none") {
                None
            } else {
                Some(cutora_export::Upscaler::parse(&upscale).map_err(|e| (2, e.to_string()))?)
            };
            // Upscale post-pass only when growing: render at canvas, then scale up.
            // Otherwise the compositor renders directly at the target size.
            let canvas = (b.project.canvas.width.max(1), b.project.canvas.height.max(1));
            let (width, height, needs_upscale) = match &upscaler {
                Some(_) if (target_w, target_h) != canvas => (canvas.0, canvas.1, true),
                Some(_) => {
                    eprintln!("note: --upscale with --size canvas is a no-op (already at canvas size)");
                    (target_w, target_h, false)
                }
                None => (target_w, target_h, false),
            };
            let duration = b.project.duration_us.max(1);
            let scene = b.scenes.iter().find(|s| s.is_main).ok_or((4, "no main scene".to_owned()))?;
            let step_us = 1_000_000i64 / fps.max(1) as i64;
            let scene_id = scene.id.clone();
            // Real decode backend (shared across frames via Arc).
            let (lib, backend) = real_backend(&cli.dir, &b);
            let lib = std::sync::Arc::new(lib);
            let backend: std::sync::Arc<dyn cutora_media::DecodeBackend> = backend;
            // Audio mix upfront (offline, flat memory: one PCM buffer for the timeline).
            let audio_pcm: Option<(Vec<f32>, u32)> = if include_audio {
                let provider = FfmpegAudioProvider::open(&cli.dir, &b);
                let rate = cutora_media::MIX_RATE;
                let pcm = cutora_audio::mix_timeline_stereo(&b, &provider, 0, duration, rate);
                let audible = pcm.iter().any(|&v| v.abs() > 0.001);
                if audible { Some((pcm, rate)) } else { None }
            } else {
                None
            };
            // Stage 1: always encode video-only to a temp file; post passes
            // (upscale, audio mux) then produce the final output.
            let mut stage = out.clone();
            let stage_ext = match fmt {
                cutora_export::ExportFormat::WebM => "video.stage.webm",
                _ => "video.stage.mp4",
            };
            stage.set_extension(stage_ext);
            let video_tmp = stage.clone();
            let opts = cutora_export::ExportOptions { format: fmt, quality: qual, fps, include_audio, width, height, out: video_tmp.clone() };
            // Stream frames one at a time (never buffer the whole timeline).
            let n_frames = ((duration + step_us - 1) / step_us).max(1) as usize;
            let frames = (0..n_frames).map({
                let lib = lib.clone();
                let backend = backend.clone();
                let b = b.clone();
                move |i| {
                    let t = i as i64 * step_us;
                    let nodes = cutora_compositor::build_scene_with_luts(
                        &b,
                        &scene_id,
                        cutora_time::MediaTime(t),
                        &|seg, mat, src_us| {
                            decode_for_preview(
                                &lib, backend.as_ref(), seg, mat, src_us, width, height,
                            )
                        },
                        &|name| lib.lut(name),
                    );
                    let rgb = match cutora_compositor::compose_frame(&nodes, width, height) {
                        Ok(rgba) => rgba.chunks(4).flat_map(|c| [c[0], c[1], c[2]]).collect(),
                        Err(e) => {
                            eprintln!("export warning: frame at {t}us failed to compose ({e}), using black");
                            vec![0u8; width as usize * height as usize * 3]
                        }
                    };
                    (cutora_time::MediaTime(t), rgb)
                }
            });
            let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let mut last_pct = 0.0f32;
            let result = cutora_export::encode_rawvideo(frames, duration, opts, cancel, |pct, eta| {
                if wait && (pct - last_pct).abs() >= 1.0 {
                    last_pct = pct;
                    println!("{}", serde_json::json!({"pct": pct, "eta_s": eta}));
                }
            });
            // Stage 2+3: upscale post-pass, then audio mux. Each stage replaces
            // the working file; temps are deleted as we go.
            let result = match result.success {
                false => result,
                true => {
                    // Encode succeeded, so ffmpeg exists (encode fails
                    // otherwise with FfmpegNotFound).
                    let ffmpeg = which_ffmpeg().ok_or((
                        4,
                        "ffmpeg not found (fix: install ffmpeg or set CUTORA_FFMPEG_BIN)".to_owned(),
                    ))?;
                    let mut cur = video_tmp.clone();
                    let mut staged_error: Option<String> = None;
                    if needs_upscale {
                        if let Some(up) = upscaler {
                            let mut scaled = out.clone();
                            scaled.set_extension(match fmt {
                                cutora_export::ExportFormat::WebM => "video.upscaled.webm",
                                _ => "video.upscaled.mp4",
                            });
                            match cutora_export::upscale_video(&ffmpeg, &up, &cur, target_w, target_h, fps, &scaled) {
                                Ok(()) => {
                                    if cur != scaled {
                                        let _ = std::fs::remove_file(&cur);
                                    }
                                    cur = scaled;
                                }
                                Err(e) => staged_error = Some(e.to_string()),
                            }
                        }
                    }
                    if staged_error.is_none() {
                        match &audio_pcm {
                            Some((pcm, rate)) => {
                                match cutora_export::mux_audio(&ffmpeg, &cur, pcm, *rate, &out) {
                                    Ok(()) => {
                                        if cur != out {
                                            let _ = std::fs::remove_file(&cur);
                                        }
                                    }
                                    Err(e) => staged_error = Some(e.to_string()),
                                }
                            }
                            None => {
                                if cur != out {
                                    if let Err(e) = std::fs::rename(&cur, &out) {
                                        staged_error = Some(format!("move to output failed: {e}"));
                                    }
                                }
                            }
                        }
                    }
                    match staged_error {
                        None => cutora_export::ExportResult {
                            success: true,
                            output: Some(out.clone()),
                            error: None,
                            cancelled: false,
                        },
                        Some(error) => cutora_export::ExportResult {
                            success: false,
                            output: None,
                            error: Some(error),
                            cancelled: false,
                        },
                    }
                }
            };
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

/// Locate ffmpeg binary (PATH, CUTORA_FFMPEG_BIN or pinned media cache).
fn which_ffmpeg() -> Option<PathBuf> {
    if let Ok(bins) = cutora_media::FfmpegBins::resolve() {
        return Some(bins.ffmpeg);
    }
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

/// Real decode backend: FFmpeg when present, stub only as an explicit fallback.
/// The boolean in the log tells the user which path renders their frames.
fn real_backend(
    dir: &std::path::Path,
    bundle: &cutora_model::ProjectBundle,
) -> (
    cutora_compositor::MediaLibrary,
    std::sync::Arc<dyn cutora_media::DecodeBackend>,
) {
    let lib = cutora_compositor::MediaLibrary::new(dir.to_path_buf(), bundle);
    match cutora_media::FfmpegMedia::open() {
        Ok(m) => (lib, std::sync::Arc::new(m)),
        Err(e) => {
            eprintln!("warning: ffmpeg unavailable ({e}); preview/export renders placeholder frames (fix: install ffmpeg)");
            (lib, std::sync::Arc::new(cutora_media::StubDecode))
        }
    }
}

/// Decode one frame for preview/export, scaling images down to render size.
/// Optical-flow clips interpolate via `minterpolate` (falls back to exact
/// seek when the backend has no interpolator). Returns `None` for
/// audio-only (caller falls back to placeholder).
fn decode_for_preview(
    lib: &cutora_compositor::MediaLibrary,
    backend: &dyn cutora_media::DecodeBackend,
    seg: &cutora_model::scene::Segment,
    mat: &cutora_model::Material,
    src_us: i64,
    render_w: u32,
    render_h: u32,
) -> Option<cutora_media::Frame> {
    if matches!(
        mat.kind,
        cutora_model::MaterialKind::Audio
            | cutora_model::MaterialKind::Music
            | cutora_model::MaterialKind::Sfx
    ) {
        return None;
    }
    if mat.path.is_empty() {
        return None; // text/sticker generated by the scene builder
    }
    let path = lib.resolve(&seg.material_id)?;
    let at = cutora_time::MediaTime(src_us.max(0));
    if seg.optical_flow {
        if let Some(f) = backend.decode_optical(&path, at, Some((render_w.max(1), render_h.max(1)))) {
            return Some(f);
        }
        // No interpolator (stub backend): fall through to exact seek.
    }
    // Images decode at native resolution (compositor scales); video seeks exactly.
    backend.decode_frame(&path, at).ok()
}

/// FFmpeg audio provider for the offline timeline mixer.
/// Missing files decode to silence (logged once); missing ffmpeg yields
/// silence for everything (the export still succeeds video-only when the
/// caller passes `include_audio=false`, otherwise ffmpeg is required anyway).
struct FfmpegAudioProvider {
    bins: Option<cutora_media::FfmpegBins>,
    dir: PathBuf,
    materials: std::collections::HashMap<String, cutora_model::Material>,
}

impl FfmpegAudioProvider {
    fn open(dir: &std::path::Path, bundle: &cutora_model::ProjectBundle) -> Self {
        Self {
            bins: cutora_media::FfmpegBins::resolve().ok(),
            dir: dir.to_path_buf(),
            materials: bundle.materials.iter().map(|m| (m.id.clone(), m.clone())).collect(),
        }
    }
}

impl cutora_audio::AudioProvider for FfmpegAudioProvider {
    fn decode(&self, material_id: &str, start_us: i64, dur_us: i64, out_rate: u32) -> Vec<f32> {
        let Some(mat) = self.materials.get(material_id) else {
            return vec![0.0; ((dur_us.max(0) as f64 / 1_000_000.0) * out_rate as f64).round() as usize * 2];
        };
        if mat.path.is_empty() {
            return vec![0.0; ((dur_us.max(0) as f64 / 1_000_000.0) * out_rate as f64).round() as usize * 2];
        }
        let Some(bins) = &self.bins else {
            return vec![0.0; ((dur_us.max(0) as f64 / 1_000_000.0) * out_rate as f64).round() as usize * 2];
        };
        let rel = std::path::Path::new(&mat.path);
        let path = self.dir.join(rel.strip_prefix("/").unwrap_or(rel));
        cutora_media::audio_f32(bins, &path, start_us.max(0), dur_us.max(0), None, out_rate)
            .unwrap_or_else(|e| {
                eprintln!("warning: audio decode failed for {} ({e}); using silence", path.display());
                vec![0.0; ((dur_us.max(0) as f64 / 1_000_000.0) * out_rate as f64).round() as usize * 2]
            })
    }
}

fn save_png(path: &PathBuf, width: u32, height: u32, rgba: &[u8]) -> std::io::Result<()> {
    let file = std::fs::File::create(path)?;
    let encoder = image::codecs::png::PngEncoder::new(file);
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

    #[test]
    fn lane_parser_accepts_aliases_and_rejects_unknown() {
        use cutora_model::scene::TrackType;
        assert_eq!(parse_lane_type("main").unwrap(), TrackType::VideoMain);
        assert_eq!(parse_lane_type("video_overlay").unwrap(), TrackType::VideoOverlay);
        assert_eq!(parse_lane_type("multicam").unwrap(), TrackType::MultiCam);
        assert_eq!(parse_lane_type("cam").unwrap(), TrackType::MultiCam);
        assert_eq!(parse_lane_type("captions").unwrap(), TrackType::TextAuto);
        assert_eq!(parse_lane_type("audio").unwrap(), TrackType::Audio);
        assert!(parse_lane_type("nope").is_err());
    }

    #[test]
    fn transition_kind_parser_accepts_aliases() {
        use cutora_model::TransitionKind;
        assert_eq!(parse_transition_kind("dissolve").unwrap(), TransitionKind::Dissolve);
        assert_eq!(parse_transition_kind("cross-dissolve").unwrap(), TransitionKind::Dissolve);
        assert_eq!(parse_transition_kind("wipe-left").unwrap(), TransitionKind::WipeLeft);
        assert_eq!(parse_transition_kind("WIPE_RIGHT").unwrap(), TransitionKind::WipeRight);
        assert_eq!(parse_transition_kind("fade-to-black").unwrap(), TransitionKind::FadeBlack);
        assert!(parse_transition_kind("swirl").is_err());
        assert_eq!(parse_transition_kind("x").unwrap_err().0, 2);
    }

    #[test]
    fn seg_and_track_parsers_reject_garbage() {
        assert!(parse_seg("not-a-uuid").is_err());
        assert!(parse_track("not-a-uuid").is_err());
        // Error codes are 2 (usage) with a fix hint.
        assert_eq!(parse_seg("x").unwrap_err().0, 2);
        assert!(parse_seg("x").unwrap_err().1.contains("fix:"));
    }

    #[test]
    fn text_templates_match_registry() {
        for id in ["", "pop", "fade", "slide-up", "slide-left", "bounce", "typewriter"] {
            assert!(cutora_textgfx::is_known_template(id), "{id}");
        }
        assert!(!cutora_textgfx::is_known_template("swirl"));
    }

    #[test]
    fn audio_dsp_wrappers_are_pure() {
        // Arg builders never touch disk: exact flags asserted in audio crate;
        // here verify strength clamping flows through.
        let f = cutora_audio::denoise_filter(2.0);
        assert!(f.contains("afftdn"), "{f}");
        let v = cutora_audio::voice_filter(0.0, 1.0);
        assert!(v.contains("atempo=1.000"), "{v}");
    }
}
