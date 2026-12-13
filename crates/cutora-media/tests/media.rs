//! Headless tests for cutora-media: stub probe/decode backends and ports.

use cutora_media::{StubProbe, StubDecode, ProbeBackend, DecodeBackend};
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
}

#[test]
fn stub_probe_always_returns_info() {
    // Stub backend never touches the filesystem - always returns canned info.
    let probe = StubProbe;
    let info = probe.probe(&PathBuf::from("/no/such/file.mp4")).unwrap();
    assert!(info.has_video);
    assert!(info.has_audio);
    assert_eq!(info.duration_us, 10_000_000);
}

#[test]
fn stub_decode_returns_magenta_frame() {
    let decode = StubDecode;
    let asset = cutora_media::AssetId(uuid::Uuid::new_v4());
    let frame = decode.decode_frame(&asset, MediaTime(1_500_000)).unwrap();
    assert_eq!(frame.width, 1920);
    assert_eq!(frame.height, 1080);
    assert_eq!(frame.rgb24.len(), 1920 * 1080 * 3);
    // Magenta: R=255, G=0, B=255.
    assert_eq!(&frame.rgb24[0..3], &[255, 0, 255]);
}

#[test]
fn stub_decode_negative_time_errors() {
    let decode = StubDecode;
    let asset = cutora_media::AssetId(uuid::Uuid::new_v4());
    let err = decode.decode_frame(&asset, MediaTime(-1)).unwrap_err();
    assert!(format!("{err:?}").contains("Decode"));
}

#[test]
fn probe_backend_is_object_safe() {
    // Ensures the trait can be used as a trait object for headless fallback.
    let probe: Box<dyn ProbeBackend> = Box::new(StubProbe);
    let _ = probe.probe(&PathBuf::from("/fake/x.mp4")).unwrap();
    let decode: Box<dyn DecodeBackend> = Box::new(StubDecode);
    let asset = cutora_media::AssetId(uuid::Uuid::new_v4());
    let _ = decode.decode_frame(&asset, MediaTime(0)).unwrap();
}
