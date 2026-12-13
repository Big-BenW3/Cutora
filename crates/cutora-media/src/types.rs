//! Media types.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use uuid::Uuid;

/// Stable handle to an imported asset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AssetId(pub Uuid);

/// One decoded video frame (RGB24, CPU-owned).
#[derive(Debug, Clone)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    /// RGB24 interleaved, top-left origin.
    pub rgb24: Vec<u8>,
}

/// Probed stream.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StreamInfo {
    pub index: i32,
    pub codec: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub sample_rate: Option<i32>,
    pub channels: Option<i32>,
    pub duration_us: Option<i64>,
    /// Average frame rate for video streams (`None` when unknown, e.g. stills).
    #[serde(default)]
    pub fps: Option<f64>,
}

/// Probe result for a media file.
#[derive(Debug, Clone)]
pub struct ProbeInfo {
    pub path: PathBuf,
    pub duration_us: i64,
    pub streams: Vec<StreamInfo>,
    pub has_video: bool,
    pub has_audio: bool,
}

impl ProbeInfo {
    /// First video stream, if any.
    #[must_use]
    pub fn video_stream(&self) -> Option<&StreamInfo> {
        self.streams.iter().find(|s| s.width.is_some() || s.height.is_some())
    }
}
