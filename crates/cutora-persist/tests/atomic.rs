use std::env::temp_dir;

use cutora_model::ProjectBundle;
use cutora_persist::save_bundle_atomic;

fn empty_bundle() -> ProjectBundle {
    ProjectBundle {
        project: cutora_model::Project {
            id: "p1".to_owned(),
            version: cutora_model::CURRENT_VERSION.to_owned(),
            name: "t".to_owned(),
            canvas: cutora_model::Canvas {
                width: 1080,
                height: 1920,
                ratio: "9:16".to_owned(),
            },
            fps: 30.0,
            duration_us: 10_000_000,
        },
        scenes: vec![],
        materials: vec![],
    }
}

#[test]
fn atomic_save_into_empty_dir_works() {
    let n = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = temp_dir().join(format!("cutcut-atomic-{}", n));
    std::fs::create_dir_all(&dir).expect("create dir");
    let bundle = empty_bundle();
    // Direct atomic save, no subdir creation.
    let r = save_bundle_atomic(&dir, &bundle);
    assert!(r.is_ok(), "atomic save failed: {:?}", r.err());
    assert!(dir.join("project.json").exists());
    assert!(dir.join("tracks.json").exists());
    assert!(dir.join("materials.json").exists());
    assert!(dir.join("keyframes.json").exists());
    // .bak should not exist on first save (nothing to back up).
    assert!(!dir.join(".bak").join("project.json").exists());
}

#[test]
fn atomic_save_overwrite_keeps_bak() {
    let n = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = temp_dir().join(format!("cutcut-atomic2-{}", n));
    std::fs::create_dir_all(&dir).expect("create dir");
    let mut bundle = empty_bundle();
    save_bundle_atomic(&dir, &bundle).expect("first save");
    bundle.project.name = "changed".to_owned();
    save_bundle_atomic(&dir, &bundle).expect("second save");
    // .bak of previous good version should exist.
    assert!(dir.join(".bak").join("project.json").exists());
    let reloaded = cutora_persist::load_bundle(&dir).expect("reload");
    assert_eq!(reloaded.project.name, "changed");
}
