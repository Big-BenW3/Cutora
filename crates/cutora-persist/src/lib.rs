//! Load / save / atomic / validate / legacy draft import.
//!
//! Job folder shape:
//! ```text
//! my-job.cutora/
//!   project.json tracks.json materials.json keyframes.json
//!   assets/video|audio|image/  proxies/ thumbs/ waves/  .lock  .bak/
//! ```

mod atomic;
mod legacy;
mod lock;
mod validate;

pub use atomic::{load_bundle, save_bundle_atomic};
pub use legacy::{legacy_import, legacy_import_str, LegacyImportReport};
pub use lock::{acquire_lock, release_lock};
pub use validate::{validate_bundle, ValidationError};

use std::path::{Path, PathBuf};
use thiserror::Error;

/// Persist errors (typed, no panics).
#[derive(Debug, Error)]
pub enum PersistError {
    /// Filesystem failure.
    #[error("io at {path}: {source}")]
    Io {
        /// File involved.
        path: PathBuf,
        /// Cause.
        #[source]
        source: std::io::Error,
    },
    /// JSON decode failure.
    #[error("decode {path}: {source}")]
    Decode {
        /// File involved.
        path: PathBuf,
        /// Cause.
        #[source]
        source: serde_json::Error,
    },
    /// Newer schema than we support.
    #[error("schema {found} newer than supported {supported} at {path}")]
    NewerSchema {
        /// File involved.
        path: PathBuf,
        /// Found version.
        found: String,
        /// Supported version.
        supported: String,
    },
    /// Job folder locked.
    #[error("locked by pid {pid}: {path} (fix: remove .lock if no Cutora/CLI session is running there)")]
    Locked {
        /// File involved.
        path: PathBuf,
        /// Holder pid.
        pid: u32,
    },
    /// Validation failed.
    #[error("invalid project: {0}")]
    Invalid(String),
    /// Media file missing (import keeps placeholder + warns).
    #[error("media missing: {0}")]
    MediaMissing(String),
}

/// Project file names.
pub const PROJECT_JSON: &str = "project.json";
/// Project file names.
pub const TRACKS_JSON: &str = "tracks.json";
/// Project file names.
pub const MATERIALS_JSON: &str = "materials.json";
/// Project file names.
pub const KEYFRAMES_JSON: &str = "keyframes.json";

/// Create fresh job folder with 4 JSON files + subdirs.
pub fn new_job(
    dir: &Path,
    name: &str,
    width: u32,
    height: u32,
    ratio: &str,
    fps: f32,
) -> Result<cutora_model::ProjectBundle, PersistError> {
    std::fs::create_dir_all(dir.join("assets/video"))
        .map_err(|source| PersistError::Io { path: dir.to_path_buf(), source })?;
    for sub in ["assets/audio", "assets/image", "proxies", "thumbs", "waves", ".bak"] {
        std::fs::create_dir_all(dir.join(sub))
            .map_err(|source| PersistError::Io { path: dir.to_path_buf(), source })?;
    }
    let bundle = cutora_model::ProjectBundle {
        project: cutora_model::Project {
            id: uuid::Uuid::new_v4().to_string(),
            version: cutora_model::CURRENT_VERSION.to_owned(),
            name: name.to_owned(),
            canvas: cutora_model::Canvas {
                width,
                height,
                ratio: ratio.to_owned(),
            },
            fps,
            duration_us: 0,
        },
        scenes: vec![cutora_model::scene::Scene {
            id: uuid::Uuid::new_v4().to_string(),
            name: "Main".to_owned(),
            is_main: true,
            tracks: vec![cutora_model::scene::Track {
                track_type: cutora_model::scene::TrackType::VideoMain,
                name: "MAIN".to_owned(),
                ..Default::default()
            }],
            ..Default::default()
        }],
        materials: Vec::new(),
    };
    save_bundle_atomic(dir, &bundle)?;
    Ok(bundle)
}

/// Recompute total duration (max segment end across scenes).
pub fn recompute_duration(bundle: &mut cutora_model::ProjectBundle) {
    let mut max = 0i64;
    for scene in &bundle.scenes {
        for track in &scene.tracks {
            for seg in &track.segments {
                max = max.max(seg.target.end());
            }
        }
    }
    bundle.project.duration_us = max;
}
