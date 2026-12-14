//! Preview math — canvas fit + transport label. Pure, headless-tested.
//!
//! The wgpu surface itself lives behind `gui`; this module owns the numbers:
//! fit-height from width + canvas ratio, and the `MM:SS:FF` timecode label.

/// Fit height for a preview width given the canvas ratio.
#[must_use]
pub fn fit_height(width: u32, canvas_w: u32, canvas_h: u32) -> u32 {
    if canvas_w == 0 {
        return width;
    }
    (width as f64 * canvas_h as f64 / canvas_w as f64).round() as u32
}

/// Transport timecode label `MM:SS:FF` at `fps`.
#[must_use]
pub fn timecode_label(playhead_us: i64, fps: f32) -> String {
    let fps = if fps.is_finite() && fps > 0.0 { fps } else { 30.0 };
    let total_sec = (playhead_us.max(0) as f64 / 1_000_000.0).floor() as i64;
    let mm = total_sec / 60;
    let ss = total_sec % 60;
    let frac = (playhead_us.max(0) as f64 / 1_000_000.0) - total_sec as f64;
    let ff = (frac * fps as f64).floor() as i64;
    format!("{mm:02}:{ss:02}:{ff:02}")
}

/// Clamp a fit percentage to the preview range.
#[must_use]
pub fn clamp_fit(pct: f32) -> f32 {
    pct.clamp(10.0, 400.0)
}

/// Preview canvas dimensions for an aspect label given a base width.
/// Pure helper so the transport selector stays headless-tested.
#[must_use]
pub fn aspect_dimensions(aspect: &str, base_w: u32) -> (u32, u32) {
    match aspect {
        "9:16" => (base_w * 9 / 16.max(1), base_w),
        "1:1" => (base_w, base_w),
        "4:3" => (base_w, base_w * 3 / 4.max(1)),
        _ => (base_w, base_w * 9 / 16.max(1)),
    }
}

/// Full transport label `time / duration`.
#[must_use]
pub fn transport_label(playhead_us: i64, duration_us: i64, fps: f32) -> String {
    format!(
        "{} / {}",
        timecode_label(playhead_us, fps),
        timecode_label(duration_us, fps)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_height_keeps_ratio() {
        assert_eq!(fit_height(540, 1080, 1920), 960);
        assert_eq!(fit_height(960, 1920, 1080), 540);
        assert_eq!(fit_height(540, 1080, 1080), 540);
    }

    #[test]
    fn timecode_formats() {
        assert_eq!(timecode_label(0, 30.0), "00:00:00");
        assert_eq!(timecode_label(7_400_000, 30.0), "00:07:12");
        assert_eq!(timecode_label(-100, 30.0), "00:00:00");
        assert_eq!(timecode_label(65_000_000, 30.0), "01:05:00");
    }

    #[test]
    fn fit_clamps() {
        assert_eq!(clamp_fit(0.0), 10.0);
        assert_eq!(clamp_fit(9999.0), 400.0);
        assert_eq!(clamp_fit(100.0), 100.0);
    }

    #[test]
    fn aspect_and_transport_helpers() {
        assert_eq!(aspect_dimensions("16:9", 160), (160, 90));
        assert_eq!(aspect_dimensions("9:16", 90), (50, 90));
        assert_eq!(aspect_dimensions("1:1", 100), (100, 100));
        assert_eq!(transport_label(0, 30_000_000, 30.0), "00:00:00 / 00:30:00");
    }
}
