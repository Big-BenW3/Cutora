//! Project identity + canvas.

use cutora_time::Fps;
use serde::{Deserialize, Serialize};

/// Canvas shape.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Canvas {
    /// Width px.
    pub width: u32,
    /// Height px.
    pub height: u32,
    /// Ratio label.
    pub ratio: String,
}

impl Default for Canvas {
    fn default() -> Self {
        Self {
            width: 1080,
            height: 1920,
            ratio: "9:16".to_owned(),
        }
    }
}

/// Top-level project.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Project {
    /// Stable id.
    pub id: String,
    /// Schema version, e.g. "1.0.0".
    pub version: String,
    /// Display name.
    pub name: String,
    /// Canvas.
    pub canvas: Canvas,
    /// Fps.
    pub fps: f32,
    /// Total length us.
    pub duration_us: i64,
}

impl Default for Project {
    fn default() -> Self {
        Self {
            id: String::new(),
            version: super::CURRENT_VERSION.to_owned(),
            name: String::new(),
            canvas: Canvas::default(),
            fps: 30.0,
            duration_us: 0,
        }
    }
}

impl Project {
    /// Fps as typed value.
    #[must_use]
    pub fn fps_typed(&self) -> Fps {
        Fps::new(f64::from(self.fps)).unwrap_or(Fps::F30)
    }
}
