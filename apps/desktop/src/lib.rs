//! Cutora desktop logic.
//!
//! Pure headless state lives here and is fully tested without a window:
//! [`theme`] (brand tokens), [`layout`] (shell state), [`inspector`]
//! (params → widgets), [`timeline_gestures`] (pointer → editor commands),
//! [`preview`] (canvas math + transport label).
//!
//! The real GPUI window lives behind the `gui` feature in [`shell_gui`].

pub mod inspector;
pub mod layout;
pub mod preview;
pub mod theme;
pub mod timeline_gestures;

#[cfg(feature = "gui")]
pub mod shell_gui;
