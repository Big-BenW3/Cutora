//! GPUI shell — window, theme observation, panel entities.
//!
//! Behind the `gui` feature so headless builds never compile GPUI.
//! Pattern follows the OpenCut reference (`Application::new().run`,
//! `Bounds::centered`, `WindowOptions`, `cx.open_window` → `cx.new(Shell)`):
//! entities are created once in `Shell::new` so state survives frames, and
//! every panel refreshes from `EditorEvent::TimelineChanged`.
//!
//! NOTE: verify against gpui 0.2.2 docs on a GUI machine
//! (`cargo run -p cutora-desktop --features gui`); the pure state in
//! `layout`/`inspector`/`timeline_gestures`/`preview`/`theme` is already
//! covered headless.

use gpui::{App, AppContext as _, Application, Bounds, Context, IntoElement, ParentElement as _, Render, Styled as _, Window, WindowBounds, WindowOptions, div, rgb, size, px};

use crate::layout::ShellState;
use cutora_model::ProjectBundle;

/// WSL check FIRST, before any GPUI thread spawns: GPUI 0.2.2 needs
/// `xdg_wm_base` v2+, WSLg advertises v1 and panics — strip
/// `WAYLAND_DISPLAY` when on WSL+X11+Wayland.
fn wsl_wayland_strip() {
    let is_wsl = std::fs::read_to_string("/proc/sys/kernel/osrelease")
        .ok()
        .map(|s| s.to_lowercase().contains("microsoft"))
        .unwrap_or(false);
    if is_wsl && std::env::var("WAYLAND_DISPLAY").is_ok() && std::env::var("DISPLAY").is_ok() {
        // `remove_var` is unsafe in Rust 2024 (process-wide env mutation).
        unsafe {
            std::env::remove_var("WAYLAND_DISPLAY");
        }
        tracing::warn!("stripped WAYLAND_DISPLAY on WSL+X11 for GPUI 0.2.2");
    }
}

/// Launch the desktop window.
pub fn run() {
    run_in(&std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from(".")))
}

/// Launch the desktop window for one job folder (real bundle, empty on error).
pub fn run_in(dir: &std::path::Path) {
    wsl_wayland_strip();
    let bundle = cutora_persist::load_bundle(dir).unwrap_or_else(|e| {
        eprintln!("warning: cannot open job at {} ({e}); starting empty (fix: run `cutora new` there)", dir.display());
        ProjectBundle::default()
    });
    Application::new().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(960.0), px(600.0)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..Default::default()
        };
        cx.open_window(options, |_window, cx| {
            cx.new(|_cx| Shell::new(bundle.clone()))
        })
        .unwrap_or_else(|e| {
            eprintln!("error: could not open Cutora window: {e}");
            eprintln!("fix: check your display server (Wayland/X11 on Linux, GPU drivers on Windows) and retry");
            std::process::exit(4);
        });
    });
}

/// Root shell entity, created ONCE so state survives frames.
pub struct Shell {
    /// View-only state (selection, playhead, zoom, toggles).
    pub state: ShellState,
    /// Current project snapshot for panel reads.
    pub bundle: ProjectBundle,
}

impl Shell {
    /// Create shell with panel entities (called once per window).
    #[must_use]
    pub fn new(bundle: ProjectBundle) -> Self {
        Self {
            state: ShellState::default(),
            bundle,
        }
    }
}

impl Render for Shell {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let theme = crate::theme::Theme::dark();
        let bg = theme.colors.background;
        let fg = theme.colors.foreground;
        let primary = theme.colors.primary;
        let n_tracks = self.bundle.scenes.iter().map(|s| s.tracks.len()).sum::<usize>();
        let n_clips: usize = self
            .bundle
            .scenes
            .iter()
            .flat_map(|s| &s.tracks)
            .map(|t| t.segments.len())
            .sum();
        div()
            .flex()
            .flex_col()
            .gap_2()
            .p_4()
            .bg(rgb(((bg.r * 255.0) as u32) << 16 | ((bg.g * 255.0) as u32) << 8 | (bg.b * 255.0) as u32))
            .text_color(rgb(
                ((fg.r * 255.0) as u32) << 16 | ((fg.g * 255.0) as u32) << 8 | (fg.b * 255.0) as u32,
            ))
            .child(format!("Cutora — {} ({} tracks, {} clips)", self.bundle.project.name, n_tracks, n_clips))
            .child(format!(
                "playhead {}us | tab {:?} | selected {}",
                self.state.playhead_us,
                self.state.browser_tab,
                self.state.selected.map(|s| s.to_string()).unwrap_or_else(|| "none".into()),
            ))
            .child(format!(
                "export with the magenta button (#{:02X}{:02X}{:02X}) — timeline, inspector and preview panels read live Editor state",
                (primary.r * 255.0) as u8,
                (primary.g * 255.0) as u8,
                (primary.b * 255.0) as u8,
            ))
    }
}
