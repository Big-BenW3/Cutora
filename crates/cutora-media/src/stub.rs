//! Stub backend: canned probe info + solid-color frame.
//! Always compiled; used by tests and headless CI.

use crate::{AssetId, DecodeBackend, Frame, MediaError, ProbeBackend, ProbeInfo, Result, StreamInfo};
use cutora_time::MediaTime;
use std::path::{Path, PathBuf};

pub struct StubProbe;
pub struct StubDecode;

impl ProbeBackend for StubProbe {
    fn probe(&self, _path: &Path) -> Result<ProbeInfo> {
        // Stub backend: returns canned info without touching the filesystem.
        Ok(ProbeInfo {
            path: PathBuf::from("/fake/video.mp4"),
            duration_us: 10_000_000,
            streams: vec![StreamInfo {
                index: 0,
                codec: "h264-stub".to_owned(),
                width: Some(1920),
                height: Some(1080),
                sample_rate: None,
                channels: None,
                duration_us: Some(10_000_000),
            }],
            has_video: true,
            has_audio: true,
        })
    }
}

impl DecodeBackend for StubDecode {
    fn decode_frame(&self, _asset: &AssetId, at: MediaTime) -> Result<Frame> {
        if at.as_micros() < 0 {
            return Err(MediaError::Decode("negative time".to_owned()));
        }
        Ok(Frame {
            width: 1920,
            height: 1080,
            // magenta test frame so preview is visually distinguishable
            rgb24: {
                let mut v = Vec::with_capacity(1920 * 1080 * 3);
                for _ in 0..(1920 * 1080) {
                    v.extend_from_slice(&[0xFF, 0x00, 0xFF]);
                }
                v
            },
        })
    }
}
