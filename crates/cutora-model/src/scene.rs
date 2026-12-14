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
    /// Multi-camera program lane (angle segments resolve via a group).
    MultiCam,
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

/// 2D clip transform in NDC space (centre-origin, +y up).
/// Stored per-segment; animated via keyframes on `transform.x`, etc.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Transform2D {
    /// NDC x (-1 left .. 1 right).
    pub x: f32,
    /// NDC y (-1 bottom .. 1 top).
    pub y: f32,
    /// Scale factors.
    pub scale_x: f32,
    /// Scale Y.
    pub scale_y: f32,
    /// Rotation degrees clockwise.
    pub rotation_deg: f32,
    /// Mirror flags.
    pub flip_h: bool,
    /// Mirror vertical.
    pub flip_v: bool,
    /// Opacity 0..1.
    pub alpha: f32,
}

impl Default for Transform2D {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            scale_x: 1.0,
            scale_y: 1.0,
            rotation_deg: 0.0,
            flip_h: false,
            flip_v: false,
            alpha: 1.0,
        }
    }
}

fn default_speed() -> f32 {
    1.0
}

/// One effect instance on a clip (V1: chroma-key, background, grade, blur,
/// bloom, sharpen, denoise, vignette, mosaic, hsl-curves, lut).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EffectInstance {
    /// Effect id, e.g. `chroma-key`, `background-blur`, `grade`, `gaussian-blur`, `bloom`.
    #[serde(default)]
    pub effect_id: String,
    /// Numeric params (validated against the definition at dispatch time).
    #[serde(default)]
    pub params: std::collections::HashMap<String, f64>,
    /// Curve params as flat `[x0, y0, x1, y1, ...]` polylines keyed by
    /// channel (`sat`, `lum` for `hsl-curves`). Validated at dispatch.
    #[serde(default)]
    pub curves: std::collections::HashMap<String, Vec<f64>>,
    /// LUT file name under `assets/luts/` for the `lut` effect (empty = none).
    /// Only the final file name is used, so `../../etc/x.cube` can never escape.
    #[serde(default)]
    pub lut: String,
    /// Disabled effects stay stored but are skipped at render.
    #[serde(default = "default_enabled")]
    pub enabled: bool,
}

fn default_enabled() -> bool {
    true
}

impl Default for EffectInstance {
    fn default() -> Self {
        Self {
            effect_id: String::new(),
            params: std::collections::HashMap::new(),
            curves: std::collections::HashMap::new(),
            lut: String::new(),
            enabled: true,
        }
    }
}

/// One mask instance on a clip (shape + feather + invert).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MaskInstance {
    /// Shape name: `circle` | `rect` | `linear` | `mirror` | `heart` | `star`.
    #[serde(default = "default_mask_shape")]
    pub shape: String,
    /// Normalised centre (0..1).
    pub center_x: f32,
    /// Normalised centre Y.
    pub center_y: f32,
    /// Normalised size (0..1+).
    pub width: f32,
    /// Normalised height.
    pub height: f32,
    /// Rotation degrees.
    pub rotation: f32,
    /// Corner radius 0..1 (rect only).
    pub round_corner: f32,
    /// Feather 0..1 (soft edge).
    pub feather: f32,
    /// Expansion -1..1 (grow/shrink).
    pub expansion: f32,
    /// Invert mask.
    pub invert: bool,
    /// Disabled masks stay stored but are skipped at render.
    #[serde(default = "default_enabled")]
    pub enabled: bool,
}

fn default_mask_shape() -> String {
    "rect".to_owned()
}

impl Default for MaskInstance {
    fn default() -> Self {
        Self {
            shape: default_mask_shape(),
            center_x: 0.5,
            center_y: 0.5,
            width: 1.0,
            height: 1.0,
            rotation: 0.0,
            round_corner: 0.0,
            feather: 0.0,
            expansion: 0.0,
            invert: false,
            enabled: true,
        }
    }
}

/// Text / caption content stored on text segments (and text materials).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TextContent {
    /// UTF-8 text (may contain newlines).
    #[serde(default)]
    pub text: String,
    /// Font id (resolved by textgfx; empty = default bundled font).
    #[serde(default)]
    pub font_id: String,
    /// Size in px at 1080p canvas height.
    #[serde(default = "default_text_size")]
    pub size_px: f32,
    /// RGBA 0..1.
    #[serde(default = "default_white")]
    pub color: [f32; 4],
    /// Background RGBA 0..1 (a=0 transparent).
    #[serde(default)]
    pub background: [f32; 4],
    /// `left` | `center` | `right`.
    #[serde(default = "default_center")]
    pub align: String,
    /// Entrance template: `` (static) | `pop` | `fade` | `slide-up` |
    /// `slide-left` | `bounce` | `typewriter`. Validated at dispatch.
    #[serde(default)]
    pub template: String,
}

fn default_text_size() -> f32 {
    64.0
}

fn default_white() -> [f32; 4] {
    [1.0, 1.0, 1.0, 1.0]
}

fn default_center() -> String {
    "center".to_owned()
}

impl Default for TextContent {
    fn default() -> Self {
        Self {
            text: String::new(),
            font_id: String::new(),
            size_px: default_text_size(),
            color: default_white(),
            background: [0.0, 0.0, 0.0, 0.0],
            align: default_center(),
            template: String::new(),
        }
    }
}

/// A transition into the head of a clip (blends from the abutting left
/// neighbour, or from black/white for fades).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TransitionSpec {
    /// Transition kind.
    pub kind: TransitionKind,
    /// Duration in timeline µs, claimed from both sides of the cut.
    pub duration_us: i64,
}

/// Transition kinds (V1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TransitionKind {
    /// Cross-dissolve between neighbours.
    #[default]
    Dissolve,
    /// Wipe revealing the new clip from the left.
    WipeLeft,
    /// Wipe revealing the new clip from the right.
    WipeRight,
    /// Wipe revealing the new clip from the top.
    WipeUp,
    /// Wipe revealing the new clip from the bottom.
    WipeDown,
    /// Fade in from black.
    FadeBlack,
    /// Fade in from white.
    FadeWhite,
}

impl Default for TransitionSpec {
    fn default() -> Self {
        Self { kind: TransitionKind::Dissolve, duration_us: 0 }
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
    /// 2D transform (keyframable via `transform.x`, `transform.y`, ...).
    #[serde(default)]
    pub transform: Transform2D,
    /// Playback speed 0.25..4 (1 = normal). Applied with source retiming.
    #[serde(default = "default_speed")]
    pub speed: f32,
    /// Play source backwards.
    #[serde(default)]
    pub reverse: bool,
    /// Optical-flow interpolation for slow motion (ffmpeg `minterpolate`;
    /// falls back to linear resample when unavailable).
    #[serde(default)]
    pub optical_flow: bool,
    /// Effect stack in order (chroma-key, background, grade, blur, bloom...).
    #[serde(default)]
    pub effects: Vec<EffectInstance>,
    /// Mask stack in order.
    #[serde(default)]
    pub masks: Vec<MaskInstance>,
    /// Text content for text/manual + text/auto lanes.
    #[serde(default)]
    pub text: Option<TextContent>,
    /// Audio/video fade in duration us.
    #[serde(default)]
    pub fade_in_us: i64,
    /// Fade out duration us.
    #[serde(default)]
    pub fade_out_us: i64,
    /// Transition into the head of this clip (blends from the abutting
    /// left neighbour, or from black/white for fades). `None` = hard cut.
    #[serde(default)]
    pub transition_in: Option<TransitionSpec>,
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
            transform: Transform2D::default(),
            speed: 1.0,
            reverse: false,
            optical_flow: false,
            effects: Vec::new(),
            masks: Vec::new(),
            text: None,
            fade_in_us: 0,
            fade_out_us: 0,
            transition_in: None,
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

/// One camera angle in a multi-camera group.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CamAngle {
    /// Angle index within the group (unique per group).
    pub index: u32,
    /// Display name (e.g. "Wide", "Close-up").
    pub name: String,
    /// Source material id.
    pub material_id: String,
    /// Sync offset added to the mapped source time (µs, from audio sync or markers).
    pub offset_us: i64,
}

impl Default for CamAngle {
    fn default() -> Self {
        Self { index: 0, name: String::new(), material_id: String::new(), offset_us: 0 }
    }
}

/// One programmed switch: from `at_us` on, `angle` is live.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SwitchPoint {
    /// Timeline position where the switch takes effect (µs).
    pub at_us: i64,
    /// Angle index that goes live.
    pub angle: u32,
}

impl Default for SwitchPoint {
    fn default() -> Self {
        Self { at_us: 0, angle: 0 }
    }
}

/// A multi-camera group: angles + programmed switches.
/// Segments on a [`TrackType::MultiCam`] lane reference the group via
/// `group_id`; at any playhead the active angle's material is decoded.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MultiCamGroup {
    /// Stable id referenced by lane segments (`group_id`).
    pub id: String,
    /// Display name.
    pub name: String,
    /// Angle definitions (index unique per group).
    #[serde(default)]
    pub angles: Vec<CamAngle>,
    /// Switch points in time order.
    #[serde(default)]
    pub switches: Vec<SwitchPoint>,
}

impl Default for MultiCamGroup {
    fn default() -> Self {
        Self { id: String::new(), name: String::new(), angles: Vec::new(), switches: Vec::new() }
    }
}

impl MultiCamGroup {
    /// Angle live at timeline `t` (last switch at or before `t`).
    /// Defaults to angle 0 when no switch has fired yet.
    #[must_use]
    pub fn angle_at(&self, t: i64) -> u32 {
        let mut angle = 0u32;
        for s in &self.switches {
            if s.at_us <= t {
                angle = s.angle;
            } else {
                break;
            }
        }
        angle
    }

    /// Look up an angle definition by index.
    #[must_use]
    pub fn angle(&self, index: u32) -> Option<&CamAngle> {
        self.angles.iter().find(|a| a.index == index)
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
    /// Multi-camera groups referenced by [`TrackType::MultiCam`] lane segments.
    #[serde(default)]
    pub multicam: Vec<MultiCamGroup>,
}

impl Default for Scene {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            is_main: false,
            tracks: Vec::new(),
            multicam: Vec::new(),
        }
    }
}
