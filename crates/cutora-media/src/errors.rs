//! Media errors (typed, no panics).

use std::path::PathBuf;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum MediaError {
    #[error("io at {path}: {source}")]
    Io { path: PathBuf, #[source] source: std::io::Error },
    #[error("ffmpeg: {0}")]
    Ffmpeg(String),
    #[error("asset not found: {0}")]
    NotFound(String),
    #[error("decode failed: {0}")]
    Decode(String),
    #[error("unsupported codec/format: {0}")]
    Unsupported(String),
    #[error("seek out of range: {0}us")]
    SeekOutOfRange(i64),
}
