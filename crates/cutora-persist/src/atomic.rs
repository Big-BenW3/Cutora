//! Atomic write: tmp -> fsync -> rename, keep .bak.

use std::path::Path;

use super::{KEYFRAMES_JSON, MATERIALS_JSON, PROJECT_JSON, TRACKS_JSON, PersistError};

/// Load 4 JSON files into a bundle.
pub fn load_bundle(dir: &Path) -> Result<cutora_model::ProjectBundle, PersistError> {
    let project_p = dir.join(PROJECT_JSON);
    let tracks_p = dir.join(TRACKS_JSON);
    let materials_p = dir.join(MATERIALS_JSON);
    let keyframes_p = dir.join(KEYFRAMES_JSON);

    let read = |p: &std::path::PathBuf| {
        std::fs::read_to_string(p).map_err(|source| PersistError::Io {
            path: p.clone(),
            source,
        })
    };
    let project: cutora_model::Project = serde_json::from_str(&read(&project_p)?)
        .map_err(|source| PersistError::Decode { path: project_p.clone(), source })?;
    check_version(&project_p, &project.version)?;

    let scenes: Vec<cutora_model::scene::Scene> = if tracks_p.exists() {
        serde_json::from_str(&read(&tracks_p)?)
            .map_err(|source| PersistError::Decode { path: tracks_p.clone(), source })?
    } else {
        Vec::new()
    };
    let materials: Vec<cutora_model::Material> = if materials_p.exists() {
        serde_json::from_str(&read(&materials_p)?)
            .map_err(|source| PersistError::Decode { path: materials_p.clone(), source })?
    } else {
        Vec::new()
    };
    // Keyframes live inside segments in V1; file reserved for flat export compat.
    if keyframes_p.exists() {
        let _raw = read(&keyframes_p)?;
    }
    Ok(cutora_model::ProjectBundle { project, scenes, materials })
}

fn check_version(path: &std::path::PathBuf, found: &str) -> Result<(), PersistError> {
    let major = |v: &str| v.split('.').next().unwrap_or("").to_owned();
    if major(found) != major(cutora_model::CURRENT_VERSION) {
        return Err(PersistError::NewerSchema {
            path: path.clone(),
            found: found.to_owned(),
            supported: cutora_model::CURRENT_VERSION.to_owned(),
        });
    }
    Ok(())
}

fn write_atomic(dir: &Path, name: &str, bytes: &[u8]) -> Result<(), PersistError> {
    let dst = dir.join(name);
    // Keep .bak of previous good save.
    if dst.exists() {
        let bak = dir.join(".bak").join(name);
        if let Some(parent) = bak.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|source| PersistError::Io { path: parent.to_path_buf(), source })?;
        }
        let _ = std::fs::copy(&dst, &bak);
    }
    let tmp = dir.join(format!("{}.tmp-{}", name, std::process::id()));
    std::fs::write(&tmp, bytes).map_err(|source| PersistError::Io {
        path: tmp.clone(),
        source,
    })?;
    let f = std::fs::File::open(&tmp).map_err(|source| PersistError::Io {
        path: tmp.clone(),
        source,
    })?;
    f.sync_all().map_err(|source| PersistError::Io {
        path: tmp.clone(),
        source,
    })?;
    drop(f);
    std::fs::rename(&tmp, &dst).map_err(|source| PersistError::Io {
        path: dst.clone(),
        source,
    })?;
    Ok(())
}

/// Save bundle atomically (4 files).
pub fn save_bundle_atomic(
    dir: &Path,
    bundle: &cutora_model::ProjectBundle,
) -> Result<(), PersistError> {
    let project = serde_json::to_string_pretty(&bundle.project)
        .map_err(|e| PersistError::Invalid(e.to_string()))?;
    let tracks = serde_json::to_string_pretty(&bundle.scenes)
        .map_err(|e| PersistError::Invalid(e.to_string()))?;
    let materials = serde_json::to_string_pretty(&bundle.materials)
        .map_err(|e| PersistError::Invalid(e.to_string()))?;
    // Flat keyframe dump for forward compat (segments remain source of truth).
    let mut flat = Vec::new();
    for scene in &bundle.scenes {
        for track in &scene.tracks {
            for seg in &track.segments {
                for kf in &seg.keyframes {
                    flat.push(serde_json::json!({
                        "segment": seg.id.to_string(),
                        "property": kf.property,
                        "points": kf.points,
                    }));
                }
            }
        }
    }
    let keyframes = serde_json::to_string_pretty(&flat)
        .map_err(|e| PersistError::Invalid(e.to_string()))?;
    write_atomic(dir, PROJECT_JSON, project.as_bytes())?;
    write_atomic(dir, TRACKS_JSON, tracks.as_bytes())?;
    write_atomic(dir, MATERIALS_JSON, materials.as_bytes())?;
    write_atomic(dir, KEYFRAMES_JSON, keyframes.as_bytes())?;
    Ok(())
}
