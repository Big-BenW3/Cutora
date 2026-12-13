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
        // Audio lane + video lanes with audio (video files carry sound).
        let carries_audio = matches!(
            track.track_type,
            cutora_model::scene::TrackType::Audio
                | cutora_model::scene::TrackType::VideoMain
                | cutora_model::scene::TrackType::VideoOverlay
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
            let src_base = seg.source.as_ref().map(|s| s.start).unwrap_or(0);
            let need_us = (src_end_off - src_start_off).max(0);
            if need_us <= 0 {
                continue;
            }
            let mut pcm = provider.decode(&seg.material_id, src_base + src_start_off.max(0), need_us, out_rate);
            if pcm.len() % 2 != 0 {
                pcm.pop();
            }
            if pcm.is_empty() {
                continue;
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
    }
    // Soft-clip to avoid hard digital distortion.
    for v in mix.iter_mut() {
        *v = soft_clip(*v);
    }
    mix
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

fn soft_clip(x: f32) -> f32 {
    if x > 1.0 {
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
        });
        b
    }

    #[test]
    fn empty_timeline_is_silence() {
        let b = ProjectBundle::default();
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
}
