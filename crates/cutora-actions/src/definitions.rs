//! Action catalogue (mirrors MCP tools + CLI subcommands 1:1).

use serde::{Deserialize, Serialize};

/// One named action.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActionDef {
    /// Machine name.
    pub name: String,
    /// Human description.
    pub desc: String,
    /// Category.
    pub category: String,
    /// Default shortcuts.
    pub shortcuts: Vec<String>,
}

/// All V1 actions.
#[must_use]
pub fn action_list() -> Vec<ActionDef> {
    vec![
        ActionDef {
            name: "trim".to_owned(),
            desc: "Trim clip head/tail".to_owned(),
            category: "editing".to_owned(),
            shortcuts: vec![],
        },
        ActionDef {
            name: "split".to_owned(),
            desc: "Split clip at playhead".to_owned(),
            category: "editing".to_owned(),
            shortcuts: vec!["S".to_owned(), "Ctrl+B".to_owned()],
        },
        ActionDef {
            name: "move".to_owned(),
            desc: "Move clip".to_owned(),
            category: "editing".to_owned(),
            shortcuts: vec![],
        },
        ActionDef {
            name: "delete".to_owned(),
            desc: "Delete clip".to_owned(),
            category: "editing".to_owned(),
            shortcuts: vec!["Delete".to_owned()],
        },
    ]
}
