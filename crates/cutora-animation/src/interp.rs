//! Interpolation: lerp, color lerp, hold, bezier.

/// Linear interpolate between a and b by frac (0..1).
#[must_use]
pub fn lerp(a: f64, b: f64, frac: f64) -> f64 {
    a + (b - a) * frac.clamp(0.0, 1.0)
}

/// Linear interpolate between two linear-RGBA colours.
#[must_use]
pub fn lerp_color(a: [f32; 4], b: [f32; 4], frac: f64) -> [f32; 4] {
    let f = frac.clamp(0.0, 1.0) as f32;
    [
        a[0] + (b[0] - a[0]) * f,
        a[1] + (b[1] - a[1]) * f,
        a[2] + (b[2] - a[2]) * f,
        a[3] + (b[3] - a[3]) * f,
    ]
}

/// Hold: return start value (discrete).
#[must_use]
pub fn hold<T: Copy>(a: T, _b: T, _frac: f64) -> T {
    a
}

/// Cubic bezier easing for frac with control points (cx1, cy1, cx2, cy2).
/// Solves x(t)=frac via bisection, returns y(t).
#[must_use]
pub fn bezier(frac: f64, cx1: f64, cy1: f64, cx2: f64, cy2: f64) -> f64 {
    let f = frac.clamp(0.0, 1.0);
    let bx = |t: f64| {
        3.0 * (1.0 - t) * (1.0 - t) * t * cx1
            + 3.0 * (1.0 - t) * t * t * cx2
            + t * t * t
    };
    let by = |t: f64| {
        3.0 * (1.0 - t) * (1.0 - t) * t * cy1
            + 3.0 * (1.0 - t) * t * t * cy2
            + t * t * t
    };
    // Bisection on x(t) = f.
    let mut lo = 0.0f64;
    let mut hi = 1.0f64;
    for _ in 0..16 {
        let mid = (lo + hi) / 2.0;
        if bx(mid) < f {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let t = (lo + hi) / 2.0;
    by(t)
}
