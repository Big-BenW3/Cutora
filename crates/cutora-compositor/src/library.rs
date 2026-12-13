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
}

impl MediaLibrary {
    /// Build from a loaded bundle (no I/O).
    #[must_use]
    pub fn new(dir: PathBuf, bundle: &ProjectBundle) -> Self {
        let materials = bundle.materials.iter().map(|m| (m.id.clone(), m.clone())).collect();
        Self { dir, materials }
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
}
