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
    /// Brightness offset (-1..1, 0 = identity).
    pub brightness: f32,
    /// Contrast 0..2 (1 = identity).
    pub contrast: f32,
    /// Saturation 0..2 (1 = identity).
    pub saturation: f32,
    /// Warmth -1..1 (0 = identity, + = warmer).
    pub warmth: f32,
    /// Temperature -1..1 (0 = identity, + = warmer/orange, - = cooler/blue).
    pub temperature: f32,
    /// Tint -1..1 (0 = identity, + = green, - = magenta).
    pub tint: f32,
}

impl Default for GradeParams {
    fn default() -> Self {
        Self { exposure: 0.0, brightness: 0.0, contrast: 1.0, saturation: 1.0, warmth: 0.0, temperature: 0.0, tint: 0.0 }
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
        if let Some(v) = params.get("brightness") {
            p.brightness = (*v as f32).clamp(-1.0, 1.0);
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
        if let Some(v) = params.get("temperature") {
            p.temperature = (*v as f32).clamp(-1.0, 1.0);
        }
        if let Some(v) = params.get("tint") {
            p.tint = (*v as f32).clamp(-1.0, 1.0);
        }
        p
    }
}

/// Apply colour grade in place
/// (exposure -> brightness -> contrast -> saturation -> warmth -> temperature -> tint).
pub fn apply_grade(rgb24: &mut [u8], p: &GradeParams) {
    if *p == GradeParams::default() {
        return;
    }
    let gain = 2.0f32.powf(p.exposure);
    for px in rgb24.chunks_exact_mut(3) {
        let mut r = px[0] as f32 / 255.0 * gain + p.brightness;
        let mut g = px[1] as f32 / 255.0 * gain + p.brightness;
        let mut b = px[2] as f32 / 255.0 * gain + p.brightness;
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
        // Temperature: orange/blue balance (stronger than warmth).
        r += p.temperature * 0.12;
        b -= p.temperature * 0.12;
        // Tint: green/magenta balance on G.
        g += p.tint * 0.10;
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

/// Unsharp mask sharpen in place.
/// `radius` (px, 0 = no-op), `amount` 0..2 (0 = no-op, 1 = full).
pub fn apply_sharpen(rgb24: &mut [u8], width: u32, height: u32, radius: f32, amount: f32) {
    let amount = amount.clamp(0.0, 2.0);
    if radius <= 0.0 || amount <= 0.0 {
        return;
    }
    let w = width as usize;
    let h = height as usize;
    if w == 0 || h == 0 || rgb24.len() < w * h * 3 {
        return;
    }
    let mut blurred = rgb24.to_vec();
    apply_blur(&mut blurred, width, height, radius);
    for i in 0..(w * h) {
        for c in 0..3 {
            let orig = rgb24[i * 3 + c] as f32;
            let blur = blurred[i * 3 + c] as f32;
            rgb24[i * 3 + c] = (orig + (orig - blur) * amount).clamp(0.0, 255.0).round() as u8;
        }
    }
}

/// Vignette in place: darken toward the corners.
/// `strength` 0..1 (0 = no-op), `softness` 0..1 (edge ramp width).
pub fn apply_vignette(rgb24: &mut [u8], width: u32, height: u32, strength: f32, softness: f32) {
    let strength = strength.clamp(0.0, 1.0);
    if strength <= 0.0 {
        return;
    }
    let soft = softness.clamp(0.01, 1.0);
    let w = width as usize;
    let h = height as usize;
    if w == 0 || h == 0 || rgb24.len() < w * h * 3 {
        return;
    }
    let cx = w as f32 / 2.0;
    let cy = h as f32 / 2.0;
    let max_d = (cx * cx + cy * cy).sqrt().max(1.0);
    for y in 0..h {
        for x in 0..w {
            let dx = (x as f32 + 0.5 - cx) / max_d;
            let dy = (y as f32 + 0.5 - cy) / max_d;
            let d = (dx * dx + dy * dy).sqrt() / std::f32::consts::FRAC_1_SQRT_2;
            // 1.0 at centre, ramps down to (1-strength) at corners over `soft`.
            let t = ((d - (1.0 - soft)) / soft.max(1e-4)).clamp(0.0, 1.0);
            let gain = 1.0 - strength * t * t;
            let base = (y * w + x) * 3;
            for c in 0..3 {
                rgb24[base + c] = (rgb24[base + c] as f32 * gain).clamp(0.0, 255.0).round() as u8;
            }
        }
    }
}

/// Edge-preserving denoise in place.
/// `strength` 0..1 (0 = no-op): smooths flat areas, keeps high-contrast edges.
pub fn apply_denoise(rgb24: &mut [u8], width: u32, height: u32, strength: f32) {
    let strength = strength.clamp(0.0, 1.0);
    if strength <= 0.0 {
        return;
    }
    let w = width as usize;
    let h = height as usize;
    if w == 0 || h == 0 || rgb24.len() < w * h * 3 {
        return;
    }
    // Blurred reference (radius grows with strength).
    let mut blurred = rgb24.to_vec();
    apply_blur(&mut blurred, width, height, 1.0 + strength * 4.0);
    // Blend toward the blur where the local edge is weak.
    let edge_scale = 30.0 + (1.0 - strength) * 120.0;
    for i in 0..(w * h) {
        let mut edge = 0.0f32;
        for c in 0..3 {
            edge += (rgb24[i * 3 + c] as f32 - blurred[i * 3 + c] as f32).abs();
        }
        edge /= 3.0;
        let mix = (1.0 - edge / edge_scale).clamp(0.0, 1.0) * strength;
        for c in 0..3 {
            let o = rgb24[i * 3 + c] as f32;
            let b = blurred[i * 3 + c] as f32;
            rgb24[i * 3 + c] = (o + (b - o) * mix).clamp(0.0, 255.0).round() as u8;
        }
    }
}

/// Pixelate / mosaic in place.
/// `block` is the block edge in px (>= 1; 1 = no-op).
pub fn apply_mosaic(rgb24: &mut [u8], width: u32, height: u32, block: u32) {
    let block = block.max(1) as usize;
    if block <= 1 {
        return;
    }
    let w = width as usize;
    let h = height as usize;
    if w == 0 || h == 0 || rgb24.len() < w * h * 3 {
        return;
    }
    let mut y = 0;
    while y < h {
        let y1 = (y + block).min(h);
        let mut x = 0;
        while x < w {
            let x1 = (x + block).min(w);
            // Block average.
            let mut acc = [0u64; 3];
            let mut count = 0u64;
            for by in y..y1 {
                for bx in x..x1 {
                    let base = (by * w + bx) * 3;
                    acc[0] += rgb24[base] as u64;
                    acc[1] += rgb24[base + 1] as u64;
                    acc[2] += rgb24[base + 2] as u64;
                    count += 1;
                }
            }
            let avg = [(acc[0] / count) as u8, (acc[1] / count) as u8, (acc[2] / count) as u8];
            for by in y..y1 {
                for bx in x..x1 {
                    let base = (by * w + bx) * 3;
                    rgb24[base..base + 3].copy_from_slice(&avg);
                }
            }
            x = x1;
        }
        y = y1;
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

/// RGB 0..1 -> HSL (h 0..1 circular, s 0..1, l 0..1).
fn rgb_to_hsl(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    if (max - min).abs() < 1e-6 {
        return (0.0, 0.0, l);
    }
    let d = max - min;
    let s = if l > 0.5 { d / (2.0 - max - min) } else { d / (max + min) };
    let mut h = if (max - r).abs() < 1e-6 {
        (g - b) / d + if g < b { 6.0 } else { 0.0 }
    } else if (max - g).abs() < 1e-6 {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    h /= 6.0;
    (h.fract(), s.clamp(0.0, 1.0), l.clamp(0.0, 1.0))
}

/// HSL -> RGB 0..1.
fn hsl_to_rgb(h: f32, s: f32, l: f32) -> (f32, f32, f32) {
    let h = h.rem_euclid(1.0);
    let s = s.clamp(0.0, 1.0);
    let l = l.clamp(0.0, 1.0);
    if s <= 0.0 {
        return (l, l, l);
    }
    let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let p = 2.0 * l - q;
    let hk = |t: f32| {
        let t = t.rem_euclid(1.0);
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    (hk(h + 1.0 / 3.0), hk(h), hk(h - 1.0 / 3.0))
}

/// Sample a sorted polyline curve given as flat `[x0, y0, x1, y1, ...]`.
/// Out-of-range clamps to the end points; a degenerate curve is identity.
fn sample_curve(flat: &[f64], x: f32) -> f32 {
    if flat.len() < 4 || flat.len() % 2 != 0 {
        return x;
    }
    let x = x.clamp(0.0, 1.0);
    let n = flat.len() / 2;
    let (mut px, mut py) = (flat[0] as f32, flat[1] as f32);
    if x <= px {
        return py.clamp(0.0, 1.0);
    }
    for k in 1..n {
        let (qx, qy) = (flat[k * 2] as f32, flat[k * 2 + 1] as f32);
        if x <= qx {
            let span = (qx - px).max(1e-6);
            let f = ((x - px) / span).clamp(0.0, 1.0);
            return (py + (qy - py) * f).clamp(0.0, 1.0);
        }
        px = qx;
        py = qy;
    }
    py.clamp(0.0, 1.0)
}

/// Apply HSL curves in place.
/// `hue_shift` rotates hue -1..1; `sat_curve`/`lum_curve` are flat polylines
/// (`[]` or degenerate = identity).
pub fn apply_hsl_curves(
    rgb24: &mut [u8],
    hue_shift: f32,
    sat_curve: &[f64],
    lum_curve: &[f64],
) {
    if hue_shift.abs() < 1e-6 && sat_curve.len() < 4 && lum_curve.len() < 4 {
        return;
    }
    for px in rgb24.chunks_exact_mut(3) {
        let (h, s, l) = rgb_to_hsl(px[0] as f32 / 255.0, px[1] as f32 / 255.0, px[2] as f32 / 255.0);
        let (r, g, b) = hsl_to_rgb(h + hue_shift, sample_curve(sat_curve, s), sample_curve(lum_curve, l));
        px[0] = (r.clamp(0.0, 1.0) * 255.0).round() as u8;
        px[1] = (g.clamp(0.0, 1.0) * 255.0).round() as u8;
        px[2] = (b.clamp(0.0, 1.0) * 255.0).round() as u8;
    }
}

/// 3D LUT loaded from an Adobe `.cube` file.
#[derive(Debug, Clone, PartialEq)]
pub struct Lut3D {
    /// Edge length (N for an N×N×N lattice).
    pub size: usize,
    /// R-major lattice: `table[(r * size + g) * size + b]`, values 0..1.
    pub table: Vec<[f32; 3]>,
}

/// Parse an Adobe `.cube` file body.
/// Accepts `LUT_3D_SIZE`, optional `DOMAIN_MIN`/`DOMAIN_MAX`, and N³
/// `r g b` lines in R-major order. Values may be 0..1 or 0..255.
pub fn parse_cube(text: &str) -> Result<Lut3D, String> {
    let mut size: Option<usize> = None;
    let mut domain_min = [0.0f32; 3];
    let mut domain_max = [1.0f32; 3];
    let mut table: Vec<[f32; 3]> = Vec::new();
    for (ln, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let head = parts.next().unwrap_or("");
        match head {
            "TITLE" => {}
            "LUT_3D_SIZE" => {
                let n: usize = parts
                    .next()
                    .ok_or_else(|| format!("line {}: LUT_3D_SIZE needs a number", ln + 1))?
                    .parse()
                    .map_err(|_| format!("line {}: bad LUT_3D_SIZE", ln + 1))?;
                if n < 2 || n > 256 {
                    return Err(format!("line {}: LUT_3D_SIZE {n} out of range 2..256", ln + 1));
                }
                size = Some(n);
            }
            "DOMAIN_MIN" => {
                domain_min = parse_triplet(parts.clone(), ln)?;
            }
            "DOMAIN_MAX" => {
                domain_max = parse_triplet(parts.clone(), ln)?;
            }
            "LUT_1D_SIZE" => {
                return Err("1D LUTs are not supported (fix: export a 3D LUT)".to_owned());
            }
            _ => {
                // Data line: three floats.
                let r: f32 = head
                    .parse()
                    .map_err(|_| format!("line {}: expected `r g b` floats, got {line:?}", ln + 1))?;
                let g: f32 = parts
                    .next()
                    .ok_or_else(|| format!("line {}: expected `r g b` floats", ln + 1))?
                    .parse()
                    .map_err(|_| format!("line {}: bad green channel", ln + 1))?;
                let b: f32 = parts
                    .next()
                    .ok_or_else(|| format!("line {}: expected `r g b` floats", ln + 1))?
                    .parse()
                    .map_err(|_| format!("line {}: bad blue channel", ln + 1))?;
                // Accept 0..255 files by rescaling.
                let scale = if r > 1.0 || g > 1.0 || b > 1.0 { 1.0 / 255.0 } else { 1.0 };
                table.push([r * scale, g * scale, b * scale]);
            }
        }
    }
    let n = size.ok_or_else(|| "missing LUT_3D_SIZE (fix: export a 3D .cube)".to_owned())?;
    if table.len() != n * n * n {
        return Err(format!(
            "expected {} entries for size {n}, got {} (fix: check the file is a complete 3D LUT)",
            n * n * n,
            table.len()
        ));
    }
    // Normalize domain to 0..1.
    for entry in table.iter_mut() {
        for c in 0..3 {
            let span = (domain_max[c] - domain_min[c]).max(1e-6);
            entry[c] = ((entry[c] - domain_min[c]) / span).clamp(0.0, 1.0);
        }
    }
    Ok(Lut3D { size: n, table })
}

fn parse_triplet<'a>(mut parts: impl Iterator<Item = &'a str>, ln: usize) -> Result<[f32; 3], String> {
    let mut out = [0.0f32; 3];
    for c in 0..3 {
        out[c] = parts
            .next()
            .ok_or_else(|| format!("line {}: DOMAIN needs 3 numbers", ln + 1))?
            .parse()
            .map_err(|_| format!("line {}: bad DOMAIN number", ln + 1))?;
    }
    Ok(out)
}

/// Apply a 3D LUT in place (trilinear interpolation, R-major lattice).
pub fn apply_lut(rgb24: &mut [u8], lut: &Lut3D) {
    if lut.size < 2 || lut.table.len() != lut.size * lut.size * lut.size {
        return;
    }
    let n = lut.size;
    let scale = (n - 1) as f32;
    for px in rgb24.chunks_exact_mut(3) {
        let r = px[0] as f32 / 255.0 * scale;
        let g = px[1] as f32 / 255.0 * scale;
        let b = px[2] as f32 / 255.0 * scale;
        let (r0, g0, b0) = (r.floor() as usize, g.floor() as usize, b.floor() as usize);
        let (r1, g1, b1) = ((r0 + 1).min(n - 1), (g0 + 1).min(n - 1), (b0 + 1).min(n - 1));
        let (fr, fg, fb) = (r - r0 as f32, g - g0 as f32, b - b0 as f32);
        let at = |ri: usize, gi: usize, bi: usize| -> [f32; 3] { lut.table[(ri * n + gi) * n + bi] };
        let mut out = [0.0f32; 3];
        for c in 0..3 {
            // Trilinear blend of the 8 corners.
            let c000 = at(r0, g0, b0)[c];
            let c100 = at(r1, g0, b0)[c];
            let c010 = at(r0, g1, b0)[c];
            let c110 = at(r1, g1, b0)[c];
            let c001 = at(r0, g0, b1)[c];
            let c101 = at(r1, g0, b1)[c];
            let c011 = at(r0, g1, b1)[c];
            let c111 = at(r1, g1, b1)[c];
            let c00 = c000 + (c100 - c000) * fr;
            let c10 = c010 + (c110 - c010) * fr;
            let c01 = c001 + (c101 - c001) * fr;
            let c11 = c011 + (c111 - c011) * fr;
            let c0 = c00 + (c10 - c00) * fg;
            let c1 = c01 + (c11 - c01) * fg;
            out[c] = c0 + (c1 - c0) * fb;
        }
        px[0] = (out[0].clamp(0.0, 1.0) * 255.0).round() as u8;
        px[1] = (out[1].clamp(0.0, 1.0) * 255.0).round() as u8;
        px[2] = (out[2].clamp(0.0, 1.0) * 255.0).round() as u8;
    }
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

    #[test]
    fn grade_brightness_shifts_mid_grey() {
        let mut frame = solid(1, 1, [128, 128, 128]);
        let mut p = GradeParams::default();
        p.brightness = 0.2;
        apply_grade(&mut frame, &p);
        assert!(frame[0] > 128, "{frame:?}");
        let mut frame = solid(1, 1, [128, 128, 128]);
        p.brightness = -0.2;
        apply_grade(&mut frame, &p);
        assert!(frame[0] < 128, "{frame:?}");
    }

    #[test]
    fn grade_temperature_warms_and_cools() {
        let mut warm = solid(1, 1, [128, 128, 128]);
        let mut p = GradeParams::default();
        p.temperature = 1.0;
        apply_grade(&mut warm, &p);
        assert!(warm[0] > warm[2], "{warm:?}");
        let mut cool = solid(1, 1, [128, 128, 128]);
        p.temperature = -1.0;
        apply_grade(&mut cool, &p);
        assert!(cool[2] > cool[0], "{cool:?}");
    }

    #[test]
    fn grade_tint_shifts_green() {
        let mut frame = solid(1, 1, [128, 128, 128]);
        let mut p = GradeParams::default();
        p.tint = 1.0;
        apply_grade(&mut frame, &p);
        assert!(frame[1] > 128, "{frame:?}");
    }

    #[test]
    fn sharpen_increases_edge_contrast() {
        // Step edge: sharpening must push the bright side up and dark side down.
        let mut frame = vec![0u8, 0, 0, 0, 0, 0, 255, 255, 255, 255, 255, 255];
        apply_sharpen(&mut frame, 4, 1, 2.0, 1.0);
        assert_eq!(frame.len(), 12);
        assert!(frame[3] < 128, "{frame:?}");
        assert!(frame[6] > 128, "{frame:?}");
        // Zero amount is a no-op.
        let mut flat = solid(2, 2, [100, 100, 100]);
        let before = flat.clone();
        apply_sharpen(&mut flat, 2, 2, 2.0, 0.0);
        assert_eq!(flat, before);
    }

    #[test]
    fn vignette_darkens_corners_not_centre() {
        let mut frame = solid(8, 8, [200, 200, 200]);
        apply_vignette(&mut frame, 8, 8, 1.0, 0.6);
        let centre = frame[(4 * 8 + 4) * 3];
        let corner = frame[0];
        assert!(corner < centre, "corner={corner} centre={centre}");
        assert!(centre >= 195, "centre should stay bright, got {centre}");
    }

    #[test]
    fn denoise_smooths_flat_noise_keeps_edges() {
        // Noisy flat field: single hot pixel in grey.
        let mut frame = solid(5, 5, [128, 128, 128]);
        frame[(2 * 5 + 2) * 3] = 200;
        apply_denoise(&mut frame, 5, 5, 1.0);
        // Hot pixel pulled toward neighbours.
        assert!(frame[(2 * 5 + 2) * 3] < 200, "{frame:?}");
        // Zero strength is a no-op.
        let mut flat = solid(3, 3, [100, 100, 100]);
        let before = flat.clone();
        apply_denoise(&mut flat, 3, 3, 0.0);
        assert_eq!(flat, before);
    }

    #[test]
    fn mosaic_pixelates_to_blocks() {
        // 4x1 gradient: block=2 must average pairs.
        let mut frame = vec![0u8, 0, 0, 100, 100, 100, 200, 200, 200, 255, 255, 255];
        apply_mosaic(&mut frame, 4, 1, 2);
        assert_eq!(&frame[0..3], &[50, 50, 50]);
        assert_eq!(&frame[3..6], &[50, 50, 50]);
        assert_eq!(&frame[6..9], &[227, 227, 227]);
        assert_eq!(&frame[9..12], &[227, 227, 227]);
        // Block 1 is a no-op.
        let mut same = vec![10u8, 20, 30];
        apply_mosaic(&mut same, 1, 1, 1);
        assert_eq!(same, vec![10u8, 20, 30]);
    }

    #[test]
    fn hsl_curves_identity_and_desaturate() {
        let mut frame = solid(1, 1, [200, 30, 30]);
        let before = frame.clone();
        // Empty curves = identity.
        apply_hsl_curves(&mut frame, 0.0, &[], &[]);
        assert_eq!(frame, before);
        // Flat-zero saturation curve greys the pixel.
        let sat_zero = vec![0.0, 0.0, 1.0, 0.0];
        apply_hsl_curves(&mut frame, 0.0, &sat_zero, &[]);
        assert!((frame[0] as i32 - frame[1] as i32).abs() <= 2, "{frame:?}");
        assert!((frame[1] as i32 - frame[2] as i32).abs() <= 2, "{frame:?}");
    }

    #[test]
    fn hsl_round_trip_primary_colours() {
        for rgb in [[255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 255, 255], [0, 0, 0], [128, 128, 128]] {
            let mut frame = vec![rgb[0], rgb[1], rgb[2]];
            apply_hsl_curves(&mut frame, 0.0, &[0.0, 0.0, 1.0, 1.0], &[0.0, 0.0, 1.0, 1.0]);
            for c in 0..3 {
                assert!((frame[c] as i32 - rgb[c] as i32).abs() <= 2, "{rgb:?} -> {frame:?}");
            }
        }
    }

    #[test]
    fn cube_identity_parses_and_applies() {
        let mut text = String::from("TITLE \"id\"\nLUT_3D_SIZE 2\n");
        for v in [0.0f32, 1.0] {
            for g in [0.0f32, 1.0] {
                for b in [0.0f32, 1.0] {
                    text.push_str(&format!("{v} {g} {b}\n"));
                }
            }
        }
        let lut = parse_cube(&text).unwrap();
        assert_eq!(lut.size, 2);
        let mut frame = vec![255u8, 0, 0];
        apply_lut(&mut frame, &lut);
        assert!(frame[0] > 250 && frame[1] < 5 && frame[2] < 5, "{frame:?}");
    }

    #[test]
    fn cube_rejects_bad_files() {
        assert!(parse_cube("TITLE x\n").is_err());
        assert!(parse_cube("LUT_3D_SIZE 2\n0 0\n").is_err());
        assert!(parse_cube("LUT_1D_SIZE 2\n0 0 0\n1 1 1\n").is_err());
    }
}
