//! Pure timeline types. Zero I/O, GPU, FFmpeg. Millisecond tests.

pub mod ids;
pub mod keyframe;
pub mod material;
pub mod project;
pub mod scene;

pub use ids::{SegmentId, TrackId};
pub use keyframe::{Keyframe, KeyframePoint};
pub use material::{Material, MaterialKind};
pub use project::{Canvas, Project};
pub use scene::{CamAngle, EffectInstance, MaskInstance, MultiCamGroup, Scene, Segment, SwitchPoint, TextContent, TimeRange, Track, TrackType, Transform2D, TransitionKind, TransitionSpec};

use serde::{Deserialize, Serialize};

/// Schema version gate. Bump only on breaking change.
pub const CURRENT_VERSION: &str = "1.0.0";

/// Whole job in memory. Persist splits it into 4 JSON files.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProjectBundle {
    /// Project identity + canvas.
    pub project: Project,
    /// Timelines (first is main).
    #[serde(default)]
    pub scenes: Vec<crate::scene::Scene>,
    /// Store-room assets.
    #[serde(default)]
    pub materials: Vec<Material>,
}

impl Default for ProjectBundle {
    fn default() -> Self {
        Self {
            project: Project::default(),
            scenes: Vec::new(),
            materials: Vec::new(),
        }
    }
}
