//! Editor: the ONLY mutator. UI / CLI / MCP build a [`Command`]
//! and call [`Editor::dispatch`]. Validates, quantises, mutates,
//! pushes undo, prunes empty lanes, recomputes duration, saves atomically.

pub mod commands;
pub mod manager;
pub mod ops;

pub use commands::{Command, Edge, UndoId};
pub use manager::{Checkpoint, CommandManager};

use cutora_model::{ProjectBundle, SegmentId, TrackId};
use cutora_persist::PersistError;
use thiserror::Error;
use tokio::sync::broadcast;

/// Editor errors (typed).
#[derive(Debug, Error)]
pub enum EditorError {
    /// Segment not found.
    #[error("segment not found: {0}")]
    SegmentNotFound(SegmentId),
    /// Track not found.
    #[error("track not found: {0}")]
    TrackNotFound(TrackId),
    /// Track locked.
    #[error("track locked: {0}")]
    TrackLocked(TrackId),
    /// Edit would overlap a neighbour.
    #[error("overlap rejected: {0}")]
    OverlapRejected(String),
    /// Nothing to undo / redo.
    #[error("nothing to undo")]
    NothingToUndo,
    /// Nothing to redo.
    #[error("nothing to redo")]
    NothingToRedo,
    /// Persist failure.
    #[error("persist: {0}")]
    Persist(#[from] PersistError),
    /// Invalid argument.
    #[error("invalid: {0}")]
    Invalid(String),
}

/// Broadcast event after each dispatch.
#[derive(Debug, Clone)]
pub enum EditorEvent {
    /// Timeline changed; carries undo id.
    TimelineChanged {
        /// Undo receipt.
        undo_id: UndoId,
    },
}

/// Headless editor session (one per CLI/MCP invocation, one in desktop).
pub struct Editor {
    /// Job folder.
    pub dir: std::path::PathBuf,
    /// Current state.
    bundle: ProjectBundle,
    /// Undo / redo.
    manager: CommandManager,
    /// Broadcast channel.
    bus: broadcast::Sender<EditorEvent>,
}

impl Editor {
    /// Open job folder (loads bundle, subscribes bus).
    pub fn open(dir: &std::path::Path) -> Result<Self, EditorError> {
        let bundle = cutora_persist::load_bundle(dir)?;
        Ok(Self::from_bundle(dir.to_path_buf(), bundle))
    }

    /// Build a session from an in-memory bundle (no disk I/O).
    /// Used by headless tests and the MCP server's session handling.
    #[must_use]
    pub fn from_bundle(dir: std::path::PathBuf, bundle: ProjectBundle) -> Self {
        let (bus, _) = broadcast::channel(256);
        Self {
            dir,
            bundle,
            manager: CommandManager::new(),
            bus,
        }
    }

    /// Current bundle (read-only).
    #[must_use]
    pub fn bundle(&self) -> &ProjectBundle {
        &self.bundle
    }

    /// Subscribe to [`EditorEvent`].
    pub fn subscribe(&self) -> broadcast::Receiver<EditorEvent> {
        self.bus.subscribe()
    }

    /// The only mutation entry point.
    pub fn dispatch(&mut self, cmd: Command) -> Result<UndoId, EditorError> {
        let fps = self.bundle.project.fps_typed();
        let undo_id = self.manager.execute(&mut self.bundle, cmd, fps)?;
        ops::reactor::after_each(&mut self.bundle);
        cutora_persist::recompute_duration(&mut self.bundle);
        cutora_persist::save_bundle_atomic(&self.dir, &self.bundle)?;
        let _ = self.bus.send(EditorEvent::TimelineChanged { undo_id });
        Ok(undo_id)
    }

    /// Undo last dispatch.
    pub fn undo(&mut self) -> Result<(), EditorError> {
        self.manager.undo(&mut self.bundle)?;
        cutora_persist::recompute_duration(&mut self.bundle);
        cutora_persist::save_bundle_atomic(&self.dir, &self.bundle)?;
        Ok(())
    }

    /// Redo.
    pub fn redo(&mut self) -> Result<(), EditorError> {
        self.manager.redo(&mut self.bundle)?;
        cutora_persist::recompute_duration(&mut self.bundle);
        cutora_persist::save_bundle_atomic(&self.dir, &self.bundle)?;
        Ok(())
    }

    /// Session checkpoint (MCP confirm-gating / batch rollback).
    #[must_use]
    pub fn checkpoint(&self) -> Checkpoint {
        self.manager.checkpoint()
    }

    /// Roll back to checkpoint.
    pub fn restore(&mut self, cp: Checkpoint) -> Result<(), EditorError> {
        self.manager.rollback_to(&mut self.bundle, cp)?;
        cutora_persist::recompute_duration(&mut self.bundle);
        cutora_persist::save_bundle_atomic(&self.dir, &self.bundle)?;
        Ok(())
    }
}
