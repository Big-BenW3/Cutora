//! Store-room entries.

use serde::{Deserialize, Serialize};

/// Asset kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum MaterialKind {
    /// Video file.
    #[default]
    Video,
    /// Audio file.
    Audio,
    /// Image file.
    Image,
    /// Text / caption.
    Text,
    /// Sticker / shape.
    Sticker,
}

/// One pooled asset.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Material {
    /// Stable id referenced by segments.
    pub id: String,
    /// Kind.
    pub kind: MaterialKind,
    /// Relative path under assets/ (never absolute).
    pub path: String,
    /// Duration us (0 when unknown).
    pub duration_us: i64,
    /// Display name.
    pub name: String,
}

impl Default for Material {
    fn default() -> Self {
        Self {
            id: String::new(),
            kind: MaterialKind::Video,
            path: String::new(),
            duration_us: 0,
            name: String::new(),
        }
    }
}
