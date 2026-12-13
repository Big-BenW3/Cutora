//! CPU effect kernels (headless preview + export fallback).
//!
//! GPU surfaces run the WGSL equivalents from `shader_registry`; these CPU
//! kernels implement the same math so headless renders match.

/// Chroma-key params (all 0..1 unless noted).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChromaParams {
    /// Key colour RGB 0..1 (default pure green).
    pub key: [f32; 3],
    /// Similarity threshold 0..1 (distance below = transparent).
    pub similarity: f32,
    /// Edge smoothness 0..1.
    pub smoothness: f32,
    /// Spill suppression 0..1.
    pub spill: f32,
}

impl Default for ChromaParams {
    fn default() -> Self {
        Self {
            key: [0.0, 1.0, 0.0],
            similarity: 0.4,
            smoothness: 0.15,
            spill: 0.5,
        }
    }
}

impl ChromaParams {
    /// Build from a generic param map (missing keys fall back to defaults).
    #[must_use]
    pub fn from_map(params: &std::collections::HashMap<String, f64>) -> Self {
        let mut p = Self::default();
        if let Some(v) = params.get("key_r") {
            p.key[0] = (*v as f32).clamp(0.0, 1.0);
        }
        if let Some(v) = params.get("key_g") {
            p.key[1] = (*v as f32).clamp(0.0, 1.0);
        }
        if let Some(v) = params.get("key_b") {
            p.key[2] = (*v as f32).clamp(0.0, 1.0);
        }
        if let Some(v) = params.get("similarity") {
            p.similarity = (*v as f32).clamp(0.0, 1.0);
        }
        if let Some(v) = params.get("smoothness") {
            p.smoothness = (*v as f32).clamp(0.0, 1.0);
        }
        if let Some(v) = params.get("spill") {
            p.spill = (*v as f32).clamp(0.0, 1.0);
        }
        p
    }
}

/// Compute per-pixel alpha (0 transparent .. 255 opaque) for chroma-key.
///
/// Distance is Euclidean in RGB 0..1. Pixels closer than `similarity` are
/// transparent, with a `smoothness` ramp to opaque.
#[must_use]
pub fn chroma_alpha(rgb24: &[u8], width: u32, height: u32, p: &ChromaParams) -> Vec<u8> {
    let n = width as usize * height as usize;
    let mut alpha = vec![255u8; n];
    if rgb24.len() < n * 3 {
        return alpha;
    }
    let smooth = p.smoothness.max(1e-4);
    for i in 0..n {
        let r = rgb24[i * 3] as f32 / 255.0;
        let g = rgb24[i * 3 + 1] as f32 / 255.0;
        let b = rgb24[i * 3 + 2] as f32 / 255.0;
        let dr = r - p.key[0];
        let dg = g - p.key[1];
        let db = b - p.key[2];
        let dist = (dr * dr + dg * dg + db * db).sqrt() / 1.7320508;
        let t = ((dist - p.similarity) / smooth).clamp(0.0, 1.0);
        alpha[i] = (t * 255.0).round() as u8;
    }
    alpha
}

/// Suppress green/blue spill on near-key pixels in place.
pub fn despill(rgb24: &mut [u8], alpha: &[u8], p: &ChromaParams) {
    if p.spill <= 0.0 {
        return;
    }
    let n = alpha.len();
    for i in 0..n {
        if rgb24.len() < (i + 1) * 3 {
            break;
        }
        // Only touch semi-transparent edge pixels.
        let a = alpha[i] as f32 / 255.0;
        if a >= 0.99 || a <= 0.01 {
            continue;
        }
        let r = rgb24[i * 3] as f32;
        let g = rgb24[i * 3 + 1] as f32;
        let b = rgb24[i * 3 + 2] as f32;
        // Reduce the dominant key channel toward the max of the other two.
        let key_is_green = p.key[1] >= p.key[0] && p.key[1] >= p.key[2];
        let key_is_blue = p.key[2] >= p.key[0] && p.key[2] >= p.key[1];
        if key_is_green {
            let m = r.max(b);
            let ng = m + (g - m) * (1.0 - p.spill * (1.0 - a));
            rgb24[i * 3 + 1] = ng.clamp(0.0, 255.0) as u8;
        } else if key_is_blue {
            let m = r.max(g);
            let nb = m + (b - m) * (1.0 - p.spill * (1.0 - a));
            rgb24[i * 3 + 2] = nb.clamp(0.0, 255.0) as u8;
        }
    }
}

/// Colour grade params.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GradeParams {
    /// Exposure stops (-3..3, 0 = identity).
    pub exposure: f32,
    /// Contrast 0..2 (1 = identity).
    pub contrast: f32,
    /// Saturation 0..2 (1 = identity).
    pub saturation: f32,
    /// Warmth -1..1 (0 = identity, + = warmer).
    pub warmth: f32,
}

impl Default for GradeParams {
    fn default() -> Self {
        Self { exposure: 0.0, contrast: 1.0, saturation: 1.0, warmth: 0.0 }
    }
}

impl GradeParams {
    /// Build from a generic param map.
    #[must_use]
    pub fn from_map(params: &std::collections::HashMap<String, f64>) -> Self {
        let mut p = Self::default();
        if let Some(v) = params.get("exposure") {
            p.exposure = (*v as f32).clamp(-3.0, 3.0);
        }
        if let Some(v) = params.get("contrast") {
            p.contrast = (*v as f32).clamp(0.0, 2.0);
        }
        if let Some(v) = params.get("saturation") {
            p.saturation = (*v as f32).clamp(0.0, 2.0);
        }
        if let Some(v) = params.get("warmth") {
            p.warmth = (*v as f32).clamp(-1.0, 1.0);
        }
        p
    }
}

/// Apply colour grade in place (exposure -> contrast -> saturation -> warmth).
pub fn apply_grade(rgb24: &mut [u8], p: &GradeParams) {
    if *p == GradeParams::default() {
        return;
    }
    let gain = 2.0f32.powf(p.exposure);
    for px in rgb24.chunks_exact_mut(3) {
        let mut r = px[0] as f32 / 255.0 * gain;
        let mut g = px[1] as f32 / 255.0 * gain;
        let mut b = px[2] as f32 / 255.0 * gain;
        // Contrast around 0.5.
        r = (r - 0.5) * p.contrast + 0.5;
        g = (g - 0.5) * p.contrast + 0.5;
        b = (b - 0.5) * p.contrast + 0.5;
        // Saturation via luma mix.
        let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        r = luma + (r - luma) * p.saturation;
        g = luma + (g - luma) * p.saturation;
        b = luma + (b - luma) * p.saturation;
        // Warmth: shift R/B.
        r += p.warmth * 0.08;
        b -= p.warmth * 0.08;
        px[0] = (r.clamp(0.0, 1.0) * 255.0).round() as u8;
        px[1] = (g.clamp(0.0, 1.0) * 255.0).round() as u8;
        px[2] = (b.clamp(0.0, 1.0) * 255.0).round() as u8;
    }
}

/// Cheap separable box blur approximating gaussian `sigma` (CPU fallback).
/// Radius derived from sigma; sigma <= 0 is a no-op.
pub fn apply_blur(rgb24: &mut [u8], width: u32, height: u32, sigma: f32) {
    if sigma <= 0.0 {
        return;
    }
    let w = width as usize;
    let h = height as usize;
    if w == 0 || h == 0 || rgb24.len() < w * h * 3 {
        return;
    }
    let radius = (sigma * 1.5).round() as usize + 1;
    let radius = radius.min(w.min(h) / 2 + 1).max(1);
    // Horizontal pass into temp buffer.
    let mut tmp = vec![0u8; w * h * 3];
    for y in 0..h {
        for x in 0..w {
            let mut acc = [0u32; 3];
            let mut count = 0u32;
            let x0 = x.saturating_sub(radius);
            let x1 = (x + radius).min(w - 1);
            for sx in x0..=x1 {
                let base = (y * w + sx) * 3;
                acc[0] += rgb24[base] as u32;
                acc[1] += rgb24[base + 1] as u32;
                acc[2] += rgb24[base + 2] as u32;
                count += 1;
            }
            let base = (y * w + x) * 3;
            tmp[base] = (acc[0] / count) as u8;
            tmp[base + 1] = (acc[1] / count) as u8;
            tmp[base + 2] = (acc[2] / count) as u8;
        }
    }
    // Vertical pass back into rgb24.
    for y in 0..h {
        for x in 0..w {
            let mut acc = [0u32; 3];
            let mut count = 0u32;
            let y0 = y.saturating_sub(radius);
            let y1 = (y + radius).min(h - 1);
            for sy in y0..=y1 {
                let base = (sy * w + x) * 3;
                acc[0] += tmp[base] as u32;
                acc[1] += tmp[base + 1] as u32;
                acc[2] += tmp[base + 2] as u32;
                count += 1;
            }
            let base = (y * w + x) * 3;
            rgb24[base] = (acc[0] / count) as u8;
            rgb24[base + 1] = (acc[1] / count) as u8;
            rgb24[base + 2] = (acc[2] / count) as u8;
        }
    }
}

/// Background replacement modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackgroundMode {
    /// Blur the original frame behind the subject.
    Blur,
    /// Flat colour behind the subject.
    Colour,
    /// Fully transparent behind the subject (alpha 0).
    Remove,
}

/// Composite foreground over a processed background using `alpha` (0..255).
/// `background` is one of: blurred copy, flat colour, or transparent.
#[must_use]
pub fn composite_background(
    fg: &[u8],
    width: u32,
    height: u32,
    alpha: &[u8],
    mode: BackgroundMode,
    blur_sigma: f32,
    colour: [u8; 3],
) -> Vec<u8> {
    let n = width as usize * height as usize;
    let mut bg = fg.to_vec();
    match mode {
        BackgroundMode::Blur => apply_blur(&mut bg, width, height, blur_sigma.max(6.0)),
        BackgroundMode::Colour => {
            for px in bg.chunks_exact_mut(3) {
                px[0] = colour[0];
                px[1] = colour[1];
                px[2] = colour[2];
            }
        }
        BackgroundMode::Remove => {
            bg.fill(0);
        }
    }
    let mut out = vec![0u8; n * 3];
    for i in 0..n {
        let a = alpha.get(i).copied().unwrap_or(255) as f32 / 255.0;
        for c in 0..3 {
            let f = fg.get(i * 3 + c).copied().unwrap_or(0) as f32;
            let b = bg.get(i * 3 + c).copied().unwrap_or(0) as f32;
            out[i * 3 + c] = ((f * a + b * (1.0 - a)).round()).clamp(0.0, 255.0) as u8;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(w: u32, h: u32, rgb: [u8; 3]) -> Vec<u8> {
        let mut v = Vec::with_capacity(w as usize * h as usize * 3);
        for _ in 0..(w * h) {
            v.extend_from_slice(&rgb);
        }
        v
    }

    #[test]
    fn green_screen_keys_out() {
        let frame = solid(4, 4, [0, 255, 0]);
        let p = ChromaParams::default();
        let alpha = chroma_alpha(&frame, 4, 4, &p);
        assert!(alpha.iter().all(|&a| a == 0), "{alpha:?}");
    }

    #[test]
    fn red_subject_stays_opaque() {
        let frame = solid(4, 4, [200, 30, 30]);
        let p = ChromaParams::default();
        let alpha = chroma_alpha(&frame, 4, 4, &p);
        assert!(alpha.iter().all(|&a| a == 255), "{alpha:?}");
    }

    #[test]
    fn grade_identity_is_noop() {
        let mut frame = solid(2, 2, [10, 128, 250]);
        let before = frame.clone();
        apply_grade(&mut frame, &GradeParams::default());
        assert_eq!(frame, before);
    }

    #[test]
    fn grade_exposure_brightens() {
        let mut frame = solid(1, 1, [64, 64, 64]);
        let mut p = GradeParams::default();
        p.exposure = 1.0;
        apply_grade(&mut frame, &p);
        assert!(frame[0] > 64, "{frame:?}");
    }

    #[test]
    fn blur_preserves_size_and_softens_edge() {
        let mut frame = vec![0u8, 0, 0, 255, 255, 255];
        apply_blur(&mut frame, 2, 1, 2.0);
        assert_eq!(frame.len(), 6);
        // Edge pixels bleed toward each other.
        assert!(frame[0] > 0 && frame[3] < 255, "{frame:?}");
    }

    #[test]
    fn background_remove_keeps_subject() {
        let fg = solid(2, 1, [200, 30, 30]);
        let alpha = vec![255, 0];
        let out = composite_background(&fg, 2, 1, &alpha, BackgroundMode::Remove, 0.0, [0, 0, 0]);
        assert_eq!(&out[0..3], &[200, 30, 30]);
        assert_eq!(&out[3..6], &[0, 0, 0]);
    }
}
