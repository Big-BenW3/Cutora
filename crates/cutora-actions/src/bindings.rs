//! Keybinding store (persisted separately from project).

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// Stored shortcuts.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct KeybindingStore {
    /// action -> shortcuts.
    pub map: HashMap<String, Vec<String>>,
}
