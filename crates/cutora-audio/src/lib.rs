//! Audio: mixer (gain/pan), fades, LUFS loudness, retime pitch-keep, timeline mix.
//! Phase 3 MVP: CPU reference implementation; HW mix wired in Phase 4.

mod fades;
mod loudness;
mod enhance;
mod retime;
mod timeline;

pub use fades::{FadeCurve, apply_fades, fade_gain};
pub use loudness::{loudness_lufs, normalize_to_lufs};
pub use enhance::{denoise_args, denoise_filter, extract_args, find_tts, tts_args, vocal_isolate, voice_args, voice_filter, IsolateMode};
pub use retime::{retime_target_duration, RetimeRate, PitchKeep, pitch_keep};
pub use timeline::{AudioProvider, mix_timeline_stereo, speed_filter, sync_offset_samples};

/// Stereo frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AudioFrame {
    pub left: f32,
    pub right: f32,
}

impl AudioFrame {
    pub const SILENCE: Self = Self { left: 0.0, right: 0.0 };
}

/// Apply linear gain + pan (-1..1) to a frame.
#[must_use]
pub fn mix_frame(frame: AudioFrame, gain: f32, pan: f32) -> AudioFrame {
    let pan = pan.clamp(-1.0, 1.0);
    let left_gain = (1.0 - pan).max(0.0);
    let right_gain = (1.0 + pan).max(0.0);
    AudioFrame {
        left: frame.left * gain * left_gain,
        right: frame.right * gain * right_gain,
    }
}

/// Mix multiple frames into one (sum, then soft-clip).
#[must_use]
pub fn mix_sum(frames: &[AudioFrame]) -> AudioFrame {
    let mut l = 0.0f32;
    let mut r = 0.0f32;
    for f in frames {
        l += f.left;
        r += f.right;
    }
    // Soft clip to avoid hard digital distortion.
    AudioFrame { left: soft_clip(l), right: soft_clip(r) }
}

#[must_use]
fn soft_clip(x: f32) -> f32 {
    if x > 1.0 {
        1.0 - (1.0 / (x + 1.0))
    } else if x < -1.0 {
        -1.0 + (1.0 / (-x + 1.0))
    } else {
        x
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pan_left_is_left() {
        let f = AudioFrame { left: 1.0, right: 1.0 };
        let out = mix_frame(f, 1.0, -1.0);
        assert!((out.right).abs() < 0.001);
        assert!((out.left - 2.0).abs() < 0.001);
    }

    #[test]
    fn mix_sum_clips() {
        let frames = vec![
            AudioFrame { left: 1.0, right: 0.0 },
            AudioFrame { left: 1.0, right: 0.0 },
        ];
        let out = mix_sum(&frames);
        assert!(out.left <= 1.0);
    }
}
