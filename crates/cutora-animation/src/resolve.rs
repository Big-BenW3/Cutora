//! Resolve functions per value kind.

use crate::ResolvedValue;
use cutora_model::keyframe::KeyframePoint;
use cutora_time::MediaTime;

/// Resolve a scalar number at time t (clip-local us).
#[must_use]
pub fn resolve_number_at_time(
    keyframes: &[KeyframePoint],
    t: MediaTime,
    default: f64,
) -> f64 {
    if keyframes.is_empty() {
        return default;
    }
    if t.as_micros() <= keyframes[0].at_us {
        return keyframes[0].values.first().copied().unwrap_or(default);
    }
    if let Some(last) = keyframes.last() {
        if t.as_micros() >= last.at_us {
            return last.values.first().copied().unwrap_or(default);
        }
    }
    for i in 0..keyframes.len().saturating_sub(1) {
        let a = &keyframes[i];
        let b = &keyframes[i + 1];
        if t.as_micros() >= a.at_us && t.as_micros() < b.at_us {
            let span = (b.at_us - a.at_us).max(1) as f64;
            let frac = ((t.as_micros() - a.at_us) as f64) / span;
            let frac = if a.curve == "hold" { 0.0 } else { frac.clamp(0.0, 1.0) };
            let va = a.values.first().copied().unwrap_or(default);
            let vb = b.values.first().copied().unwrap_or(default);
            return crate::interp::lerp(va, vb, frac);
        }
    }
    default
}

/// Resolve a color at time t (clip-local us).
#[must_use]
pub fn resolve_color_at_time(
    keyframes: &[KeyframePoint],
    t: MediaTime,
    default: [f32; 4],
) -> [f32; 4] {
    if keyframes.is_empty() {
        return default;
    }
    if t.as_micros() <= keyframes[0].at_us {
        return values_to_color(&keyframes[0].values, default);
    }
    if let Some(last) = keyframes.last() {
        if t.as_micros() >= last.at_us {
            return values_to_color(&last.values, default);
        }
    }
    for i in 0..keyframes.len().saturating_sub(1) {
        let a = &keyframes[i];
        let b = &keyframes[i + 1];
        if t.as_micros() >= a.at_us && t.as_micros() < b.at_us {
            let span = (b.at_us - a.at_us).max(1) as f64;
            let frac = ((t.as_micros() - a.at_us) as f64) / span;
            let frac = if a.curve == "hold" { 0.0 } else { frac.clamp(0.0, 1.0) };
            let ca = values_to_color(&a.values, default);
            let cb = values_to_color(&b.values, default);
            return crate::interp::lerp_color(ca, cb, frac);
        }
    }
    default
}

/// Generic resolve returning ResolvedValue.
#[must_use]
pub fn resolve_value_at_time(
    keyframes: &[KeyframePoint],
    t: MediaTime,
    default: ResolvedValue,
) -> ResolvedValue {
    match default {
        ResolvedValue::Number(d) => ResolvedValue::Number(resolve_number_at_time(keyframes, t, d)),
        ResolvedValue::Color(d) => ResolvedValue::Color(resolve_color_at_time(keyframes, t, d)),
        ResolvedValue::Discrete(d) => {
            if keyframes.is_empty() {
                return ResolvedValue::Discrete(d);
            }
            // Discrete hold: last point at or before t.
            let mut chosen = &keyframes[0];
            for k in keyframes {
                if k.at_us <= t.as_micros() {
                    chosen = k;
                } else {
                    break;
                }
            }
            ResolvedValue::Discrete(format!("discrete-{}", chosen.values.len()))
        }
    }
}

pub fn values_to_color(values: &[f64], default: [f32; 4]) -> [f32; 4] {
    if values.len() >= 4 {
        [values[0] as f32, values[1] as f32, values[2] as f32, values[3] as f32]
    } else if values.len() >= 3 {
        [values[0] as f32, values[1] as f32, values[2] as f32, default[3]]
    } else {
        default
    }
}
