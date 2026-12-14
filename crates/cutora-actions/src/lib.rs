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
    let cmd = action_command(name, args)?;
    editor.dispatch(cmd)
}

/// Map action name + args to a typed command (no disk I/O — unit-testable).
/// Surfaces call [`invoke`]; tests call this directly.
pub fn action_command(
    name: &str,
    args: serde_json::Value,
) -> Result<Command, EditorError> {
    action_to_command(name, args)
}

fn get_str(args: &serde_json::Value, key: &str) -> Result<String, EditorError> {
    args.get(key)
        .and_then(|v| v.as_str())
        .map(str::to_owned)
        .ok_or_else(|| EditorError::Invalid(format!("missing string arg {key}")))
}

fn get_i64(args: &serde_json::Value, key: &str, fps: cutora_time::Fps) -> Result<i64, EditorError> {    let v = args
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

fn get_f32(args: &serde_json::Value, key: &str) -> Option<f32> {
    args.get(key).and_then(|v| v.as_f64()).map(|v| v as f32)
}

fn parse_lane(s: &str) -> Result<cutora_model::scene::TrackType, EditorError> {
    use cutora_model::scene::TrackType;
    match s.to_lowercase().as_str() {
        "video_main" | "main" => Ok(TrackType::VideoMain),
        "video_overlay" | "overlay" => Ok(TrackType::VideoOverlay),
        "multicam" | "multicam_program" | "cam" => Ok(TrackType::MultiCam),
        "text_manual" | "text" => Ok(TrackType::TextManual),
        "text_auto" | "captions" => Ok(TrackType::TextAuto),
        "audio" => Ok(TrackType::Audio),
        "sticker" => Ok(TrackType::Sticker),
        "effect" => Ok(TrackType::Effect),
        _ => Err(EditorError::Invalid(format!("bad lane type {s}"))),
    }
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
        "clip-add" => {
            let mut seg: cutora_model::scene::Segment = serde_json::from_value(args.get("seg").cloned().unwrap_or_else(|| {
                serde_json::json!({
                    "target": {"start": get_i64(&args, "at", fps).unwrap_or(0), "duration": get_i64(&args, "duration", fps).unwrap_or(4_000_000)},
                    "material_id": args.get("material_id").and_then(|v| v.as_str()).unwrap_or(""),
                })
            }))
            .map_err(|e| EditorError::Invalid(format!("bad seg: {e}")))?;
            // Fresh id every time: a caller-supplied id would collide on repeat use.
            seg.id = cutora_model::SegmentId::new();
            Ok(Command::Add {
                track: parse_track(&get_str(&args, "track")?)?,
                seg,
            })
        }
        "track-add" => Ok(Command::TrackAdd {
            track: cutora_model::TrackId::new(),
            track_type: parse_lane(&get_str(&args, "type").unwrap_or_else(|_| "video_overlay".to_owned()))?,
            name: args.get("name").and_then(|v| v.as_str()).unwrap_or("Overlay").to_owned(),
        }),
        "track-remove" => Ok(Command::TrackRemove {
            track: parse_track(&get_str(&args, "id")?)?,
        }),
        "track-set" => Ok(Command::TrackSet {
            track: parse_track(&get_str(&args, "id")?)?,
            muted: args.get("muted").and_then(|v| v.as_bool()),
            hidden: args.get("hidden").and_then(|v| v.as_bool()),
            locked: args.get("locked").and_then(|v| v.as_bool()),
            name: args.get("name").and_then(|v| v.as_str()).map(str::to_owned),
        }),
        "set-transform" => Ok(Command::SetTransform {
            seg: parse_seg(&get_str(&args, "clip").or_else(|_| get_str(&args, "id"))?)?,
            x: get_f32(&args, "x"),
            y: get_f32(&args, "y"),
            scale_x: get_f32(&args, "scale_x"),
            scale_y: get_f32(&args, "scale_y"),
            rotation_deg: get_f32(&args, "rotation_deg"),
            alpha: get_f32(&args, "alpha"),
            flip_h: args.get("flip_h").and_then(|v| v.as_bool()),
            flip_v: args.get("flip_v").and_then(|v| v.as_bool()),
        }),
        "set-speed" => {
            let seg = parse_seg(&get_str(&args, "clip").or_else(|_| get_str(&args, "id"))?)?;
            let speed = get_f32(&args, "speed")
                .ok_or_else(|| EditorError::Invalid("missing numeric arg speed".to_owned()))?;
            if args.get("optical_flow").and_then(|v| v.as_bool()).unwrap_or(false) {
                Ok(Command::Batch(vec![
                    Command::SetSpeed { seg, speed },
                    Command::SetOpticalFlow { seg, optical_flow: true },
                ]))
            } else {
                Ok(Command::SetSpeed { seg, speed })
            }
        }
        "set-reverse" => Ok(Command::SetReverse {
            seg: parse_seg(&get_str(&args, "clip").or_else(|_| get_str(&args, "id"))?)?,
            reverse: args.get("reverse").and_then(|v| v.as_bool()).unwrap_or(false),
        }),
        "set-volume" => Ok(Command::SetVolume {
            seg: parse_seg(&get_str(&args, "clip").or_else(|_| get_str(&args, "id"))?)?,
            volume: get_f32(&args, "volume")
                .ok_or_else(|| EditorError::Invalid("missing numeric arg volume".to_owned()))?,
        }),
        "set-fade" => Ok(Command::SetFade {
            seg: parse_seg(&get_str(&args, "clip").or_else(|_| get_str(&args, "id"))?)?,
            fade_in_us: args.get("fade_in_us").and_then(|v| v.as_i64()),
            fade_out_us: args.get("fade_out_us").and_then(|v| v.as_i64()),
        }),
        "set-visible" => Ok(Command::SetVisible {
            seg: parse_seg(&get_str(&args, "clip").or_else(|_| get_str(&args, "id"))?)?,
            visible: args.get("visible").and_then(|v| v.as_bool()).unwrap_or(true),
        }),
        "set-text" => {
            let text = match args.get("text").and_then(|v| v.as_str()) {
                None | Some("") => None,
                Some(t) => Some(cutora_model::TextContent {
                    text: t.to_owned(),
                    size_px: args.get("size_px").and_then(|v| v.as_f64()).unwrap_or(64.0) as f32,
                    template: args.get("template").and_then(|v| v.as_str()).unwrap_or("").to_owned(),
                    ..Default::default()
                }),
            };
            Ok(Command::SetText {
                seg: parse_seg(&get_str(&args, "clip").or_else(|_| get_str(&args, "id"))?)?,
                text,
            })
        }
        "effect-set" | "effect-attach" => {
            let effect_id = get_str(&args, "effect_type").or_else(|_| get_str(&args, "effect_id"))?;
            let params = args
                .get("params")
                .and_then(|v| v.as_object())
                .map(|o| {
                    o.iter()
                        .filter_map(|(k, v)| v.as_f64().map(|n| (k.clone(), n)))
                        .collect::<std::collections::HashMap<String, f64>>()
                })
                .unwrap_or_default();
            let curves = args
                .get("curves")
                .and_then(|v| v.as_object())
                .map(|o| {
                    o.iter()
                        .filter_map(|(k, v)| {
                            v.as_array().map(|a| {
                                (
                                    k.clone(),
                                    a.iter().filter_map(|n| n.as_f64()).collect::<Vec<f64>>(),
                                )
                            })
                        })
                        .collect::<std::collections::HashMap<String, Vec<f64>>>()
                })
                .unwrap_or_default();
            let lut = args.get("lut").and_then(|v| v.as_str()).map(str::to_owned);
            Ok(Command::EffectSet {
                seg: parse_seg(&get_str(&args, "clip").or_else(|_| get_str(&args, "id"))?)?,
                effect_id,
                params,
                curves,
                lut,
                enabled: args.get("enabled").and_then(|v| v.as_bool()).unwrap_or(true),
            })
        }
        "effect-detach" => Ok(Command::EffectDetach {
            seg: parse_seg(&get_str(&args, "clip").or_else(|_| get_str(&args, "id"))?)?,
            effect_id: get_str(&args, "effect_id").or_else(|_| get_str(&args, "effect_type"))?,
        }),
        "mask-add" => {
            let shape = args.get("shape").and_then(|v| v.as_str()).unwrap_or("rect").to_owned();
            Ok(Command::MaskAdd {
                seg: parse_seg(&get_str(&args, "clip").or_else(|_| get_str(&args, "id"))?)?,
                mask: cutora_model::MaskInstance {
                    shape,
                    feather: args.get("feather").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32,
                    invert: args.get("invert").and_then(|v| v.as_bool()).unwrap_or(false),
                    ..Default::default()
                },
            })
        }
        "mask-clear" => Ok(Command::MaskClear {
            seg: parse_seg(&get_str(&args, "clip").or_else(|_| get_str(&args, "id"))?)?,
        }),
        "transition-set" => {
            let kind = match get_str(&args, "kind")?.to_lowercase().as_str() {
                "dissolve" | "cross-dissolve" | "cross_dissolve" => {
                    cutora_model::TransitionKind::Dissolve
                }
                "wipe-left" | "wipe_left" => cutora_model::TransitionKind::WipeLeft,
                "wipe-right" | "wipe_right" => cutora_model::TransitionKind::WipeRight,
                "wipe-up" | "wipe_up" => cutora_model::TransitionKind::WipeUp,
                "wipe-down" | "wipe_down" => cutora_model::TransitionKind::WipeDown,
                "fade-black" | "fade_black" | "fade-to-black" => {
                    cutora_model::TransitionKind::FadeBlack
                }
                "fade-white" | "fade_white" | "fade-to-white" => {
                    cutora_model::TransitionKind::FadeWhite
                }
                other => return Err(EditorError::Invalid(format!("bad transition kind {other}"))),
            };
            let duration_us = args
                .get("duration_us")
                .and_then(|v| v.as_i64())
                .or_else(|| args.get("duration").and_then(|v| v.as_i64()))
                .ok_or_else(|| EditorError::Invalid("missing integer arg duration_us".to_owned()))?;
            Ok(Command::SetTransition {
                seg: parse_seg(&get_str(&args, "clip").or_else(|_| get_str(&args, "id"))?)?,
                transition: Some(cutora_model::TransitionSpec { kind, duration_us }),
            })
        }
        "transition-clear" => Ok(Command::SetTransition {
            seg: parse_seg(&get_str(&args, "clip").or_else(|_| get_str(&args, "id"))?)?,
            transition: None,
        }),
        "set-group" => Ok(Command::SetGroup {
            seg: parse_seg(&get_str(&args, "clip").or_else(|_| get_str(&args, "id"))?)?,
            group_id: args.get("group_id").and_then(|v| v.as_str()).unwrap_or("").to_owned(),
        }),
        "multicam-create" => Ok(Command::MultiCamCreate {
            group_id: get_str(&args, "group_id").or_else(|_| get_str(&args, "id"))?,
            name: args.get("name").and_then(|v| v.as_str()).unwrap_or("Multicam").to_owned(),
        }),
        "multicam-add-angle" => Ok(Command::MultiCamAddAngle {
            group_id: get_str(&args, "group_id")?,
            index: args.get("index").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
            name: args.get("name").and_then(|v| v.as_str()).unwrap_or("").to_owned(),
            material_id: get_str(&args, "material_id")?,
            offset_us: args.get("offset_us").and_then(|v| v.as_i64()).unwrap_or(0),
        }),
        "multicam-switch" => Ok(Command::MultiCamSwitch {
            group_id: get_str(&args, "group_id")?,
            angle: args.get("angle").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
            at_us: get_i64(&args, "at", fps)?,
        }),
        "multicam-set-offset" => Ok(Command::MultiCamSetOffset {
            group_id: get_str(&args, "group_id")?,
            angle: args.get("angle").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
            offset_us: args.get("offset_us").and_then(|v| v.as_i64()).unwrap_or(0),
        }),
        "clip-set-group" => Ok(Command::SetGroup {
            seg: parse_seg(&get_str(&args, "clip").or_else(|_| get_str(&args, "id"))?)?,
            group_id: args.get("group_id").and_then(|v| v.as_str()).unwrap_or("").to_owned(),
        }),
        "keyframe-set" => Ok(Command::KeyframeSet {
            seg: parse_seg(&get_str(&args, "clip").or_else(|_| get_str(&args, "id"))?)?,
            property: get_str(&args, "property")?,
            at_us: get_i64(&args, "at", fps)?,
            values: vec![args
                .get("value")
                .and_then(|v| v.as_f64())
                .ok_or_else(|| EditorError::Invalid("missing numeric arg value".to_owned()))?],
        }),
        "keyframe-clear" => Ok(Command::KeyframeClear {
            seg: parse_seg(&get_str(&args, "clip").or_else(|_| get_str(&args, "id"))?)?,
            property: get_str(&args, "property")?,
        }),
        _ => Err(EditorError::Invalid(format!("unknown action {name}"))),
    }
}
