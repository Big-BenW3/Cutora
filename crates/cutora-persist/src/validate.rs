//! Validation: overlaps, material refs, durations.

use std::collections::HashSet;

/// Validation failure detail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationError(pub String);

/// Check overlaps (per lane), material resolution, non-negative durations.
pub fn validate_bundle(bundle: &cutora_model::ProjectBundle) -> Result<(), ValidationError> {
    let mats: HashSet<&str> = bundle.materials.iter().map(|m| m.id.as_str()).collect();
    for scene in &bundle.scenes {
        for track in &scene.tracks {
            let mut spans: Vec<(i64, i64, String)> = track
                .segments
                .iter()
                .map(|s| (s.target.start, s.target.end(), s.id.to_string()))
                .collect();
            spans.sort_by_key(|v| v.0);
            for w in spans.windows(2) {
                if w[0].1 > w[1].0 {
                    return Err(ValidationError(format!(
                        "overlap in track {}: {} vs {}",
                        track.id, w[0].2, w[1].2
                    )));
                }
            }
            for seg in &track.segments {
                if seg.target.duration < 0 {
                    return Err(ValidationError(format!("negative duration {}", seg.id)));
                }                if !seg.material_id.is_empty() && !mats.contains(seg.material_id.as_str()) {
                    return Err(ValidationError(format!(
                        "missing material {} for segment {}",
                        seg.material_id, seg.id
                    )));
                }
                if !seg.speed.is_finite() || seg.speed < 0.25 || seg.speed > 4.0 {
                    return Err(ValidationError(format!(
                        "bad speed {} for segment {} (want 0.25..4)",
                        seg.speed, seg.id
                    )));
                }
                if !seg.volume.is_finite() || seg.volume < 0.0 || seg.volume > 4.0 {
                    return Err(ValidationError(format!(
                        "bad volume {} for segment {} (want 0..4)",
                        seg.volume, seg.id
                    )));
                }
                let tr = &seg.transform;
                if !tr.alpha.is_finite() || tr.alpha < 0.0 || tr.alpha > 1.0 {
                    return Err(ValidationError(format!(
                        "bad alpha {} for segment {} (want 0..1)",
                        tr.alpha, seg.id
                    )));
                }
                if !tr.scale_x.is_finite() || tr.scale_x <= 0.0 || !tr.scale_y.is_finite() || tr.scale_y <= 0.0
                {
                    return Err(ValidationError(format!(
                        "bad scale {}/{} for segment {} (want > 0)",
                        tr.scale_x, tr.scale_y, seg.id
                    )));
                }
                if seg.fade_in_us < 0
                    || seg.fade_out_us < 0
                    || seg.fade_in_us > seg.target.duration
                    || seg.fade_out_us > seg.target.duration
                {
                    return Err(ValidationError(format!(
                        "bad fades {}/{} for segment {} (want 0..duration)",
                        seg.fade_in_us, seg.fade_out_us, seg.id
                    )));
                }
                for fx in &seg.effects {
                    if cutora_effects::lookup_builtin(&fx.effect_id).is_none() {
                        return Err(ValidationError(format!(
                            "unknown effect {} on segment {}",
                            fx.effect_id, seg.id
                        )));
                    }
                }
                if let Some(t) = seg.text.as_ref() {
                    if !cutora_textgfx::is_known_template(&t.template) {
                        return Err(ValidationError(format!(
                            "unknown text template {:?} on segment {}",
                            t.template, seg.id
                        )));
                    }
                }
                for m in &seg.masks {
                    match m.shape.to_lowercase().as_str() {
                        "circle" | "rect" | "linear" | "mirror" | "heart" | "star" => {}
                        other => {
                            return Err(ValidationError(format!(
                                "unknown mask shape {other} on segment {}",
                                seg.id
                            )));
                        }
                    }
                    if !m.width.is_finite() || !m.height.is_finite() || m.width <= 0.0 || m.height <= 0.0
                    {
                        return Err(ValidationError(format!(
                            "bad mask size {}/{} on segment {} (want > 0)",
                            m.width, m.height, seg.id
                        )));
                    }
                    if !(0.0..=1.0).contains(&m.feather) {
                        return Err(ValidationError(format!(
                            "bad mask feather {} on segment {} (want 0..1)",
                            m.feather, seg.id
                        )));
                    }
                }
                if let Some(tr) = seg.transition_in.as_ref() {
                    if tr.duration_us <= 0 {
                        return Err(ValidationError(format!(
                            "bad transition duration {} on segment {} (want > 0)",
                            tr.duration_us, seg.id
                        )));
                    }
                    if tr.duration_us > seg.target.duration {
                        return Err(ValidationError(format!(
                            "transition {}us exceeds clip duration {}us on segment {}",
                            tr.duration_us, seg.target.duration, seg.id
                        )));
                    }
                    use cutora_model::TransitionKind;
                    if !matches!(tr.kind, TransitionKind::FadeBlack | TransitionKind::FadeWhite) {
                        let neighbour = track.segments.iter().find(|n| {
                            n.visible && n.target.end() == seg.target.start && n.target.duration > 0
                        });
                        match neighbour {
                            None => {
                                return Err(ValidationError(format!(
                                    "transition {:?} on segment {} needs an abutting left neighbour",
                                    tr.kind, seg.id
                                )));
                            }
                            Some(n) if tr.duration_us > n.target.duration => {
                                return Err(ValidationError(format!(
                                    "transition {}us exceeds neighbour duration {}us on segment {}",
                                    tr.duration_us, n.target.duration, seg.id
                                )));
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
        // Multicam groups: unique ids, unique angle indexes, known switch
        // angles, existing angle materials, and every referenced group exists.
        {
            let mut seen_groups = std::collections::HashSet::new();
            for g in &scene.multicam {
                if !seen_groups.insert(g.id.as_str()) {
                    return Err(ValidationError(format!(
                        "duplicate multicam group {}",
                        g.id
                    )));
                }
                let mut seen_angles = std::collections::HashSet::new();
                for a in &g.angles {
                    if !seen_angles.insert(a.index) {
                        return Err(ValidationError(format!(
                            "duplicate angle {} in multicam group {}",
                            a.index, g.id
                        )));
                    }
                    if !a.material_id.is_empty() && !mats.contains(a.material_id.as_str()) {
                        return Err(ValidationError(format!(
                            "missing material {} for multicam angle {} in group {}",
                            a.material_id, a.index, g.id
                        )));
                    }
                }
                for s in &g.switches {
                    if s.at_us < 0 {
                        return Err(ValidationError(format!(
                            "negative switch time in multicam group {}",
                            g.id
                        )));
                    }
                    if !g.angles.iter().any(|a| a.index == s.angle) {
                        return Err(ValidationError(format!(
                            "unknown angle {} in multicam group {} switches",
                            s.angle, g.id
                        )));
                    }
                }
            }
            for track in &scene.tracks {
                if track.track_type == cutora_model::scene::TrackType::MultiCam {
                    for seg in &track.segments {
                        if !seg.group_id.is_empty()
                            && !scene.multicam.iter().any(|g| g.id == seg.group_id)
                        {
                            return Err(ValidationError(format!(
                                "missing multicam group {} for segment {}",
                                seg.group_id, seg.id
                            )));
                        }
                    }
                }
            }
        }
    }
    Ok(())
}
