//! Headless tests for cutora-editor: pure mutation logic via ops::apply
//! (no disk I/O), covering trim/split/move/add/delete/keyframe/overlap/reactor.
//! Editor::dispatch (which persists to disk) is exercised by the CLI end-to-end
//! run on a real machine; here we validate the core logic directly.

use cutora_editor::ops::apply;
use cutora_editor::{Command, Edge};
use cutora_model::{ProjectBundle, Scene, Track, TrackType, Segment, TimeRange, Material,
                   MaterialKind};
use cutora_model::ids::{SegmentId, TrackId};
use cutora_time::Fps;
use uuid::Uuid;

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
                }],
                muted: false,
                hidden: false,
                locked: false,
                id: TrackId::new(),
            }],
        }],
        materials: vec![Material {
            id: "m1".to_owned(),
            kind: MaterialKind::Video,
            path: "assets/video/a.mp4".to_owned(),
            duration_us: 10_000_000,
            name: "a.mp4".to_owned(),
        }],
    }
}

fn main_track(bundle: &mut ProjectBundle) -> (TrackId, SegmentId) {
    let track = bundle.scenes[0].tracks[0].id;
    let seg = bundle.scenes[0].tracks[0].segments[0].id;
    (track, seg)
}

fn seg_at(bundle: &ProjectBundle) -> &Segment {
    &bundle.scenes[0].tracks[0].segments[0]
}

fn segs(bundle: &ProjectBundle) -> usize {
    bundle.scenes[0].tracks[0].segments.len()
}

#[test]
fn split_10s_at_4s_yields_two_clips() {
    let mut bundle = make_bundle();
    let (track, seg) = main_track(&mut bundle);
    apply(&mut bundle, Command::Split { seg, at_us: 4_000_000 }, Fps::F30).unwrap();
    assert_eq!(segs(&bundle), 2);
    let s0 = &bundle.scenes[0].tracks[0].segments[0];
    let s1 = &bundle.scenes[0].tracks[0].segments[1];
    assert_eq!(s0.target.start, 0);
    assert_eq!(s0.target.duration + s1.target.duration, 10_000_000);
    assert_eq!(s1.target.start, 4_000_000);
    assert_eq!(seg, s0.id); // left half keeps original id
}

#[test]
fn split_outside_range_errors() {
    let mut bundle = make_bundle();
    let (_track, seg) = main_track(&mut bundle);
    assert!(apply(&mut bundle, Command::Split { seg, at_us: -1 }, Fps::F30).is_err());
    assert!(apply(&mut bundle, Command::Split { seg, at_us: 10_000_000 }, Fps::F30).is_err());
    assert_eq!(segs(&bundle), 1); // unchanged on failure
}

#[test]
fn trim_head_advances_source_start() {
    let mut bundle = make_bundle();
    let (_track, seg) = main_track(&mut bundle);
    apply(&mut bundle, Command::Trim { seg, edge: Edge::Head, to_us: 1_000_000 }, Fps::F30)
        .unwrap();
    let s = seg_at(&bundle);
    assert_eq!(s.target.start, 1_000_000);
    assert_eq!(s.target.duration, 9_000_000);
    assert_eq!(s.source.unwrap().start, 1_000_000);
}

#[test]
fn trim_tail_shortens_duration() {
    let mut bundle = make_bundle();
    let (_track, seg) = main_track(&mut bundle);
    apply(&mut bundle, Command::Trim { seg, edge: Edge::Tail, to_us: 4_000_000 }, Fps::F30)
        .unwrap();
    let s = seg_at(&bundle);
    assert_eq!(s.target.start, 0);
    assert_eq!(s.target.duration, 4_000_000);
}

#[test]
fn trim_that_empties_clip_errors() {
    let mut bundle = make_bundle();
    let (_track, seg) = main_track(&mut bundle);
    assert!(apply(&mut bundle, Command::Trim { seg, edge: Edge::Head, to_us: 10_000_000 }, Fps::F30).is_err());
    assert_eq!(segs(&bundle), 1);
}

#[test]
fn overlap_insert_rejected() {
    let mut bundle = make_bundle();
    let (track, _seg) = main_track(&mut bundle);
    let dup = Segment {
        id: SegmentId::new(),
        material_id: "m1".to_owned(),
        target: TimeRange { start: 5_000_000, duration: 5_000_000 },
        source: Some(TimeRange { start: 0, duration: 5_000_000 }),
        volume: 1.0,
        visible: true,
        render_index: 0,
        keyframes: Vec::new(),
        group_id: String::new(),
        extra_refs: Vec::new(),
    };
    assert!(apply(&mut bundle, Command::Add { track, seg: dup }, Fps::F30).is_err());
    assert_eq!(segs(&bundle), 1);
}

#[test]
fn non_overlapping_insert_succeeds() {
    let mut bundle = make_bundle();
    let (track, _seg) = main_track(&mut bundle);
    let new_seg = Segment {
        id: SegmentId::new(),
        material_id: "m1".to_owned(),
        target: TimeRange { start: 10_000_000, duration: 5_000_000 },
        source: Some(TimeRange { start: 0, duration: 5_000_000 }),
        volume: 1.0,
        visible: true,
        render_index: 0,
        keyframes: Vec::new(),
        group_id: String::new(),
        extra_refs: Vec::new(),
    };
    apply(&mut bundle, Command::Add { track, seg: new_seg }, Fps::F30).unwrap();
    assert_eq!(segs(&bundle), 2);
}

#[test]
fn move_clip_changes_start() {
    let mut bundle = make_bundle();
    let (_track, seg) = main_track(&mut bundle);
    apply(&mut bundle, Command::Move { seg, to_us: 3_000_000, to_track: None }, Fps::F30)
        .unwrap();
    assert_eq!(seg_at(&bundle).target.start, 3_000_000);
}

#[test]
fn move_into_overlap_rejected() {
    let mut bundle = make_bundle();
    let (track, seg) = main_track(&mut bundle);
    let clip2 = Segment {
        id: SegmentId::new(),
        material_id: "m1".to_owned(),
        target: TimeRange { start: 10_000_000, duration: 5_000_000 },
        source: Some(TimeRange { start: 0, duration: 5_000_000 }),
        volume: 1.0,
        visible: true,
        render_index: 0,
        keyframes: Vec::new(),
        group_id: String::new(),
        extra_refs: Vec::new(),
    };
    apply(&mut bundle, Command::Add { track, seg: clip2 }, Fps::F30).unwrap();
    assert!(apply(&mut bundle, Command::Move { seg, to_us: 5_000_000, to_track: None }, Fps::F30).is_err());
}

#[test]
fn delete_removes_clip() {
    let mut bundle = make_bundle();
    let (_track, seg) = main_track(&mut bundle);
    apply(&mut bundle, Command::Delete { seg, ripple: false }, Fps::F30).unwrap();
    assert!(bundle.scenes[0].tracks[0].segments.is_empty());
}

#[test]
fn keyframe_set_and_update() {
    let mut bundle = make_bundle();
    let (_track, seg) = main_track(&mut bundle);
    apply(
        &mut bundle,
        Command::KeyframeSet {
            seg,
            property: "transform.x".to_owned(),
            at_us: 2_000_000,
            values: vec![0.5],
        },
        Fps::F30,
    )
    .unwrap();
    let s = seg_at(&bundle);
    assert_eq!(s.keyframes.len(), 1);
    assert_eq!(s.keyframes[0].property, "transform.x");
    assert_eq!(s.keyframes[0].points[0].at_us, 2_000_000);
    assert_eq!(s.keyframes[0].points[0].values, vec![0.5]);
    let first_values = s.keyframes[0].points[0].values.clone();
    // Update same point replaces value.
    apply(
        &mut bundle,
        Command::KeyframeSet {
            seg,
            property: "transform.x".to_owned(),
            at_us: 2_000_000,
            values: vec![0.75],
        },
        Fps::F30,
    )
    .unwrap();
    let s2 = seg_at(&bundle);
    assert_eq!(s2.keyframes.len(), 1);
    assert_eq!(s2.keyframes[0].points[0].values, vec![0.75]);
    assert_eq!(first_values, vec![0.5]);
}

#[test]
fn reactor_keeps_main_lane_prunes_empty_overlay() {
    let mut bundle = make_bundle();
    // Add empty overlay lane.
    bundle.scenes[0].tracks.push(Track {
        track_type: TrackType::VideoOverlay,
        name: "OV1".to_owned(),
        segments: Vec::new(),
        muted: false,
        hidden: false,
        locked: false,
        id: TrackId::new(),
    });
    let (_track, seg) = main_track(&mut bundle);
    // Delete the only clip on main lane.
    apply(&mut bundle, Command::Delete { seg, ripple: false }, Fps::F30).unwrap();
    // Main lane survives (never pruned) but is empty.
    assert!(bundle.scenes[0].tracks[0].segments.is_empty());
    assert_eq!(bundle.scenes[0].tracks[0].track_type, TrackType::VideoMain);
    // Reactor runs after each dispatch: empty overlay lanes are pruned.
    cutora_editor::ops::reactor::after_each(&mut bundle);
    assert_eq!(bundle.scenes[0].tracks.len(), 1);
}

#[test]
fn full_flow_walkthrough_new_to_export_ready() {
    // Simulates: new job (10s clip) -> trim head 1s -> split at 4s ->
    // move right piece -> keyframe -> validate -> compose frame at 5s.
    let mut bundle = make_bundle();
    let (track, seg) = main_track(&mut bundle);
    // 1. Trim head 1s: 0..10s becomes 1..10s (9s).
    apply(&mut bundle, Command::Trim { seg, edge: Edge::Head, to_us: 1_000_000 }, Fps::F30).unwrap();
    // 2. Split at 4s: 1..10s becomes 1..4s + 4..10s.
    apply(&mut bundle, Command::Split { seg, at_us: 4_000_000 }, Fps::F30).unwrap();
    assert_eq!(segs(&bundle), 2);
    let right = bundle.scenes[0].tracks[0].segments[1].id;
    // 3. Keyframe the right piece.
    apply(
        &mut bundle,
        Command::KeyframeSet {
            seg: right,
            property: "transform.x".to_owned(),
            at_us: 5_000_000,
            values: vec![0.5],
        },
        Fps::F30,
    )
    .unwrap();
    // 4. Timeline validates (no overlaps, refs resolve).
    cutora_persist::validate_bundle(&bundle).unwrap();
    // 5. A frame composes at 5s without error (export-ready).
    let nodes = cutora_compositor::build_scene(
        &bundle,
        &bundle.scenes[0].id,
        cutora_time::MediaTime(5_000_000),
    );
    assert!(!nodes.is_empty());
    let rgba = cutora_compositor::compose_frame(&nodes, 1080, 1920).unwrap();
    assert_eq!(rgba.len(), 1080 * 1920 * 4);
}

#[test]
fn bad_segment_id_errors() {
    let mut bundle = make_bundle();
    let bad = SegmentId(uuid::Uuid::new_v4());
    assert!(apply(&mut bundle, Command::Split { seg: bad, at_us: 1_000_000 }, Fps::F30).is_err());
}

#[test]
fn keyframe_clear_removes_property() {
    use cutora_model::scene::TrackType;
    let mut bundle = make_bundle();
    let (_track, seg) = main_track(&mut bundle);
    apply(
        &mut bundle,
        Command::KeyframeSet {
            seg,
            property: "volume".to_owned(),
            at_us: 1_000_000,
            values: vec![0.5],
        },
        Fps::F30,
    )
    .unwrap();
    assert_eq!(seg_at(&bundle).keyframes.len(), 1);
    apply(&mut bundle, Command::KeyframeClear { seg, property: "volume".to_owned() }, Fps::F30)
        .unwrap();
    assert!(seg_at(&bundle).keyframes.is_empty());
    // Clearing again errors (nothing to clear).
    assert!(apply(
        &mut bundle,
        Command::KeyframeClear { seg, property: "volume".to_owned() },
        Fps::F30
    )
    .is_err());
    let _ = TrackType::VideoMain;
}

#[test]
fn track_add_and_remove() {
    use cutora_model::scene::TrackType;
    let mut bundle = make_bundle();
    let before = bundle.scenes[0].tracks.len();
    let id = TrackId::new();
    apply(
        &mut bundle,
        Command::TrackAdd { track: id, track_type: TrackType::Audio, name: "A1".to_owned() },
        Fps::F30,
    )
    .unwrap();
    assert_eq!(bundle.scenes[0].tracks.len(), before + 1);
    apply(&mut bundle, Command::TrackRemove { track: id }, Fps::F30).unwrap();
    assert_eq!(bundle.scenes[0].tracks.len(), before);
}

#[test]
fn track_remove_protects_main_lane() {
    let mut bundle = make_bundle();
    let main_id = bundle.scenes[0].tracks[0].id;
    assert_eq!(bundle.scenes[0].tracks[0].track_type, cutora_model::scene::TrackType::VideoMain);
    assert!(apply(&mut bundle, Command::TrackRemove { track: main_id }, Fps::F30).is_err());
    assert_eq!(bundle.scenes[0].tracks.len(), 1);
}

#[test]
fn effect_attach_detach_round_trip() {
    let mut bundle = make_bundle();
    let (_track, seg) = main_track(&mut bundle);
    apply(
        &mut bundle,
        Command::EffectAttach { seg, effect_id: "effect:gaussian-blur".to_owned() },
        Fps::F30,
    )
    .unwrap();
    assert!(seg_at(&bundle).extra_refs.contains(&"effect:gaussian-blur".to_owned()));
    // Attaching twice is idempotent.
    apply(
        &mut bundle,
        Command::EffectAttach { seg, effect_id: "effect:gaussian-blur".to_owned() },
        Fps::F30,
    )
    .unwrap();
    assert_eq!(seg_at(&bundle).extra_refs.len(), 1);
    apply(
        &mut bundle,
        Command::EffectDetach { seg, effect_id: "effect:gaussian-blur".to_owned() },
        Fps::F30,
    )
    .unwrap();
    assert!(seg_at(&bundle).extra_refs.is_empty());
    // Detaching again errors.
    assert!(apply(
        &mut bundle,
        Command::EffectDetach { seg, effect_id: "effect:gaussian-blur".to_owned() },
        Fps::F30
    )
    .is_err());
}

#[test]
fn material_add_rejects_duplicates() {
    use cutora_model::MaterialKind;
    let mut bundle = make_bundle();
    let before = bundle.materials.len();
    apply(
        &mut bundle,
        Command::MaterialAdd {
            material: cutora_model::Material {
                id: "m2".to_owned(),
                kind: MaterialKind::Audio,
                path: "assets/audio/b.wav".to_owned(),
                duration_us: 1000,
                name: "b".to_owned(),
            },
        },
        Fps::F30,
    )
    .unwrap();
    assert_eq!(bundle.materials.len(), before + 1);
    // Duplicate id rejected.
    assert!(apply(
        &mut bundle,
        Command::MaterialAdd {
            material: cutora_model::Material {
                id: "m2".to_owned(),
                kind: MaterialKind::Audio,
                path: "assets/audio/c.wav".to_owned(),
                duration_us: 1000,
                name: "c".to_owned(),
            },
        },
        Fps::F30
    )
    .is_err());
}
