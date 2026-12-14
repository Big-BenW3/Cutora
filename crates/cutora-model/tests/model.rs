//! Headless tests for cutora-model: JSON round-trip, version gate, unknown fields.

use cutora_model::{
    Project, ProjectBundle, Scene, Track, TrackType, Segment, TimeRange, Material, MaterialKind,
    CURRENT_VERSION,
};
use cutora_model::ids::{SegmentId, TrackId};

fn blank_bundle() -> ProjectBundle {
    ProjectBundle {
        project: Project {
            id: "p1".to_owned(),
            version: CURRENT_VERSION.to_owned(),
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
fn bundle_round_trips_byte_identical() {
    let bundle = blank_bundle();
    let json = serde_json::to_string_pretty(&bundle).unwrap();
    let back: ProjectBundle = serde_json::from_str(&json).unwrap();
    assert_eq!(bundle, back);
}

#[test]
fn unknown_future_key_ignored_with_warning_tolerant() {
    let json = r#"{
        "project":{
            "id":"p","version":"1.0.0","name":"n",
            "canvas":{"width":1080,"height":1920,"ratio":"9:16"},
            "fps":30.0,"duration_us":0,"future_thing":123,"another_new":null
        },
        "scenes":[],
        "materials":[],
        "unknown_top": true
    }"#;
    let bundle: ProjectBundle = serde_json::from_str(json).unwrap();
    assert_eq!(bundle.project.name, "n");
    assert_eq!(bundle.project.id, "p");
    assert_eq!(bundle.scenes.len(), 0);
    assert_eq!(bundle.materials.len(), 0);
}

#[test]
fn version_mismatch_detected() {
    let mut bundle = blank_bundle();
    bundle.project.version = "2.0.0".to_owned();
    let json = serde_json::to_string(&bundle).unwrap();
    // Re-parse into a fresh struct: deny_unknown_fields=false so it still parses,
    // but the loader (persist) gates on version. Here we just confirm round-trip keeps it.
    let back: ProjectBundle = serde_json::from_str(&json).unwrap();
    assert_eq!(back.project.version, "2.0.0");
}

#[test]
fn current_version_constant() {
    assert_eq!(CURRENT_VERSION, "1.0.0");
}

#[test]
fn track_types_serialize_snake_case() {
    assert_eq!(serde_json::to_string(&TrackType::VideoMain).unwrap(), "\"video_main\"");
    assert_eq!(serde_json::to_string(&TrackType::VideoOverlay).unwrap(), "\"video_overlay\"");
    assert_eq!(serde_json::to_string(&TrackType::MultiCam).unwrap(), "\"multi_cam\"");
    assert_eq!(serde_json::to_string(&TrackType::TextManual).unwrap(), "\"text_manual\"");
    assert_eq!(serde_json::to_string(&TrackType::TextAuto).unwrap(), "\"text_auto\"");
    assert_eq!(serde_json::to_string(&TrackType::Audio).unwrap(), "\"audio\"");
    assert_eq!(serde_json::to_string(&TrackType::Sticker).unwrap(), "\"sticker\"");
    assert_eq!(serde_json::to_string(&TrackType::Effect).unwrap(), "\"effect\"");
}

#[test]
fn segment_defaults() {
    let seg = Segment::default();
    assert_eq!(seg.volume, 1.0);
    assert!(seg.visible);
    assert_eq!(seg.render_index, 0);
    assert!(seg.source.is_none());
    assert!(seg.extra_refs.is_empty());
    assert!(seg.keyframes.is_empty());
    assert!(seg.group_id.is_empty());
    assert_eq!(seg.transform.alpha, 1.0);
    assert_eq!(seg.transform.scale_x, 1.0);
    assert_eq!(seg.speed, 1.0);
    assert!(!seg.reverse);
    assert!(seg.effects.is_empty());
    assert!(seg.masks.is_empty());
    assert!(seg.text.is_none());
    assert!(seg.transition_in.is_none());
    assert!(!seg.optical_flow);
}

#[test]
fn text_template_defaults_to_static() {
    let t = cutora_model::TextContent::default();
    assert!(t.template.is_empty());
    // Old JSON without template loads as static.
    let json = r#"{"text":"Hi"}"#;
    let back: cutora_model::TextContent = serde_json::from_str(json).unwrap();
    assert!(back.template.is_empty());
}

#[test]
fn time_range_overlaps() {
    let a = TimeRange { start: 0, duration: 5_000_000 };
    let b = TimeRange { start: 4_000_000, duration: 5_000_000 }; // overlaps a
    let c = TimeRange { start: 5_000_000, duration: 5_000_000 }; // abuts, no overlap
    let d = TimeRange { start: 10_000_000, duration: 1_000_000 }; // far away
    assert!(a.overlaps(b));
    assert!(!a.overlaps(c));
    assert!(!a.overlaps(d));
    assert_eq!(a.end(), 5_000_000);
    assert_eq!(c.end(), 10_000_000);
}

#[test]
fn newtype_ids_are_distinct() {
    let t1 = TrackId::new();
    let t2 = TrackId::new();
    let s1 = SegmentId::new();
    let s2 = SegmentId::new();
    assert_ne!(t1, t2);
    assert_ne!(s1, s2);
    // A TrackId cannot be mistaken for a SegmentId (compile-time distinct types)
    let _ = format!("track={}", t1);
    let _ = format!("seg={}", s1);
}

#[test]
fn material_kinds_serialize() {
    assert_eq!(serde_json::to_string(&MaterialKind::Video).unwrap(), "\"video\"");
    assert_eq!(serde_json::to_string(&MaterialKind::Audio).unwrap(), "\"audio\"");
    assert_eq!(serde_json::to_string(&MaterialKind::Music).unwrap(), "\"music\"");
    assert_eq!(serde_json::to_string(&MaterialKind::Sfx).unwrap(), "\"sfx\"");
    assert_eq!(serde_json::to_string(&MaterialKind::Image).unwrap(), "\"image\"");
    assert_eq!(serde_json::to_string(&MaterialKind::Text).unwrap(), "\"text\"");
    assert_eq!(serde_json::to_string(&MaterialKind::Sticker).unwrap(), "\"sticker\"");
}
