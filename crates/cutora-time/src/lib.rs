//! Time: integer microseconds, frame-quantised on WRITE.
//!
//! 1s = 1_000_000 us. Storage is always `i64` us. Parsers accept
//! `s / ms / us / frames@fps / timecode HH:MM:SS:FF`.

mod parse;
mod ticks;

pub use parse::parse_time;
pub use ticks::{fps_list, frames_to_micros_truncate, micros_per_frame, round_to_frame};

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Integer microseconds on the timeline.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default,
)]
#[serde(transparent)]
pub struct MediaTime(pub i64);

/// Frames-per-second as float with validation.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Fps(pub f64);

/// Errors for time parsing / construction.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum TimeError {
    /// Input string could not be parsed.
    #[error("cannot parse time {0:?}")]
    Parse(String),
    /// Fps value invalid.
    #[error("bad fps {0}")]
    BadFps(String),
    /// Arithmetic overflow.
    #[error("time overflow")]
    Overflow,
}

impl Fps {
    /// Common editing frame rates.
    pub const F24: Self = Self(24.0);
    /// Common editing frame rates.
    pub const F25: Self = Self(25.0);
    /// Common editing frame rates.
    pub const F30: Self = Self(30.0);
    /// Common editing frame rates.
    pub const F50: Self = Self(50.0);
    /// Common editing frame rates.
    pub const F60: Self = Self(60.0);

    /// Validate fps > 0 and finite.
    pub fn new(v: f64) -> Result<Self, TimeError> {
        if v.is_finite() && v > 0.0 {
            Ok(Self(v))
        } else {
            Err(TimeError::BadFps(format!("{v}")))
        }
    }

    /// Raw value.
    #[must_use]
    pub fn value(self) -> f64 {
        self.0
    }
}

impl MediaTime {
    /// Zero time.
    pub const ZERO: Self = Self(0);
    /// One second.
    pub const SECOND: Self = Self(1_000_000);

    /// Construct from raw microseconds.
    #[must_use]
    pub fn from_micros(us: i64) -> Self {
        Self(us)
    }

    /// Raw microseconds.
    #[must_use]
    pub fn as_micros(self) -> i64 {
        self.0
    }

    /// Seconds as f64 (display / conversion only, never storage).
    #[must_use]
    pub fn as_secs_f64(self) -> f64 {
        self.0 as f64 / 1_000_000.0
    }

    /// From seconds, rounded to nearest us.
    #[must_use]
    pub fn from_secs_f64(s: f64) -> Self {
        Self((s * 1_000_000.0).round() as i64)
    }

    /// Quantise to nearest frame boundary for `fps`.
    #[must_use]
    pub fn round_to_frame(self, fps: Fps) -> Self {
        round_to_frame(self, fps)
    }

    /// Parse user string (`6.5s`, `250ms`, `9000us`, `12f@30`, `00:00:07:12`).
    ///
    /// # Errors
    /// Returns [`TimeError::Parse`] on bad input.
    pub fn parse(s: &str, default_fps: Fps) -> Result<Self, TimeError> {
        parse_time(s, default_fps)
    }
}

impl std::fmt::Display for MediaTime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}us", self.0)
    }
}

impl std::ops::Add for MediaTime {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Self(self.0.saturating_add(rhs.0))
    }
}

impl std::ops::Sub for MediaTime {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        Self(self.0.saturating_sub(rhs.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_40_at_30() {
        let us = frames_to_micros_truncate(40, Fps::F30);
        assert!((us - 1_333_333).abs() <= 1, "got {us}");
    }

    #[test]
    fn frames_185_at_30_truncates() {
        // 185 * 1e6 / 30 = 6166666.66 -> CapCut truncates -> 6166666
        assert_eq!(frames_to_micros_truncate(185, Fps::F30), 6_166_666);
    }

    #[test]
    fn parse_round_trip() {
        let fps = Fps::F30;
        for s in ["6.5s", "250ms", "9000us", "12f@30", "00:00:07:12", "0s"] {
            let t = MediaTime::parse(s, fps).expect("parse");
            assert!(t.as_micros() >= 0, "{s}");
        }
        assert_eq!(MediaTime::parse("6.5s", fps).unwrap(), MediaTime(6_500_000));
        assert_eq!(MediaTime::parse("12f@30", fps).unwrap().as_micros(), 400_000);
    }
}
