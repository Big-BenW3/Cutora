//! Fades: fade-in / fade-out duration in us, curve types.

/// Fade curve shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FadeCurve {
    Linear,
    /// Equal-power (classic audio fade).
    EqualPower,
}

/// Apply fade to a frame at position `pos_us` within a segment of `dur_us`.
/// Returns gain 0..1.
#[must_use]
pub fn fade_gain(pos_us: i64, dur_us: i64, fade_in_us: i64, fade_out_us: i64, curve: FadeCurve) -> f32 {
    let pos = pos_us.clamp(0, dur_us.max(1));
    let mut gain = 1.0f32;
    if fade_in_us > 0 && pos < fade_in_us {
        let f = pos as f32 / fade_in_us as f32;
        gain *= match curve {
            FadeCurve::Linear => f,
            FadeCurve::EqualPower => (f * std::f32::consts::PI / 2.0).sin(),
        };
    }
    if fade_out_us > 0 && pos > dur_us - fade_out_us {
        let f = (dur_us - pos) as f32 / fade_out_us as f32;
        gain *= match curve {
            FadeCurve::Linear => f,
            FadeCurve::EqualPower => (f * std::f32::consts::PI / 2.0).sin(),
        };
    }
    gain.clamp(0.0, 1.0)
}

/// Apply fade gains to a buffer of frames.
pub fn apply_fades(frames: &mut [f32], dur_us: i64, fade_in_us: i64, fade_out_us: i64, curve: FadeCurve) {
    for (i, frame) in frames.iter_mut().enumerate() {
        let pos_us = (i as i64) * (1_000_000 / 48_000); // assume 48kHz for MVP
        *frame *= fade_gain(pos_us, dur_us, fade_in_us, fade_out_us, curve);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fade_in_starts_silent() {
        let g = fade_gain(0, 1_000_000, 1_000_000, 0, FadeCurve::Linear);
        assert!((g).abs() < 0.001);
    }

    #[test]
    fn fade_in_ends_full() {
        let g = fade_gain(1_000_000, 1_000_000, 1_000_000, 0, FadeCurve::Linear);
        assert!((g - 1.0).abs() < 0.001);
    }

    #[test]
    fn fade_out_ends_silent() {
        let g = fade_gain(1_000_000, 1_000_000, 0, 1_000_000, FadeCurve::Linear);
        assert!((g).abs() < 0.001);
    }
}
