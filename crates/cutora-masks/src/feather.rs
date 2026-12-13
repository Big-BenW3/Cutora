//! Mask feather blur separable (single-channel alpha 0..255).

/// Gaussian blur over a single-channel alpha plane (CPU reference).
/// `radius == 0` returns a copy. Edges clamp (no dark halo).
#[must_use]
pub fn blur_alpha(src: &[u8], width: u32, height: u32, radius: u32) -> Vec<u8> {
    if radius == 0 {
        return src.to_vec();
    }
    let w = width as usize;
    let h = height as usize;
    if src.len() < w * h || w == 0 || h == 0 {
        return src.to_vec();
    }
    // Two-pass separable gauss via repeated box approximation is overkill
    // here; one H + one V gaussian pass is enough for a feather rolloff.
    let mut tmp = vec![0u8; w * h];
    let mut out = vec![0u8; w * h];
    let r = radius as isize;
    for y in 0..h {
        for x in 0..w {
            let mut acc = 0.0f32;
            let mut wsum = 0.0f32;
            for i in -r..=r {
                let sx = (x as isize + i).clamp(0, w as isize - 1) as usize;
                let a = src[y * w + sx] as f32;
                let wi = gauss(i as f32, r as f32);
                acc += a * wi;
                wsum += wi;
            }
            tmp[y * w + x] = (acc / wsum.max(1e-6)).clamp(0.0, 255.0) as u8;
        }
    }
    for y in 0..h {
        for x in 0..w {
            let mut acc = 0.0f32;
            let mut wsum = 0.0f32;
            for i in -r..=r {
                let sy = (y as isize + i).clamp(0, h as isize - 1) as usize;
                let a = tmp[sy * w + x] as f32;
                let wi = gauss(i as f32, r as f32);
                acc += a * wi;
                wsum += wi;
            }
            out[y * w + x] = (acc / wsum.max(1e-6)).clamp(0.0, 255.0) as u8;
        }
    }
    out
}

fn gauss(x: f32, sigma: f32) -> f32 {
    (-0.5 * (x * x) / (sigma.max(0.5) * sigma.max(0.5))).exp()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feather_affects_only_edge() {
        // Opaque centre with a transparent border: blur pulls the edge down
        // but leaves the deep interior at 255.
        let mut src = vec![255u8; 7 * 7];
        for x in 0..7 {
            src[x] = 0;
            src[6 * 7 + x] = 0;
        }
        for y in 0..7 {
            src[y * 7] = 0;
            src[y * 7 + 6] = 0;
        }
        let out = blur_alpha(&src, 7, 7, 1);
        assert_eq!(out[3 * 7 + 3], 255);
        assert!(out[1 * 7 + 1] < 255, "{:?}", &out[0..21]);
    }

    #[test]
    fn zero_radius_is_copy() {
        let src = vec![1u8, 2, 3, 4];
        assert_eq!(blur_alpha(&src, 2, 2, 0), src);
    }
}
