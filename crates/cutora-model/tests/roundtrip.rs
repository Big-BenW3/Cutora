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
        }],
        materials: vec![Material {
            id: "m1".to_owned(),
            kind: MaterialKind::Video,
            path: "assets/video/a.mp4".to_owned(),
            duration_us: 10_000_000,
            name: "a.mp4".to_owned(),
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
