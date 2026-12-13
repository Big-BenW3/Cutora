//! Animation registry + resolve + interpolation (port of classic
//! `docs/keyframes.md` + `lib/params`).
//!
//! Add a property = 1 params entry + channel layout + resolve call + test.

mod registry;
mod resolve;
mod interp;

pub use registry::{AnimationRegistry, default_property_paths};
pub use resolve::{resolve_number_at_time, resolve_color_at_time, resolve_value_at_time};
pub use interp::{lerp, lerp_color, hold, bezier};
use crate::resolve::values_to_color;

use cutora_time::MediaTime;
use cutora_model::keyframe::KeyframePoint;
use serde::{Deserialize, Serialize};

/// Resolved animated value at a time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ResolvedValue {
    Number(f64),
    Color([f32; 4]), // linear RGBA
    Discrete(String),
}

/// Look up how to get/set a property path.
#[derive(Debug, Clone)]
pub struct PropertyPath {
    pub path: String,
    pub value_kind: cutora_params::ChannelValueKind,
    pub default: ResolvedValue,
    pub easing: cutora_params::ChannelEasingMode,
}

/// Resolve all keyframes for a property at `t` (clip-local us).
#[must_use]
pub fn resolve_property(
    registry: &AnimationRegistry,
    path: &str,
    keyframes: &[KeyframePoint],
    t: MediaTime,
) -> ResolvedValue {
    let Some(prop) = registry.get(path) else {
        return prop_default_fallback(path);
    };
    let points = keyframes;
    if points.is_empty() {
        return prop.default.clone();
    }
    // Clamp t to [first, last] range; out-of-range falls back to static (classic).
    if t.as_micros() <= points[0].at_us {
        return point_to_value(&points[0], &prop.default);
    }
    if let Some(last) = points.last() {
        if t.as_micros() >= last.at_us {
            return point_to_value(last, &prop.default);
        }
    }
    // Find surrounding segment.
    for i in 0..points.len().saturating_sub(1) {
        let a = &points[i];
        let b = &points[i + 1];
        if t.as_micros() >= a.at_us && t.as_micros() < b.at_us {
            let span = (b.at_us - a.at_us).max(1) as f64;
            let frac = ((t.as_micros() - a.at_us) as f64) / span;
            let frac = match a.curve.as_str() {
                "hold" => 0.0,
                _ => frac.clamp(0.0, 1.0),
            };
            return interpolate_points(a, b, frac, &prop.default);
        }
    }
    prop.default.clone()
}

fn prop_default_fallback(_path: &str) -> ResolvedValue {
    // Unknown path -> static default (never crash the render).
    ResolvedValue::Number(0.0)
}

fn point_to_value(point: &KeyframePoint, default: &ResolvedValue) -> ResolvedValue {
    match default {
        ResolvedValue::Number(d) => ResolvedValue::Number(point.values.first().copied().unwrap_or(*d)),
        ResolvedValue::Color(d) => {
            ResolvedValue::Color(values_to_color(&point.values, *d))
        }
        ResolvedValue::Discrete(d) => ResolvedValue::Discrete(d.clone()),
    }
}

fn interpolate_points(
    a: &KeyframePoint,
    b: &KeyframePoint,
    frac: f64,
    default: &ResolvedValue,
) -> ResolvedValue {
    match default {
        ResolvedValue::Number(d) => {
            let va = a.values.first().copied().unwrap_or(*d);
            let vb = b.values.first().copied().unwrap_or(*d);
            ResolvedValue::Number(lerp(va, vb, frac))
        }
        ResolvedValue::Color(d) => {
            let va = values_to_color(&a.values, *d);
            let vb = values_to_color(&b.values, *d);
            ResolvedValue::Color(crate::interp::lerp_color(va, vb, frac))
        }
        ResolvedValue::Discrete(d) => {
            // Hold: use start value until the next keyframe.
            ResolvedValue::Discrete(d.clone())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cutora_model::keyframe::KeyframePoint;

    fn reg() -> AnimationRegistry {
        AnimationRegistry::new()
    }

    #[test]
    fn number_lerp_midpoint() {
        let mut registry = reg();
        registry.add("transform.x", cutora_params::ChannelValueKind::Scalar, ResolvedValue::Number(0.0), cutora_params::ChannelEasingMode::Independent);
        let kfs = vec![
            KeyframePoint { at_us: 0, values: vec![0.0], curve: "line".into() },
            KeyframePoint { at_us: 1_000_000, values: vec![1.0], curve: "line".into() },
        ];
        let v = resolve_property(&registry, "transform.x", &kfs, MediaTime(500_000));
        assert!(matches!(v, ResolvedValue::Number(n) if (n - 0.5).abs() < 0.001));
    }

    #[test]
    fn out_of_range_falls_back_to_static() {
        let mut registry = reg();
        registry.add("volume", cutora_params::ChannelValueKind::Scalar, ResolvedValue::Number(1.0), cutora_params::ChannelEasingMode::Independent);
        let kfs = vec![KeyframePoint { at_us: 0, values: vec![0.5], curve: "line".into() }];
        let v = resolve_property(&registry, "volume", &kfs, MediaTime(5_000_000));
        assert!(matches!(v, ResolvedValue::Number(n) if (n - 0.5).abs() < 0.001));
    }

    #[test]
    fn unknown_path_returns_default() {
        let registry = reg();
        let kfs = vec![KeyframePoint { at_us: 0, values: vec![9.0], curve: "line".into() }];
        let v = resolve_property(&registry, "nonexistent.prop", &kfs, MediaTime(0));
        assert!(matches!(v, ResolvedValue::Number(n) if n == 0.0));
    }
}
