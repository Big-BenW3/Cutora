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
}
