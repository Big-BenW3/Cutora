//! Keyframes: saved changes over clip-local time.

use serde::{Deserialize, Serialize};

/// One animated property on a clip.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Keyframe {
    /// Property path, e.g. "transform.x" or "volume".
    pub property: String,
    /// Empty = segment prop, else constant material id.
    #[serde(default)]
    pub material_id: String,
    /// Points in time order.
    #[serde(default)]
    pub points: Vec<KeyframePoint>,
}

impl Default for Keyframe {
    fn default() -> Self {
        Self {
            property: String::new(),
            material_id: String::new(),
            points: Vec::new(),
        }
    }
}

/// One point: us FROM SEGMENT START + values.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KeyframePoint {
    /// Offset from segment start, us.
    pub at_us: i64,
    /// Scalar 1-elem, colour/point vector otherwise.
    pub values: Vec<f64>,
    /// Curve: "line" | "bezier" | "hold".
    pub curve: String,
}

impl Default for KeyframePoint {
    fn default() -> Self {
        Self {
            at_us: 0,
            values: Vec::new(),
            curve: "line".to_owned(),
        }
    }
}
