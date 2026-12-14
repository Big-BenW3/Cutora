//! Headless tests for cutora-persist: new_job, atomic save/load, lock, validate, legacy draft import.
//! These exercise real file I/O.

use std::fs;
use cutora_persist::{
    new_job, load_bundle, save_bundle_atomic, acquire_lock, release_lock, validate_bundle,
    legacy_import, PROJECT_JSON, TRACKS_JSON, MATERIALS_JSON, KEYFRAMES_JSON,
};
use cutora_model::{ProjectBundle, Scene, Track, TrackType, Segment, TimeRange, Material,
                   MaterialKind};
use cutora_model::ids::{SegmentId, TrackId};

fn make_bundle() -> ProjectBundle {
    ProjectBundle {
        project: cutora_model::Project {
            id: "p1".to_owned(),
            version: cutora_model::CURRENT_VERSION.to_owned(),
            name: "demo".to_owned(),
            canvas: cutora_model::Canvas {
                width: 1080,
                height: 1920,
                ratio: "9:16".to_owned(),
            },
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

#[test]
fn new_job_creates_folder_and_files() {
    let dir = std::env::temp_dir().join(format!("cutcut-persist-newjob-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let bundle = new_job(&dir, "My Job", 1920, 1080, "16:9", 30.0).unwrap();
    assert!(!bundle.project.id.is_empty());
    assert_eq!(bundle.project.name, "My Job");
    assert_eq!(bundle.project.fps, 30.0);
    assert_eq!(bundle.project.canvas.width, 1920);
    assert_eq!(bundle.project.canvas.height, 1080);
    assert_eq!(bundle.project.canvas.ratio, "16:9");
    assert_eq!(bundle.scenes.len(), 1);
    assert!(bundle.scenes[0].is_main);
    assert_eq!(bundle.scenes[0].tracks.len(), 1);
    assert_eq!(bundle.scenes[0].tracks[0].track_type, TrackType::VideoMain);
    // 4 JSON files exist.
    assert!(dir.join(PROJECT_JSON).exists());
    assert!(dir.join(TRACKS_JSON).exists());
    assert!(dir.join(MATERIALS_JSON).exists());
    assert!(dir.join(KEYFRAMES_JSON).exists());
    // subdirs exist.
    assert!(dir.join("assets/video").is_dir());
    assert!(dir.join("assets/audio").is_dir());
    assert!(dir.join("assets/image").is_dir());
    assert!(dir.join(".bak").is_dir());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn save_bundle_atomic_round_trip() {
    let dir = std::env::temp_dir().join(format!("cutcut-persist-atomic-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let bundle = make_bundle();
    save_bundle_atomic(&dir, &bundle).unwrap();
    let loaded = load_bundle(&dir).unwrap();
    assert_eq!(bundle, loaded);
    // .bak should not exist on first save.
    assert!(!dir.join(".bak").join(PROJECT_JSON).exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn save_bundle_atomic_keeps_bak_on_overwrite() {
    let dir = std::env::temp_dir().join(format!("cutcut-persist-bak-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let mut bundle = make_bundle();
    save_bundle_atomic(&dir, &bundle).unwrap();
    bundle.project.name = "changed".to_owned();
    save_bundle_atomic(&dir, &bundle).unwrap();
    // .bak of previous good version should exist.
    assert!(dir.join(".bak").join(PROJECT_JSON).exists(), "bak should exist after overwrite");
    let reloaded = load_bundle(&dir).unwrap();
    assert_eq!(reloaded.project.name, "changed");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn load_bundle_missing_file_errors() {
    let dir = std::env::temp_dir().join(format!("cutcut-persist-missing-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    // Only write project.json, omit tracks.json.
    let project = cutora_model::Project {
        id: "p".to_owned(),
        version: cutora_model::CURRENT_VERSION.to_owned(),
        name: "n".to_owned(),
        canvas: cutora_model::Canvas { width: 1080, height: 1920, ratio: "9:16".to_owned() },
        fps: 30.0,
        duration_us: 0,
    };
    let json = serde_json::to_string(&project).unwrap();
    fs::write(dir.join(PROJECT_JSON), &json).unwrap();
    let err = load_bundle(&dir).unwrap_err();
    assert!(format!("{err:?}").contains("Io") || format!("{err:?}").contains("Decode"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn load_bundle_rejects_newer_schema() {
    let dir = std::env::temp_dir().join(format!("cutcut-persist-schema-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let project = cutora_model::Project {
        id: "p".to_owned(),
        version: "9.9.9".to_owned(), // newer major
        name: "n".to_owned(),
        canvas: cutora_model::Canvas { width: 1080, height: 1920, ratio: "9:16".to_owned() },
        fps: 30.0,
        duration_us: 0,
    };
    let json = serde_json::to_string(&project).unwrap();
    fs::write(dir.join(PROJECT_JSON), &json).unwrap();
    fs::write(dir.join(TRACKS_JSON), "[]").unwrap();
    fs::write(dir.join(MATERIALS_JSON), "[]").unwrap();
    fs::write(dir.join(KEYFRAMES_JSON), "[]").unwrap();
    let err = load_bundle(&dir).unwrap_err();
    assert!(format!("{err:?}").contains("NewerSchema"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn lock_acquire_and_release() {
    let dir = std::env::temp_dir().join(format!("cutcut-persist-lock-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    acquire_lock(&dir).unwrap();
    // Second acquire should fail (locked).
    let err = acquire_lock(&dir).unwrap_err();
    assert!(format!("{err:?}").contains("Locked"));
    release_lock(&dir);
    // After release, acquire again succeeds.
    acquire_lock(&dir).unwrap();
    release_lock(&dir);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn validate_rejects_overlapping_segments() {
    let mut bundle = make_bundle();
    // Add a second segment overlapping the first (0..10s).
    bundle.scenes[0].tracks[0].segments.push(Segment {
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
    });
    let err = validate_bundle(&bundle).unwrap_err();
    assert!(format!("{err:?}").contains("overlap"));
}

#[test]
fn validate_rejects_missing_material() {
    let mut bundle = make_bundle();
    bundle.scenes[0].tracks[0].segments[0].material_id = "nonexistent".to_owned();
    let err = validate_bundle(&bundle).unwrap_err();
    assert!(format!("{err:?}").contains("missing material"));
}

#[test]
fn validate_passes_on_clean_bundle() {
    let bundle = make_bundle();
    validate_bundle(&bundle).unwrap();
}

#[test]
fn validate_rejects_bad_speed_volume_alpha() {
    let mut bundle = make_bundle();
    bundle.scenes[0].tracks[0].segments[0].speed = 99.0;
    assert!(format!("{:?}", validate_bundle(&bundle).unwrap_err()).contains("bad speed"));
    let mut bundle = make_bundle();
    bundle.scenes[0].tracks[0].segments[0].volume = -1.0;
    assert!(format!("{:?}", validate_bundle(&bundle).unwrap_err()).contains("bad volume"));
    let mut bundle = make_bundle();
    bundle.scenes[0].tracks[0].segments[0].transform.alpha = 5.0;
    assert!(format!("{:?}", validate_bundle(&bundle).unwrap_err()).contains("bad alpha"));
}

#[test]
fn validate_rejects_unknown_effect_and_mask() {
    let mut bundle = make_bundle();
    bundle.scenes[0].tracks[0].segments[0].effects.push(cutora_model::EffectInstance {
        effect_id: "nope".into(),
        params: Default::default(),
        enabled: true,
        ..Default::default()
    });
    assert!(format!("{:?}", validate_bundle(&bundle).unwrap_err()).contains("unknown effect"));
    let mut bundle = make_bundle();
    bundle.scenes[0].tracks[0].segments[0].masks.push(cutora_model::MaskInstance {
        shape: "blob".into(),
        ..Default::default()
    });
    assert!(format!("{:?}", validate_bundle(&bundle).unwrap_err()).contains("unknown mask shape"));
}

#[test]
fn validate_checks_transitions() {
    use cutora_model::{TransitionKind, TransitionSpec};
    // Fade on a lone clip: valid.
    let mut bundle = make_bundle();
    bundle.scenes[0].tracks[0].segments[0].transition_in = Some(TransitionSpec {
        kind: TransitionKind::FadeBlack,
        duration_us: 500_000,
    });
    validate_bundle(&bundle).unwrap();
    // Dissolve with no neighbour: invalid.
    bundle.scenes[0].tracks[0].segments[0].transition_in = Some(TransitionSpec {
        kind: TransitionKind::Dissolve,
        duration_us: 500_000,
    });
    assert!(format!("{:?}", validate_bundle(&bundle).unwrap_err()).contains("abutting"));
    // Zero duration: invalid.
    bundle.scenes[0].tracks[0].segments[0].transition_in = Some(TransitionSpec {
        kind: TransitionKind::FadeBlack,
        duration_us: 0,
    });
    assert!(format!("{:?}", validate_bundle(&bundle).unwrap_err()).contains("bad transition"));
}

#[test]
fn validate_checks_multicam() {
    use cutora_model::{CamAngle, MultiCamGroup, SwitchPoint};
    // Clean bundle with no groups passes.
    validate_bundle(&make_bundle()).unwrap();
    // Valid group: two angles + switch.
    let mut bundle = make_bundle();
    bundle.scenes[0].multicam.push(MultiCamGroup {
        id: "g1".into(),
        name: "G".into(),
        angles: vec![
            CamAngle { index: 0, name: "wide".into(), material_id: "m1".into(), offset_us: 0 },
            CamAngle { index: 1, name: "close".into(), material_id: "m1".into(), offset_us: 0 },
        ],
        switches: vec![SwitchPoint { at_us: 0, angle: 0 }, SwitchPoint { at_us: 1_000_000, angle: 1 }],
    });
    validate_bundle(&bundle).unwrap();
    // Duplicate group id rejected.
    let mut dup = bundle.clone();
    dup.scenes[0].multicam.push(MultiCamGroup {
        id: "g1".into(),
        name: "G2".into(),
        ..Default::default()
    });
    assert!(format!("{:?}", validate_bundle(&dup).unwrap_err()).contains("duplicate multicam"));
    // Duplicate angle index rejected.
    let mut dup_angle = bundle.clone();
    dup_angle.scenes[0].multicam[0].angles.push(CamAngle {
        index: 1,
        name: "dup".into(),
        material_id: "m1".into(),
        offset_us: 0,
    });
    assert!(format!("{:?}", validate_bundle(&dup_angle).unwrap_err()).contains("duplicate angle"));
    // Missing angle material rejected.
    let mut bad_mat = bundle.clone();
    bad_mat.scenes[0].multicam[0].angles[0].material_id = "nope".into();
    assert!(format!("{:?}", validate_bundle(&bad_mat).unwrap_err()).contains("missing material"));
    // Unknown switch angle rejected.
    let mut bad_sw = bundle.clone();
    bad_sw.scenes[0].multicam[0].switches.push(SwitchPoint { at_us: 2_000_000, angle: 9 });
    assert!(format!("{:?}", validate_bundle(&bad_sw).unwrap_err()).contains("unknown angle"));
    // Segment referencing missing group rejected (only on multicam lanes).
    let mut bad_ref = bundle.clone();
    bad_ref.scenes[0].tracks[0].track_type = TrackType::MultiCam;
    bad_ref.scenes[0].tracks[0].segments[0].group_id = "nope".into();
    assert!(format!("{:?}", validate_bundle(&bad_ref).unwrap_err()).contains("missing multicam group"));
}

#[test]
fn validate_checks_text_template() {
    let mut bundle = make_bundle();
    bundle.scenes[0].tracks[0].segments[0].text = Some(cutora_model::TextContent {
        text: "Hi".into(),
        template: "bounce".into(),
        ..Default::default()
    });
    validate_bundle(&bundle).unwrap();
    bundle.scenes[0].tracks[0].segments[0].text = Some(cutora_model::TextContent {
        text: "Hi".into(),
        template: "swirl".into(),
        ..Default::default()
    });
    assert!(format!("{:?}", validate_bundle(&bundle).unwrap_err()).contains("unknown text template"));
}

#[test]
fn legacy_import_maps_tracks() {
    // Build a minimal timeline draft_content.json.
    let draft = serde_json::json!({
        "id": "legacy-id",
        "version": "360000",
        "fps": 30.0,
        "duration": 10000000,
        "canvas_config": {"width": 1080, "height": 1920, "ratio": "9:16"},
        "tracks": [
            {"type": "video", "attribute": 0, "flag": 0, "name": "MAIN",
             "segments": [
                 {"id": "seg-1", "material_id": "vid-1", "target_timerange": {"start": 0, "duration": 10000000},
                  "source_timerange": {"start": 0, "duration": 10000000}, "volume": 1.0}
             ]},
            {"type": "audio", "attribute": 0, "flag": 0, "name": "AUDIO",
             "segments": [
                 {"id": "seg-2", "material_id": "aud-1", "target_timerange": {"start": 0, "duration": 5000000},
                  "source_timerange": {"start": 0, "duration": 5000000}, "volume": 0.5}
             ]}
        ]
    });
    let dir = std::env::temp_dir().join(format!("cutcut-draft-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let draft_path = dir.join("draft_content.json");
    fs::write(&draft_path, serde_json::to_string(&draft).unwrap()).unwrap();
    let report = legacy_import(&draft_path).unwrap();
    assert_eq!(report.bundle.project.id, "legacy-id");
    assert_eq!(report.bundle.project.fps, 30.0);
    assert_eq!(report.bundle.scenes.len(), 1);
    let scene = &report.bundle.scenes[0];
    assert_eq!(scene.tracks.len(), 2);
    assert_eq!(scene.tracks[0].track_type, TrackType::VideoMain);
    assert_eq!(scene.tracks[0].segments.len(), 1);
    assert_eq!(scene.tracks[0].segments[0].target.start, 0);
    assert_eq!(scene.tracks[0].segments[0].target.duration, 10_000_000);
    assert_eq!(scene.tracks[1].track_type, TrackType::Audio);
    assert_eq!(scene.tracks[1].segments[0].target.duration, 5_000_000);
    let _ = fs::remove_dir_all(&dir);
}
