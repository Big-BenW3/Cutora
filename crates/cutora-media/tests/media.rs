//! Headless tests for cutora-media: stub probe/decode backends and ports.

use cutora_media::{DecodeBackend, ProbeBackend, StubDecode, StubProbe, ThumbBackend, WaveBackend};
use cutora_time::MediaTime;
use std::path::PathBuf;

#[test]
fn stub_probe_returns_canned_info() {
    let probe = StubProbe;
    let info = probe.probe(&PathBuf::from("/fake/video.mp4")).unwrap();
    assert!(info.has_video);
    assert!(info.has_audio);
    assert_eq!(info.duration_us, 10_000_000);
    assert_eq!(info.video_stream().unwrap().codec, "h264-stub");
    assert_eq!(info.video_stream().unwrap().width, Some(1920));
    assert_eq!(info.video_stream().unwrap().height, Some(1080));
    assert_eq!(info.path, PathBuf::from("/fake/video.mp4"));
}

#[test]
fn stub_decode_returns_magenta_frame() {
    let decode = StubDecode;
    let frame = decode
        .decode_frame(&PathBuf::from("/fake/video.mp4"), MediaTime(1_500_000))
        .unwrap();
    assert_eq!(frame.width, 1920);
    assert_eq!(frame.height, 1080);
    assert_eq!(frame.rgb24.len(), 1920 * 1080 * 3);
    // Magenta: R=255, G=0, B=255.
    assert_eq!(&frame.rgb24[0..3], &[255, 0, 255]);
}

#[test]
fn stub_decode_negative_time_errors() {
    let decode = StubDecode;
    let err = decode
        .decode_frame(&PathBuf::from("/fake/video.mp4"), MediaTime(-1))
        .unwrap_err();
    assert!(format!("{err:?}").contains("Decode"));
}

#[test]
fn stub_thumb_and_waves_work() {
    let decode = StubDecode;
    let dir = std::env::temp_dir().join(format!(
        "cutora-stub-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("thumb.png");
    decode
        .thumb(&PathBuf::from("/fake/video.mp4"), MediaTime(0), &out)
        .unwrap();
    assert!(out.exists());
    let peaks = decode.waves(&PathBuf::from("/fake/audio.wav"), 16).unwrap();
    assert_eq!(peaks.len(), 16);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn probe_backend_is_object_safe() {
    // Ensures the trait can be used as a trait object for headless fallback.
    let probe: Box<dyn ProbeBackend> = Box::new(StubProbe);
    let _ = probe.probe(&PathBuf::from("/fake/x.mp4")).unwrap();
    let decode: Box<dyn DecodeBackend> = Box::new(StubDecode);
    let _ = decode
        .decode_frame(&PathBuf::from("/fake/x.mp4"), MediaTime(0))
        .unwrap();
}
