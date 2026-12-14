//! Headless tests for cutora-actions: action catalogue + command mapping.
//! Uses pure ops::apply (no disk I/O), since Editor::dispatch persists to disk.

use cutora_actions::action_command;
use cutora_editor::ops::apply;
use cutora_editor::{Command, Edge};
use cutora_model::{ProjectBundle, Scene, Track, TrackType, Segment, TimeRange, Material,
                   MaterialKind};
use cutora_model::ids::SegmentId;
use cutora_time::Fps;

fn make_bundle() -> ProjectBundle {
    ProjectBundle {
        project: cutora_model::Project {
            id: "p1".to_owned(),
            version: cutora_model::CURRENT_VERSION.to_owned(),
            name: "demo".to_owned(),
            canvas: cutora_model::Canvas { width: 1080, height: 1920, ratio: "9:16".to_owned() },
            fps: 30.0,
            duration_us: 10_000_000,
        },
        scenes: vec![Scene {
            id: "s1".to_owned(),
            name: "main".to_owned(),
            is_main: true,
            tracks: vec![Track {
                track_type: TrackType::VideoMain,
                name: "MAIN".to_owned(),
                segments: vec![Segment {
                    id: SegmentId::new(),
                    material_id: "m1".to_owned(),
                    target: TimeRange { start: 0, duration: 10_000_000 },
                    source: Some(TimeRange { start: 0, duration: 10_000_000 }),
                    volume: 1.0,
                    visible: true,
                    render_index: 0,
                    keyframes: Vec::new(),
                    group_id: String::new(),
                    extra_refs: Vec::new(),
                ..Default::default()
                }],
                muted: false,
                hidden: false,
                locked: false,
                id: cutora_model::ids::TrackId::new(),
            }],
            ..Default::default()
        }],
        materials: vec![Material {
            id: "m1".to_owned(),
            kind: MaterialKind::Video,
            path: "assets/video/a.mp4".to_owned(),
            duration_us: 10_000_000,
            name: "a.mp4".to_owned(),
        ..Default::default()
        }],
    }
}

fn seg_at(bundle: &ProjectBundle) -> &Segment {
    &bundle.scenes[0].tracks[0].segments[0]
}

fn segs(bundle: &ProjectBundle) -> usize {
    bundle.scenes[0].tracks[0].segments.len()
}

#[test]
fn action_trim_head_dispatches() {
    let mut bundle = make_bundle();
    let seg = bundle.scenes[0].tracks[0].segments[0].id;
    apply(&mut bundle, Command::Trim { seg, edge: Edge::Head, to_us: 1_000_000 }, Fps::F30).unwrap();
    assert_eq!(seg_at(&bundle).target.start, 1_000_000);
}

#[test]
fn action_split_dispatches() {
    let mut bundle = make_bundle();
    let seg = bundle.scenes[0].tracks[0].segments[0].id;
    apply(&mut bundle, Command::Split { seg, at_us: 4_000_000 }, Fps::F30).unwrap();
    assert_eq!(segs(&bundle), 2);
}

#[test]
fn action_move_dispatches() {
    let mut bundle = make_bundle();
    let seg = bundle.scenes[0].tracks[0].segments[0].id;
    apply(&mut bundle, Command::Move { seg, to_us: 3_000_000, to_track: None }, Fps::F30).unwrap();
    assert_eq!(seg_at(&bundle).target.start, 3_000_000);
}

#[test]
fn action_delete_dispatches() {
    let mut bundle = make_bundle();
    let seg = bundle.scenes[0].tracks[0].segments[0].id;
    apply(&mut bundle, Command::Delete { seg, ripple: false }, Fps::F30).unwrap();
    assert!(bundle.scenes[0].tracks[0].segments.is_empty());
}

#[test]
fn action_list_returns_catalogue() {
    let list = cutora_actions::action_list();
    assert!(!list.is_empty());
    let names: Vec<&str> = list.iter().map(|a| a.name.as_str()).collect();
    for required in [
        "trim", "split", "move", "delete", "clip-add",
        "track-add", "track-remove", "track-set",
        "set-transform", "set-speed", "set-reverse", "set-volume",
        "set-fade", "set-visible", "set-text",
        "effect-set", "effect-detach", "mask-add", "mask-clear",
        "transition-set", "transition-clear",
        "set-group", "multicam-create", "multicam-add-angle", "multicam-switch",
        "multicam-set-offset", "clip-set-group",
        "keyframe-set", "keyframe-clear",
    ] {
        assert!(names.contains(&required), "missing action {required}");
    }
    // Unique names, non-empty desc/category.
    let mut seen = std::collections::HashSet::new();
    for a in &list {
        assert!(seen.insert(a.name.clone()), "duplicate action {}", a.name);
        assert!(!a.desc.is_empty());
        assert!(!a.category.is_empty());
    }
}

#[test]
fn action_command_maps_all_catalogue_names() {
    // Every catalogue name maps to a Command without unknown-action errors
    // (no disk I/O: mapping only).
    let seg = seg_at(&make_bundle()).id.to_string();
    let cases: Vec<(&str, serde_json::Value)> = vec![
        ("trim", serde_json::json!({"id": seg, "to": 1_000_000})),
        ("split", serde_json::json!({"id": seg, "at": 2_000_000})),
        ("move", serde_json::json!({"id": seg, "to": 3_000_000})),
        ("delete", serde_json::json!({"id": seg})),
        ("clip-add", serde_json::json!({"track": "00000000-0000-0000-0000-000000000000", "at": 0, "duration": 1_000_000})),
        ("track-add", serde_json::json!({"type": "audio"})),
        ("track-remove", serde_json::json!({"id": "00000000-0000-0000-0000-000000000000"})),
        ("track-set", serde_json::json!({"id": "00000000-0000-0000-0000-000000000000", "muted": true})),
        ("set-transform", serde_json::json!({"id": seg, "x": 0.5})),
        ("set-speed", serde_json::json!({"id": seg, "speed": 2.0})),
        ("set-reverse", serde_json::json!({"id": seg, "reverse": true})),
        ("set-volume", serde_json::json!({"id": seg, "volume": 0.5})),
        ("set-fade", serde_json::json!({"id": seg})),
        ("set-visible", serde_json::json!({"id": seg, "visible": false})),
        ("set-text", serde_json::json!({"id": seg, "text": "hi"})),
        ("set-text", serde_json::json!({"id": seg, "text": "hi", "template": "fade"})),
        ("effect-set", serde_json::json!({"id": seg, "effect_type": "grade"})),
        ("effect-detach", serde_json::json!({"id": seg, "effect_id": "effect:grade"})),
        ("mask-add", serde_json::json!({"id": seg})),
        ("mask-clear", serde_json::json!({"id": seg})),
        ("transition-set", serde_json::json!({"id": seg, "kind": "dissolve", "duration_us": 500_000})),
        ("transition-clear", serde_json::json!({"id": seg})),
        ("set-group", serde_json::json!({"id": seg, "group_id": "g1"})),
        ("multicam-create", serde_json::json!({"group_id": "g1", "name": "G"})),
        ("multicam-add-angle", serde_json::json!({"group_id": "g1", "index": 0, "material_id": "m1"})),
        ("multicam-switch", serde_json::json!({"group_id": "g1", "angle": 0, "at": 1000000})),
        ("multicam-set-offset", serde_json::json!({"group_id": "g1", "angle": 0, "offset_us": 1000})),
        ("clip-set-group", serde_json::json!({"id": seg, "group_id": "g1"})),
        ("keyframe-set", serde_json::json!({"id": seg, "property": "volume", "at": 0, "value": 1.0})),
        ("keyframe-clear", serde_json::json!({"id": seg, "property": "volume"})),
    ];
    for (name, args) in &cases {
        assert!(action_command(name, args.clone()).is_ok(), "action {name}");
    }
    assert!(action_command("nope", serde_json::json!({})).is_err());
    // `effect-attach` is accepted as an alias of `effect-set`.
    assert!(action_command("effect-attach", serde_json::json!({"id": seg, "effect_type": "grade"})).is_ok());
}

#[test]
fn action_commands_apply_cleanly() {
    // Mapped commands are valid ops (apply on an in-memory bundle).
    let mut bundle = make_bundle();
    let seg = bundle.scenes[0].tracks[0].segments[0].id.to_string();
    let cmd = action_command("set-volume", serde_json::json!({"id": seg, "volume": 0.5})).unwrap();
    apply(&mut bundle, cmd, Fps::F30).unwrap();
    assert_eq!(seg_at(&bundle).volume, 0.5);
    let seg = bundle.scenes[0].tracks[0].segments[0].id.to_string();
    let cmd = action_command(
        "effect-set",
        serde_json::json!({"id": seg, "effect_type": "grade", "params": {"exposure": 1.0}}),
    )
    .unwrap();
    apply(&mut bundle, cmd, Fps::F30).unwrap();
    assert_eq!(seg_at(&bundle).effects.len(), 1);
}
