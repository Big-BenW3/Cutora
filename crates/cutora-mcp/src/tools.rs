//! Tool + resource catalogue. Mirrors the CLI Actions 1:1 (typed, JSON Schema).
//!
//! Read tools are always on. Write tools are confirm-gated unless the
//! session runs with `--write-always` (same rule as the CLI `--json` runs).

use serde::{Deserialize, Serialize};

/// One MCP tool definition.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolDef {
    /// Machine name (e.g. `element_trim`).
    pub name: String,
    /// Human description.
    pub description: String,
    /// JSON Schema for arguments (always `{type: "object", …}`).
    #[serde(rename = "inputSchema")]
    pub input_schema: serde_json::Value,
    /// True when the tool mutates the project (confirm-gated).
    #[serde(default)]
    pub writes: bool,
}

fn tool(name: &str, desc: &str, props: serde_json::Value, required: &[&str], writes: bool) -> ToolDef {
    let mut schema = serde_json::json!({"type": "object", "properties": props});
    if !required.is_empty() {
        schema["required"] = required.iter().map(|s| serde_json::Value::from(*s)).collect();
    }
    ToolDef { name: name.to_owned(), description: desc.to_owned(), input_schema: schema, writes }
}

fn id_prop() -> serde_json::Value {
    serde_json::json!({"type": "string", "description": "Segment UUID (see timeline_get, or CLI list --json)"})
}

fn time_prop() -> serde_json::Value {
    serde_json::json!({"type": "string", "description": "Time: 6.5s, 250ms, 9000us, 12f@30, or HH:MM:SS:FF"})
}

/// Full tool catalogue (read + write).
#[must_use]
pub fn all_tools() -> Vec<ToolDef> {
    vec![
        // ---- read (always on, no confirm) ----
        tool("timeline_get", "Lane + clip overview {tracks[{id,type,muted,hidden,elements}]}", serde_json::json!({"scene": {"type": "string"}}), &[], false),
        tool("element_get", "Full segment + material + keyframes for one clip", serde_json::json!({"id": id_prop()}), &["id"], false),
        tool("playhead_get", "Current session playhead (us + timecode)", serde_json::json!({}), &[], false),
        tool("playhead_set", "Move session playhead (view-only, no undo)", serde_json::json!({"at": time_prop()}), &["at"], false),
        tool("media_list", "Store-room assets [{id,type,path,duration_us}]", serde_json::json!({}), &[], false),
        tool("effect_list", "Available effects [{type,name,params}]", serde_json::json!({}), &[], false),
        tool("keyframe_list", "Animated points for a clip [{property,points}]", serde_json::json!({"clip": id_prop()}), &["clip"], false),
        tool("export_status", "Poll an export job {pct,eta,output?}", serde_json::json!({"job": {"type": "integer"}}), &["job"], false),
        tool("doctor", "Project/ffmpeg/gpu checks + fixes", serde_json::json!({}), &[], false),
        tool("preview_render_frame", "Composite one frame to PNG file (not inline)", serde_json::json!({"at": time_prop(), "width": {"type": "integer"}}), &["at"], false),
        tool("checkpoint_create", "Save an undo checkpoint (one-click restore)", serde_json::json!({"label": {"type": "string"}}), &[], false),
        // ---- write (confirm-gated, undoable, return undo_id) ----
        tool("element_add", "Append a clip to a lane", serde_json::json!({"track": {"type": "string"}, "material_id": {"type": "string"}, "at": time_prop(), "duration": time_prop()}), &["track"], true),
        tool("element_delete", "Delete a clip", serde_json::json!({"id": id_prop(), "ripple": {"type": "boolean"}}), &["id"], true),
        tool("element_trim", "Trim head and/or tail to absolute times", serde_json::json!({"id": id_prop(), "start": time_prop(), "end": time_prop()}), &["id"], true),
        tool("element_split", "Split a clip at an absolute time", serde_json::json!({"id": id_prop(), "at": time_prop()}), &["id"], true),
        tool("element_move", "Move a clip (optionally to another lane)", serde_json::json!({"id": id_prop(), "to": time_prop(), "track": {"type": "string"}}), &["id", "to"], true),
        tool("track_add", "Add an empty lane", serde_json::json!({"type": {"type": "string", "description": "video_main|video_overlay|multicam|text_manual|text_auto|audio|sticker|effect"}, "name": {"type": "string"}}), &["type"], true),
        tool("track_remove", "Remove a lane (main lane protected)", serde_json::json!({"id": {"type": "string"}}), &["id"], true),
        tool("effect_apply", "Attach a named effect to a clip (params validated, e.g. chroma-key/background-blur/grade)", serde_json::json!({"clip": id_prop(), "effect_type": {"type": "string"}, "params": {"type": "object"}}), &["clip", "effect_type"], true),
        tool("effect_set", "Upsert effect params on a clip (validated + clamped)", serde_json::json!({"clip": id_prop(), "effect_type": {"type": "string"}, "params": {"type": "object"}, "curves": {"type": "object", "description": "HSL curves, e.g. {\"sat\": [0,0,1,1]}"}, "lut": {"type": "string", "description": ".cube file in assets/luts/"}, "enabled": {"type": "boolean"}}), &["clip", "effect_type"], true),
        tool("effect_remove", "Detach a named effect from a clip", serde_json::json!({"clip": id_prop(), "effect_id": {"type": "string"}}), &["clip", "effect_id"], true),
        tool("element_set_transform", "Set static transform (x,y,scale,rotation,alpha,flip)", serde_json::json!({"clip": id_prop(), "x": {"type": "number"}, "y": {"type": "number"}, "scale_x": {"type": "number"}, "scale_y": {"type": "number"}, "rotation_deg": {"type": "number"}, "alpha": {"type": "number"}, "flip_h": {"type": "boolean"}, "flip_v": {"type": "boolean"}}), &["clip"], true),
        tool("element_set_speed", "Set playback speed 0.25..4 (optical_flow enables minterpolate slow-mo)", serde_json::json!({"clip": id_prop(), "speed": {"type": "number"}, "optical_flow": {"type": "boolean"}}), &["clip", "speed"], true),
        tool("element_set_reverse", "Set reverse playback", serde_json::json!({"clip": id_prop(), "reverse": {"type": "boolean"}}), &["clip", "reverse"], true),
        tool("element_set_volume", "Set volume gain 0..4", serde_json::json!({"clip": id_prop(), "volume": {"type": "number"}}), &["clip", "volume"], true),
        tool("element_set_fade", "Set fades (us)", serde_json::json!({"clip": id_prop(), "fade_in_us": {"type": "integer"}, "fade_out_us": {"type": "integer"}}), &["clip"], true),
        tool("element_set_visible", "Show/hide a clip", serde_json::json!({"clip": id_prop(), "visible": {"type": "boolean"}}), &["clip", "visible"], true),
        tool("element_set_text", "Set/clear text content on a text clip (template: static|pop|fade|slide-up|slide-left|bounce|typewriter)", serde_json::json!({"clip": id_prop(), "text": {"type": "string"}, "size_px": {"type": "number"}, "template": {"type": "string"}}), &["clip"], true),
        tool("text_template_list", "List animated text templates", serde_json::json!({}), &[], false),
        tool("mask_add", "Add a shape mask (circle|rect|linear|mirror|heart|star) with feather", serde_json::json!({"clip": id_prop(), "shape": {"type": "string"}, "feather": {"type": "number"}, "invert": {"type": "boolean"}}), &["clip"], true),
        tool("mask_clear", "Remove all masks from a clip", serde_json::json!({"clip": id_prop()}), &["clip"], true),
        tool("transition_set", "Set a head transition (dissolve|wipe-*|fade-black|fade-white) blending from the abutting left clip", serde_json::json!({"clip": id_prop(), "kind": {"type": "string"}, "duration_us": {"type": "integer", "description": "Transition length in us (or duration like 0.5s)"}}), &["clip", "kind"], true),
        tool("transition_clear", "Clear a clip's head transition (hard cut)", serde_json::json!({"clip": id_prop()}), &["clip"], true),
        tool("multicam_create", "Create an empty multicam group", serde_json::json!({"group_id": {"type": "string"}, "name": {"type": "string"}}), &["group_id"], true),
        tool("multicam_add_angle", "Add a camera angle to a group", serde_json::json!({"group_id": {"type": "string"}, "index": {"type": "integer"}, "name": {"type": "string"}, "material_id": {"type": "string"}, "offset_us": {"type": "integer"}}), &["group_id", "material_id"], true),
        tool("multicam_switch", "Program a multicam angle switch", serde_json::json!({"group_id": {"type": "string"}, "angle": {"type": "integer"}, "at_us": {"type": "integer", "description": "Switch time us (or at like 2s)"}}), &["group_id", "angle"], true),
        tool("multicam_set_offset", "Set an angle's sync offset (us)", serde_json::json!({"group_id": {"type": "string"}, "angle": {"type": "integer"}, "offset_us": {"type": "integer"}}), &["group_id", "angle", "offset_us"], true),
        tool("multicam_sync", "Estimate audio sync offset between two materials (returns offset_us to add to target)", serde_json::json!({"reference": {"type": "string"}, "target": {"type": "string"}, "max_lag_us": {"type": "integer"}}), &["reference", "target"], false),
        tool("clip_set_group", "Link a clip to a multicam group (empty clears)", serde_json::json!({"clip": id_prop(), "group_id": {"type": "string"}}), &["clip"], true),
        tool("track_set", "Set lane flags (mute/hide/lock/rename)", serde_json::json!({"id": {"type": "string"}, "muted": {"type": "boolean"}, "hidden": {"type": "boolean"}, "locked": {"type": "boolean"}, "name": {"type": "string"}}), &["id"], true),
        tool("media_remove", "Remove an asset from the store-room pool", serde_json::json!({"id": {"type": "string"}}), &["id"], true),
        tool("captions_import", "Import SRT captions onto a text lane (creates clips per cue)", serde_json::json!({"track": {"type": "string"}, "srt": {"type": "string"}}), &["track", "srt"], true),
        tool("captions_generate", "Transcribe audio via whisper into word-timed caption clips", serde_json::json!({"material": {"type": "string"}, "track": {"type": "string"}, "model": {"type": "string"}, "language": {"type": "string"}}), &["material", "track"], true),
        tool("audio_extract", "Extract audio from a video material to WAV", serde_json::json!({"material": {"type": "string"}, "out_name": {"type": "string"}}), &["material"], true),
        tool("audio_enhance", "Denoise an audio material offline (afftdn)", serde_json::json!({"material": {"type": "string"}, "strength": {"type": "number"}}), &["material"], true),
        tool("tts", "Synthesize speech to WAV via espeak-ng/piper", serde_json::json!({"text": {"type": "string"}, "voice": {"type": "string"}, "wpm": {"type": "integer"}, "out_name": {"type": "string"}}), &["text"], true),
        tool("voice_change", "Pitch/speed shift an audio material", serde_json::json!({"material": {"type": "string"}, "pitch_semi": {"type": "number"}, "rate": {"type": "number"}}), &["material"], true),
        tool("vocal_isolate", "Isolate vocals or instrumental via center DSP", serde_json::json!({"material": {"type": "string"}, "mode": {"type": "string", "description": "vocals|instrumental"}}), &["material"], true),
        tool("keyframe_set", "Set one keyframe point", serde_json::json!({"clip": id_prop(), "property": {"type": "string"}, "at": time_prop(), "value": {"type": "number"}}), &["clip", "property", "at", "value"], true),
        tool("keyframe_clear", "Remove a property's keyframes from a clip", serde_json::json!({"clip": id_prop(), "property": {"type": "string"}}), &["clip", "property"], true),
        tool("media_import", "Copy a file into assets/ and register it (returns mediaId)", serde_json::json!({"path": {"type": "string"}, "kind": {"type": "string", "description": "video|audio|music|sfx|image|text"}}), &["path"], true),
        tool("export_start", "Encode timeline to MP4/WebM with audio mux, optional size + upscale (returns jobId, poll export_status)", serde_json::json!({"format": {"type": "string"}, "quality": {"type": "string"}, "fps": {"type": "integer", "description": "Output fps"}, "size": {"type": "string", "description": "canvas|720p|1080p|4k|8k"}, "upscale": {"type": "string", "description": "none|lanczos|waifu2x|realesrgan"}, "out": {"type": "string"}}), &["out"], true),
        tool("export_cancel", "Cancel a running export (deletes partial output)", serde_json::json!({"job": {"type": "integer"}}), &["job"], true),
        tool("checkpoint_restore", "Roll back to a checkpoint label", serde_json::json!({"label": {"type": "string"}}), &["label"], true),
        tool("undo", "Undo last change (pops the same stack as desktop Ctrl+Z)", serde_json::json!({}), &[], true),
        tool("redo", "Redo", serde_json::json!({}), &[], true),
    ]
}

/// True when the tool mutates the project (confirm-gated by default).
#[must_use]
pub fn is_write_tool(name: &str) -> bool {
    all_tools().iter().find(|t| t.name == name).is_some_and(|t| t.writes)
}

/// Resource catalogue.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResourceDef {
    /// URI template.
    pub uri: String,
    /// Human name.
    pub name: String,
    /// What it contains.
    pub description: String,
}

/// MCP resources.
#[must_use]
pub fn all_resources() -> Vec<ResourceDef> {
    vec![
        ResourceDef { uri: "opencut://project".into(), name: "project".into(), description: "Project identity + canvas + duration".into() },
        ResourceDef { uri: "opencut://project/scenes/{id}".into(), name: "scene".into(), description: "One timeline tab with lanes + clips".into() },
        ResourceDef { uri: "opencut://media/{id}".into(), name: "media".into(), description: "One store-room asset".into() },
    ]
}

/// Prompt catalogue.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PromptDef {
    /// Machine name.
    pub name: String,
    /// Human description.
    pub description: String,
}

/// MCP prompts.
#[must_use]
pub fn all_prompts() -> Vec<PromptDef> {
    vec![
        PromptDef { name: "summarize_project".into(), description: "Summarize lanes, clips, duration".into() },
        PromptDef { name: "suggest_cuts".into(), description: "Suggest pause/silence cuts for approval".into() },
        PromptDef { name: "caption_fix".into(), description: "Fix caption spelling/timing for approval".into() },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn tool_names_unique() {
        let tools = all_tools();
        assert!(!tools.is_empty());
        let names: HashSet<_> = tools.iter().map(|t| &t.name).collect();
        assert_eq!(names.len(), tools.len(), "duplicate tool names");
    }

    #[test]
    fn every_schema_is_object() {
        for t in all_tools() {
            assert_eq!(t.input_schema["type"], serde_json::json!("object"), "{}", t.name);
            assert!(!t.description.is_empty(), "{}", t.name);
        }
    }

    #[test]
    fn write_set_matches_flags() {
        for t in all_tools() {
            assert_eq!(is_write_tool(&t.name), t.writes, "{}", t.name);
        }
        // Reads never gated; core writes always gated.
        assert!(!is_write_tool("timeline_get"));
        assert!(is_write_tool("element_trim"));
        assert!(is_write_tool("undo"));
        assert!(!is_write_tool("preview_render_frame"));
        // export_start is gated: it kicks off a long encode + writes files.
        assert!(is_write_tool("export_start"));
    }

    #[test]
    fn resources_and_prompts_present() {
        assert_eq!(all_resources().len(), 3);
        assert_eq!(all_prompts().len(), 3);
    }
}
