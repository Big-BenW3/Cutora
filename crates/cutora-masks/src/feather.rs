//! Mask feather blur separable (SDF -> blurred alpha).

/// Vertical/horizontal blur pass over an alpha channel (CPU reference impl).
pub fn blur_alpha(src: &[u8], width: u32, height: u32, radius: u32, horizontal: bool) -> Vec<u8> {
    if radius == 0 {
        return src.to_vec();
    }
    let mut out = vec![0u8; src.len()];
    let w = width as isize;
    let h = height as isize;
    for y in 0..h {
        for x in 0..w {
            let mut acc: f32 = 0.0;
            let mut wsum: f32 = 0.0;
            for i in -(radius as isize)..=(radius as isize) {
                let (sx, sy) = if horizontal { (x + i, y) } else { (x, y + i) };
                if sx >= 0 && sx < w && sy >= 0 && sy < h {
                    let idx = if horizontal { (sy * w + sx) as usize } else { (sy * w + sx) as usize };
                    let a = src[idx * 4 + 3] as f32;
                    let wi = gauss(i as f32, radius as f32);
                    acc += a * wi;
                    wsum += wi;
                }
            }
            let base = (y * w + x) as usize * 4;
            out[base] = src[base];
            out[base + 1] = src[base + 1];
            out[base + 2] = src[base + 2];
            out[base + 3] = (acc / wsum.max(1e-6)).clamp(0.0, 255.0) as u8;
        }
    }
    out
}

fn gauss(x: f32, sigma: f32) -> f32 {
    (-0.5 * (x * x) / (sigma * sigma)).exp()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feather_affects_only_edge() {
        let src = vec![255u8; 4 * 3 * 3];
        let out = blur_alpha(&src, 3, 3, 1, true);
        // Interior pixels remain opaque.
        assert_eq!(out[4 * 4 + 3], 255);
    }
}
