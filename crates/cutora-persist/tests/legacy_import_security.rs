//! Headless tests for legacy draft import security + shape handling.
//! Uses `legacy_import_str` (pure, no disk I/O).

use cutora_persist::legacy_import_str;
use std::path::Path;

#[test]
fn absolute_draft_paths_never_leak_into_bundle() {
    // Hostile draft with absolute Windows cache paths everywhere.
    let draft = serde_json::json!({
        "id": "evil",
        "version": "360000",
        "fps": 30.0,
        "duration": 5000000,
        "canvas_config": {"width": 1080, "height": 1920, "ratio": "9:16"},
        "tracks": [{
            "type": "video", "attribute": 0, "flag": 0, "name": "MAIN",
            "segments": [{
                "id": "s1",
                "material_id": "vid-1",
                "target_timerange": {"start": 0, "duration": 5000000},
                "source_timerange": {"start": 0, "duration": 5000000},
                "extra_material_refs": ["C:\\Users\\Victim\\AppData\\Local\\OtherEditor\\secret.mp4"]
            }]
        }],
        "materials": {
            "videos": [{
                "id": "vid-1",
                "path": "C:\\Users\\Victim\\AppData\\Local\\OtherEditor\\secret.mp4",
                "duration": 5000000
            }]
        }
    });
    let report =
        legacy_import_str(&serde_json::to_string(&draft).unwrap(), Path::new("draft_content.json"))
            .unwrap();
    // No absolute path may appear anywhere in the imported bundle.
    let json = serde_json::to_string(&report.bundle).unwrap();
    assert!(!json.contains("C:\\"), "absolute path leaked: {json}");
    assert!(!json.contains("Victim"), "absolute path leaked: {json}");
    // Material id is kept so the timeline still opens with a placeholder warning.
    assert_eq!(report.bundle.scenes[0].tracks[0].segments[0].material_id, "vid-1");
    assert!(!report.warnings.is_empty());
}

#[test]
fn malformed_draft_errors_clearly() {
    let err = legacy_import_str("not json at all", Path::new("draft_content.json")).unwrap_err();
    assert!(format!("{err:?}").contains("Decode"));
}

#[test]
fn empty_tracks_import_opens() {
    let draft = serde_json::json!({
        "id": "empty", "version": "360000", "fps": 30.0, "duration": 0,
        "tracks": []
    });
    let report =
        legacy_import_str(&serde_json::to_string(&draft).unwrap(), Path::new("draft_content.json"))
            .unwrap();
    assert_eq!(report.bundle.scenes.len(), 1);
    assert!(report.bundle.scenes[0].tracks.is_empty());
}
