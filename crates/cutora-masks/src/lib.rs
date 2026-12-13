//! Mask SDF + feather (port of classic masks/sdf + feather).

/// Signed distance shape sampler.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MaskShape {
    Circle,
    Rect,
    Linear,
    Mirror,
    Heart,
    Star,
}

/// Compute signed distance in normalized mask space (centre 0.5,0.5).
#[must_use]
pub fn sdf(shape: MaskShape, x: f32, y: f32, config: &MaskConfig) -> f32 {
    let cx = config.center_x;
    let cy = config.center_y;
    let dx = (x - cx) / config.width.max(0.001);
    let dy = (y - cy) / config.height.max(0.001);
    match shape {
        MaskShape::Circle => (dx * dx + dy * dy).sqrt() - 0.5,
        MaskShape::Rect => {
            let qx = dx.abs() - 0.5;
            let qy = dy.abs() - 0.5;
            (qx.max(qy)).min(0.0) + (qx.max(qy)).max(0.0)
        }
        MaskShape::Linear => (dx - dy).abs() * 0.707 - 0.5,
        MaskShape::Mirror => {
            let d1 = (dx - dy).abs() * 0.707 - 0.5;
            let d2 = (dx + dy - 1.0).abs() * 0.707 - 0.5;
            d1.min(d2)
        }
        MaskShape::Heart => {
            // Approximate heart SDF.
            let hx = dx * 2.0 - 1.0;
            let hy = dy * 2.0 - 1.0;
            let d = (hx * hx + hy * hy).sqrt() - 0.6;
            d
        }
        MaskShape::Star => {
            // 5-point star approximation via angle sectors.
            let ang = dy.atan2(dx);
            let sector = (ang / (2.0 * std::f32::consts::PI / 5.0)).round();
            let r = (dx * dx + dy * dy).sqrt();
            r - (0.4 + 0.1 * (sector as f32 * 2.0 * std::f32::consts::PI / 5.0).cos())
        }
    }
}

/// Mask configuration (canvas-width-normalised, constant_material_id linked).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MaskConfig {
    pub center_x: f32,
    pub center_y: f32,
    pub width: f32,
    pub height: f32,
    pub rotation: f32,
    pub round_corner: f32,
    pub feather: f32,
    pub expansion: f32,
    pub invert: bool,
}

impl Default for MaskConfig {
    fn default() -> Self {
        Self {
            center_x: 0.5,
            center_y: 0.5,
            width: 1.0,
            height: 1.0,
            rotation: 0.0,
            round_corner: 0.0,
            feather: 0.0,
            expansion: 0.0,
            invert: false,
        }
    }
}

/// Feather: soften SDF edge by `feather` amount.
#[must_use]
pub fn feather(sdf: f32, feather: f32) -> f32 {
    if feather <= 0.0 {
        return sdf;
    }
    1.0 - (sdf / feather).clamp(0.0, 1.0).min(1.0)
}

/// Stroke width around edge.
#[must_use]
pub fn stroke(sdf: f32, width: f32) -> f32 {
    if width <= 0.0 {
        return sdf;
    }
    sdf.abs().min(width) * sdf.signum()
}
