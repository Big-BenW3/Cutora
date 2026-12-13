//! Actions: named operations (UI/CLI/MCP) -> [`cutora_editor::Command`].
//!
//! Surfaces never touch tracks directly; they call [`invoke`] which
//! validates args and dispatches through [`cutora_editor::Editor`].

mod bindings;
mod definitions;
mod migrate;

pub use bindings::KeybindingStore;
pub use definitions::{action_list, ActionDef};
pub use migrate::{migrate_bindings, CURRENT_BINDINGS_VERSION};

use cutora_editor::{Command, Editor, EditorError};

/// Invoke named action with JSON args on an editor session.
pub fn invoke(
    editor: &mut Editor,
    name: &str,
    args: serde_json::Value,
) -> Result<cutora_editor::commands::UndoId, EditorError> {
    let cmd = action_to_command(name, args)?;
    editor.dispatch(cmd)
}

fn get_str(args: &serde_json::Value, key: &str) -> Result<String, EditorError> {
    args.get(key)
        .and_then(|v| v.as_str())
        .map(str::to_owned)
        .ok_or_else(|| EditorError::Invalid(format!("missing string arg {key}")))
}

fn get_i64(args: &serde_json::Value, key: &str, fps: cutora_time::Fps) -> Result<i64, EditorError> {
    let v = args
        .get(key)
        .ok_or_else(|| EditorError::Invalid(format!("missing time arg {key}")))?;
    if let Some(n) = v.as_i64() {
        return Ok(n);
    }
    if let Some(s) = v.as_str() {
        return cutora_time::parse_time(s, fps)
            .map(|t| t.0)
            .map_err(|e| EditorError::Invalid(e.to_string()));
    }
    Err(EditorError::Invalid(format!("bad time arg {key}")))
}

fn parse_seg(s: &str) -> Result<cutora_model::SegmentId, EditorError> {
    let u = s.parse().map_err(|_| EditorError::Invalid(format!("bad segment id {s}")))?;
    Ok(cutora_model::SegmentId(u))
}

fn parse_track(s: &str) -> Result<cutora_model::TrackId, EditorError> {
    let u = s.parse().map_err(|_| EditorError::Invalid(format!("bad track id {s}")))?;
    Ok(cutora_model::TrackId(u))
}

/// Map action name + args to a typed command.
fn action_to_command(
    name: &str,
    args: serde_json::Value,
) -> Result<Command, EditorError> {
    // Default fps for parsing; exact quantisation happens in editor with project fps.
    let fps = cutora_time::Fps::F30;
    match name {
        "trim" => Ok(Command::Trim {
            seg: parse_seg(&get_str(&args, "id")?)?,
            edge: if args.get("edge").and_then(|v| v.as_str()).unwrap_or("head") == "tail" {
                cutora_editor::Edge::Tail
            } else {
                cutora_editor::Edge::Head
            },
            to_us: get_i64(&args, "to", fps)?,
        }),
        "split" => Ok(Command::Split {
            seg: parse_seg(&get_str(&args, "id")?)?,
            at_us: get_i64(&args, "at", fps)?,
        }),
        "move" => Ok(Command::Move {
            seg: parse_seg(&get_str(&args, "id")?)?,
            to_us: get_i64(&args, "to", fps)?,
            to_track: args
                .get("track")
                .and_then(|v| v.as_str())
                .map(parse_track)
                .transpose()?,
        }),
        "delete" => Ok(Command::Delete {
            seg: parse_seg(&get_str(&args, "id")?)?,
            ripple: args.get("ripple").and_then(|v| v.as_bool()).unwrap_or(false),
        }),
        _ => Err(EditorError::Invalid(format!("unknown action {name}"))),
    }
}
