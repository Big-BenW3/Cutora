//! Backend trait ports — core never names a FFmpeg symbol directly.

use crate::{AssetId, Frame, ProbeInfo, Result};
use cutora_time::MediaTime;
use std::path::Path;

/// Probe a media file (stream ticks — never container-rounded duration).
pub trait ProbeBackend: Send + Sync {
    fn probe(&self, path: &Path) -> Result<ProbeInfo>;
}

/// Decode one frame at `at` (MediaTime) for `asset`.
pub trait DecodeBackend: Send + Sync {
    fn decode_frame(&self, asset: &AssetId, at: MediaTime) -> Result<Frame>;
}

/// Write an exact-tick thumbnail PNG.
pub trait ThumbBackend: Send + Sync {
    fn thumb(&self, asset: &AssetId, at: MediaTime, out: &Path) -> Result<()>;
}

/// Waveform peaks for an audio asset.
pub trait WaveBackend: Send + Sync {
    fn waves(&self, asset: &AssetId, samples: usize) -> Result<Vec<f32>>;
}
