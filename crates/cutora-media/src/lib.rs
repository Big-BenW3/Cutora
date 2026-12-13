//! Media I/O: probe, decode, seek, thumbnails, waveforms, proxies.
//!
//! Real FFmpeg 8.1.3 backend is behind the `ffmpeg` feature and loads the
//! pinned shared libraries at runtime via libloading. A stub backend is always
//! available for tests and headless CI (never spawns FFmpeg in unit tests).

mod errors;
mod ports;
mod stub;
mod types;

#[cfg(feature = "ffmpeg")]
mod ffmpeg;

pub use errors::MediaError;
pub use ports::{DecodeBackend, ProbeBackend, ThumbBackend, WaveBackend};
pub use stub::{StubDecode, StubProbe};
pub use types::{AssetId, Frame, ProbeInfo, StreamInfo};

pub type Result<T> = std::result::Result<T, MediaError>;
