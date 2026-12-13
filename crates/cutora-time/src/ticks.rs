//! Frame math: truncate on import, round on write.

use super::{Fps, MediaTime};

/// Supported fps table.
#[must_use]
pub fn fps_list() -> &'static [f64] {
    &[24.0, 25.0, 30.0, 50.0, 60.0]
}

/// Microseconds per frame (float, display only).
#[must_use]
pub fn micros_per_frame(fps: Fps) -> f64 {
    1_000_000.0 / fps.0
}

/// Convert frame count to us by truncation (matches imported drafts).
#[must_use]
pub fn frames_to_micros_truncate(frames: i64, fps: Fps) -> i64 {
    ((frames as f64) * 1_000_000.0 / fps.0).trunc() as i64
}

/// Quantise `t` to nearest frame boundary (use on WRITE).
#[must_use]
pub fn round_to_frame(t: MediaTime, fps: Fps) -> MediaTime {
    let frames = ((t.0 as f64) * fps.0 / 1_000_000.0).round();
    MediaTime((frames * 1_000_000.0 / fps.0).round() as i64)
}
