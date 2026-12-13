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

use gpui::{App, Application, Bounds, WindowBounds, WindowOptions, size, px};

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
        std::env::remove_var("WAYLAND_DISPLAY");
        tracing::warn!("stripped WAYLAND_DISPLAY on WSL+X11 for GPUI 0.2.2");
    }
}

/// Launch the desktop window.
pub fn run() {
    wsl_wayland_strip();
    Application::new().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(960.0), px(600.0)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..Default::default()
        };
        cx.open_window(options, |_window, cx| {
            cx.new(|_cx| Shell::new(ProjectBundle::default()))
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
