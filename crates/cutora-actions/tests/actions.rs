//! Headless tests for cutora-actions: action catalogue + command mapping.
//! Uses pure ops::apply (no disk I/O), since Editor::dispatch persists to disk.

use cutora_actions::action_list;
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
    assert!(names.contains(&"trim"));
    assert!(names.contains(&"split"));
    assert!(names.contains(&"move"));
    assert!(names.contains(&"delete"));
    for a in &list {
        assert!(!a.desc.is_empty());
        assert!(!a.category.is_empty());
    }
}
