use cutora_model::{Material, MaterialKind, Project, ProjectBundle};
use cutora_model::scene::{Scene, Segment, TimeRange, Track, TrackType};

#[test]
fn bundle_round_trips() {
    let bundle = ProjectBundle {
        project: Project {
            id: "p1".to_owned(),
            version: cutora_model::CURRENT_VERSION.to_owned(),
            name: "demo".to_owned(),
            canvas: Default::default(),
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
                    material_id: "m1".to_owned(),
                    target: TimeRange { start: 0, duration: 10_000_000 },
                    source: Some(TimeRange { start: 0, duration: 10_000_000 }),
                    ..Default::default()
                }],
                ..Default::default()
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
    };
    let json = serde_json::to_string(&bundle).expect("serialize");
    let back: ProjectBundle = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(bundle, back);
}

#[test]
fn unknown_future_key_ignored() {
    let json = r#"{"project":{"id":"p","version":"1.0.0","name":"n","canvas":{"width":1080,"height":1920,"ratio":"9:16"},"fps":30.0,"duration_us":0,"future_thing":123},"scenes":[],"materials":[]}"#;
    let bundle: ProjectBundle = serde_json::from_str(json).expect("tolerant read");
    assert_eq!(bundle.project.name, "n");
}

#[test]
fn old_segment_json_loads_with_defaults() {
    // Pre-V1 file without transform/speed/effects/masks/text/fades.
    let json = r#"{"id":"00000000-0000-0000-0000-000000000000","material_id":"m1","extra_refs":[],"target":{"start":0,"duration":1000000},"source":null,"volume":1.0,"visible":true,"render_index":0,"keyframes":[],"group_id":""}"#;
    let seg: Segment = serde_json::from_str(json).expect("old segment loads");
    assert_eq!(seg.transform.alpha, 1.0);
    assert_eq!(seg.speed, 1.0);
    assert!(!seg.reverse);
    assert!(seg.effects.is_empty());
    assert!(seg.masks.is_empty());
    assert!(seg.text.is_none());
    assert_eq!(seg.fade_in_us, 0);
    assert!(!seg.optical_flow);
    assert!(seg.transition_in.is_none());
}

#[test]
fn multicam_group_round_trips_and_angle_at() {
    use cutora_model::{CamAngle, MultiCamGroup, SwitchPoint};
    let g = MultiCamGroup {
        id: "g1".into(),
        name: "G".into(),
        angles: vec![
            CamAngle { index: 0, name: "wide".into(), material_id: "m1".into(), offset_us: 0 },
            CamAngle { index: 1, name: "close".into(), material_id: "m2".into(), offset_us: 5000 },
        ],
        switches: vec![
            SwitchPoint { at_us: 0, angle: 0 },
            SwitchPoint { at_us: 1_000_000, angle: 1 },
        ],
    };
    assert_eq!(g.angle_at(500_000), 0);
    assert_eq!(g.angle_at(1_000_000), 1);
    assert_eq!(g.angle_at(99_000_000), 1);
    assert!(g.angle(0).is_some());
    assert!(g.angle(9).is_none());
    let json = serde_json::to_string(&g).expect("serialize");
    let back: MultiCamGroup = serde_json::from_str(&json).expect("deserialize");
    assert_eq!(g, back);
    // Empty group defaults to angle 0.
    assert_eq!(MultiCamGroup::default().angle_at(0), 0);
    // Old scene JSON without multicam loads (default empty).
    let scene_json = r#"{"id":"s1","name":"main","is_main":true,"tracks":[]}"#;
    let scene: Scene = serde_json::from_str(scene_json).expect("old scene loads");
    assert!(scene.multicam.is_empty());
}

#[test]
fn old_material_json_loads_with_defaults() {
    let json = r#"{"id":"m1","kind":"video","path":"assets/video/a.mp4","duration_us":1000000,"name":"a.mp4"}"#;
    let mat: Material = serde_json::from_str(json).expect("old material loads");
    assert!(mat.fps.is_none());
    assert!(mat.content.is_empty());
}
