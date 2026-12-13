//! Undo manager: validated execute + inverse stacks + checkpoints.

use cutora_model::ProjectBundle;
use cutora_time::Fps;

use super::commands::{Command, UndoId};
use super::ops;
use super::EditorError;

/// Opaque checkpoint (undo-stack depth).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Checkpoint(pub usize);

/// Undo / redo stacks with inverse snapshots.
pub struct CommandManager {
    undo: Vec<(UndoId, ProjectBundle)>,
    redo: Vec<ProjectBundle>,
    next_id: UndoId,
}

impl CommandManager {
    /// Empty manager.
    #[must_use]
    pub fn new() -> Self {
        Self { undo: Vec::new(), redo: Vec::new(), next_id: 1 }
    }

    /// Execute command (validate -> quantise -> mutate), push inverse.
    /// A failed command restores the pre-execution bundle, so dispatch is
    /// atomic: callers never observe a half-applied mutation.
    pub fn execute(
        &mut self,
        bundle: &mut ProjectBundle,
        cmd: Command,
        fps: Fps,
    ) -> Result<UndoId, EditorError> {
        let before = bundle.clone();
        if let Err(e) = ops::apply(bundle, cmd, fps) {
            *bundle = before;
            return Err(e);
        }
        let id = self.next_id;
        self.next_id += 1;
        self.undo.push((id, before));
        self.redo.clear();
        Ok(id)
    }

    /// Undo.
    pub fn undo(&mut self, bundle: &mut ProjectBundle) -> Result<(), EditorError> {
        let (id, before) = self.undo.pop().ok_or(EditorError::NothingToUndo)?;
        let _ = id;
        self.redo.push(bundle.clone());
        *bundle = before;
        Ok(())
    }

    /// Redo.
    pub fn redo(&mut self, bundle: &mut ProjectBundle) -> Result<(), EditorError> {
        let next = self.redo.pop().ok_or(EditorError::NothingToRedo)?;
        self.undo.push((self.next_id, bundle.clone()));
        self.next_id += 1;
        *bundle = next;
        Ok(())
    }

    /// Checkpoint = current undo depth.
    #[must_use]
    pub fn checkpoint(&self) -> Checkpoint {
        Checkpoint(self.undo.len())
    }

    /// Roll back N steps.
    pub fn rollback_to(
        &mut self,
        bundle: &mut ProjectBundle,
        cp: Checkpoint,
    ) -> Result<(), EditorError> {
        while self.undo.len() > cp.0 {
            self.undo(bundle)?;
        }
        Ok(())
    }
}

impl Default for CommandManager {
    fn default() -> Self {
        Self::new()
    }
}
