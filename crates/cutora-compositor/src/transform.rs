//! Keyframed transform evaluation (clip-local time).
//!
//! Property paths: `transform.x|y|scale_x|scale_y|rotation|alpha`, `volume`,
//! `speed` is NOT keyframable in V1 (static per clip).

use crate::Transform;
use cutora_animation::resolve_number_at_time;
use cutora_model::scene::Segment;
use cutora_time::MediaTime;

/// Evaluate the render transform + alpha + volume for `seg` at clip-local `local_us`.
pub fn eval_transform(seg: &Segment, local_us: i64) -> (Transform, f32, f32) {
    let t = MediaTime(local_us.max(0));
    let kf = |prop: &str| seg.keyframes.iter().find(|k| k.property == prop).map(|k| k.points.as_slice()).unwrap_or(&[]);
    let x = resolve_number_at_time(kf("transform.x"), t, seg.transform.x as f64) as f32;
    let y = resolve_number_at_time(kf("transform.y"), t, seg.transform.y as f64) as f32;
    let scale_x = resolve_number_at_time(kf("transform.scale_x"), t, seg.transform.scale_x as f64) as f32;
    let scale_y = resolve_number_at_time(kf("transform.scale_y"), t, seg.transform.scale_y as f64) as f32;
    let rotation = resolve_number_at_time(kf("transform.rotation"), t, seg.transform.rotation_deg as f64) as f32;
    let alpha = resolve_number_at_time(kf("transform.alpha"), t, seg.transform.alpha as f64) as f32;
    let alpha = resolve_number_at_time(kf("alpha"), t, alpha as f64) as f32;
    let volume = resolve_number_at_time(kf("volume"), t, seg.volume as f64) as f32;
    // Static flips (not keyframable in V1).
    let tr = Transform {
        scale: [scale_x.max(0.001), scale_y.max(0.001)],
        position: [x, y],
        rotation_deg: rotation,
        flip_h: seg.transform.flip_h,
        flip_v: seg.transform.flip_v,
    };
    (tr, alpha.clamp(0.0, 1.0), volume.max(0.0))
}

/// Linear fade multiplier 0..1 at clip-local `local_us`.
#[must_use]
pub fn fade_factor(seg: &Segment, local_us: i64) -> f32 {
    let mut f = 1.0f32;
    if seg.fade_in_us > 0 && local_us < seg.fade_in_us {
        f *= local_us as f32 / seg.fade_in_us as f32;
    }
    let tail = seg.target.duration - local_us;
    if seg.fade_out_us > 0 && tail < seg.fade_out_us {
        f *= (tail.max(0) as f32) / seg.fade_out_us as f32;
    }
    f.clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cutora_model::keyframe::{Keyframe, KeyframePoint};

    #[test]
    fn static_transform_passes_through() {
        let mut seg = Segment::default();
        seg.transform.x = 0.25;
        seg.transform.scale_x = 2.0;
        let (tr, alpha, vol) = eval_transform(&seg, 0);
        assert!((tr.position[0] - 0.25).abs() < 1e-6);
        assert!((tr.scale[0] - 2.0).abs() < 1e-6);
        assert_eq!(alpha, 1.0);
        assert_eq!(vol, 1.0);
    }

    #[test]
    fn keyframed_x_interpolates() {
        let seg = Segment {
            keyframes: vec![Keyframe {
                property: "transform.x".into(),
                material_id: String::new(),
                points: vec![
                    KeyframePoint { at_us: 0, values: vec![0.0], curve: "line".into() },
                    KeyframePoint { at_us: 1_000_000, values: vec![1.0], curve: "line".into() },
                ],
            }],
            ..Default::default()
        };
        let (tr, _, _) = eval_transform(&seg, 500_000);
        assert!((tr.position[0] - 0.5).abs() < 0.01, "{tr:?}");
    }

    #[test]
    fn fade_ramps() {
        let seg = Segment {
            target: cutora_model::scene::TimeRange { start: 0, duration: 1_000_000 },
            fade_in_us: 250_000,
            fade_out_us: 250_000,
            ..Default::default()
        };
        assert!((fade_factor(&seg, 125_000) - 0.5).abs() < 0.01);
        assert_eq!(fade_factor(&seg, 500_000), 1.0);
        assert!((fade_factor(&seg, 875_000) - 0.5).abs() < 0.01);
    }
}
