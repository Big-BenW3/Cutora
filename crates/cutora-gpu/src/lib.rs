//! GPU context: wgpu device/queue + texture pool + fullscreen blit.
//!
//! Real backend behind `wgpu` feature. Default headless backend returns the
//! source canvas unchanged (matches compositor fallback contract).

mod backend;

pub use backend::{GpuBackend, HeadlessBackend, gpu_available};
#[cfg(feature = "wgpu")]
pub use backend::WgpuBackend;

/// Typed GPU errors.
#[derive(Debug, thiserror::Error)]
pub enum GpuError {
    #[error("no suitable wgpu adapter")]
    AdapterUnavailable,
    #[error("wgpu device creation failed: {0}")]
    RequestDevice(String),
    #[error("surface creation failed: {0}")]
    CreateSurface(String),
    #[error("unsupported surface format")]
    UnsupportedSurfaceFormat,
    #[error("gpu not available: {0}")]
    Unavailable(String),
}

/// Result type for GPU ops.
pub type GpuResult<T> = std::result::Result<T, GpuError>;
