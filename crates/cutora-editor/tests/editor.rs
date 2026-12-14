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
                ..Default::default()
                }],
                muted: false,
                hidden: false,
                locked: false,
                id: TrackId::new(),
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

/// Two abutting clips: A 0..4s, B 4..10s (for transition tests).
fn make_abutting_bundle() -> ProjectBundle {
    let mut bundle = make_bundle();
    let (_track, seg) = main_track(&mut bundle);
    // Split the 10s clip at 4s: left keeps id, right is fresh.
    apply(&mut bundle, Command::Split { seg, at_us: 4_000_000 }, Fps::F30).unwrap();
    assert_eq!(segs(&bundle), 2);
    bundle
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
    ..Default::default()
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
    ..Default::default()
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
    ..Default::default()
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
fn material_add_rejects_duplicates() {    use cutora_model::MaterialKind;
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
            ..Default::default()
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
            ..Default::default()
            },
        },
        Fps::F30
    )
    .is_err());
}

#[test]
fn effect_attach_creates_real_stack_entry() {
    let mut bundle = make_bundle();
    let (_track, seg) = main_track(&mut bundle);
    apply(
        &mut bundle,
        Command::EffectAttach { seg, effect_id: "chroma-key".to_owned() },
        Fps::F30,
    )
    .unwrap();
    let s = seg_at(&bundle);
    assert_eq!(s.effects.len(), 1);
    assert_eq!(s.effects[0].effect_id, "chroma-key");
    assert!(s.effects[0].enabled);
    // Unknown effect rejected (no partial mutation).
    assert!(apply(
        &mut bundle,
        Command::EffectAttach { seg, effect_id: "nope-effect".to_owned() },
        Fps::F30
    )
    .is_err());
    assert_eq!(seg_at(&bundle).effects.len(), 1);
}

#[test]
fn effect_set_validates_and_clamps() {
    let mut bundle = make_bundle();
    let (_track, seg) = main_track(&mut bundle);
    let mut params = std::collections::HashMap::new();
    params.insert("exposure".to_owned(), 99.0); // clamped to 3.0
    params.insert("bogus".to_owned(), 1.0); // dropped
    apply(
        &mut bundle,
        Command::EffectSet { seg, effect_id: "grade".to_owned(), params, curves: Default::default(), lut: None, enabled: true },
        Fps::F30,
    )
    .unwrap();
    let s = seg_at(&bundle);
    assert_eq!(s.effects.len(), 1);
    assert_eq!(s.effects[0].params.get("exposure"), Some(&3.0));
    assert!(!s.effects[0].params.contains_key("bogus"));
    // Unknown effect rejected.
    assert!(apply(
        &mut bundle,
        Command::EffectSet {
            seg,
            effect_id: "nope".to_owned(),
            params: Default::default(),
            curves: Default::default(),
            lut: None,
            enabled: true,
        },
        Fps::F30
    )
    .is_err());
}

#[test]
fn effect_set_validates_curves_and_lut() {
    let mut bundle = make_bundle();
    let (_track, seg) = main_track(&mut bundle);
    let curves = std::collections::HashMap::from([
        ("sat".to_owned(), vec![0.0, 0.0, 1.0, 1.0]),
        ("lum".to_owned(), vec![0.0, 0.2, 1.0, 0.9]),
    ]);
    apply(
        &mut bundle,
        Command::EffectSet {
            seg,
            effect_id: "hsl-curves".to_owned(),
            params: Default::default(),
            curves,
            lut: None,
            enabled: true,
        },
        Fps::F30,
    )
    .unwrap();
    assert_eq!(seg_at(&bundle).effects.len(), 1);
    assert_eq!(seg_at(&bundle).effects[0].curves["sat"], vec![0.0, 0.0, 1.0, 1.0]);
    // Unknown curve channel rejected.
    assert!(apply(
        &mut bundle,
        Command::EffectSet {
            seg,
            effect_id: "hsl-curves".to_owned(),
            params: Default::default(),
            curves: std::collections::HashMap::from([("hue".to_owned(), vec![0.0, 0.0, 1.0, 1.0])]),
            lut: None,
            enabled: true,
        },
        Fps::F30
    )
    .is_err());
    // Odd-length curve rejected.
    assert!(apply(
        &mut bundle,
        Command::EffectSet {
            seg,
            effect_id: "hsl-curves".to_owned(),
            params: Default::default(),
            curves: std::collections::HashMap::from([("sat".to_owned(), vec![0.0, 0.0, 1.0])]),
            lut: None,
            enabled: true,
        },
        Fps::F30
    )
    .is_err());
    // Unsorted x rejected.
    assert!(apply(
        &mut bundle,
        Command::EffectSet {
            seg,
            effect_id: "hsl-curves".to_owned(),
            params: Default::default(),
            curves: std::collections::HashMap::from([("sat".to_owned(), vec![0.5, 0.5, 0.0, 0.0])]),
            lut: None,
            enabled: true,
        },
        Fps::F30
    )
    .is_err());
    // Bad LUT name rejected.
    assert!(apply(
        &mut bundle,
        Command::EffectSet {
            seg,
            effect_id: "lut".to_owned(),
            params: Default::default(),
            curves: Default::default(),
            lut: Some("film.png".to_owned()),
            enabled: true,
        },
        Fps::F30
    )
    .is_err());
    // Good LUT name stored.
    apply(
        &mut bundle,
        Command::EffectSet {
            seg,
            effect_id: "lut".to_owned(),
            params: Default::default(),
            curves: Default::default(),
            lut: Some("film.cube".to_owned()),
            enabled: true,
        },
        Fps::F30,
    )
    .unwrap();
    assert_eq!(seg_at(&bundle).effects.len(), 2);
}

#[test]
fn speed_aware_trim_scales_source() {    let mut bundle = make_bundle();
    let (_track, seg) = main_track(&mut bundle);
    apply(&mut bundle, Command::SetSpeed { seg, speed: 2.0 }, Fps::F30).unwrap();
    // Head trim 2s timeline = 4s source at 2x.
    apply(&mut bundle, Command::Trim { seg, edge: Edge::Head, to_us: 2_000_000 }, Fps::F30).unwrap();
    let s = seg_at(&bundle);
    assert_eq!(s.target.start, 2_000_000);
    assert_eq!(s.target.duration, 8_000_000);
    assert_eq!(s.source.unwrap().start, 4_000_000);
    assert_eq!(s.source.unwrap().duration, 6_000_000);
    // Invalid speed rejected.
    assert!(apply(&mut bundle, Command::SetSpeed { seg, speed: 99.0 }, Fps::F30).is_err());
}

#[test]
fn speed_aware_split_scales_source() {
    let mut bundle = make_bundle();
    let (_track, seg) = main_track(&mut bundle);
    apply(&mut bundle, Command::SetSpeed { seg, speed: 2.0 }, Fps::F30).unwrap();
    apply(&mut bundle, Command::Split { seg, at_us: 4_000_000 }, Fps::F30).unwrap();
    assert_eq!(segs(&bundle), 2);
    let left = &bundle.scenes[0].tracks[0].segments[0];
    let right = &bundle.scenes[0].tracks[0].segments[1];
    // 4s timeline left = 8s source at 2x; right 6s timeline = 12s... capped by orig 10s source scaled?
    assert_eq!(left.target.duration, 4_000_000);
    assert_eq!(left.source.unwrap().duration, 8_000_000);
    assert_eq!(right.target.duration, 6_000_000);
    assert_eq!(right.source.unwrap().start, 8_000_000);
}

#[test]
fn split_rebases_keyframes() {
    let mut bundle = make_bundle();
    let (_track, seg) = main_track(&mut bundle);
    for (at, v) in [(2_000_000, 0.2), (6_000_000, 0.6)] {
        apply(
            &mut bundle,
            Command::KeyframeSet {
                seg,
                property: "transform.x".to_owned(),
                at_us: at,
                values: vec![v],
            },
            Fps::F30,
        )
        .unwrap();
    }
    apply(&mut bundle, Command::Split { seg, at_us: 4_000_000 }, Fps::F30).unwrap();
    let left = &bundle.scenes[0].tracks[0].segments[0];
    let right = &bundle.scenes[0].tracks[0].segments[1];
    let lkf = left.keyframes.iter().find(|k| k.property == "transform.x").unwrap();
    assert_eq!(lkf.points.len(), 1);
    assert_eq!(lkf.points[0].at_us, 2_000_000);
    let rkf = right.keyframes.iter().find(|k| k.property == "transform.x").unwrap();
    assert_eq!(rkf.points.len(), 1);
    assert_eq!(rkf.points[0].at_us, 2_000_000); // 6s - 4s rebased
}

#[test]
fn set_transform_validates() {
    let mut bundle = make_bundle();
    let (_track, seg) = main_track(&mut bundle);
    apply(
        &mut bundle,
        Command::SetTransform {
            seg, x: Some(0.5), y: None, scale_x: Some(2.0), scale_y: None,
            rotation_deg: Some(45.0), alpha: Some(0.5), flip_h: Some(true), flip_v: None,
        },
        Fps::F30,
    )
    .unwrap();
    let s = seg_at(&bundle);
    assert_eq!(s.transform.x, 0.5);
    assert_eq!(s.transform.scale_x, 2.0);
    assert_eq!(s.transform.rotation_deg, 45.0);
    assert_eq!(s.transform.alpha, 0.5);
    assert!(s.transform.flip_h);
    // Bad scale rejected, alpha out of range rejected.
    assert!(apply(
        &mut bundle,
        Command::SetTransform {
            seg, x: None, y: None, scale_x: Some(-1.0), scale_y: None,
            rotation_deg: None, alpha: None, flip_h: None, flip_v: None,
        },
        Fps::F30
    )
    .is_err());
    assert!(apply(
        &mut bundle,
        Command::SetTransform {
            seg, x: None, y: None, scale_x: None, scale_y: None,
            rotation_deg: None, alpha: Some(5.0), flip_h: None, flip_v: None,
        },
        Fps::F30
    )
    .is_err());
}

#[test]
fn mask_add_validates_and_clears() {
    let mut bundle = make_bundle();
    let (_track, seg) = main_track(&mut bundle);
    apply(
        &mut bundle,
        Command::MaskAdd {
            seg,
            mask: cutora_model::MaskInstance {
                shape: "circle".into(),
                ..Default::default()
            },
        },
        Fps::F30,
    )
    .unwrap();
    assert_eq!(seg_at(&bundle).masks.len(), 1);
    // Bad mask rejected.
    assert!(apply(
        &mut bundle,
        Command::MaskAdd {
            seg,
            mask: cutora_model::MaskInstance {
                shape: "circle".into(),
                width: -1.0,
                ..Default::default()
            },
        },
        Fps::F30
    )
    .is_err());
    apply(&mut bundle, Command::MaskClear { seg }, Fps::F30).unwrap();
    assert!(seg_at(&bundle).masks.is_empty());
}

#[test]
fn track_set_and_material_remove() {
    let mut bundle = make_bundle();
    let (track, _seg) = main_track(&mut bundle);
    apply(
        &mut bundle,
        Command::TrackSet {
            track, muted: Some(true), hidden: None, locked: None, name: Some("M".into()),
        },
        Fps::F30,
    )
    .unwrap();
    assert!(bundle.scenes[0].tracks[0].muted);
    apply(&mut bundle, Command::MaterialRemove { id: "m1".to_owned() }, Fps::F30).unwrap();
    assert!(bundle.materials.is_empty());
    assert!(apply(&mut bundle, Command::MaterialRemove { id: "m1".to_owned() }, Fps::F30).is_err());
}

#[test]
fn set_optical_flow_toggles_flag() {
    let mut bundle = make_bundle();
    let (_track, seg) = main_track(&mut bundle);
    assert!(!seg_at(&bundle).optical_flow);
    apply(&mut bundle, Command::SetOpticalFlow { seg, optical_flow: true }, Fps::F30).unwrap();
    assert!(seg_at(&bundle).optical_flow);
    apply(&mut bundle, Command::SetOpticalFlow { seg, optical_flow: false }, Fps::F30).unwrap();
    assert!(!seg_at(&bundle).optical_flow);
    // Locked lanes reject.
    let (track, _) = main_track(&mut bundle);
    bundle.scenes[0].tracks[0].locked = true;
    let _ = track;
    assert!(apply(&mut bundle, Command::SetOpticalFlow { seg, optical_flow: true }, Fps::F30).is_err());
}

#[test]
fn set_transition_validates_abutment_and_durations() {
    use cutora_model::{TransitionKind, TransitionSpec};
    let mut bundle = make_abutting_bundle();
    let right = bundle.scenes[0].tracks[0].segments[1].id;
    // Dissolve into B with an abutting A: ok.
    apply(
        &mut bundle,
        Command::SetTransition {
            seg: right,
            transition: Some(TransitionSpec { kind: TransitionKind::Dissolve, duration_us: 1_000_000 }),
        },
        Fps::F30,
    )
    .unwrap();
    let b = &bundle.scenes[0].tracks[0].segments[1];
    assert_eq!(b.transition_in.unwrap().duration_us, 1_000_000);
    // Exceeding own duration rejected, bundle untouched.
    assert!(apply(
        &mut bundle,
        Command::SetTransition {
            seg: right,
            transition: Some(TransitionSpec { kind: TransitionKind::Dissolve, duration_us: 9_000_000 }),
        },
        Fps::F30
    )
    .is_err());
    assert_eq!(bundle.scenes[0].tracks[0].segments[1].transition_in.unwrap().duration_us, 1_000_000);
    // Zero duration rejected.
    assert!(apply(
        &mut bundle,
        Command::SetTransition {
            seg: right,
            transition: Some(TransitionSpec { kind: TransitionKind::Dissolve, duration_us: 0 }),
        },
        Fps::F30
    )
    .is_err());
    // Fades need no neighbour: first clip accepts fade, rejects dissolve.
    let left = bundle.scenes[0].tracks[0].segments[0].id;
    apply(
        &mut bundle,
        Command::SetTransition {
            seg: left,
            transition: Some(TransitionSpec { kind: TransitionKind::FadeBlack, duration_us: 500_000 }),
        },
        Fps::F30,
    )
    .unwrap();
    assert!(apply(
        &mut bundle,
        Command::SetTransition {
            seg: left,
            transition: Some(TransitionSpec { kind: TransitionKind::WipeLeft, duration_us: 500_000 }),
        },
        Fps::F30
    )
    .is_err());
    // Clearing always works.
    apply(&mut bundle, Command::SetTransition { seg: right, transition: None }, Fps::F30).unwrap();
    assert!(bundle.scenes[0].tracks[0].segments[1].transition_in.is_none());
}

#[test]
fn trim_and_split_clamp_transitions() {
    use cutora_model::{TransitionKind, TransitionSpec};
    let mut bundle = make_abutting_bundle();
    let right = bundle.scenes[0].tracks[0].segments[1].id;
    apply(
        &mut bundle,
        Command::SetTransition {
            seg: right,
            transition: Some(TransitionSpec { kind: TransitionKind::Dissolve, duration_us: 1_000_000 }),
        },
        Fps::F30,
    )
    .unwrap();
    // Head-trim 500ms into B (4s -> 4.5s): transition shrinks to 500ms.
    apply(&mut bundle, Command::Trim { seg: right, edge: Edge::Head, to_us: 4_500_000 }, Fps::F30).unwrap();
    assert_eq!(bundle.scenes[0].tracks[0].segments[1].transition_in.unwrap().duration_us, 500_000);
    // Split B at 7s: left keeps clamped transition, right has none.
    let right2 = bundle.scenes[0].tracks[0].segments[1].id;
    apply(&mut bundle, Command::Split { seg: right2, at_us: 7_000_000 }, Fps::F30).unwrap();
    assert_eq!(bundle.scenes[0].tracks[0].segments[1].transition_in.unwrap().duration_us, 500_000);
    assert!(bundle.scenes[0].tracks[0].segments[2].transition_in.is_none());
}

#[test]
fn move_breaking_abutment_rejects_and_restores() {
    use cutora_model::{TransitionKind, TransitionSpec};
    let mut bundle = make_abutting_bundle();
    let right = bundle.scenes[0].tracks[0].segments[1].id;
    apply(
        &mut bundle,
        Command::SetTransition {
            seg: right,
            transition: Some(TransitionSpec { kind: TransitionKind::WipeLeft, duration_us: 1_000_000 }),
        },
        Fps::F30,
    )
    .unwrap();
    // Moving B away from A breaks abutment: rejected, bundle untouched.
    let before = bundle.clone();
    assert!(apply(&mut bundle, Command::Move { seg: right, to_us: 20_000_000, to_track: None }, Fps::F30).is_err());
    assert_eq!(bundle, before);
}

#[test]
fn multicam_create_add_switch_round_trip() {
    let mut bundle = make_bundle();
    apply(&mut bundle, Command::MultiCamCreate { group_id: "g1".into(), name: "G".into() }, Fps::F30).unwrap();
    // Duplicate group rejected.
    assert!(apply(&mut bundle, Command::MultiCamCreate { group_id: "g1".into(), name: "G2".into() }, Fps::F30).is_err());
    // Unknown group rejected.
    assert!(apply(
        &mut bundle,
        Command::MultiCamAddAngle {
            group_id: "nope".into(),
            index: 0,
            name: "wide".into(),
            material_id: "m1".into(),
            offset_us: 0,
        },
        Fps::F30
    )
    .is_err());
    apply(
        &mut bundle,
        Command::MultiCamAddAngle {
            group_id: "g1".into(),
            index: 0,
            name: "wide".into(),
            material_id: "m1".into(),
            offset_us: 0,
        },
        Fps::F30,
    )
    .unwrap();
    // Duplicate angle index rejected.
    assert!(apply(
        &mut bundle,
        Command::MultiCamAddAngle {
            group_id: "g1".into(),
            index: 0,
            name: "dup".into(),
            material_id: "m1".into(),
            offset_us: 0,
        },
        Fps::F30
    )
    .is_err());
    apply(
        &mut bundle,
        Command::MultiCamAddAngle {
            group_id: "g1".into(),
            index: 1,
            name: "close".into(),
            material_id: "m1".into(),
            offset_us: 250_000,
        },
        Fps::F30,
    )
    .unwrap();
    // Unknown angle rejected.
    assert!(apply(
        &mut bundle,
        Command::MultiCamSwitch { group_id: "g1".into(), angle: 9, at_us: 1_000_000 },
        Fps::F30
    )
    .is_err());
    apply(&mut bundle, Command::MultiCamSwitch { group_id: "g1".into(), angle: 1, at_us: 2_000_000 }, Fps::F30).unwrap();
    apply(&mut bundle, Command::MultiCamSwitch { group_id: "g1".into(), angle: 0, at_us: 0 }, Fps::F30).unwrap();
    // Same timestamp replaces instead of duplicating, kept sorted.
    apply(&mut bundle, Command::MultiCamSwitch { group_id: "g1".into(), angle: 1, at_us: 0 }, Fps::F30).unwrap();
    let g = bundle.scenes[0].multicam.iter().find(|g| g.id == "g1").unwrap();
    assert_eq!(g.switches.len(), 2);
    assert_eq!(g.switches[0], cutora_model::SwitchPoint { at_us: 0, angle: 1 });
    assert_eq!(g.switches[1], cutora_model::SwitchPoint { at_us: 2_000_000, angle: 1 });
    assert_eq!(g.angle_at(1_500_000), 1);
    assert_eq!(g.angle_at(3_000_000), 1);
    // Switch before any cue falls back to angle 0.
    let mut bundle2 = make_bundle();
    apply(&mut bundle2, Command::MultiCamCreate { group_id: "g1".into(), name: "G".into() }, Fps::F30).unwrap();
    let g2 = bundle2.scenes[0].multicam.iter().find(|g| g.id == "g1").unwrap();
    assert_eq!(g2.angle_at(99_000_000), 0);
}

#[test]
fn set_group_links_and_clears() {
    let mut bundle = make_bundle();
    let (_track, seg) = main_track(&mut bundle);
    // Unknown group rejected, bundle untouched.
    let before = bundle.clone();
    assert!(apply(&mut bundle, Command::SetGroup { seg, group_id: "nope".into() }, Fps::F30).is_err());
    assert_eq!(bundle, before);
    apply(&mut bundle, Command::MultiCamCreate { group_id: "g1".into(), name: "G".into() }, Fps::F30).unwrap();
    apply(&mut bundle, Command::SetGroup { seg, group_id: "g1".into() }, Fps::F30).unwrap();
    assert_eq!(seg_at(&bundle).group_id, "g1");
    apply(&mut bundle, Command::SetGroup { seg, group_id: String::new() }, Fps::F30).unwrap();
    assert!(seg_at(&bundle).group_id.is_empty());
}

#[test]
fn multicam_set_offset_updates_angle() {
    let mut bundle = make_bundle();
    apply(&mut bundle, Command::MultiCamCreate { group_id: "g1".into(), name: "G".into() }, Fps::F30).unwrap();
    apply(
        &mut bundle,
        Command::MultiCamAddAngle {
            group_id: "g1".into(),
            index: 0,
            name: "wide".into(),
            material_id: "m1".into(),
            offset_us: 0,
        },
        Fps::F30,
    )
    .unwrap();
    apply(
        &mut bundle,
        Command::MultiCamSetOffset { group_id: "g1".into(), angle: 0, offset_us: 12345 },
        Fps::F30,
    )
    .unwrap();
    let g = bundle.scenes[0].multicam.iter().find(|g| g.id == "g1").unwrap();
    assert_eq!(g.angles[0].offset_us, 12345);
    assert!(apply(
        &mut bundle,
        Command::MultiCamSetOffset { group_id: "g1".into(), angle: 9, offset_us: 0 },
        Fps::F30
    )
    .is_err());
    assert!(apply(
        &mut bundle,
        Command::MultiCamSetOffset { group_id: "nope".into(), angle: 0, offset_us: 0 },
        Fps::F30
    )
    .is_err());
}

#[test]
fn set_text_validates_template() {
    use cutora_model::TextContent;
    let mut bundle = make_bundle();
    let (_track, seg) = main_track(&mut bundle);
    apply(
        &mut bundle,
        Command::SetText {
            seg,
            text: Some(TextContent {
                text: "Hi".into(),
                template: "pop".into(),
                ..Default::default()
            }),
        },
        Fps::F30,
    )
    .unwrap();
    assert_eq!(seg_at(&bundle).text.as_ref().unwrap().template, "pop");
    let before = bundle.clone();
    assert!(apply(
        &mut bundle,
        Command::SetText {
            seg,
            text: Some(TextContent {
                text: "Hi".into(),
                template: "swirl".into(),
                ..Default::default()
            }),
        },
        Fps::F30
    )
    .is_err());
    assert_eq!(bundle, before);
    apply(&mut bundle, Command::SetText { seg, text: None }, Fps::F30).unwrap();
    assert!(seg_at(&bundle).text.is_none());
}
