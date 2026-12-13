//! Headless integration tests for cutora-audio: mixer, fades, loudness, retime.

use cutora_audio::{mix_frame, mix_sum, AudioFrame, fade_gain, FadeCurve, apply_fades,
                   loudness_lufs, normalize_to_lufs, retime_target_duration, RetimeRate,
                   PitchKeep, pitch_keep};

#[test]
fn mixer_identity_gain() {
    let f = AudioFrame { left: 0.5, right: 0.25 };
    let out = mix_frame(f, 1.0, 0.0);
    assert!((out.left - 0.5).abs() < 0.001);
    assert!((out.right - 0.25).abs() < 0.001);
}

#[test]
fn mixer_pan_left() {
    let f = AudioFrame { left: 1.0, right: 1.0 };
    let out = mix_frame(f, 1.0, -1.0);
    assert!(out.right.abs() < 0.001);
    assert!((out.left - 2.0).abs() < 0.001);
}

#[test]
fn mixer_pan_right() {
    let f = AudioFrame { left: 1.0, right: 1.0 };
    let out = mix_frame(f, 1.0, 1.0);
    assert!(out.left.abs() < 0.001);
    assert!((out.right - 2.0).abs() < 0.001);
}

#[test]
fn mixer_gain_scales() {
    let f = AudioFrame { left: 1.0, right: 1.0 };
    let out = mix_frame(f, 0.5, 0.0);
    assert!((out.left - 0.5).abs() < 0.001);
    assert!((out.right - 0.5).abs() < 0.001);
}

#[test]
fn mixer_sum_soft_clips() {
    let frames = vec![
        AudioFrame { left: 1.0, right: 0.0 },
        AudioFrame { left: 1.0, right: 0.0 },
        AudioFrame { left: 1.0, right: 0.0 },
    ];
    let out = mix_sum(&frames);
    assert!(out.left <= 1.0, "sum should soft-clip to <= 1.0, got {}", out.left);
    assert!(out.left > 0.5);
}

#[test]
fn fade_linear_in_out() {
    assert!((fade_gain(0, 1_000_000, 1_000_000, 0, FadeCurve::Linear)).abs() < 0.001);
    assert!((fade_gain(500_000, 1_000_000, 1_000_000, 0, FadeCurve::Linear) - 0.5).abs() < 0.001);
    assert!((fade_gain(1_000_000, 1_000_000, 1_000_000, 0, FadeCurve::Linear) - 1.0).abs() < 0.001);
    assert!((fade_gain(1_000_000, 1_000_000, 0, 1_000_000, FadeCurve::Linear)).abs() < 0.001);
    assert!((fade_gain(500_000, 1_000_000, 0, 1_000_000, FadeCurve::Linear) - 0.5).abs() < 0.001);
}

#[test]
fn fade_equal_power() {
    let ep = fade_gain(500_000, 1_000_000, 1_000_000, 0, FadeCurve::EqualPower);
    let lin = fade_gain(500_000, 1_000_000, 1_000_000, 0, FadeCurve::Linear);
    // Equal-power at midpoint = sin(pi/4) = 0.707, linear = 0.5.
    assert!((ep - 0.707).abs() < 0.01, "ep={ep}");
    assert!((lin - 0.5).abs() < 0.001);
    assert!(ep > lin);
}

#[test]
fn apply_fades_scales_buffer() {
    let sample_rate = 50_000;
    let dur_us = 1_000_000; // 1 second
    let n_samples = (dur_us * sample_rate / 1_000_000) as usize; // 48000 samples
    let mut buf = vec![1.0f32; n_samples];
    // Fade out over the whole duration: start full, end silent.
    apply_fades(&mut buf, dur_us, 0, dur_us, FadeCurve::Linear);
    assert!((buf[0] - 1.0).abs() < 0.001);
    assert!(buf[n_samples - 1].abs() < 0.001);
}

#[test]
fn loudness_silence_min() {
    assert_eq!(loudness_lufs(&[], 48000), -60.0);
    assert_eq!(loudness_lufs(&[0.0, 0.0], 48000), -60.0);
}

#[test]
fn loudness_full_scale() {
    let lufs = loudness_lufs(&[1.0, 1.0], 48000);
    assert!((lufs - 0.0).abs() < 0.01, "full scale should be ~0 dBFS, got {lufs}");
}

#[test]
fn normalize_to_target_changes_level() {
    let mut frames = vec![0.1f32; 1000];
    let before = loudness_lufs(&frames, 48000);
    let gain = normalize_to_lufs(&mut frames, -14.0, 48000);
    assert!(gain > 0.0);
    let after = loudness_lufs(&frames, 48000);
    let expected = before + 20.0 * gain.log10();
    assert!((after - expected).abs() < 0.5, "after={after} expected={expected}");
    // No clipping.
    for f in &frames {
        assert!((*f).abs() <= 1.0);
    }
}

#[test]
fn retime_target_duration_computes() {
    // 11.3667s at 1.5x -> 7.5778s, CapCut rounds up.
    let d = retime_target_duration(11_366_700, 1.5);
    assert_eq!(d, 7_577_800);
    // 10s at 2x -> 5s.
    assert_eq!(retime_target_duration(10_000_000, 2.0), 5_000_000);
    // 10s at 0.25x -> 40s.
    assert_eq!(retime_target_duration(10_000_000, 0.25), 40_000_000);
    // rate 0 -> 0.
    assert_eq!(retime_target_duration(10_000_000, 0.0), 0);
}

#[test]
fn retime_rate_bounds() {
    assert!((RetimeRate::MIN.0 - 0.25).abs() < 0.001);
    assert!((RetimeRate::MAX.0 - 4.0).abs() < 0.001);
}

#[test]
fn pitch_keep_only_when_rate_changes() {
    assert!(!pitch_keep(1.0, PitchKeep::On));
    assert!(!pitch_keep(1.0, PitchKeep::Off));
    assert!(pitch_keep(1.5, PitchKeep::On));
    assert!(!pitch_keep(1.5, PitchKeep::Off));
    assert!(pitch_keep(0.5, PitchKeep::On));
}
