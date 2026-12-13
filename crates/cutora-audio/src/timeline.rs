//! Timeline audio mixer (offline, headless).
//!
//! Mixes all audio segments overlapping `[start_us, start_us + dur_us)` to
//! stereo f32 at `out_rate`. Speed/reverse/fades/volume apply in Rust so the
//! result is identical with or without FFmpeg installed; surfaces inject a
//! `decode_audio` closure (real `audio_f32` or synthetic in tests).

use cutora_animation::resolve_number_at_time;
use cutora_model::ProjectBundle;
use cutora_time::MediaTime;

/// Decode hook: returns stereo f32 at `out_rate` for `material` slice.
/// `afilter` is already applied by the provider when needed (e.g. atempo);
/// the mixer handles speed/reverse itself when the provider returns raw audio.
pub trait AudioProvider {
    /// Decode `dur_us` from `start_us` (source time) as stereo f32.
    fn decode(&self, material_id: &str, start_us: i64, dur_us: i64, out_rate: u32) -> Vec<f32>;
}

/// Mix timeline audio to interleaved stereo f32.
#[must_use]
pub fn mix_timeline_stereo<P: AudioProvider>(
    bundle: &ProjectBundle,
    provider: &P,
    start_us: i64,
    dur_us: i64,
    out_rate: u32,
) -> Vec<f32> {
    let rate = out_rate.max(1) as i64;
    let n_frames = ((dur_us.max(0) as f64 / 1_000_000.0) * rate as f64).round() as usize;
    let mut mix = vec![0.0f32; n_frames * 2];
    if n_frames == 0 {
        return mix;
    }
    let scene = match bundle.scenes.iter().find(|s| s.is_main) {
        Some(s) => s,
        None => return mix,
    };
    for track in &scene.tracks {
        // Audio lane + video lanes with audio (video files carry sound) +
        // multicam program lanes (active angle's audio mixes).
        let carries_audio = matches!(
            track.track_type,
            cutora_model::scene::TrackType::Audio
                | cutora_model::scene::TrackType::VideoMain
                | cutora_model::scene::TrackType::VideoOverlay
                | cutora_model::scene::TrackType::MultiCam
        );
        if !carries_audio || track.muted {
            continue;
        }
        for seg in &track.segments {
            if track.track_type == cutora_model::scene::TrackType::Audio && seg.volume <= 0.0 {
                // Still need keyframed volume; checked per-sample below.
            }
            let seg_end = seg.target.start + seg.target.duration;
            let win_end = start_us + dur_us;
            if seg_end <= start_us || seg.target.start >= win_end {
                continue;
            }
            // Overlap window in timeline time.
            let ov_start = seg.target.start.max(start_us);
            let ov_end = seg_end.min(win_end);
            if ov_end <= ov_start {
                continue;
            }
            if track.track_type == cutora_model::scene::TrackType::MultiCam {
                mix_multicam_slice(scene, provider, seg, ov_start, ov_end, start_us, &mut mix, n_frames, rate);
                continue;
            }
            mix_slice(provider, seg, &seg.material_id, 0, ov_start, ov_end, start_us, &mut mix, n_frames, rate);
        }
    }
    // Soft-clip to avoid hard digital distortion.
    for v in mix.iter_mut() {
        *v = soft_clip(*v);
    }
    mix
}

/// Mix one material slice for the overlap window `[ov_start, ov_end)`.
/// `src_base_extra` shifts the source mapping (multicam angle sync offset).
#[allow(clippy::too_many_arguments)]
fn mix_slice<P: AudioProvider>(
    provider: &P,
    seg: &cutora_model::scene::Segment,
    material_id: &str,
    src_base_extra: i64,
    ov_start: i64,
    ov_end: i64,
    start_us: i64,
    mix: &mut [f32],
    n_frames: usize,
    rate: i64,
) {
    let out_rate = rate as u32;
    let speed = if seg.speed.is_finite() && seg.speed > 0.0 { seg.speed } else { 1.0 };
    // Source slice needed for the overlap (with speed expansion).
    let local_start = ov_start - seg.target.start;
    let local_end = ov_end - seg.target.start;
    let mut src_start_off = (local_start as f32 / speed).round() as i64;
    let mut src_end_off = (local_end as f32 / speed).round() as i64;
    if seg.reverse {
        let src_dur = seg.source.as_ref().map(|s| s.duration).unwrap_or(seg.target.duration);
        let scaled = (src_dur as f32 / speed).round() as i64;
        let rs = scaled - src_end_off;
        let re = scaled - src_start_off;
        src_start_off = rs;
        src_end_off = re;
    }
    let src_base = seg.source.as_ref().map(|s| s.start).unwrap_or(0) + src_base_extra;
    let need_us = (src_end_off - src_start_off).max(0);
    if need_us <= 0 {
        return;
    }
    let mut pcm = provider.decode(material_id, src_base + src_start_off.max(0), need_us, out_rate);
    if pcm.len() % 2 != 0 {
        pcm.pop();
    }
    if pcm.is_empty() {
        return;
    }
    if seg.reverse {
        // Reverse per-frame (stereo pairs).
        let frames: Vec<[f32; 2]> = pcm.chunks_exact(2).map(|c| [c[0], c[1]]).collect();
        pcm = frames.iter().rev().flat_map(|f| [f[0], f[1]]).collect();
    }
    // Resample to timeline rate when speed != 1 (linear interp).
    let pcm = if (speed - 1.0).abs() > 1e-6 {
        resample_speed(&pcm, speed)
    } else {
        pcm
    };
    // Mix into the window with per-sample volume + fades.
    let dst_start_frame = ((ov_start - start_us) as f64 / 1_000_000.0 * rate as f64).round() as usize;
    let src_frames = pcm.len() / 2;
    let dst_frames = ((ov_end - ov_start) as f64 / 1_000_000.0 * rate as f64).round() as usize;
    for i in 0..dst_frames.min(src_frames) {
        let dst = dst_start_frame + i;
        if dst >= n_frames {
            break;
        }
        let clip_local = local_start + (i as i64 * 1_000_000 / rate);
        let vol = resolve_number_at_time(
            &points_for(seg, "volume"),
            MediaTime(clip_local.max(0)),
            seg.volume as f64,
        ) as f32;
        let fade = crate::fade_gain(
            clip_local,
            seg.target.duration,
            seg.fade_in_us,
            seg.fade_out_us,
            crate::FadeCurve::EqualPower,
        );
        let g = vol.max(0.0) * fade;
        mix[dst * 2] += pcm[i * 2] * g;
        mix[dst * 2 + 1] += pcm[i * 2 + 1] * g;
    }
}

/// Mix a multicam program segment: walk the group's switches inside the
/// overlap window so each sub-range decodes its active angle (+ sync offset).
#[allow(clippy::too_many_arguments)]
fn mix_multicam_slice<P: AudioProvider>(
    scene: &cutora_model::scene::Scene,
    provider: &P,
    seg: &cutora_model::scene::Segment,
    ov_start: i64,
    ov_end: i64,
    start_us: i64,
    mix: &mut [f32],
    n_frames: usize,
    rate: i64,
) {
    let Some(group) = scene.multicam.iter().find(|g| g.id == seg.group_id) else {
        return;
    };
    // Sub-range boundaries: overlap start, interior switches, overlap end.
    let mut cuts = vec![ov_start];
    let mut switches: Vec<&cutora_model::SwitchPoint> = group.switches.iter().collect();
    switches.sort_by_key(|s| s.at_us);
    for s in switches {
        if s.at_us > ov_start && s.at_us < ov_end {
            cuts.push(s.at_us);
        }
    }
    cuts.push(ov_end);
    for w in cuts.windows(2) {
        let (a, b) = (w[0], w[1]);
        if b <= a {
            continue;
        }
        let Some(angle) = group.angle(group.angle_at(a)) else {
            continue;
        };
        mix_slice(
            provider,
            seg,
            &angle.material_id,
            angle.offset_us,
            a,
            b,
            start_us,
            mix,
            n_frames,
            rate,
        );
    }
}

fn points_for(seg: &cutora_model::scene::Segment, prop: &str) -> Vec<cutora_model::keyframe::KeyframePoint> {
    seg.keyframes.iter().find(|k| k.property == prop).map(|k| k.points.clone()).unwrap_or_default()
}

/// Linear resample for speed change: speed > 1 shortens (fewer output frames).
fn resample_speed(pcm: &[f32], speed: f32) -> Vec<f32> {
    if (speed - 1.0).abs() < 1e-6 || pcm.len() < 4 {
        return pcm.to_vec();
    }
    let in_frames = pcm.len() / 2;
    let out_frames = ((in_frames as f32 / speed).round() as usize).max(1);
    let mut out = Vec::with_capacity(out_frames * 2);
    for i in 0..out_frames {
        let pos = i as f32 * speed;
        let i0 = pos.floor() as usize;
        let frac = pos - i0 as f32;
        let i1 = (i0 + 1).min(in_frames - 1);
        let i0 = i0.min(in_frames - 1);
        for c in 0..2 {
            let a = pcm[i0 * 2 + c];
            let b = pcm[i1 * 2 + c];
            out.push(a + (b - a) * frac);
        }
    }
    out
}

/// Estimate the sync offset (µs, to ADD to B's timestamps) aligning mono
/// signal `b` to mono signal `a` (both at `rate` Hz).
///
/// Searches lags in `[-max_lag_us, +max_lag_us]` for maximum normalized
/// cross-correlation. Runs coarse-to-fine (envelope at ~2k points, then full
/// resolution in a narrow window) so long files stay cheap. Returns 0 when
/// either side is silent or too short to correlate.
#[must_use]
pub fn sync_offset_samples(a: &[f32], b: &[f32], rate: u32, max_lag_us: i64) -> i64 {
    if rate == 0 || a.len() < 64 || b.len() < 64 {
        return 0;
    }
    // Silence gate: correlating silence is meaningless.
    let energy = |v: &[f32]| v.iter().map(|x| x * x).sum::<f32>();
    if energy(a) < 1e-6 || energy(b) < 1e-6 {
        return 0;
    }
    let n = a.len().min(b.len());
    let max_lag = ((max_lag_us.max(0) as f64 / 1_000_000.0) * rate as f64).round() as isize;
    let max_lag = max_lag.min(n as isize / 2).max(1);
    // Coarse: mean-absolute envelopes (~2k points) keep the peak cheap and
    // wide enough that a dense coarse search cannot skip over it.
    let block = (n / 2048).max(1);
    let env = |v: &[f32]| -> Vec<f32> {
        v[..n]
            .chunks(block)
            .map(|c| c.iter().map(|x| x.abs()).sum::<f32>() / c.len().max(1) as f32)
            .collect()
    };
    let ea = env(a);
    let eb = env(b);
    let coarse_lag = max_lag / block as isize;
    let best_coarse = best_lag(&ea, &eb, coarse_lag);
    // Refine at full resolution in a window around the coarse winner.
    let center = best_coarse * block as isize;
    let half = (block as isize * 2).max(8).min(max_lag);
    let lo = (center - half).max(-max_lag);
    let hi = (center + half).min(max_lag);
    let best_fine = best_lag_window(a, b, lo, hi);
    (best_fine as f64 / rate as f64 * 1_000_000.0).round() as i64
}

/// Normalized cross-correlation at integer lag (samples of `b`), with DC
/// removal so constant offsets cannot fake a peak. Positive lag shifts B
/// later; callers convert the winning lag to a re-aligning offset.
fn ncc_at(a: &[f32], b: &[f32], mean_a: f64, mean_b: f64, lag: isize) -> f32 {
    let n = a.len().min(b.len()) as isize;
    let (start, end) = if lag >= 0 {
        (lag, n)
    } else {
        (0, (n + lag).max(0))
    };
    if end <= start {
        return -1.0;
    }
    let mut num = 0.0f64;
    let mut ea = 0.0f64;
    let mut eb = 0.0f64;
    for i in start..end {
        let j = i - lag;
        if j < 0 {
            continue;
        }
        let x = a[i as usize] as f64 - mean_a;
        let y = b[j as usize] as f64 - mean_b;
        num += x * y;
        ea += x * x;
        eb += y * y;
    }
    if ea <= 0.0 || eb <= 0.0 {
        return -1.0;
    }
    (num / (ea * eb).sqrt()) as f32
}

fn mean(v: &[f32]) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.iter().map(|x| *x as f64).sum::<f64>() / v.len() as f64
}

/// Best lag over the full `[-max_lag, +max_lag]` range (dense).
fn best_lag(a: &[f32], b: &[f32], max_lag: isize) -> isize {
    best_lag_window(a, b, -max_lag, max_lag)
}

/// Best lag within `[lo, hi]` (dense, inclusive).
fn best_lag_window(a: &[f32], b: &[f32], lo: isize, hi: isize) -> isize {
    let ma = mean(a);
    let mb = mean(b);
    let mut best_lag = lo;
    let mut best = f32::NEG_INFINITY;
    for lag in lo..=hi {
        let r = ncc_at(a, b, ma, mb, lag);
        if r > best {
            best = r;
            best_lag = lag;
        }
    }
    best_lag
}

fn soft_clip(x: f32) -> f32 {    if x > 1.0 {
        1.0 - (1.0 / (x + 1.0))
    } else if x < -1.0 {
        -1.0 + (1.0 / (-x + 1.0))
    } else {
        x
    }
}

/// FFmpeg `atempo` chain for a speed rate (reference; offline mixer is default).
/// Returns `None` for 1.0 (no filter needed).
#[must_use]
pub fn speed_filter(speed: f32) -> Option<String> {
    if (speed - 1.0).abs() < 0.001 {
        return None;
    }
    // atempo supports 0.5..100 per instance; chain for 0.25..4.
    let mut s = speed.clamp(0.25, 4.0);
    let mut parts = Vec::new();
    while s < 0.5 {
        parts.push("atempo=0.5".to_owned());
        s /= 0.5;
    }
    while s > 100.0 {
        parts.push("atempo=100".to_owned());
        s /= 100.0;
    }
    parts.push(format!("atempo={s:.4}"));
    Some(parts.join(","))
}

#[cfg(test)]
mod tests {
    use super::*;
    use cutora_model::scene::{Scene, Segment, TimeRange, Track, TrackType};

    struct Sine {
        freq: f32,
        rate: u32,
    }

    impl AudioProvider for Sine {
        fn decode(&self, _id: &str, start_us: i64, dur_us: i64, out_rate: u32) -> Vec<f32> {
            assert_eq!(out_rate, self.rate);
            let n = ((dur_us as f64 / 1_000_000.0) * out_rate as f64).round() as usize;
            let mut out = Vec::with_capacity(n * 2);
            for i in 0..n {
                let t = (start_us as f64 / 1_000_000.0) + i as f64 / out_rate as f64;
                let v = (2.0 * std::f32::consts::PI * self.freq * t as f32).sin() * 0.5;
                out.push(v);
                out.push(v);
            }
            out
        }
    }

    fn bundle_one(seg: Segment) -> ProjectBundle {
        let mut b = ProjectBundle::default();
        b.scenes.push(Scene {
            id: "s1".into(),
            name: "main".into(),
            is_main: true,
            tracks: vec![Track {
                track_type: TrackType::Audio,
                name: "A".into(),
                segments: vec![seg],
                ..Default::default()
            }],
            ..Default::default()
        });
        b
    }

    #[test]
    fn empty_timeline_is_silence() {        let b = ProjectBundle::default();
        let out = mix_timeline_stereo(&b, &Sine { freq: 440.0, rate: 8000 }, 0, 1_000_000, 8000);
        assert_eq!(out.len(), 8000 * 2);
        assert!(out.iter().all(|&v| v == 0.0));
    }

    #[test]
    fn sine_mixes_audible() {
        let seg = Segment {
            target: TimeRange { start: 0, duration: 1_000_000 },
            material_id: "m1".into(),
            volume: 1.0,
            ..Default::default()
        };
        let b = bundle_one(seg);
        let out = mix_timeline_stereo(&b, &Sine { freq: 440.0, rate: 8000 }, 0, 1_000_000, 8000);
        assert!(out.iter().any(|&v| v.abs() > 0.1), "sine should be audible");
    }

    #[test]
    fn muted_track_is_silent() {
        let seg = Segment {
            target: TimeRange { start: 0, duration: 1_000_000 },
            material_id: "m1".into(),
            ..Default::default()
        };
        let mut b = bundle_one(seg);
        b.scenes[0].tracks[0].muted = true;
        let out = mix_timeline_stereo(&b, &Sine { freq: 440.0, rate: 8000 }, 0, 1_000_000, 8000);
        assert!(out.iter().all(|&v| v == 0.0));
    }

    #[test]
    fn speed_shortens_content() {
        let seg = Segment {
            target: TimeRange { start: 0, duration: 1_000_000 },
            material_id: "m1".into(),
            speed: 2.0,
            ..Default::default()
        };
        let b = bundle_one(seg);
        // 2x speed of a 1s source into a 1s window: only first half is real content.
        let out = mix_timeline_stereo(&b, &Sine { freq: 440.0, rate: 8000 }, 0, 1_000_000, 8000);
        assert_eq!(out.len(), 16000);
        assert!(out.iter().any(|&v| v.abs() > 0.1));
    }

    #[test]
    fn reverse_produces_different_phase() {
        let mk = |reverse| Segment {
            target: TimeRange { start: 0, duration: 500_000 },
            material_id: "m1".into(),
            reverse,
            ..Default::default()
        };
        let fwd = mix_timeline_stereo(&bundle_one(mk(false)), &Sine { freq: 440.0, rate: 8000 }, 0, 500_000, 8000);
        let rev = mix_timeline_stereo(&bundle_one(mk(true)), &Sine { freq: 440.0, rate: 8000 }, 0, 500_000, 8000);
        // Same energy, different samples.
        assert!(fwd.iter().zip(rev.iter()).any(|(&a, &b)| (a - b).abs() > 0.01));
    }

    #[test]
    fn fade_in_starts_quiet() {
        let seg = Segment {
            target: TimeRange { start: 0, duration: 1_000_000 },
            material_id: "m1".into(),
            fade_in_us: 1_000_000,
            ..Default::default()
        };
        let b = bundle_one(seg);
        let out = mix_timeline_stereo(&b, &Sine { freq: 440.0, rate: 8000 }, 0, 1_000_000, 8000);
        assert!(out[0].abs() < 0.01);
        assert!(out[out.len() - 2].abs() > 0.05);
    }

    #[test]
    fn speed_filter_chains() {
        assert_eq!(speed_filter(1.0), None);
        assert!(speed_filter(2.0).unwrap().contains("atempo=2"));
    }

    fn sine_mono(freq: f32, rate: u32, n: usize) -> Vec<f32> {
        (0..n)
            .map(|i| (2.0 * std::f32::consts::PI * freq * i as f32 / rate as f32).sin() * 0.5)
            .collect()
    }

    /// Deterministic pseudo-random signal (unique correlation peak, unlike a
    /// pure sine whose periodicity admits many equal-scoring lags).
    fn noise_mono(n: usize) -> Vec<f32> {
        let mut s = 0x12345678u32;
        (0..n)
            .map(|_| {
                s = s.wrapping_mul(1664525).wrapping_add(1013904223);
                ((s >> 9) as f32 / 8388608.0 - 1.0) * 0.5
            })
            .collect()
    }

    #[test]
    fn sync_offset_recovers_known_delay() {
        // B is A delayed by 400 samples @8kHz (50ms): aligning needs -50ms.
        let a = noise_mono(8000);
        let mut b = vec![0.0; 8000];
        b[400..].copy_from_slice(&a[..7600]);
        let off = sync_offset_samples(&a, &b, 8000, 500_000);
        assert!((off + 50_000).abs() <= 125, "offset {off}");
        // Identical signals need no shift.
        assert_eq!(sync_offset_samples(&a, &a, 8000, 500_000), 0);
    }

    #[test]
    fn sync_offset_ignores_silence_and_short_inputs() {
        assert_eq!(sync_offset_samples(&[], &[], 8000, 500_000), 0);
        assert_eq!(sync_offset_samples(&vec![0.0; 1000], &vec![0.0; 1000], 8000, 500_000), 0);
        assert_eq!(sync_offset_samples(&[0.1; 10], &[0.1; 10], 8000, 500_000), 0);
        assert_eq!(sync_offset_samples(&sine_mono(440.0, 8000, 100), &sine_mono(440.0, 8000, 100), 0, 500_000), 0);
    }

    /// Provider that plays a different frequency per material id.
    struct PerAngle {
        rate: u32,
    }

    impl AudioProvider for PerAngle {
        fn decode(&self, id: &str, start_us: i64, dur_us: i64, out_rate: u32) -> Vec<f32> {
            assert_eq!(out_rate, self.rate);
            // angle ids "a0"/"a1" map to 440Hz/880Hz; anything else silent.
            let freq = match id {
                "a0" => 440.0,
                "a1" => 880.0,
                _ => return vec![0.0; ((dur_us as f64 / 1_000_000.0) * out_rate as f64).round() as usize * 2],
            };
            let n = ((dur_us as f64 / 1_000_000.0) * out_rate as f64).round() as usize;
            let mut out = Vec::with_capacity(n * 2);
            for i in 0..n {
                let t = (start_us as f64 / 1_000_000.0) + i as f64 / out_rate as f64;
                let v = (2.0 * std::f32::consts::PI * freq * t as f32).sin() * 0.5;
                out.push(v);
                out.push(v);
            }
            out
        }
    }

    fn multicam_bundle() -> ProjectBundle {
        use cutora_model::{CamAngle, MultiCamGroup, SwitchPoint};
        let mut b = ProjectBundle::default();
        b.materials.push(cutora_model::Material {
            id: "a0".into(),
            kind: cutora_model::MaterialKind::Audio,
            path: "assets/audio/a0.wav".into(),
            duration_us: 2_000_000,
            name: "a0".into(),
            ..Default::default()
        });
        b.materials.push(cutora_model::Material {
            id: "a1".into(),
            kind: cutora_model::MaterialKind::Audio,
            path: "assets/audio/a1.wav".into(),
            duration_us: 2_000_000,
            name: "a1".into(),
            ..Default::default()
        });
        b.scenes.push(Scene {
            id: "s1".into(),
            name: "main".into(),
            is_main: true,
            tracks: vec![Track {
                track_type: TrackType::MultiCam,
                name: "CAM".into(),
                segments: vec![Segment {
                    target: TimeRange { start: 0, duration: 2_000_000 },
                    source: Some(TimeRange { start: 0, duration: 2_000_000 }),
                    group_id: "g1".into(),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            multicam: vec![MultiCamGroup {
                id: "g1".into(),
                name: "G".into(),
                angles: vec![
                    CamAngle { index: 0, name: "wide".into(), material_id: "a0".into(), offset_us: 0 },
                    CamAngle { index: 1, name: "close".into(), material_id: "a1".into(), offset_us: 0 },
                ],
                switches: vec![SwitchPoint { at_us: 0, angle: 0 }, SwitchPoint { at_us: 1_000_000, angle: 1 }],
            }],
            ..Default::default()
        });
        b
    }

    fn dominant_freq(buf: &[f32], rate: u32, start_us: i64, dur_us: i64) -> &'static str {
        // Zero-crossing estimate over the window.
        let s0 = ((start_us as f64 / 1_000_000.0) * rate as f64).round() as usize * 2;
        let n = ((dur_us as f64 / 1_000_000.0) * rate as f64).round() as usize * 2;
        let w = &buf[s0..(s0 + n).min(buf.len())];
        let mut crossings = 0;
        for p in w.chunks_exact(2).collect::<Vec<_>>().windows(2) {
            if (p[0][0] <= 0.0) != (p[1][0] <= 0.0) {
                crossings += 1;
            }
        }
        let secs = dur_us as f32 / 1_000_000.0;
        let hz = crossings as f32 / 2.0 / secs.max(0.001);
        if (hz - 440.0).abs() < (hz - 880.0).abs() { "a0" } else { "a1" }
    }

    #[test]
    fn multicam_mixes_active_angle_per_switch() {
        let b = multicam_bundle();
        let out = mix_timeline_stereo(&b, &PerAngle { rate: 8000 }, 0, 2_000_000, 8000);
        assert_eq!(out.len(), 16000 * 2);
        // First second follows angle 0 (440Hz), second follows angle 1 (880Hz).
        assert_eq!(dominant_freq(&out, 8000, 0, 1_000_000), "a0");
        assert_eq!(dominant_freq(&out, 8000, 1_000_000, 1_000_000), "a1");
    }

    #[test]
    fn multicam_missing_group_is_silent() {
        let mut b = multicam_bundle();
        b.scenes[0].multicam.clear();
        let out = mix_timeline_stereo(&b, &PerAngle { rate: 8000 }, 0, 1_000_000, 8000);
        assert!(out.iter().all(|&v| v == 0.0));
    }
}
