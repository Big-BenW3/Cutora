//! Tracks + segments. One shape for all lanes.

use cutora_time::MediaTime;
use serde::{Deserialize, Serialize};

use super::ids::{SegmentId, TrackId};
use super::keyframe::Keyframe;

/// Lane kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TrackType {
    /// Magnetic main video lane.
    #[default]
    VideoMain,
    /// Picture-in-picture.
    VideoOverlay,
    /// Manual titles.
    TextManual,
    /// Auto captions.
    TextAuto,
    /// Sound lane.
    Audio,
    /// Stickers.
    Sticker,
    /// Shared effect lane.
    Effect,
}

/// Half-open range on timeline / in source, us.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct TimeRange {
    /// Start us.
    pub start: i64,
    /// Duration us.
    pub duration: i64,
}

impl TimeRange {
    /// End = start + duration.
    #[must_use]
    pub fn end(self) -> i64 {
        self.start.saturating_add(self.duration)
    }

    /// True when ranges share any us.
    #[must_use]
    pub fn overlaps(self, other: Self) -> bool {
        self.start < other.end() && other.start < self.end()
    }

    /// Quantise both edges to frames.
    #[must_use]
    pub fn quantised(self, fps: cutora_time::Fps) -> Self {
        let s = MediaTime(self.start).round_to_frame(fps).0;
        let e = MediaTime(self.end()).round_to_frame(fps).0;
        Self {
            start: s,
            duration: (e - s).max(0),
        }
    }
}

/// One clip on a lane.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Segment {
    /// Clip id.
    pub id: SegmentId,
    /// Primary material.
    pub material_id: String,
    /// Flat companion ids (effects, fades, masks...).
    #[serde(default)]
    pub extra_refs: Vec<String>,
    /// Placement on timeline.
    pub target: TimeRange,
    /// Window inside source (None for text/sticker).
    pub source: Option<TimeRange>,
    /// Volume linear gain.
    pub volume: f32,
    /// Per-clip video mute.
    pub visible: bool,
    /// Draw order (explicit, track order wins).
    pub render_index: i64,
    /// Keyframes for this clip.
    #[serde(default)]
    pub keyframes: Vec<Keyframe>,
    /// Group id or empty.
    #[serde(default)]
    pub group_id: String,
}

impl Default for Segment {
    fn default() -> Self {
        Self {
            id: SegmentId::new(),
            material_id: String::new(),
            extra_refs: Vec::new(),
            target: TimeRange::default(),
            source: None,
            volume: 1.0,
            visible: true,
            render_index: 0,
            keyframes: Vec::new(),
            group_id: String::new(),
        }
    }
}

/// One lane.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Track {
    /// Lane id.
    pub id: TrackId,
    /// Lane kind.
    pub track_type: TrackType,
    /// Display name.
    pub name: String,
    /// Muted / hidden / locked.
    pub muted: bool,
    /// Hidden video.
    pub hidden: bool,
    /// Locked against edits.
    pub locked: bool,
    /// Clips in time order.
    #[serde(default)]
    pub segments: Vec<Segment>,
}

impl Default for Track {
    fn default() -> Self {
        Self {
            id: TrackId::new(),
            track_type: TrackType::VideoMain,
            name: String::new(),
            muted: false,
            hidden: false,
            locked: false,
            segments: Vec::new(),
        }
    }
}

/// One timeline tab.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Scene {
    /// Scene id.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Main flag.
    pub is_main: bool,
    /// Lanes in draw order.
    #[serde(default)]
    pub tracks: Vec<Track>,
}

impl Default for Scene {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            is_main: false,
            tracks: Vec::new(),
        }
    }
}
