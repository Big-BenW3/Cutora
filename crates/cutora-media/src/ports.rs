//! Backend trait ports — decode needs a file, so backends take paths.
//!
//! The headless `StubBackend` in `stub.rs` and the real FFmpeg subprocess
//! backend in `ffmpeg.rs` both implement these traits, so surfaces can swap
//! backends without touching call sites.

use crate::{Frame, ProbeInfo, Result};
use cutora_time::MediaTime;
use std::path::Path;

/// Probe a media file (stream ticks — never container-rounded duration).
pub trait ProbeBackend: Send + Sync {
    /// Probe `path`, returning per-stream info and total duration in us.
    fn probe(&self, path: &Path) -> Result<ProbeInfo>;
}

/// Decode one video frame at `at`.
pub trait DecodeBackend: Send + Sync {
    /// Decode the frame at `at` from `path` as RGB24.
    fn decode_frame(&self, path: &Path, at: MediaTime) -> Result<Frame>;

    /// Decode an optical-flow interpolated frame at `at` (slow motion).
    /// Default: `None` (backend has no interpolator — caller falls back to
    /// [`DecodeBackend::decode_frame`], i.e. linear resample).
    fn decode_optical(&self, path: &Path, at: MediaTime, scale: Option<(u32, u32)>) -> Option<Frame> {
        let _ = (path, at, scale);
        None
    }
}

/// Write an exact-tick thumbnail PNG.
pub trait ThumbBackend: Send + Sync {
    /// Decode the frame at `at` from `path` and write it as PNG to `out`.
    fn thumb(&self, path: &Path, at: MediaTime, out: &Path) -> Result<()>;
}

/// Waveform peaks for an audio asset.
pub trait WaveBackend: Send + Sync {
    /// Return `samples` peak values in `[0.0, 1.0]` across the whole file.
    fn waves(&self, path: &Path, samples: usize) -> Result<Vec<f32>>;
}
