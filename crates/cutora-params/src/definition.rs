//! Parameter definition types.

use serde::{Deserialize, Serialize};

/// A single parameter value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ParamValue {
    Number(f64),
    Boolean(bool),
    String(String),
    Colour([f32; 4]), // linear RGBA
}

/// Collection of param key -> value.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ParamValues(pub Vec<(String, ParamValue)>);

impl ParamValues {
    /// Get a param by key.
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&ParamValue> {
        self.0.iter().find(|(k, _)| k == key).map(|(_, v)| v)
    }
}

/// Kind of a channel value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChannelValueKind {
    Scalar,
    Discrete,
}

/// Easing mode across channels of a composite.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChannelEasingMode {
    Independent,
    Shared,
}

/// A single channel's layout (leaf of a composite).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LeafChannelLayout {
    pub kind: ChannelValueKind,
    pub component: String,
    pub easing_mode: ChannelEasingMode,
    pub decompose: bool,
    pub compose: bool,
}

/// A composite channel layout (e.g. colour = r/g/b/a shared).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CompositeChannelLayout {
    pub components: Vec<String>,
    pub easing_mode: ChannelEasingMode,
    pub decompose: bool,
    pub compose: bool,
}

/// A channel layout, either leaf or composite.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ChannelLayout {
    Leaf(LeafChannelLayout),
    Composite(CompositeChannelLayout),
}

/// One parameter definition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum ParamDefinition {
    Number {
        key: String,
        min: Option<f64>,
        max: Option<f64>,
        step: Option<f64>,
        display_multiplier: Option<f64>,
        unit: Option<String>,
        short_label: Option<String>,
        keyframable: bool,
        dependencies: Option<Vec<String>>,
    },
    Boolean { key: String },
    Text { key: String },
    Color { key: String },
    Select { key: String, options: Vec<String> },
    Font { key: String },
}

impl ParamDefinition {
    /// Channel layout for this definition.
    #[must_use]
    pub fn channel_layout(&self) -> ChannelLayout {
        match self {
            ParamDefinition::Number { .. } => number_channel_layout(),
            ParamDefinition::Boolean { .. } => boolean_channel_layout(),
            ParamDefinition::Text { .. } => string_channel_layout(),
            ParamDefinition::Color { .. } => color_channel_layout(),
            ParamDefinition::Select { .. } => string_channel_layout(),
            ParamDefinition::Font { .. } => string_channel_layout(),
        }
    }
}

/// Standard channel layouts.
#[must_use]
pub fn number_channel_layout() -> ChannelLayout {
    ChannelLayout::Leaf(LeafChannelLayout {
        kind: ChannelValueKind::Scalar,
        component: "value".to_owned(),
        easing_mode: ChannelEasingMode::Independent,
        decompose: false,
        compose: false,
    })
}

#[must_use]
pub fn boolean_channel_layout() -> ChannelLayout {
    ChannelLayout::Leaf(LeafChannelLayout {
        kind: ChannelValueKind::Discrete,
        component: "value".to_owned(),
        easing_mode: ChannelEasingMode::Independent,
        decompose: false,
        compose: false,
    })
}

#[must_use]
pub fn string_channel_layout() -> ChannelLayout {
    ChannelLayout::Leaf(LeafChannelLayout {
        kind: ChannelValueKind::Discrete,
        component: "value".to_owned(),
        easing_mode: ChannelEasingMode::Independent,
        decompose: false,
        compose: false,
    })
}

/// Colour = composite r/g/b/a shared easing.
#[must_use]
pub fn color_channel_layout() -> ChannelLayout {
    ChannelLayout::Composite(CompositeChannelLayout {
        components: vec!["r".to_owned(), "g".to_owned(), "b".to_owned(), "a".to_owned()],
        easing_mode: ChannelEasingMode::Shared,
        decompose: false,
        compose: false,
    })
}
