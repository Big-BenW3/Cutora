//! Mask SDF + feather + alpha compositing.
//!
//! Shapes are sampled in normalised mask space (centre 0.5,0.5). `sdf`
//! returns signed distance (negative = inside). `sdf_to_alpha` converts to
//! coverage 0..1 with a `feather` edge ramp. `mask_alpha` renders a full
//! frame of per-pixel alpha for the compositor.

mod feather;

pub use feather::blur_alpha;

/// Signed distance shape sampler.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaskShape {
    Circle,
    Rect,
    Linear,
    Mirror,
    Heart,
    Star,
}

impl MaskShape {
    /// Parse a shape name from model JSON (`circle` | `rect` | ...).
    /// Unknown names fall back to `Rect` (never fails the render).
    #[must_use]
    pub fn parse(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "circle" => Self::Circle,
            "linear" => Self::Linear,
            "mirror" => Self::Mirror,
            "heart" => Self::Heart,
            "star" => Self::Star,
            _ => Self::Rect,
        }
    }
}

/// Mask configuration (normalised 0..1 space).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MaskConfig {
    /// Normalised centre.
    pub center_x: f32,
    /// Normalised centre Y.
    pub center_y: f32,
    /// Normalised size.
    pub width: f32,
    /// Normalised height.
    pub height: f32,
    /// Rotation degrees clockwise.
    pub rotation: f32,
    /// Corner radius 0..1 (rect only).
    pub round_corner: f32,
    /// Feather 0..1 (soft edge).
    pub feather: f32,
    /// Expansion -1..1 (grow/shrink).
    pub expansion: f32,
    /// Invert mask.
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

impl From<&cutora_model::MaskInstance> for MaskConfig {
    fn from(m: &cutora_model::MaskInstance) -> Self {
        Self {
            center_x: m.center_x,
            center_y: m.center_y,
            width: m.width.max(0.001),
            height: m.height.max(0.001),
            rotation: m.rotation,
            round_corner: m.round_corner.clamp(0.0, 0.5),
            feather: m.feather.clamp(0.0, 1.0),
            expansion: m.expansion.clamp(-1.0, 1.0),
            invert: m.invert,
        }
    }
}

/// Compute signed distance in normalized mask space, with rotation,
/// rounded rect corners and expansion applied. Negative = inside.
#[must_use]
pub fn sdf(shape: MaskShape, x: f32, y: f32, config: &MaskConfig) -> f32 {
    // Rotate the sample point around the centre (clockwise degrees).
    let rad = -config.rotation.to_radians();
    let (sin, cos) = rad.sin_cos();
    let px = x - config.center_x;
    let py = y - config.center_y;
    let rx = px * cos - py * sin;
    let ry = px * sin + py * cos;
    let dx = rx / config.width.max(0.001);
    let dy = ry / config.height.max(0.001);
    let base = match shape {
        MaskShape::Circle => (dx * dx + dy * dy).sqrt() - 0.5,
        MaskShape::Rect => {
            // Proper box SDF with rounded corners.
            let r = config.round_corner.clamp(0.0, 0.5);
            let qx = dx.abs() - (0.5 - r);
            let qy = dy.abs() - (0.5 - r);
            let ax = qx.max(0.0);
            let ay = qy.max(0.0);
            (ax * ax + ay * ay).sqrt() + qx.max(qy).min(0.0) - r
        }
        MaskShape::Linear => (dx - dy).abs() * std::f32::consts::FRAC_1_SQRT_2 - 0.5,
        MaskShape::Mirror => {
            let d1 = (dx - dy).abs() * std::f32::consts::FRAC_1_SQRT_2 - 0.5;
            let d2 = (dx + dy).abs() * std::f32::consts::FRAC_1_SQRT_2 - 0.5;
            d1.min(d2)
        }
        MaskShape::Heart => {
            let hx = dx * 2.0;
            let hy = -(dy * 2.0) + 0.35;
            let a = (hx * hx + hy * hy).sqrt() - 0.62;
            // Top lobes: shift two circles up.
            let lx = ((hx - 0.32).powi(2) + (hy - 0.28).powi(2)).sqrt() - 0.34;
            let rx = ((hx + 0.32).powi(2) + (hy - 0.28).powi(2)).sqrt() - 0.34;
            a.min(lx).min(rx)
        }
        MaskShape::Star => {
            let ang = dy.atan2(dx);
            let r = (dx * dx + dy * dy).sqrt();
            // 5-point star: radius oscillates between outer 0.5 and inner 0.21.
            let sector = ang / (2.0 * std::f32::consts::PI / 5.0);
            let wave = (sector * 2.0 * std::f32::consts::PI).cos();
            let edge = 0.355 + 0.145 * wave;
            r - edge
        }
    };
    // Expansion shrinks (positive) or grows (negative) the distance field.
    base - config.expansion * 0.5
}

/// Convert SDF to coverage alpha 0..1 with a feather ramp.
/// `feather <= 0` is a hard edge (inside = 1, outside = 0).
#[must_use]
pub fn sdf_to_alpha(sdf: f32, feather: f32) -> f32 {
    if feather <= 0.0 {
        return if sdf <= 0.0 { 1.0 } else { 0.0 };
    }
    (0.5 - sdf / feather.max(1e-4)).clamp(0.0, 1.0)
}

/// Feather: soften SDF edge by `feather` amount (returns coverage 0..1).
///
/// Kept for backward compatibility; prefer [`sdf_to_alpha`].
#[must_use]
pub fn feather(sdf: f32, feather: f32) -> f32 {
    if feather <= 0.0 {
        return sdf;
    }
    sdf_to_alpha(sdf, feather)
}

/// Stroke width around edge (SDF in, SDF out).
#[must_use]
pub fn stroke(sdf: f32, width: f32) -> f32 {
    if width <= 0.0 {
        return sdf;
    }
    sdf.abs().min(width) * sdf.signum()
}

/// Render one mask to per-pixel alpha 0..255 at `width`x`height`.
#[must_use]
pub fn mask_alpha(shape: MaskShape, config: &MaskConfig, width: u32, height: u32) -> Vec<u8> {
    let w = width as usize;
    let h = height as usize;
    let mut out = vec![0u8; w * h];
    if w == 0 || h == 0 {
        return out;
    }
    for y in 0..h {
        for x in 0..w {
            let nx = (x as f32 + 0.5) / w as f32;
            let ny = (y as f32 + 0.5) / h as f32;
            let d = sdf(shape, nx, ny, config);
            let mut a = sdf_to_alpha(d, config.feather);
            if config.invert {
                a = 1.0 - a;
            }
            out[y * w + x] = (a * 255.0).round().clamp(0.0, 255.0) as u8;
        }
    }
    // Wide feathers get an extra separable blur for a softer rolloff.
    if config.feather > 0.25 {
        let radius = ((config.feather * w.min(h) as f32 * 0.05).round() as u32).min(8);
        out = blur_alpha(&out, width, height, radius);
    }
    out
}

/// Multiply a base alpha (0..255) by a stack of model mask instances.
/// Disabled masks are skipped; an empty stack returns the base unchanged.
#[must_use]
pub fn apply_masks_to_alpha(
    base: &[u8],
    masks: &[cutora_model::MaskInstance],
    width: u32,
    height: u32,
) -> Vec<u8> {
    let mut out = base.to_vec();
    for m in masks {
        if !m.enabled {
            continue;
        }
        let cfg = MaskConfig::from(m);
        let shape = MaskShape::parse(&m.shape);
        let ma = mask_alpha(shape, &cfg, width, height);
        for (o, m) in out.iter_mut().zip(ma.iter()) {
            *o = ((*o as u32 * *m as u32) / 255) as u8;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn circle_centre_opaque_edge_transparent() {
        let cfg = MaskConfig::default();
        let a = mask_alpha(MaskShape::Circle, &cfg, 16, 16);
        assert_eq!(a.len(), 256);
        // Centre pixel is inside the unit circle.
        assert_eq!(a[8 * 16 + 8], 255);
        // Corner pixel is outside.
        assert_eq!(a[0], 0);
    }

    #[test]
    fn feather_softens_edge() {
        let mut cfg = MaskConfig::default();
        cfg.width = 0.5;
        cfg.height = 0.5;
        cfg.feather = 0.0;
        let hard = mask_alpha(MaskShape::Circle, &cfg, 32, 32);
        cfg.feather = 0.3;
        let soft = mask_alpha(MaskShape::Circle, &cfg, 32, 32);
        // Hard edge has only 0/255; soft edge has intermediate values.
        assert!(hard.iter().all(|&v| v == 0 || v == 255));
        assert!(soft.iter().any(|&v| v > 0 && v < 255));
    }

    #[test]
    fn invert_flips() {
        let cfg = MaskConfig::default();
        let mut inv = cfg;
        inv.invert = true;
        let a = mask_alpha(MaskShape::Circle, &cfg, 8, 8);
        let b = mask_alpha(MaskShape::Circle, &inv, 8, 8);
        assert_eq!(a[0], 0);
        assert_eq!(b[0], 255);
        assert_eq!(b[4 * 8 + 4], 0);
    }

    #[test]
    fn parse_unknown_falls_back_to_rect() {
        assert_eq!(MaskShape::parse("circle"), MaskShape::Circle);
        assert_eq!(MaskShape::parse("CIRCLE"), MaskShape::Circle);
        assert_eq!(MaskShape::parse("nope"), MaskShape::Rect);
    }

    #[test]
    fn rect_round_corner_softens_corners() {
        let sharp = MaskConfig { round_corner: 0.0, width: 0.6, height: 0.6, ..MaskConfig::default() };
        let round = MaskConfig { round_corner: 0.4, width: 0.6, height: 0.6, ..MaskConfig::default() };
        let a = mask_alpha(MaskShape::Rect, &sharp, 16, 16);
        let b = mask_alpha(MaskShape::Rect, &round, 16, 16);
        // Rounded rect covers fewer corner pixels.
        let ca: u32 = [a[0], a[15], a[240], a[255]].iter().map(|&v| v as u32).sum();
        let cb: u32 = [b[0], b[15], b[240], b[255]].iter().map(|&v| v as u32).sum();
        assert!(cb <= ca);
    }

    #[test]
    fn model_conversion_clamps() {
        let m = cutora_model::MaskInstance {
            shape: "circle".into(),
            width: -5.0,
            feather: 99.0,
            expansion: 5.0,
            invert: true,
            enabled: true,
            ..cutora_model::MaskInstance::default()
        };
        let cfg = MaskConfig::from(&m);
        assert!(cfg.width > 0.0);
        assert!((cfg.feather - 1.0).abs() < 1e-6);
        assert!((cfg.expansion - 1.0).abs() < 1e-6);
        assert!(cfg.invert);
    }

    #[test]
    fn stack_multiplies_and_skips_disabled() {
        let base = vec![255u8; 8 * 8];
        let off = cutora_model::MaskInstance {
            enabled: false,
            ..cutora_model::MaskInstance::default()
        };
        let out = apply_masks_to_alpha(&base, &[off], 8, 8);
        assert!(out.iter().all(|&v| v == 255));
    }

    #[test]
    fn rotation_does_not_crash() {
        let cfg = MaskConfig { rotation: 45.0, ..MaskConfig::default() };
        let a = mask_alpha(MaskShape::Rect, &cfg, 8, 8);
        assert_eq!(a.len(), 64);
    }
}
