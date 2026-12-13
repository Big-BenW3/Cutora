//! Minimal timeline-draft (`draft_content.json`) importer for moving
//! projects over from other timeline editors.
//!
//! Maps tracks[].segments[] 1:1, keeps us, NDC untouched, builds
//! material index for `extra_material_refs`. Missing files become
//! placeholder materials + warnings (timeline still opens).

use super::PersistError;

/// Import warnings + produced bundle.
#[derive(Debug)]
pub struct LegacyImportReport {
    /// Result bundle.
    pub bundle: cutora_model::ProjectBundle,
    /// Non-fatal warnings (missing media etc).
    pub warnings: Vec<String>,
}

/// Import a timeline draft JSON file into our bundle.
///
/// # Errors
/// Returns [`PersistError`] on unreadable / unparsable draft.
///
/// # Security
/// Draft `path` fields (often absolute `C:\…` cache paths) are NEVER read,
/// copied, or executed — only `material_id`s are kept and reported as
/// placeholders. Importing a hostile draft cannot touch files outside the
/// draft file itself.
pub fn legacy_import(path: &std::path::Path) -> Result<LegacyImportReport, PersistError> {
    let raw = std::fs::read_to_string(path).map_err(|source| PersistError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    legacy_import_str(&raw, path)
}

/// Import timeline draft JSON text (pure, no I/O — headless-testable).
///
/// # Errors
/// Returns [`PersistError`] on unparsable draft.
pub fn legacy_import_str(raw: &str, path: &std::path::Path) -> Result<LegacyImportReport, PersistError> {
    let v: serde_json::Value =
        serde_json::from_str(raw).map_err(|source| PersistError::Decode {
            path: path.to_path_buf(),
            source,
        })?;
    let duration_us = v.get("duration").and_then(|d| d.as_i64()).unwrap_or(0);
    let fps = v.get("fps").and_then(|f| f.as_f64()).unwrap_or(30.0) as f32;
    let canvas = v.get("canvas_config");
    let (w, h) = canvas
        .map(|c| {
            (
                c.get("width").and_then(|x| x.as_u64()).unwrap_or(1080) as u32,
                c.get("height").and_then(|x| x.as_u64()).unwrap_or(1920) as u32,
            )
        })
        .unwrap_or((1080, 1920));

    let mut bundle = cutora_model::ProjectBundle {
        project: cutora_model::Project {
            id: v.get("id").and_then(|x| x.as_str()).unwrap_or("imported").to_owned(),
            version: cutora_model::CURRENT_VERSION.to_owned(),
            name: "imported".to_owned(),
            canvas: cutora_model::Canvas {
                width: w,
                height: h,
                ratio: "9:16".to_owned(),
            },
            fps,
            duration_us,
        },
        scenes: Vec::new(),
        materials: Vec::new(),
    };
    let mut warnings = Vec::new();

    let mut scene = cutora_model::scene::Scene {
        id: uuid::Uuid::new_v4().to_string(),
        name: "Main".to_owned(),
        is_main: true,
        tracks: Vec::new(),
        ..Default::default()
    };
    if let Some(tracks) = v.get("tracks").and_then(|t| t.as_array()) {
        for (ti, t) in tracks.iter().enumerate() {
            let ttype = t.get("type").and_then(|x| x.as_str()).unwrap_or("video");
            let kind = match (ti, ttype) {
                (0, _) => cutora_model::scene::TrackType::VideoMain,
                (_, "audio") => cutora_model::scene::TrackType::Audio,
                (_, "text") => cutora_model::scene::TrackType::TextManual,
                _ => cutora_model::scene::TrackType::VideoOverlay,
            };
            let mut track = cutora_model::scene::Track {
                track_type: kind,
                name: format!("T{ti}"),
                ..Default::default()
            };
            if let Some(segs) = t.get("segments").and_then(|s| s.as_array()) {
                for s in segs {
                    let target = s.get("target_timerange");
                    let source = s.get("source_timerange");
                    let raw_material_id = s
                        .get("material_id")
                        .and_then(|x| x.as_str())
                        .unwrap_or("")
                        .to_owned();
                    // Never let a draft path become an id: ids are opaque and
                    // must never resolve to the filesystem (path traversal).
                    let material_id = if looks_like_path(&raw_material_id) {
                        warnings.push(format!(
                            "segment material id looks like a filesystem path, replaced with placeholder (was: {})",
                            truncate_id(&raw_material_id)
                        ));
                        String::new()
                    } else {
                        raw_material_id
                    };
                    let extra_refs: Vec<String> = s
                        .get("extra_material_refs")
                        .and_then(|x| x.as_array())
                        .map(|a| {
                            a.iter()
                                .filter_map(|e| e.as_str())
                                .filter(|id| {
                                    if looks_like_path(id) {
                                        warnings.push(format!(
                                            "dropped path-like extra_material_ref (was: {})",
                                            truncate_id(id)
                                        ));
                                        false
                                    } else {
                                        true
                                    }
                                })
                                .map(str::to_owned)
                                .collect()
                        })
                        .unwrap_or_default();
                    let seg = cutora_model::scene::Segment {
                        material_id,
                        extra_refs,
                        target: cutora_model::scene::TimeRange {
                            start: target
                                .and_then(|x| x.get("start"))
                                .and_then(|x| x.as_i64())
                                .unwrap_or(0),
                            duration: target
                                .and_then(|x| x.get("duration"))
                                .and_then(|x| x.as_i64())
                                .unwrap_or(0),
                        },
                        source: source.map(|x| cutora_model::scene::TimeRange {
                            start: x.get("start").and_then(|v| v.as_i64()).unwrap_or(0),
                            duration: x.get("duration").and_then(|v| v.as_i64()).unwrap_or(0),
                        }),
                        volume: s
                            .get("volume")
                            .and_then(|x| x.as_f64())
                            .unwrap_or(1.0) as f32,
                        visible: true,
                        ..Default::default()
                    };
                    if !seg.material_id.is_empty() {
                        warnings.push(format!("material {}: path unresolved, placeholder", seg.material_id));
                    }
                    track.segments.push(seg);
                }
            }
            scene.tracks.push(track);
        }
    }
    bundle.scenes.push(scene);
    super::recompute_duration(&mut bundle);
    Ok(LegacyImportReport { bundle, warnings })
}

/// True when a draft string looks like a filesystem path rather than an id.
/// Ids are UUIDs / catalogue ids; paths contain separators or drive prefixes.
fn looks_like_path(s: &str) -> bool {
    s.contains('/') || s.contains('\\') || (s.len() >= 2 && s.as_bytes()[1] == b':')
}

/// Truncate an id for warning messages (never log full hostile strings).
fn truncate_id(s: &str) -> String {
    const MAX: usize = 48;
    if s.len() <= MAX {
        s.to_owned()
    } else {
        format!("{}…", &s[..MAX])
    }
}
