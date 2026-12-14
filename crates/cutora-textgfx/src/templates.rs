//! Animated text templates (kinetic typography).
//!
//! V1 templates are entrance animations over the first 500ms of a clip:
//! `pop`, `fade`, `slide-up`, `slide-left`, `bounce`, `typewriter`.
//! Empty template = static. All math is pure (headless-tested); the
//! compositor applies alpha + vertical/slide offset + typewriter reveal.

/// Entrance duration in us.
pub const ENTRANCE_US: i64 = 500_000;

/// All template ids (including static "").
#[must_use]
pub fn list_templates() -> Vec<(&'static str, &'static str)> {
    vec![
        ("", "Static (no animation)"),
        ("pop", "Pop-in: scale up with overshoot"),
        ("fade", "Fade-in: alpha ramp"),
        ("slide-up", "Slide up + fade"),
        ("slide-left", "Slide from right + fade"),
        ("bounce", "Bounce up + settle"),
        ("typewriter", "Reveal characters left to right"),
    ]
}

/// True when `name` is a known template id (empty = static).
#[must_use]
pub fn is_known_template(name: &str) -> bool {
    matches!(name, "" | "pop" | "fade" | "slide-up" | "slide-left" | "bounce" | "typewriter")
}

/// Progress 0..1 of the entrance given clip-local time.
#[must_use]
pub fn entrance_progress(local_us: i64) -> f32 {
    (local_us as f32 / ENTRANCE_US as f32).clamp(0.0, 1.0)
}

/// Alpha 0..1 + vertical offset in px (at `size_px` scale) for a template.
/// `bounce` overshoots via a damped sine; `pop` eases out cubic.
#[must_use]
pub fn alpha_and_rise(template: &str, progress: f32) -> (f32, f32) {
    let p = progress.clamp(0.0, 1.0);
    match template {
        "fade" => (p, 0.0),
        "slide-up" => (p, (1.0 - p) * 40.0),
        "slide-left" => (p, 0.0),
        "pop" => {
            let e = 1.0 - (1.0 - p).powi(3);
            (e, 0.0)
        }
        "bounce" => {
            // Damped bounce: 1 - |cos| * (1-p)^2, alpha follows progress.
            let bounce = 1.0 - (p * std::f32::consts::PI * 2.0).cos().abs() * (1.0 - p) * (1.0 - p);
            (p, (1.0 - bounce) * 30.0)
        }
        _ => (1.0, 0.0),
    }
}

/// Characters to reveal for `typewriter` at progress `p` (empty template = all).
#[must_use]
pub fn typewriter_reveal(text: &str, template: &str, progress: f32) -> String {
    if template != "typewriter" {
        return text.to_owned();
    }
    let n = text.chars().count();
    if n == 0 {
        return String::new();
    }
    let show = (progress.clamp(0.0, 1.0) * n as f32).ceil() as usize;
    text.chars().take(show.max(1)).collect()
}

/// Slide-left horizontal offset in px (0 for other templates).
#[must_use]
pub fn slide_left_offset(template: &str, progress: f32, canvas_w: u32) -> i32 {
    if template != "slide-left" {
        return 0;
    }
    ((1.0 - progress.clamp(0.0, 1.0)) * canvas_w as f32 * 0.25) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_templates_cover_catalogue() {
        let list = list_templates();
        assert_eq!(list.len(), 7);
        for (id, desc) in &list {
            assert!(!desc.is_empty());
            assert!(is_known_template(id));
        }
        assert!(!is_known_template("swirl"));
    }

    #[test]
    fn fade_ramps_alpha() {
        let (a0, _) = alpha_and_rise("fade", 0.0);
        let (a1, _) = alpha_and_rise("fade", 1.0);
        assert!(a0 < 0.01);
        assert!((a1 - 1.0).abs() < 1e-6);
    }

    #[test]
    fn pop_eases_out() {
        let (a_half, _) = alpha_and_rise("pop", 0.5);
        // Cubic ease-out: 0.875 at halfway.
        assert!((a_half - 0.875).abs() < 0.01);
    }

    #[test]
    fn slide_up_rises() {
        let (_, r0) = alpha_and_rise("slide-up", 0.0);
        let (_, r1) = alpha_and_rise("slide-up", 1.0);
        assert!(r0 > 30.0 && r1.abs() < 1e-6);
    }

    #[test]
    fn typewriter_reveals_progressively() {
        let t = "Hello";
        assert_eq!(typewriter_reveal(t, "typewriter", 0.0).len(), 1);
        assert_eq!(typewriter_reveal(t, "typewriter", 1.0), "Hello");
        assert_eq!(typewriter_reveal(t, "", 0.0), "Hello");
        assert_eq!(typewriter_reveal(t, "fade", 0.5), "Hello");
    }

    #[test]
    fn slide_left_moves_from_right() {
        assert!(slide_left_offset("slide-left", 0.0, 400) > 50);
        assert_eq!(slide_left_offset("slide-left", 1.0, 400), 0);
        assert_eq!(slide_left_offset("fade", 0.0, 400), 0);
    }
}
