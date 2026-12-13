//! Media library: material_id -> file path + decode.
//!
//! The compositor never touches the filesystem directly; surfaces hand it a
//! `DecodeBackend` (real FFmpeg or headless stub) and this library resolves
//! which file each segment needs and at which source timestamp.

use cutora_media::{DecodeBackend, Frame};
use cutora_model::{Material, ProjectBundle};
use cutora_time::MediaTime;
use std::collections::HashMap;
use std::path::PathBuf;

/// Resolved asset pool for one job folder.
pub struct MediaLibrary {
    /// Job folder (parent of `assets/`).
    pub dir: PathBuf,
    /// Material id -> material.
    pub materials: HashMap<String, Material>,
    /// Parsed LUT cache (`None` = missing/unparseable, warned once at load).
    /// `RwLock` (not `RefCell`): the library is shared across export threads.
    lut_cache: std::sync::RwLock<HashMap<String, Option<cutora_effects::Lut3D>>>,
}

impl MediaLibrary {
    /// Build from a loaded bundle (no I/O).
    #[must_use]
    pub fn new(dir: PathBuf, bundle: &ProjectBundle) -> Self {
        let materials = bundle.materials.iter().map(|m| (m.id.clone(), m.clone())).collect();
        Self { dir, materials, lut_cache: std::sync::RwLock::new(HashMap::new()) }
    }

    /// Resolve `assets/...` relative path to an absolute path.
    /// Returns `None` for empty paths (text/sticker) — callers generate frames.
    #[must_use]
    pub fn resolve(&self, material_id: &str) -> Option<PathBuf> {
        let mat = self.materials.get(material_id)?;
        if mat.path.is_empty() {
            return None;
        }
        // Belt + suspenders: ignore absolute paths, join relative only.
        let rel = std::path::Path::new(&mat.path);
        let rel = rel.strip_prefix("/").unwrap_or(rel);
        Some(self.dir.join(rel))
    }

    /// Decode the source frame for `seg` at timeline `t`.
    /// Applies speed/reverse/source mapping; returns `None` for audio-only,
    /// text/sticker (generated elsewhere) or missing assets (caller falls back).
    pub fn decode_segment(
        &self,
        backend: &dyn DecodeBackend,
        seg: &cutora_model::scene::Segment,
        t: MediaTime,
    ) -> Option<Frame> {
        let mat = self.materials.get(&seg.material_id)?;
        // Text materials: no file; the scene builder rasterizes them.
        if mat.path.is_empty() {
            return None;
        }
        let path = self.resolve(&seg.material_id)?;
        let local_us = t.as_micros() - seg.target.start;
        if local_us < 0 || local_us >= seg.target.duration {
            return None;
        }
        // Map timeline-local -> source timestamp with speed + reverse.
        let speed = if seg.speed.is_finite() && seg.speed > 0.0 { seg.speed } else { 1.0 };
        let mut src_offset = (local_us as f32 / speed).round() as i64;
        if seg.reverse {
            let src_dur = seg.source.as_ref().map(|s| s.duration).unwrap_or(seg.target.duration);
            src_offset = (src_dur as f32 / speed).round() as i64 - src_offset;
        }
        let src_base = seg.source.as_ref().map(|s| s.start).unwrap_or(0);
        let src_us = src_base + src_offset;
        backend.decode_frame(&path, MediaTime(src_us.max(0))).ok()
    }

    /// Load a 3D LUT by file name from `assets/luts/` (cached per job).
    /// Only the final path component is used, so `../../etc/x.cube` can never
    /// escape the job folder. Returns `None` (warning emitted once per name)
    /// when the file is missing or unparseable — the caller renders identity.
    pub fn lut(&self, name: &str) -> Option<cutora_effects::Lut3D> {
        if let Some(hit) = self.lut_cache.read().ok().and_then(|c| c.get(name).cloned()) {
            return hit;
        }
        let file = std::path::Path::new(name)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("lut.cube")
            .to_owned();
        let path = self.dir.join("assets/luts").join(&file);
        let parsed = std::fs::read_to_string(&path)
            .map_err(|e| format!("cannot read {}: {e} (fix: place the .cube in assets/luts/)", path.display()))
            .and_then(|text| cutora_effects::parse_cube(&text));
        let out = match parsed {
            Ok(lut) => Some(lut),
            Err(fix) => {
                eprintln!("warning: LUT {name:?} skipped ({fix}); rendering without LUT");
                None
            }
        };
        if let Ok(mut cache) = self.lut_cache.write() {
            cache.insert(name.to_owned(), out.clone());
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cutora_media::{StubDecode, StubProbe, ProbeBackend};
    use cutora_model::scene::{Segment, TimeRange};

    fn bundle_with_one_material() -> ProjectBundle {
        let mut b = ProjectBundle::default();
        b.materials.push(Material {
            id: "m1".into(),
            kind: cutora_model::MaterialKind::Video,
            path: "assets/video/a.mp4".into(),
            duration_us: 10_000_000,
            name: "a.mp4".into(),
            ..Default::default()
        });
        b
    }

    #[test]
    fn resolve_joins_relative() {
        let b = bundle_with_one_material();
        let lib = MediaLibrary::new(PathBuf::from("/job"), &b);
        assert_eq!(lib.resolve("m1"), Some(PathBuf::from("/job/assets/video/a.mp4")));
        assert_eq!(lib.resolve("missing"), None);
    }

    #[test]
    fn decode_uses_stub_backend() {
        let b = bundle_with_one_material();
        let lib = MediaLibrary::new(PathBuf::from("/job"), &b);
        let seg = Segment {
            material_id: "m1".into(),
            target: TimeRange { start: 0, duration: 5_000_000 },
            source: Some(TimeRange { start: 1_000_000, duration: 5_000_000 }),
            ..Default::default()
        };
        let backend = StubDecode;
        let frame = lib.decode_segment(&backend, &seg, MediaTime(2_000_000)).unwrap();
        assert_eq!((frame.width, frame.height), (1920, 1080));
        // Outside the target range -> None.
        assert!(lib.decode_segment(&backend, &seg, MediaTime(9_000_000)).is_none());
    }

    #[test]
    fn probe_stub_still_sane() {
        let p = StubProbe;
        let info = p.probe(&PathBuf::from("/fake/x.mp4")).unwrap();
        assert!(info.has_video);
    }

    #[test]
    fn lut_loads_caches_and_sanitises() {
        let dir = std::env::temp_dir().join(format!(
            "cutora-lut-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(dir.join("assets/luts")).unwrap();
        let mut text = String::from("TITLE t\nLUT_3D_SIZE 2\n");
        for _ in 0..8 {
            text.push_str("0 0 0\n");
        }
        std::fs::write(dir.join("assets/luts/film.cube"), &text).unwrap();
        let b = bundle_with_one_material();
        let lib = MediaLibrary::new(dir.clone(), &b);
        let lut = lib.lut("film.cube").expect("loads");
        assert_eq!(lut.size, 2);
        // Cached: second call hits without disk.
        assert!(lib.lut("film.cube").is_some());
        // Traversal collapses to the file name (missing file -> None).
        assert!(lib.lut("../../etc/evil.cube").is_none());
        assert!(lib.lut("missing.cube").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
