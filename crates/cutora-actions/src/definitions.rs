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
        ActionDef {
            name: "clip-add".to_owned(),
            desc: "Append a clip to a lane".to_owned(),
            category: "editing".to_owned(),
            shortcuts: vec![],
        },
        ActionDef {
            name: "track-add".to_owned(),
            desc: "Add an empty lane".to_owned(),
            category: "timeline".to_owned(),
            shortcuts: vec![],
        },
        ActionDef {
            name: "track-remove".to_owned(),
            desc: "Remove a lane".to_owned(),
            category: "timeline".to_owned(),
            shortcuts: vec![],
        },
        ActionDef {
            name: "track-set".to_owned(),
            desc: "Mute/hide/lock/rename a lane".to_owned(),
            category: "timeline".to_owned(),
            shortcuts: vec![],
        },
        ActionDef {
            name: "set-transform".to_owned(),
            desc: "Set static transform (position/scale/rotation/alpha/flip)".to_owned(),
            category: "inspector".to_owned(),
            shortcuts: vec![],
        },
        ActionDef {
            name: "set-speed".to_owned(),
            desc: "Set playback speed 0.25..4".to_owned(),
            category: "inspector".to_owned(),
            shortcuts: vec![],
        },
        ActionDef {
            name: "set-reverse".to_owned(),
            desc: "Set reverse playback".to_owned(),
            category: "inspector".to_owned(),
            shortcuts: vec![],
        },
        ActionDef {
            name: "set-volume".to_owned(),
            desc: "Set volume gain".to_owned(),
            category: "inspector".to_owned(),
            shortcuts: vec![],
        },
        ActionDef {
            name: "set-fade".to_owned(),
            desc: "Set fades".to_owned(),
            category: "inspector".to_owned(),
            shortcuts: vec![],
        },
        ActionDef {
            name: "set-visible".to_owned(),
            desc: "Show/hide a clip".to_owned(),
            category: "inspector".to_owned(),
            shortcuts: vec![],
        },
        ActionDef {
            name: "set-text".to_owned(),
            desc: "Set/clear text content (template: static|pop|fade|slide-up|slide-left|bounce|typewriter)".to_owned(),
            category: "inspector".to_owned(),
            shortcuts: vec![],
        },
        ActionDef {
            name: "effect-set".to_owned(),
            desc: "Upsert effect with validated params".to_owned(),
            category: "effects".to_owned(),
            shortcuts: vec![],
        },
        ActionDef {
            name: "effect-detach".to_owned(),
            desc: "Detach an effect".to_owned(),
            category: "effects".to_owned(),
            shortcuts: vec![],
        },
        ActionDef {
            name: "mask-add".to_owned(),
            desc: "Add a shape mask".to_owned(),
            category: "effects".to_owned(),
            shortcuts: vec![],
        },
        ActionDef {
            name: "mask-clear".to_owned(),
            desc: "Remove all masks".to_owned(),
            category: "effects".to_owned(),
            shortcuts: vec![],
        },
        ActionDef {
            name: "transition-set".to_owned(),
            desc: "Set a head transition (dissolve/wipe/fade)".to_owned(),
            category: "effects".to_owned(),
            shortcuts: vec![],
        },
        ActionDef {
            name: "transition-clear".to_owned(),
            desc: "Clear a head transition".to_owned(),
            category: "effects".to_owned(),
            shortcuts: vec![],
        },
        ActionDef {
            name: "set-group".to_owned(),
            desc: "Set a clip's multicam group".to_owned(),
            category: "timeline".to_owned(),
            shortcuts: vec![],
        },
        ActionDef {
            name: "multicam-create".to_owned(),
            desc: "Create an empty multicam group".to_owned(),
            category: "timeline".to_owned(),
            shortcuts: vec![],
        },
        ActionDef {
            name: "multicam-add-angle".to_owned(),
            desc: "Add a camera angle to a group".to_owned(),
            category: "timeline".to_owned(),
            shortcuts: vec![],
        },
        ActionDef {
            name: "multicam-switch".to_owned(),
            desc: "Program a multicam angle switch".to_owned(),
            category: "timeline".to_owned(),
            shortcuts: vec![],
        },
        ActionDef {
            name: "multicam-set-offset".to_owned(),
            desc: "Set a multicam angle sync offset".to_owned(),
            category: "timeline".to_owned(),
            shortcuts: vec![],
        },
        ActionDef {
            name: "clip-set-group".to_owned(),
            desc: "Link a clip to a multicam group".to_owned(),
            category: "timeline".to_owned(),
            shortcuts: vec![],
        },
        ActionDef {
            name: "keyframe-set".to_owned(),
            desc: "Set one keyframe point".to_owned(),
            category: "animation".to_owned(),
            shortcuts: vec![],
        },
        ActionDef {
            name: "keyframe-clear".to_owned(),
            desc: "Clear a keyframe property".to_owned(),
            category: "animation".to_owned(),
            shortcuts: vec![],
        },
    ]
}
