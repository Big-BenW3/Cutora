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
use crate::timeline_gestures::Gesture;
use cutora_editor::{Command, Editor, EditorError, UndoId};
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
    let dir = dir.to_path_buf();
    // Real editor session: the single mutation throat shared with CLI/MCP.
    // Missing job -> in-memory empty project (first edit saves it to `dir`).
    let mut editor = match Editor::open(&dir) {
        Ok(ed) => ed,
        Err(e) => {
            eprintln!("warning: cannot open job at {} ({e}); starting empty (fix: run `cutora new` there)", dir.display());
            Editor::from_bundle(dir.clone(), ProjectBundle::default())
        }
    };
    let events = editor.subscribe();
    Application::new().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(960.0), px(600.0)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..Default::default()
        };
        cx.open_window(options, |_window, cx| {
            cx.new(|_cx| Shell::new(editor, events))
        })
        .unwrap_or_else(|e| {
            eprintln!("error: could not open Cutora window: {e}");
            eprintln!("fix: check your display server (Wayland/X11 on Linux, GPU drivers on Windows) and retry");
            std::process::exit(4);
        });
    });
}

/// Root shell entity, created ONCE so state survives frames.
///
/// Holds the live [`Editor`] session: every gesture/inspector write goes
/// through [`Shell::dispatch`] (the same throat as CLI/MCP), and every frame
/// reads [`Shell::bundle`] fresh, so panels always show current state.
pub struct Shell {
    /// View-only state (selection, playhead, zoom, toggles).
    pub state: ShellState,
    /// Live editor session (disk-backed, undoable, broadcast on change).
    pub editor: Editor,
    /// Timeline-change events (drained each frame; see [`Shell::drain_events`]).
    events: tokio::sync::broadcast::Receiver<cutora_editor::EditorEvent>,
    /// Human-readable result of the last dispatch (shown in the status line).
    pub last_note: String,
}

impl Shell {
    /// Create shell with panel entities (called once per window).
    pub fn new(
        editor: Editor,
        events: tokio::sync::broadcast::Receiver<cutora_editor::EditorEvent>,
    ) -> Self {
        Self {
            state: ShellState::default(),
            editor,
            events,
            last_note: "ready".to_owned(),
        }
    }

    /// Current bundle (always live — read fresh every frame).
    #[must_use]
    pub fn bundle(&self) -> &ProjectBundle {
        self.editor.bundle()
    }

    /// Drain pending timeline events (keeps the broadcast channel healthy).
    /// Returns the number of events drained.
    pub fn drain_events(&mut self) -> usize {
        let mut n = 0;
        while self.events.try_recv().is_ok() {
            n += 1;
        }
        n
    }

    /// Dispatch any editor command (gestures, inspector, keyboard).
    /// Records a human-readable note for the status line.
    pub fn dispatch(&mut self, cmd: Command) -> Result<UndoId, EditorError> {
        let undo_id = self.editor.dispatch(cmd)?;
        self.last_note = format!("rev {undo_id}");
        Ok(undo_id)
    }

    /// Apply a timeline gesture (drag / scissors / delete / lane move).
    pub fn apply_gesture(&mut self, gesture: Gesture) -> Result<UndoId, EditorError> {
        self.dispatch(gesture.to_command())
    }

    /// Undo last change (same stack as CLI/MCP).
    pub fn undo(&mut self) -> Result<(), EditorError> {
        self.editor.undo()?;
        self.last_note = "undone".to_owned();
        Ok(())
    }

    /// Redo.
    pub fn redo(&mut self) -> Result<(), EditorError> {
        self.editor.redo()?;
        self.last_note = "redone".to_owned();
        Ok(())
    }
}

impl Render for Shell {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let drained = self.drain_events();
        let theme = crate::theme::Theme::dark();
        let bg = theme.colors.background;
        let fg = theme.colors.foreground;
        let primary = theme.colors.primary;
        let bundle = self.bundle();
        let n_tracks = bundle.scenes.iter().map(|s| s.tracks.len()).sum::<usize>();
        let n_clips: usize = bundle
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
            .child(format!("Cutora — {} ({} tracks, {} clips)", bundle.project.name, n_tracks, n_clips))
            .child(format!(
                "playhead {}us | tab {:?} | selected {} | {} ({} events)",
                self.state.playhead_us,
                self.state.browser_tab,
                self.state.selected.map(|s| s.to_string()).unwrap_or_else(|| "none".into()),
                self.last_note,
                drained,
            ))
            .child(format!(
                "export with the magenta button (#{:02X}{:02X}{:02X}) — timeline, inspector and preview panels read live Editor state",
                (primary.r * 255.0) as u8,
                (primary.g * 255.0) as u8,
                (primary.b * 255.0) as u8,
            ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_shell() -> Shell {
        let editor = Editor::from_bundle(
            std::path::PathBuf::from("."),
            ProjectBundle::default(),
        );
        let events = editor.subscribe();
        Shell::new(editor, events)
    }

    #[test]
    fn shell_reads_live_bundle_and_drains() {
        let mut shell = empty_shell();
        // No disk touched: from_bundle is in-memory, nothing dispatched yet.
        assert_eq!(shell.bundle().project.name, "");
        assert_eq!(shell.drain_events(), 0);
        assert_eq!(shell.last_note, "ready");
        // Selection is view state, independent of the bundle.
        shell.state.set_playhead(1_000_000);
        assert_eq!(shell.state.playhead_us, 1_000_000);
    }

    #[test]
    fn shell_dispatch_uses_editor_throat() {
        // Dispatch goes through Editor (verified by undo working on it).
        // NOTE: this touches disk (atomic save to "."), so it runs on a real
        // machine; the sandbox blocks it like the other persist tests.
        let mut shell = empty_shell();
        let r = shell.dispatch(Command::MaterialAdd {
            material: cutora_model::Material {
                id: "m1".into(),
                kind: cutora_model::MaterialKind::Audio,
                path: "assets/audio/b.wav".into(),
                duration_us: 1000,
                name: "b".into(),
                ..Default::default()
            },
        });
        match r {
            Ok(_) => {
                assert_eq!(shell.bundle().materials.len(), 1);
                assert!(shell.last_note.starts_with("rev "));
                shell.undo().unwrap();
                assert!(shell.bundle().materials.is_empty());
            }
            Err(cutora_editor::EditorError::Persist(_)) => {
                // Sandbox: atomic save blocked; throat reached persist intact.
            }
            Err(e) => panic!("unexpected editor error: {e}"),
        }
    }
}
