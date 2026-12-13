//! Stub backend: canned probe info + solid-color frame.
//! Always compiled; used by tests and headless CI.

use crate::{DecodeBackend, Frame, MediaError, ProbeBackend, ProbeInfo, Result, StreamInfo, ThumbBackend, WaveBackend};
use cutora_time::MediaTime;
use std::path::Path;

pub struct StubProbe;
pub struct StubDecode;

impl ProbeBackend for StubProbe {
    fn probe(&self, path: &Path) -> Result<ProbeInfo> {
        Ok(ProbeInfo {
            path: path.to_path_buf(),
            duration_us: 10_000_000,
            streams: vec![StreamInfo {
                index: 0,
                codec: "h264-stub".to_owned(),
                width: Some(1920),
                height: Some(1080),
                sample_rate: None,
                channels: None,
                duration_us: Some(10_000_000),
                fps: Some(30.0),
            }],
            has_video: true,
            has_audio: true,
        })
    }
}

impl DecodeBackend for StubDecode {
    fn decode_frame(&self, _path: &Path, at: MediaTime) -> Result<Frame> {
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

impl ThumbBackend for StubDecode {
    fn thumb(&self, _path: &Path, at: MediaTime, out: &Path) -> Result<()> {
        let frame = self.decode_frame(_path, at)?;
        let img: image::RgbImage =
            image::ImageBuffer::from_raw(frame.width, frame.height, frame.rgb24).ok_or_else(|| {
                MediaError::Decode("stub buffer mismatch".to_owned())
            })?;
        img.save(out).map_err(|e| MediaError::Io {
            path: out.to_path_buf(),
            source: std::io::Error::new(std::io::ErrorKind::Other, e.to_string()),
        })
    }
}

impl WaveBackend for StubDecode {
    fn waves(&self, _path: &Path, samples: usize) -> Result<Vec<f32>> {
        Ok(vec![0.5; samples])
    }
}
