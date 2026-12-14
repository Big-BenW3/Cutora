//! Shell state — selection, playhead, zoom, toggles. Pure, headless-tested.
//!
//! The GPUI `Shell` entity (see `shell_gui`) owns one of these, created once
//! so state survives frames. All mutation here is synchronous and undoable
//! through `cutora_editor`; this struct only holds view state.

use cutora_model::SegmentId;

/// Left panel tab (browser sections: media, audio, text, …).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BrowserTab {
    /// Media grid.
    #[default]
    Media,
    /// Music / SFX.
    Audio,
    /// Titles / captions.
    Text,
    /// Stickers / shapes.
    Stickers,
    /// Scene effects / filters.
    Effects,
    /// Transitions.
    Moves,
    /// LUT presets.
    Filters,
    /// Adjust / chroma / denoise.
    Fix,
}

/// View-only shell state.
#[derive(Debug, Clone, PartialEq)]
pub struct ShellState {
    /// Active left tab.
    pub browser_tab: BrowserTab,
    /// Selected clip, if any.
    pub selected: Option<SegmentId>,
    /// Playhead position, µs.
    pub playhead_us: i64,
    /// Timeline zoom, pixels per second.
    pub zoom_px_per_sec: f32,
    /// Magnet snapping.
    pub magnet: bool,
    /// Ripple delete (close gap).
    pub ripple: bool,
    /// Preview fit percentage.
    pub fit_pct: f32,
    /// Current screen in the splash → onboarding → gate → tutorial → home → editor flow.
    pub screen: Screen,
    /// Appearance preference (default dark per brand).
    pub appearance_mode: AppearanceMode,
    /// Show advanced controls (optical flow, LUT, multicam, vocal isolate, HSL).
    pub advanced: bool,
    /// Tutorial completed flag (gate skipped after first completion).
    pub tutorial_done: bool,
    /// Current tutorial step 1..3 when on tutorial screens.
    pub tutorial_step: u8,
    /// Export dialog open.
    pub export_open: bool,
    /// Export size selection.
    pub export_size: ExportSizeOption,
    /// Export quality selection.
    pub export_quality: ExportQualityOption,
    /// Export upscaler selection.
    pub export_upscale: UpscaleOption,
    /// Aspect ratio selection for preview.
    pub aspect: AspectOption,
    /// Playing flag for preview transport.
    pub playing: bool,
    /// Loop playback.
    pub loop_playback: bool,
    /// Recent project names for home screen.
    pub recent: Vec<String>,
    /// Autosave toggle from onboarding screen 2.
    pub autosave: bool,
}

impl Default for ShellState {
    fn default() -> Self {
        Self {
            browser_tab: BrowserTab::Media,
            selected: None,
            playhead_us: 0,
            zoom_px_per_sec: 100.0,
            magnet: true,
            ripple: false,
            fit_pct: 100.0,
            screen: Screen::Splash,
            appearance_mode: AppearanceMode::Dark,
            advanced: false,
            tutorial_done: false,
            tutorial_step: 1,
            export_open: false,
            export_size: ExportSizeOption::P1080,
            export_quality: ExportQualityOption::High,
            export_upscale: UpscaleOption::None,
            aspect: AspectOption::Widescreen,
            playing: false,
            loop_playback: false,
            recent: Vec::new(),
            autosave: true,
        }
    }
}

/// Screen in the first-launch flow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Screen {
    /// Centered logo + progress.
    #[default]
    Splash,
    /// Welcome + what Cutora does.
    Onboarding1,
    /// Setup + preferences.
    Onboarding2,
    /// 2-minute tutorial offer.
    TutorialGate,
    /// Guided 3-step tutorial (active step held in `ShellState::tutorial_step`).
    Tutorial,
    /// Recent projects + New Project.
    Home,
    /// Full editor workspace.
    Editor,
}

/// Appearance preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AppearanceMode {
    /// White + `#E6007A`.
    Light,
    /// Black `#0A0A0B` + `#FF2D9A`.
    #[default]
    Dark,
    /// Follow system.
    System,
}

/// Preview aspect ratio.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AspectOption {
    /// 16:9 landscape.
    #[default]
    Widescreen,
    /// 9:16 portrait.
    Portrait,
    /// 1:1 square.
    Square,
    /// 4:3 classic.
    Classic,
}

impl AspectOption {
    /// Label shown in the transport selector.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Widescreen => "16:9",
            Self::Portrait => "9:16",
            Self::Square => "1:1",
            Self::Classic => "4:3",
        }
    }

    /// All options in selector order.
    #[must_use]
    pub fn all() -> [Self; 4] {
        [Self::Widescreen, Self::Portrait, Self::Square, Self::Classic]
    }

    /// Canvas dimensions for the option given a base width.
    #[must_use]
    pub fn dimensions(self, base_w: u32) -> (u32, u32) {
        match self {
            Self::Widescreen => (base_w, base_w * 9 / 16.max(1)),
            Self::Portrait => (base_w * 9 / 16.max(1), base_w),
            Self::Square => (base_w, base_w),
            Self::Classic => (base_w, base_w * 3 / 4.max(1)),
        }
    }
}

/// Export size selection (mirrors `cutora_export::ExportSize`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ExportSizeOption {
    /// Project canvas.
    Canvas,
    /// 1280x720.
    P720,
    /// 1920x1080.
    #[default]
    P1080,
    /// 3840x2160.
    UHD4K,
    /// 7680x4320.
    UHD8K,
}

impl ExportSizeOption {
    /// Label for the export dialog.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Canvas => "Canvas",
            Self::P720 => "720p",
            Self::P1080 => "1080p",
            Self::UHD4K => "4K",
            Self::UHD8K => "8K",
        }
    }

    /// All options in dialog order.
    #[must_use]
    pub fn all() -> [Self; 5] {
        [Self::Canvas, Self::P720, Self::P1080, Self::UHD4K, Self::UHD8K]
    }

    /// Resolve to pixels given the project canvas.
    #[must_use]
    pub fn dimensions(self, canvas_w: u32, canvas_h: u32) -> (u32, u32) {
        match self {
            Self::Canvas => (canvas_w.max(1), canvas_h.max(1)),
            Self::P720 => (1280, 720),
            Self::P1080 => (1920, 1080),
            Self::UHD4K => (3840, 2160),
            Self::UHD8K => (7680, 4320),
        }
    }
}

/// Export quality selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ExportQualityOption {
    /// Low.
    Low,
    /// Medium.
    Medium,
    /// High.
    #[default]
    High,
    /// Very high.
    VeryHigh,
}

impl ExportQualityOption {
    /// Label for the export dialog.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Low => "Low",
            Self::Medium => "Medium",
            Self::High => "High",
            Self::VeryHigh => "VeryHigh",
        }
    }
}

/// Upscaler selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UpscaleOption {
    /// No post-scale.
    #[default]
    None,
    /// Fast ffmpeg lanczos.
    Lanczos,
    /// waifu2x-ncnn-vulkan frames.
    Waifu2x,
    /// realesrgan-ncnn-vulkan frames.
    RealEsrgan,
}

impl UpscaleOption {
    /// Label for the export dialog.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Lanczos => "lanczos",
            Self::Waifu2x => "waifu2x",
            Self::RealEsrgan => "realesrgan",
        }
    }
}

impl ShellState {
    /// Select a clip (inspector shows its sections).
    pub fn select(&mut self, id: SegmentId) {
        self.selected = Some(id);
    }

    /// Clear selection (inspector shows empty state).
    pub fn deselect(&mut self) {
        self.selected = None;
    }

    /// Move playhead, clamped at zero.
    pub fn set_playhead(&mut self, us: i64) {
        self.playhead_us = us.max(0);
    }

    /// Zoom timeline view (view-only, never touches time storage).
    pub fn set_zoom(&mut self, px_per_sec: f32) {
        self.zoom_px_per_sec = px_per_sec.clamp(1.0, 400.0);
    }

    /// Toggle magnet snapping.
    pub fn toggle_magnet(&mut self) {
        self.magnet = !self.magnet;
    }

    /// Toggle ripple delete.
    pub fn toggle_ripple(&mut self) {
        self.ripple = !self.ripple;
    }

    /// Convert an x pixel offset on the timeline to µs at current zoom.
    #[must_use]
    pub fn px_to_us(&self, px: f32) -> i64 {
        (px / self.zoom_px_per_sec * 1_000_000.0).round() as i64
    }

    /// Convert µs to x pixels at current zoom.
    #[must_use]
    pub fn us_to_px(&self, us: i64) -> f32 {
        us as f32 / 1_000_000.0 * self.zoom_px_per_sec
    }

    /// Go to a screen.
    pub fn go(&mut self, screen: Screen) {
        self.screen = screen;
    }

    /// Advance splash → onboarding 1 (or home when returning).
    pub fn splash_done(&mut self) {
        self.screen = if self.recent.is_empty() && !self.tutorial_done {
            Screen::Onboarding1
        } else {
            Screen::Home
        };
    }

    /// Toggle advanced controls.
    pub fn toggle_advanced(&mut self) {
        self.advanced = !self.advanced;
    }

    /// Toggle playing.
    pub fn toggle_playing(&mut self) {
        self.playing = !self.playing;
    }

    /// Start tutorial at step 1.
    pub fn start_tutorial(&mut self) {
        self.tutorial_step = 1;
        self.screen = Screen::Tutorial;
    }

    /// Advance tutorial; finishes after step 3 into home.
    pub fn next_tutorial(&mut self) {
        if self.tutorial_step >= 3 {
            self.tutorial_done = true;
            self.screen = Screen::Home;
        } else {
            self.tutorial_step += 1;
        }
    }

    /// Skip tutorial → home, mark seen so gate never blocks again.
    pub fn skip_tutorial(&mut self) {
        self.tutorial_done = true;
        self.screen = Screen::Home;
    }

    /// Create/open a project → editor workspace.
    pub fn open_editor(&mut self, name: &str) {
        if !name.is_empty() && !self.recent.contains(&name.to_owned()) {
            self.recent.push(name.to_owned());
        }
        self.screen = Screen::Editor;
    }

    /// Export dialog summary `1080p/high/none 1920x1080`.
    #[must_use]
    pub fn export_summary(&self, canvas_w: u32, canvas_h: u32) -> String {
        let (w, h) = self.export_size.dimensions(canvas_w, canvas_h);
        format!(
            "{}/{}/{} {w}x{h}",
            self.export_size.label(),
            self.export_quality.label(),
            self.export_upscale.label()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_spec() {
        let s = ShellState::default();
        assert_eq!(s.browser_tab, BrowserTab::Media);
        assert_eq!(s.playhead_us, 0);
        assert_eq!(s.zoom_px_per_sec, 100.0);
        assert!(s.magnet);
        assert!(!s.ripple);
        assert!(s.selected.is_none());
    }

    #[test]
    fn select_and_deselect() {
        let mut s = ShellState::default();
        let id = SegmentId::new();
        s.select(id);
        assert_eq!(s.selected, Some(id));
        s.deselect();
        assert!(s.selected.is_none());
    }

    #[test]
    fn playhead_clamps_at_zero() {
        let mut s = ShellState::default();
        s.set_playhead(-500);
        assert_eq!(s.playhead_us, 0);
        s.set_playhead(7_400_000);
        assert_eq!(s.playhead_us, 7_400_000);
    }

    #[test]
    fn zoom_clamps_and_converts() {
        let mut s = ShellState::default();
        s.set_zoom(0.0);
        assert_eq!(s.zoom_px_per_sec, 1.0);
        s.set_zoom(9999.0);
        assert_eq!(s.zoom_px_per_sec, 400.0);
        s.set_zoom(100.0);
        assert_eq!(s.px_to_us(100.0), 1_000_000);
        assert!((s.us_to_px(2_000_000) - 200.0).abs() < 0.001);
    }

    #[test]
    fn toggles_flip() {
        let mut s = ShellState::default();
        s.toggle_magnet();
        assert!(!s.magnet);
        s.toggle_ripple();
        assert!(s.ripple);
    }

    #[test]
    fn screen_flow_splash_to_home_to_editor() {
        let mut s = ShellState::default();
        assert_eq!(s.screen, Screen::Splash);
        assert_eq!(s.appearance_mode, AppearanceMode::Dark);
        assert!(!s.advanced);
        s.splash_done();
        assert_eq!(s.screen, Screen::Onboarding1);
        s.go(Screen::TutorialGate);
        s.start_tutorial();
        assert_eq!(s.screen, Screen::Tutorial);
        assert_eq!(s.tutorial_step, 1);
        s.next_tutorial();
        assert_eq!(s.tutorial_step, 2);
        s.next_tutorial();
        assert_eq!(s.tutorial_step, 3);
        s.next_tutorial();
        assert!(s.tutorial_done);
        assert_eq!(s.screen, Screen::Home);
        s.open_editor("demo");
        assert_eq!(s.screen, Screen::Editor);
        assert_eq!(s.recent, vec!["demo".to_owned()]);
    }

    #[test]
    fn export_summary_resolves_pixels() {
        let s = ShellState::default();
        assert_eq!(s.export_summary(1080, 1920), "1080p/High/none 1920x1080");
        let mut uhd = ShellState::default();
        uhd.export_size = ExportSizeOption::UHD4K;
        assert_eq!(uhd.export_summary(1080, 1920), "4K/High/none 3840x2160");
    }

    #[test]
    fn aspect_labels_and_dimensions() {
        assert_eq!(AspectOption::Widescreen.label(), "16:9");
        assert_eq!(AspectOption::all().len(), 4);
        assert_eq!(AspectOption::Widescreen.dimensions(160), (160, 90));
        assert_eq!(ExportSizeOption::all().len(), 5);
    }
}
