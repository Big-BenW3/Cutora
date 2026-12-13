//! Animation property registry.

use crate::{PropertyPath, ResolvedValue};
use cutora_params::{ChannelEasingMode, ChannelValueKind};

/// Registry of animatable property paths (classic `ANIMATION_PROPERTY_PATHS`).
#[derive(Debug, Clone, Default)]
pub struct AnimationRegistry {
    paths: std::collections::HashMap<String, PropertyPath>,
}

impl AnimationRegistry {
    pub fn new() -> Self {
        Self { paths: std::collections::HashMap::new() }
    }

    /// Register a property path with its default.
    pub fn add(
        &mut self,
        path: &str,
        value_kind: ChannelValueKind,
        default: ResolvedValue,
        easing: ChannelEasingMode,
    ) {
        self.paths.insert(
            path.to_owned(),
            PropertyPath { path: path.to_owned(), value_kind, default, easing },
        );
    }

    /// Look up a property path.
    #[must_use]
    pub fn get(&self, path: &str) -> Option<&PropertyPath> {
        self.paths.get(path)
    }

    /// Registry pre-loaded with [`default_property_paths`] (all V1 keyframable
    /// properties with their fallback defaults).
    #[must_use]
    pub fn with_defaults() -> Self {
        let mut reg = Self::new();
        for p in default_property_paths() {
            reg.paths.insert(p.path.clone(), p);
        }
        reg
    }
}

/// Default property paths ported from classic `ANIMATION_PROPERTY_PATHS`.
pub fn default_property_paths() -> Vec<PropertyPath> {
    vec![
        PropertyPath {
            path: "transform.x".into(),
            value_kind: ChannelValueKind::Scalar,
            default: ResolvedValue::Number(0.0),
            easing: ChannelEasingMode::Independent,
        },
        PropertyPath {
            path: "transform.y".into(),
            value_kind: ChannelValueKind::Scalar,
            default: ResolvedValue::Number(0.0),
            easing: ChannelEasingMode::Independent,
        },
        PropertyPath {
            path: "scale.x".into(),
            value_kind: ChannelValueKind::Scalar,
            default: ResolvedValue::Number(1.0),
            easing: ChannelEasingMode::Independent,
        },
        PropertyPath {
            path: "scale.y".into(),
            value_kind: ChannelValueKind::Scalar,
            default: ResolvedValue::Number(1.0),
            easing: ChannelEasingMode::Independent,
        },
        PropertyPath {
            path: "rotation".into(),
            value_kind: ChannelValueKind::Scalar,
            default: ResolvedValue::Number(0.0),
            easing: ChannelEasingMode::Independent,
        },
        PropertyPath {
            path: "alpha".into(),
            value_kind: ChannelValueKind::Scalar,
            default: ResolvedValue::Number(1.0),
            easing: ChannelEasingMode::Independent,
        },
        PropertyPath {
            path: "volume".into(),
            value_kind: ChannelValueKind::Scalar,
            default: ResolvedValue::Number(1.0),
            easing: ChannelEasingMode::Independent,
        },
        PropertyPath {
            path: "color".into(),
            value_kind: ChannelValueKind::Scalar,
            default: ResolvedValue::Color([1.0, 1.0, 1.0, 1.0]),
            easing: ChannelEasingMode::Shared,
        },
    ]
}

