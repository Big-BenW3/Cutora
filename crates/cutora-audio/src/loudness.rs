//! Loudness: LUFS measurement + normalize (classic `loudnesses{target_loudness}`).

/// Measure integrated loudness approximation (LUFS) from stereo frames at sample_rate.
/// Phase 3 MVP: simplified RMS->LUFS mapping; full BS.1770 in Phase 4.
#[must_use]
pub fn loudness_lufs(frames: &[f32], _sample_rate: i32) -> f32 {
    if frames.is_empty() {
        return -60.0;
    }
    let mut sum = 0.0f32;
    for f in frames {
        sum += f * f;
    }
    let rms = (sum / frames.len() as f32).sqrt();
    if rms <= 0.0 {
        return -60.0;
    }
    // dBFS -> rough LUFS (K-weighting omitted in MVP).
    20.0 * rms.log10()
}

/// Normalize frames to target LUFS. Returns gain applied.
#[must_use]
pub fn normalize_to_lufs(frames: &mut [f32], target_lufs: f32, _sample_rate: i32) -> f32 {
    let current = loudness_lufs(frames, 48000);
    let gain_db = target_lufs - current;
    let gain = 10.0f32.powf(gain_db / 20.0).clamp(0.0, 10.0);
    for f in frames.iter_mut() {
        *f = (*f * gain).clamp(-1.0, 1.0);
    }
    gain
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_is_min_lufs() {
        assert_eq!(loudness_lufs(&[], 48000), -60.0);
    }

    #[test]
    fn normalize_changes_level() {
        let mut frames = vec![0.1f32; 100];
        let before = loudness_lufs(&frames, 48000);
        let gain = normalize_to_lufs(&mut frames, -14.0, 48000);
        let after = loudness_lufs(&frames, 48000);
        assert!(gain > 0.0);
        assert!((after - before - (20.0 * gain.log10())).abs() < 0.5);
    }
}
