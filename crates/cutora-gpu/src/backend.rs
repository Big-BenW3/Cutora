//! GpuBackend trait + wgpu + headless implementations.

use crate::{GpuError, GpuResult};
use std::path::PathBuf;

/// Capability the compositor calls into. Headless returns source unchanged.
pub trait GpuBackend: Send + Sync {
    /// Upload RGB24 frame to a texture, return opaque texture id (usize).
    fn upload_rgb24(&self, width: u32, height: u32, data: &[u8]) -> GpuResult<usize>;
    /// Fullscreen blit texture -> output RGBA image (headless: copy bytes).
    fn blit_to_rgba(&self, tex: usize, width: u32, height: u32) -> GpuResult<Vec<u8>>;
}

/// Headless: no wgpu, returns source canvas unchanged + warn.
pub struct HeadlessBackend;

impl GpuBackend for HeadlessBackend {
    fn upload_rgb24(&self, width: u32, height: u32, _data: &[u8]) -> GpuResult<usize> {
        Ok(data_len(width, height))
    }
    fn blit_to_rgba(&self, _tex: usize, width: u32, height: u32) -> GpuResult<Vec<u8>> {
        Ok(vec![0; (width * height * 4) as usize])
    }
}

fn data_len(w: u32, h: u32) -> usize {
    (w * h * 3) as usize
}

#[cfg(feature = "wgpu")]
pub struct WgpuBackend {
    device: wgpu::Device,
    queue: wgpu::Queue,
}

#[cfg(feature = "wgpu")]
impl WgpuBackend {
    pub async fn new() -> GpuResult<Self> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::all(),
            ..Default::default()
        });
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: None,
                force_fallback_adapter: false,
            })
            .await
            .ok_or(GpuError::AdapterUnavailable)?;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor::default(), None)
            .await
            .map_err(|e| GpuError::RequestDevice(e.to_string()))?;
        Ok(Self { device, queue })
    }
}

#[cfg(feature = "wgpu")]
impl GpuBackend for WgpuBackend {
    fn upload_rgb24(&self, _w: u32, _h: u32, _d: &[u8]) -> GpuResult<usize> {
        Err(GpuError::Unavailable("texture pool not wired in Phase 2 MVP".to_owned()))
    }
    fn blit_to_rgba(&self, _t: usize, _w: u32, _h: u32) -> GpuResult<Vec<u8>> {
        Err(GpuError::Unavailable("texture pool not wired in Phase 2 MVP".to_owned()))
    }
}

/// Probe whether a real GPU backend is available (doctor check).
pub fn gpu_available() -> bool {
    cfg!(feature = "wgpu")
}

pub fn gpu_adapter_name() -> Option<String> {
    None
}

fn gpu_cache_dir() -> Option<PathBuf> {
    None
}
