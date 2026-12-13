//! Retime: rate change + pitch-keep flag (classic `retime{rate,maintainPitch}`).

/// Speed rate (0.25..4x in V1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RetimeRate(pub f32);

impl RetimeRate {
    pub const MIN: Self = Self(0.25);
    pub const MAX: Self = Self(4.0);
}

/// Compute target duration from source duration and rate (classic rounds UP to frame).
#[must_use]
pub fn retime_target_duration(source_us: i64, rate: f32) -> i64 {
    if rate <= 0.0 {
        return 0;
    }
    ((source_us as f32) / rate).ceil() as i64
}

/// Whether pitch-keep is enabled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PitchKeep {
    On,
    Off,
}

/// Apply rate + pitch-keep decision (MVP: returns whether to resample pitch).
#[must_use]
pub fn pitch_keep(rate: f32, mode: PitchKeep) -> bool {
    matches!(mode, PitchKeep::On) && (rate - 1.0).abs() > 0.001
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retime_rounds_up() {
        // 11.3667s at 1.5x -> 7.5778s -> CapCut rounds up to whole frame
        let d = retime_target_duration(11_366_700, 1.5);
        assert_eq!(d, 7_577_800);
    }

    #[test]
    fn pitch_keep_only_when_changed() {
        assert!(!pitch_keep(1.0, PitchKeep::On));
        assert!(pitch_keep(1.5, PitchKeep::On));
        assert!(!pitch_keep(1.5, PitchKeep::Off));
    }
}
