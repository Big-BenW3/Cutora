//! Headless integration tests for cutora-animation: registry + resolve at time.

use cutora_animation::{default_property_paths, resolve_property, AnimationRegistry, ResolvedValue};
use cutora_model::keyframe::KeyframePoint;
use cutora_params::{ChannelEasingMode, ChannelValueKind};
use cutora_time::MediaTime;

#[test]
fn with_defaults_registers_all_v1_properties() {
    let registry = AnimationRegistry::with_defaults();
    assert_eq!(default_property_paths().len(), 8);
    // Fallback defaults match the compositor contract (identity transform).
    let x = registry.get("transform.x").unwrap();
    assert!(matches!(x.default, ResolvedValue::Number(n) if n == 0.0));
    let alpha = registry.get("alpha").unwrap();
    assert!(matches!(alpha.default, ResolvedValue::Number(n) if n == 1.0));
    let volume = registry.get("volume").unwrap();
    assert!(matches!(volume.default, ResolvedValue::Number(n) if n == 1.0));
    // Empty keyframes resolve to the registered default.
    let v = resolve_property(&registry, "alpha", &[], MediaTime(0));
    assert!(matches!(v, ResolvedValue::Number(n) if n == 1.0));
}

#[test]
fn registry_add_and_get() {
    let mut registry = AnimationRegistry::new();
    registry.add("volume", ChannelValueKind::Scalar, ResolvedValue::Number(1.0), ChannelEasingMode::Independent);
    let prop = registry.get("volume").unwrap();
    assert_eq!(prop.path, "volume");
    assert!(matches!(prop.value_kind, ChannelValueKind::Scalar));
    assert!(matches!(prop.default, ResolvedValue::Number(1.0)));
    assert!(registry.get("nonexistent").is_none());
}

#[test]
fn resolve_lerp_midpoint() {
    let mut registry = AnimationRegistry::new();
    registry.add("transform.x", ChannelValueKind::Scalar, ResolvedValue::Number(0.0), ChannelEasingMode::Independent);
    let kfs = vec![
        KeyframePoint { at_us: 0, values: vec![0.0], curve: "line".to_owned() },
        KeyframePoint { at_us: 1_000_000, values: vec![1.0], curve: "line".to_owned() },
    ];
    let v = resolve_property(&registry, "transform.x", &kfs, MediaTime(500_000));
    assert!(matches!(v, ResolvedValue::Number(n) if (n - 0.5).abs() < 0.001));
}

#[test]
fn resolve_clamp_to_endpoints() {
    let mut registry = AnimationRegistry::new();
    registry.add("volume", ChannelValueKind::Scalar, ResolvedValue::Number(1.0), ChannelEasingMode::Independent);
    let kfs = vec![KeyframePoint { at_us: 0, values: vec![0.5], curve: "line".to_owned() }];
    // Before first keyframe -> start value.
    assert!(matches!(resolve_property(&registry, "volume", &kfs, MediaTime(0)),
        ResolvedValue::Number(n) if (n - 0.5).abs() < 0.001));
    // After last keyframe -> last value (static fallback).
    assert!(matches!(resolve_property(&registry, "volume", &kfs, MediaTime(5_000_000)),
        ResolvedValue::Number(n) if (n - 0.5).abs() < 0.001));
}

#[test]
fn resolve_hold_curve() {
    let mut registry = AnimationRegistry::new();
    registry.add("opacity", ChannelValueKind::Scalar, ResolvedValue::Number(1.0), ChannelEasingMode::Independent);
    let kfs = vec![
        KeyframePoint { at_us: 0, values: vec![1.0], curve: "hold".to_owned() },
        KeyframePoint { at_us: 1_000_000, values: vec![0.0], curve: "hold".to_owned() },
    ];
    // Hold: at midpoint, still 1.0 (start value held).
    assert!(matches!(resolve_property(&registry, "opacity", &kfs, MediaTime(500_000)),
        ResolvedValue::Number(n) if (n - 1.0).abs() < 0.001));
}

#[test]
fn resolve_unknown_path_returns_zero() {
    let registry = AnimationRegistry::new();
    let kfs = vec![KeyframePoint { at_us: 0, values: vec![9.0], curve: "line".to_owned() }];
    let v = resolve_property(&registry, "nonexistent.prop", &kfs, MediaTime(0));
    assert!(matches!(v, ResolvedValue::Number(n) if n == 0.0));
}

#[test]
fn resolve_empty_keyframes_returns_default() {
    let mut registry = AnimationRegistry::new();
    registry.add("volume", ChannelValueKind::Scalar, ResolvedValue::Number(0.75), ChannelEasingMode::Independent);
    let v = resolve_property(&registry, "volume", &[], MediaTime(100_000));
    assert!(matches!(v, ResolvedValue::Number(n) if (n - 0.75).abs() < 0.001));
}

#[test]
fn resolve_color_at_time() {
    let mut registry = AnimationRegistry::new();
    registry.add("color", ChannelValueKind::Scalar, ResolvedValue::Color([1.0, 1.0, 1.0, 1.0]), ChannelEasingMode::Shared);
    let kfs = vec![
        KeyframePoint { at_us: 0, values: vec![1.0, 0.0, 0.0, 1.0], curve: "line".to_owned() },
        KeyframePoint { at_us: 1_000_000, values: vec![0.0, 0.0, 1.0, 1.0], curve: "line".to_owned() },
    ];
    let v = resolve_property(&registry, "color", &kfs, MediaTime(500_000));
    assert!(matches!(v, ResolvedValue::Color(c) if (c[0] - 0.5).abs() < 0.001 && (c[2] - 0.5).abs() < 0.001));
}
