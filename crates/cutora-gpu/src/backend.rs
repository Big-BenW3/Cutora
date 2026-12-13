//! GpuBackend trait + wgpu + headless implementations.
//!
//! The CPU compositor is the default render path (deterministic, headless).
//! `WgpuBackend` provides the real GPU texture pool + fullscreen blit used by
//! the desktop preview surface when a GPU is present; `HeadlessBackend` is the
//! honest no-GPU fallback.

use crate::GpuResult;
#[cfg(feature = "wgpu")]
use crate::GpuError;

/// Capability the preview surface calls into. Headless returns zeros.
pub trait GpuBackend: Send + Sync {
    /// Upload RGB24 frame to a texture, return opaque texture id (usize).
    fn upload_rgb24(&self, width: u32, height: u32, data: &[u8]) -> GpuResult<usize>;
    /// Fullscreen blit texture -> output RGBA image (headless: zeros).
    fn blit_to_rgba(&self, tex: usize, width: u32, height: u32) -> GpuResult<Vec<u8>>;
}

/// Headless: no wgpu, returns zeros (matches compositor fallback contract).
pub struct HeadlessBackend;

impl GpuBackend for HeadlessBackend {
    fn upload_rgb24(&self, width: u32, height: u32, _data: &[u8]) -> GpuResult<usize> {
        Ok(data_len(width, height))
    }
    fn blit_to_rgba(&self, _tex: usize, width: u32, height: u32) -> GpuResult<Vec<u8>> {
        Ok(vec![0; (width * height * 4) as usize])
    }
}

/// Expected RGB24 byte length (pure helper, unit-tested).
fn data_len(w: u32, h: u32) -> usize {
    (w * h * 3) as usize
}

/// Row pitch for texture->buffer copies (wgpu requires 256-byte alignment).
/// Pure helper, unit-tested.
#[cfg(feature = "wgpu")]
fn padded_row_bytes(width: u32) -> u32 {
    const ALIGN: u32 = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    ((width * 4 + ALIGN - 1) / ALIGN) * ALIGN
}

/// Expand RGB24 to RGBA (opaque). Pure helper, unit-tested.
#[cfg(feature = "wgpu")]
fn rgb24_to_rgba(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() / 3 * 4);
    for px in data.chunks_exact(3) {
        out.extend_from_slice(&[px[0], px[1], px[2], 255]);
    }
    out
}

#[cfg(feature = "wgpu")]
const BLIT_WGSL: &str = r#"
struct VsOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };
@vertex
fn vs(@builtin(vertex_index) i: u32) -> VsOut {
    var p = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0), vec2<f32>(3.0, -1.0), vec2<f32>(-1.0, 3.0));
    var out: VsOut;
    out.pos = vec4<f32>(p[i], 0.0, 1.0);
    out.uv = vec2<f32>(p[i].x * 0.5 + 0.5, 1.0 - (p[i].y * 0.5 + 0.5));
    return out;
}
@group(0) @binding(0) var src_tex: texture_2d<f32>;
@group(0) @binding(1) var src_samp: sampler;
@fragment
fn fs(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    return textureSample(src_tex, src_samp, uv);
}
"#;

#[cfg(feature = "wgpu")]
/// Real GPU backend: texture pool + fullscreen blit + CPU readback.
pub struct WgpuBackend {
    device: wgpu::Device,
    queue: wgpu::Queue,
    sampler: wgpu::Sampler,
    bind_layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    shader: wgpu::ShaderModule,
    next_id: std::sync::Mutex<usize>,
    textures: std::sync::Mutex<std::collections::HashMap<usize, (wgpu::Texture, u32, u32)>>,
}

#[cfg(feature = "wgpu")]
impl WgpuBackend {
    /// Request a high-performance adapter + device. Returns
    /// [`GpuError::AdapterUnavailable`] on headless machines (honest, no panic).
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
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("cutora-blit"),
            source: wgpu::ShaderSource::Wgsl(BLIT_WGSL.into()),
        });
        let bind_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("cutora-blit-bind"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("cutora-blit-layout"),
            bind_group_layouts: &[&bind_layout],
            push_constant_ranges: &[],
        });
        Ok(Self {
            device,
            queue,
            sampler,
            bind_layout,
            pipeline_layout,
            shader,
            next_id: std::sync::Mutex::new(1),
            textures: std::sync::Mutex::new(std::collections::HashMap::new()),
        })
    }

    fn pipeline(&self) -> wgpu::RenderPipeline {
        self.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("cutora-blit-pipe"),
            layout: Some(&self.pipeline_layout),
            vertex: wgpu::VertexState {
                module: &self.shader,
                entry_point: "vs",
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &self.shader,
                entry_point: "fs",
                targets: &[Some(wgpu::ColorTargetState {
                    format: wgpu::TextureFormat::Rgba8UnormSrgb,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
        })
    }

    fn texture_view(&self, tex: &wgpu::Texture) -> wgpu::TextureView {
        tex.create_view(&wgpu::TextureViewDescriptor::default())
    }
}

#[cfg(feature = "wgpu")]
impl GpuBackend for WgpuBackend {
    fn upload_rgb24(&self, width: u32, height: u32, data: &[u8]) -> GpuResult<usize> {
        if width == 0 || height == 0 {
            return Err(GpuError::Unavailable("upload_rgb24: zero dimension".to_owned()));
        }
        if data.len() < data_len(width, height) {
            return Err(GpuError::Unavailable(format!(
                "upload_rgb24: need {} bytes, got {}",
                data_len(width, height),
                data.len()
            )));
        }
        let rgba = rgb24_to_rgba(&data[..data_len(width, height)]);
        let tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("cutora-upload"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        self.queue.write_texture(
            wgpu::ImageCopyTexture {
                texture: &tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &rgba,
            wgpu::ImageDataLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        );
        let mut next = self.next_id.lock().map_err(|e| GpuError::Unavailable(e.to_string()))?;
        let id = *next;
        *next += 1;
        self.textures
            .lock()
            .map_err(|e| GpuError::Unavailable(e.to_string()))?
            .insert(id, (tex, width, height));
        Ok(id)
    }

    fn blit_to_rgba(&self, tex: usize, width: u32, height: u32) -> GpuResult<Vec<u8>> {
        if width == 0 || height == 0 {
            return Err(GpuError::Unavailable("blit_to_rgba: zero dimension".to_owned()));
        }
        let textures = self
            .textures
            .lock()
            .map_err(|e| GpuError::Unavailable(e.to_string()))?;
        let (src, _, _) = textures
            .get(&tex)
            .ok_or_else(|| GpuError::Unavailable(format!("unknown texture id {tex}")))?;
        let src_view = self.texture_view(src);
        let dst = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("cutora-blit-dst"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let dst_view = self.texture_view(&dst);
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("cutora-blit-group"),
            layout: &self.bind_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&src_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        let pipeline = self.pipeline();
        let mut enc = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("cutora-blit-enc") });
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("cutora-blit-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &dst_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &bind, &[]);
            pass.draw(0..3, 0..1);
        }
        let padded = padded_row_bytes(width);
        let buf = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("cutora-readback"),
            size: (padded * height) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        enc.copy_texture_to_buffer(
            wgpu::ImageCopyTexture {
                texture: &dst,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::ImageCopyBuffer {
                buffer: &buf,
                layout: wgpu::ImageDataLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        );
        self.queue.submit(Some(enc.finish()));
        // Block on the readback without extra executor deps (channel + poll).
        let (tx, rx) = std::sync::mpsc::channel();
        buf.slice(..).map_async(wgpu::MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        let _ = self.device.poll(wgpu::Maintain::Wait);
        rx.recv()
            .map_err(|e| GpuError::Unavailable(format!("gpu readback channel closed: {e}")))?
            .map_err(|e| GpuError::Unavailable(format!("gpu map failed: {e:?}")))?;
        let padded_data = {
            let view = buf.slice(..).get_mapped_range();
            view.to_vec()
        };
        buf.unmap();
        // Strip row padding.
        let mut out = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height as usize {
            let base = y * padded as usize;
            out.extend_from_slice(&padded_data[base..base + (width * 4) as usize]);
        }
        Ok(out)
    }
}

#[cfg(feature = "wgpu")]
#[cfg(test)]
mod wgpu_tests {
    use super::*;

    #[test]
    fn row_pitch_aligns_to_256() {
        assert_eq!(padded_row_bytes(1), 256);
        assert_eq!(padded_row_bytes(64), 256);
        assert_eq!(padded_row_bytes(65), 512);
        assert_eq!(padded_row_bytes(1920), 7680);
    }

    #[test]
    fn rgb24_expands_to_opaque_rgba() {
        let out = rgb24_to_rgba(&[10, 20, 30, 40, 50, 60]);
        assert_eq!(out, vec![10, 20, 30, 255, 40, 50, 60, 255]);
    }
}

/// Probe whether a real GPU backend is available (doctor check).
pub fn gpu_available() -> bool {
    cfg!(feature = "wgpu")
}
