//! Built-in WGSL shaders for the registry (Phase 2 MVP: blur H/V + fullscreen blit).

pub const BLUR_H: &str = r#"
struct Uniforms { sigma: f32, step: f32, width: f32, height: f32 };
@group(0) @binding(0) var<uniform> uniforms: Uniforms;
@group(0) @binding(1) var s_texture: texture_2d<f32>;
@group(0) @binding(2) var s_sampler: sampler;
@fragment
fn fs_main(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let one_px = vec2<f32>(uniforms.step / uniforms.width, 0.0);
    let mut acc = vec4<f32>(0.0);
    let mut wsum = 0.0;
    for (var i = -3i; i <= 3i; i = i + 1) {
        let w = exp(-0.5 * (i as f32 * i as f32) / (uniforms.sigma * uniforms.sigma));
        acc += textureSample(s_texture, s_sampler, uv + one_px * f32(i)) * w;
        wsum += w;
    }
    return acc / wsum;
}
"#;

pub const BLUR_V: &str = r#"
struct Uniforms { sigma: f32, step: f32, width: f32, height: f32 };
@group(0) @binding(0) var<uniform> uniforms: Uniforms;
@group(0) @binding(1) var s_texture: texture_2d<f32>;
@group(0) @binding(2) var s_sampler: sampler;
@fragment
fn fs_main(@location(0) uv: vec2<f32>) -> @location(0) vec4<f32> {
    let one_px = vec2<f32>(0.0, uniforms.step / uniforms.height);
    let mut acc = vec4<f32>(0.0);
    let mut wsum = 0.0;
    for (var i = -3i; i <= 3i; i = i + 1) {
        let w = exp(-0.5 * (i as f32 * i as f32) / (uniforms.sigma * uniforms.sigma));
        acc += textureSample(s_texture, s_sampler, uv + one_px * f32(i)) * w;
        wsum += w;
    }
    return acc / wsum;
}
"#;

pub const BLIT: &str = include_str!("../gpu/src/fullscreen.wgsl");
