//! Timeline ops: trim / split / move / add / delete / snap / ripple / retime.

pub mod reactor;
pub mod ripple;
pub mod snap;

use cutora_model::{ProjectBundle, SegmentId, TrackId};
use cutora_time::Fps;

use super::commands::{Command, Edge};
use super::EditorError;

fn find_seg_mut(
    bundle: &mut ProjectBundle,
    seg: SegmentId,
) -> Option<(
    usize,
    usize,
    usize,
    cutora_model::scene::TrackType,
    bool,
)> {
    for (si, scene) in bundle.scenes.iter().enumerate() {
        for (ti, track) in scene.tracks.iter().enumerate() {
            for (ci, s) in track.segments.iter().enumerate() {
                if s.id == seg {
                    return Some((si, ti, ci, track.track_type, track.locked));
                }
            }
        }
    }
    None
}

/// Validate a head transition at `(si, ti, ci)` (durations + abutment).
/// Fades never need a neighbour; dissolve/wipe kinds need an abutting,
/// visible left neighbour on the same lane.
fn check_transition(
    bundle: &ProjectBundle,
    si: usize,
    ti: usize,
    ci: usize,
) -> Result<(), EditorError> {
    let track = &bundle.scenes[si].tracks[ti];
    let s = &track.segments[ci];
    let Some(tr) = s.transition_in.as_ref() else {
        return Ok(());
    };
    if tr.duration_us <= 0 {
        return Err(EditorError::Invalid(
            "transition duration must be > 0 (fix: pass a positive duration_us)".to_owned(),
        ));
    }
    if tr.duration_us > s.target.duration {
        return Err(EditorError::Invalid(format!(
            "transition {}us exceeds clip duration {}us (fix: shorten the transition or lengthen the clip)",
            tr.duration_us, s.target.duration
        )));
    }
    use cutora_model::TransitionKind;
    let needs_neighbour = !matches!(
        tr.kind,
        TransitionKind::FadeBlack | TransitionKind::FadeWhite
    );
    if needs_neighbour {
        let abuts = ci > 0 && {
            let prev = &track.segments[ci - 1];
            prev.visible && prev.target.end() == s.target.start && prev.target.duration > 0
        };
        if !abuts {
            return Err(EditorError::Invalid(format!(
                "transition {:?} needs an abutting left neighbour (fix: butt a clip against this clip's head, or use fade_black/fade_white)",
                tr.kind
            )));
        }
        let prev = &track.segments[ci - 1];
        if tr.duration_us > prev.target.duration {
            return Err(EditorError::Invalid(format!(
                "transition {}us exceeds neighbour duration {}us (fix: shorten the transition)",
                tr.duration_us, prev.target.duration
            )));
        }
    }
    Ok(())
}

/// Apply one command (batch recurses, single undo step handled by manager).
pub fn apply(bundle: &mut ProjectBundle, cmd: Command, fps: Fps) -> Result<(), EditorError> {
    match cmd {
        Command::Batch(cmds) => {
            for c in cmds {
                apply(bundle, c, fps)?;
            }
            Ok(())
        }
        Command::Trim { seg, edge, to_us } => {
            let to_us = cutora_time::MediaTime(to_us).round_to_frame(fps).0;
            let loc = find_seg_mut(bundle, seg).ok_or(EditorError::SegmentNotFound(seg))?;
            if loc.4 {
                let track_id = bundle.scenes[loc.0].tracks[loc.1].id;
                return Err(EditorError::TrackLocked(track_id));
            }
            let s = &mut bundle.scenes[loc.0].tracks[loc.1].segments[loc.2];
            let speed = if s.speed.is_finite() && s.speed > 0.0 { s.speed } else { 1.0 };
            match edge {
                Edge::Head => {
                    let old_start = s.target.start;
                    let delta = to_us - old_start;
                    if delta == 0 {
                        return Ok(());
                    }
                    let new_dur = s.target.duration - delta;
                    if new_dur <= 0 {
                        return Err(EditorError::Invalid("trim empties clip".to_owned()));
                    }
                    s.target.start = to_us;
                    s.target.duration = new_dur;
                    // The head transition zone shrinks with the head.
                    if let Some(tr) = s.transition_in.as_mut() {
                        tr.duration_us -= delta;
                        if tr.duration_us <= 0 {
                            s.transition_in = None;
                        }
                    }
                    // Source mapping is speed-scaled; reverse trims the other end.
                    if let Some(src) = s.source.as_mut() {
                        let src_delta = (delta as f64 * speed as f64).round() as i64;
                        if s.reverse {
                            // Timeline head = source tail: shrink from the tail.
                            src.duration -= src_delta;
                        } else {
                            src.start += src_delta;
                            src.duration -= src_delta;
                        }
                        if src.duration < 0 {
                            src.duration = 0;
                        }
                    }
                }
                Edge::Tail => {
                    let new_end = to_us;
                    let new_dur = new_end - s.target.start;
                    if new_dur <= 0 {
                        return Err(EditorError::Invalid("trim empties clip".to_owned()));
                    }
                    let delta = new_dur - s.target.duration;
                    s.target.duration = new_dur;
                    // The head transition must still fit inside the clip.
                    if let Some(tr) = s.transition_in.as_mut() {
                        tr.duration_us = tr.duration_us.min(new_dur);
                    }
                    if let Some(src) = s.source.as_mut() {
                        let src_delta = (delta as f64 * speed as f64).round() as i64;
                        if s.reverse {
                            // Timeline tail = source head: grow/shrink the head.
                            src.start -= src_delta;
                            src.duration += src_delta;
                        } else {
                            src.duration += src_delta;
                        }
                        if src.duration < 0 {
                            src.duration = 0;
                        }
                    }
                }
            }
            Ok(())
        }
        Command::Split { seg, at_us } => {
            let at_us = cutora_time::MediaTime(at_us).round_to_frame(fps).0;
            let loc = find_seg_mut(bundle, seg).ok_or(EditorError::SegmentNotFound(seg))?;
            if loc.4 {
                let track_id = bundle.scenes[loc.0].tracks[loc.1].id;
                return Err(EditorError::TrackLocked(track_id));
            }
            let track = &mut bundle.scenes[loc.0].tracks[loc.1];
            let orig = track.segments[loc.2].clone();
            if at_us <= orig.target.start || at_us >= orig.target.end() {
                return Err(EditorError::Invalid("split point outside clip".to_owned()));
            }
            let speed = if orig.speed.is_finite() && orig.speed > 0.0 { orig.speed } else { 1.0 };
            let was_reverse = orig.reverse;
            let left_dur = at_us - orig.target.start;
            let right_dur = orig.target.end() - at_us;
            // Timeline durations map to source via speed.
            let left_src_dur = (left_dur as f64 * speed as f64).round() as i64;
            let right_src_dur = (right_dur as f64 * speed as f64).round() as i64;
            let mut left = orig.clone();
            left.target.duration = left_dur;
            // The head transition stays with the left piece, clamped to it.
            if let Some(tr) = left.transition_in.as_mut() {
                tr.duration_us = tr.duration_us.min(left_dur);
            }
            let mut right = orig;
            right.id = SegmentId::new();
            right.target.start = at_us;
            right.target.duration = right_dur;
            // The right piece starts fresh: no inherited head transition.
            right.transition_in = None;
            match (left.source.as_mut(), right.source.as_mut()) {
                (Some(lsrc), Some(rsrc)) => {
                    if was_reverse {
                        // Reversed: early timeline = late source.
                        // Left (early) takes the tail slice, right (late) the head slice.
                        lsrc.start += right_src_dur;
                        lsrc.duration = left_src_dur;
                        rsrc.duration = right_src_dur;
                    } else {
                        lsrc.duration = left_src_dur;
                        rsrc.start += left_src_dur;
                        rsrc.duration = right_src_dur;
                    }
                }
                _ => {}
            }
            // Split keyframes at the cut: points before the cut stay left (rebased
            // to left-local), points at/after move right (rebased to right-local).
            for kf in left.keyframes.iter_mut() {
                kf.points.retain(|p| p.at_us < left_dur);
            }
            for kf in right.keyframes.iter_mut() {
                let mut kept = Vec::new();
                for p in kf.points.drain(..) {
                    if p.at_us >= left_dur {
                        let mut np = p;
                        np.at_us -= left_dur;
                        kept.push(np);
                    }
                }
                kf.points = kept;
            }
            right.keyframes.retain(|k| !k.points.is_empty());
            track.segments[loc.2] = left;
            track.segments.insert(loc.2 + 1, right);
            track.segments.sort_by_key(|s| s.target.start);
            Ok(())
        }
        Command::Move { seg, to_us, to_track } => {
            let to_us = cutora_time::MediaTime(to_us).round_to_frame(fps).0;
            let loc = find_seg_mut(bundle, seg).ok_or(EditorError::SegmentNotFound(seg))?;
            // Snapshot when a transition rides along: a move that breaks its
            // abutment is rejected and the bundle is restored untouched.
            let backup = bundle.scenes[loc.0].tracks[loc.1].segments[loc.2]
                .transition_in
                .is_some()
                .then(|| bundle.clone());
            if let Some(dst) = to_track {
                // Cross-track move.
                let moving = bundle.scenes[loc.0].tracks[loc.1].segments[loc.2].clone();
                let dur = moving.target.duration;
                if would_overlap(bundle, loc.0, dst, to_us, dur, Some(seg)) {
                    return Err(EditorError::OverlapRejected("destination occupied".to_owned()));
                }
                bundle.scenes[loc.0].tracks[loc.1].segments.remove(loc.2);
                let dst_loc = find_track_mut(bundle, dst).ok_or(EditorError::TrackNotFound(dst))?;
                let mut m = moving;
                m.target.start = to_us;
                bundle.scenes[dst_loc.0].tracks[dst_loc.1].segments.push(m);
                bundle.scenes[dst_loc.0].tracks[dst_loc.1]
                    .segments
                    .sort_by_key(|s| s.target.start);
            } else {
                let dur = bundle.scenes[loc.0].tracks[loc.1].segments[loc.2].target.duration;
                let track_id = bundle.scenes[loc.0].tracks[loc.1].id;
                if would_overlap(bundle, loc.0, track_id, to_us, dur, Some(seg)) {
                    return Err(EditorError::OverlapRejected("destination occupied".to_owned()));
                }
                bundle.scenes[loc.0].tracks[loc.1].segments[loc.2].target.start = to_us;
                bundle.scenes[loc.0].tracks[loc.1].segments.sort_by_key(|s| s.target.start);
            }
            // Re-validate a riding transition at its new spot.
            if backup.is_some() {
                let loc2 = find_seg_mut(bundle, seg).ok_or(EditorError::SegmentNotFound(seg))?;
                if let Err(e) = check_transition(bundle, loc2.0, loc2.1, loc2.2) {
                    if let Some(b) = backup {
                        *bundle = b;
                    }
                    return Err(e);
                }
            }
            Ok(())
        }
        Command::Add { track, seg } => {
            let loc = find_track_mut(bundle, track).ok_or(EditorError::TrackNotFound(track))?;
            if bundle.scenes[loc.0].tracks[loc.1].locked {
                return Err(EditorError::TrackLocked(track));
            }
            let quantised = seg.target.quantised(fps);
            if would_overlap(
                bundle,
                loc.0,
                track,
                quantised.start,
                quantised.duration,
                None,
            ) {
                return Err(EditorError::OverlapRejected("insert overlaps".to_owned()));
            }
            let mut seg = seg;
            seg.target = quantised;
            let seg_id = seg.id;
            let needs_check = seg.transition_in.is_some();
            bundle.scenes[loc.0].tracks[loc.1].segments.push(seg);
            bundle.scenes[loc.0].tracks[loc.1]
                .segments
                .sort_by_key(|s| s.target.start);
            // A pasted clip may carry a transition: validate abutment at the
            // insert point, removing the clip again on failure (no partials).
            if needs_check {
                let ci = bundle.scenes[loc.0].tracks[loc.1]
                    .segments
                    .iter()
                    .position(|s| s.id == seg_id);
                if let Some(ci) = ci {
                    if let Err(e) = check_transition(bundle, loc.0, loc.1, ci) {
                        bundle.scenes[loc.0].tracks[loc.1].segments.remove(ci);
                        return Err(e);
                    }
                }
            }
            Ok(())
        }
        Command::Delete { seg, ripple: rp } => {
            let loc = find_seg_mut(bundle, seg).ok_or(EditorError::SegmentNotFound(seg))?;
            let removed = bundle.scenes[loc.0].tracks[loc.1].segments.remove(loc.2);
            if rp {
                ripple::close_gap(
                    &mut bundle.scenes[loc.0].tracks[loc.1],
                    removed.target.start,
                    removed.target.duration,
                );
            }
            Ok(())
        }
        Command::KeyframeSet { seg, property, at_us, values } => {
            let loc = find_seg_mut(bundle, seg).ok_or(EditorError::SegmentNotFound(seg))?;
            let s = &mut bundle.scenes[loc.0].tracks[loc.1].segments[loc.2];
            let at_us = cutora_time::MediaTime(at_us).round_to_frame(fps).0 - s.target.start;
            let at_us = at_us.max(0);
            match s.keyframes.iter_mut().find(|k| k.property == property) {
                Some(kf) => {
                    match kf.points.iter_mut().find(|p| p.at_us == at_us) {
                        Some(p) => p.values = values,
                        None => kf.points.push(cutora_model::KeyframePoint {
                            at_us,
                            values,
                            curve: "line".to_owned(),
                        }),
                    }
                    kf.points.sort_by_key(|p| p.at_us);
                }
                None => s.keyframes.push(cutora_model::Keyframe {
                    property,
                    material_id: String::new(),
                    points: vec![cutora_model::KeyframePoint {
                        at_us,
                        values,
                        curve: "line".to_owned(),
                    }],
                }),
            }
            Ok(())
        }
        Command::KeyframeClear { seg, property } => {
            let loc = find_seg_mut(bundle, seg).ok_or(EditorError::SegmentNotFound(seg))?;
            let s = &mut bundle.scenes[loc.0].tracks[loc.1].segments[loc.2];
            let before = s.keyframes.len();
            s.keyframes.retain(|k| k.property != property);
            if s.keyframes.len() == before {
                return Err(EditorError::Invalid(format!("no keyframes for {property}")));
            }
            Ok(())
        }
        Command::TrackAdd { track, track_type, name } => {
            let scene_idx = bundle
                .scenes
                .iter()
                .position(|s| s.is_main)
                .unwrap_or(0);
            let scene = bundle.scenes.get_mut(scene_idx).ok_or_else(|| {
                EditorError::Invalid("no scenes in project".to_owned())
            })?;
            if scene.tracks.iter().any(|t| t.id == track) {
                return Err(EditorError::Invalid("track id already exists".to_owned()));
            }
            scene.tracks.push(cutora_model::scene::Track {
                id: track,
                track_type,
                name,
                muted: false,
                hidden: false,
                locked: false,
                segments: Vec::new(),
            });
            Ok(())
        }
        Command::TrackRemove { track } => {
            let loc = find_track_mut(bundle, track).ok_or(EditorError::TrackNotFound(track))?;
            if bundle.scenes[loc.0].tracks[loc.1].track_type
                == cutora_model::scene::TrackType::VideoMain
            {
                return Err(EditorError::Invalid("cannot remove the main lane".to_owned()));
            }
            bundle.scenes[loc.0].tracks.remove(loc.1);
            Ok(())
        }
        Command::EffectAttach { seg, effect_id } => {
            let loc = find_seg_mut(bundle, seg).ok_or(EditorError::SegmentNotFound(seg))?;
            let s = &mut bundle.scenes[loc.0].tracks[loc.1].segments[loc.2];
            let norm = cutora_effects::normalize_effect_id(&effect_id).to_owned();
            let def = cutora_effects::lookup_builtin(&norm).ok_or_else(|| {
                EditorError::Invalid(format!(
                    "unknown effect {effect_id} (fix: use chroma-key, background-blur, background-remove, grade, gaussian-blur or bloom)"
                ))
            })?;
            // extra_refs stays as the legacy companion list.
            let ref_name = format!("effect:{norm}");
            if !s.extra_refs.iter().any(|e| e == &ref_name) {
                s.extra_refs.push(ref_name);
            }
            // Real stack entry with definition defaults (idempotent).
            if !s.effects.iter().any(|e| cutora_effects::normalize_effect_id(&e.effect_id) == norm) {
                let mut params = std::collections::HashMap::new();
                for p in &def.params {
                    if let cutora_effects::ParamDef::Number { key, default, .. } = p {
                        params.insert(key.clone(), *default);
                    }
                }
                // Chroma/background need RGB channel keys (default green).
                if norm == "chroma-key" || norm == "background-blur" || norm == "background-remove" {
                    params.entry("key_r".into()).or_insert(0.0);
                    params.entry("key_g".into()).or_insert(1.0);
                    params.entry("key_b".into()).or_insert(0.0);
                }
                s.effects.push(cutora_model::EffectInstance {
                    effect_id: norm,
                    params,
                    enabled: true,
                    ..Default::default()
                });
            }
            Ok(())
        }
        Command::EffectDetach { seg, effect_id } => {
            let loc = find_seg_mut(bundle, seg).ok_or(EditorError::SegmentNotFound(seg))?;
            let s = &mut bundle.scenes[loc.0].tracks[loc.1].segments[loc.2];
            let norm = cutora_effects::normalize_effect_id(&effect_id);
            let before_fx = s.effects.len();
            s.effects.retain(|e| cutora_effects::normalize_effect_id(&e.effect_id) != norm);
            let ref_name = format!("effect:{norm}");
            let ref_alt = effect_id.clone();
            let before_refs = s.extra_refs.len();
            s.extra_refs.retain(|e| e != &ref_name && e != &ref_alt);
            if s.effects.len() == before_fx && s.extra_refs.len() == before_refs {
                return Err(EditorError::Invalid(format!("effect {effect_id} not attached")));
            }
            Ok(())
        }
        Command::MaterialAdd { material } => {
            if bundle.materials.iter().any(|m| m.id == material.id) {
                return Err(EditorError::Invalid(format!(
                    "material id {} already registered",
                    material.id
                )));
            }
            bundle.materials.push(material);
            Ok(())
        }
        Command::MaterialRemove { id } => {
            let before = bundle.materials.len();
            bundle.materials.retain(|m| m.id != id);
            if bundle.materials.len() == before {
                return Err(EditorError::Invalid(format!("material {id} not found")));
            }
            Ok(())
        }
        Command::SetTransform { seg, x, y, scale_x, scale_y, rotation_deg, alpha, flip_h, flip_v } => {
            let loc = find_seg_mut(bundle, seg).ok_or(EditorError::SegmentNotFound(seg))?;
            if loc.4 {
                let track_id = bundle.scenes[loc.0].tracks[loc.1].id;
                return Err(EditorError::TrackLocked(track_id));
            }
            let s = &mut bundle.scenes[loc.0].tracks[loc.1].segments[loc.2];
            if let Some(v) = x { s.transform.x = v.clamp(-2.0, 2.0); }
            if let Some(v) = y { s.transform.y = v.clamp(-2.0, 2.0); }
            if let Some(v) = scale_x {
                if v <= 0.0 || !v.is_finite() {
                    return Err(EditorError::Invalid("scale_x must be > 0".to_owned()));
                }
                s.transform.scale_x = v.clamp(0.01, 10.0);
            }
            if let Some(v) = scale_y {
                if v <= 0.0 || !v.is_finite() {
                    return Err(EditorError::Invalid("scale_y must be > 0".to_owned()));
                }
                s.transform.scale_y = v.clamp(0.01, 10.0);
            }
            if let Some(v) = rotation_deg { s.transform.rotation_deg = v.clamp(-360.0, 360.0); }
            if let Some(v) = alpha {
                if !v.is_finite() || v < 0.0 || v > 1.0 {
                    return Err(EditorError::Invalid("alpha must be 0..1".to_owned()));
                }
                s.transform.alpha = v;
            }
            if let Some(v) = flip_h { s.transform.flip_h = v; }
            if let Some(v) = flip_v { s.transform.flip_v = v; }
            Ok(())
        }
        Command::SetSpeed { seg, speed } => {
            if !speed.is_finite() || speed < 0.25 || speed > 4.0 {
                return Err(EditorError::Invalid("speed must be 0.25..4".to_owned()));
            }
            let loc = find_seg_mut(bundle, seg).ok_or(EditorError::SegmentNotFound(seg))?;
            if loc.4 {
                let track_id = bundle.scenes[loc.0].tracks[loc.1].id;
                return Err(EditorError::TrackLocked(track_id));
            }
            bundle.scenes[loc.0].tracks[loc.1].segments[loc.2].speed = speed;
            Ok(())
        }
        Command::SetReverse { seg, reverse } => {
            let loc = find_seg_mut(bundle, seg).ok_or(EditorError::SegmentNotFound(seg))?;
            if loc.4 {
                let track_id = bundle.scenes[loc.0].tracks[loc.1].id;
                return Err(EditorError::TrackLocked(track_id));
            }
            bundle.scenes[loc.0].tracks[loc.1].segments[loc.2].reverse = reverse;
            Ok(())
        }
        Command::SetOpticalFlow { seg, optical_flow } => {
            let loc = find_seg_mut(bundle, seg).ok_or(EditorError::SegmentNotFound(seg))?;
            if loc.4 {
                let track_id = bundle.scenes[loc.0].tracks[loc.1].id;
                return Err(EditorError::TrackLocked(track_id));
            }
            bundle.scenes[loc.0].tracks[loc.1].segments[loc.2].optical_flow = optical_flow;
            Ok(())
        }
        Command::SetVolume { seg, volume } => {
            if !volume.is_finite() || volume < 0.0 || volume > 4.0 {
                return Err(EditorError::Invalid("volume must be 0..4".to_owned()));
            }
            let loc = find_seg_mut(bundle, seg).ok_or(EditorError::SegmentNotFound(seg))?;
            bundle.scenes[loc.0].tracks[loc.1].segments[loc.2].volume = volume;
            Ok(())
        }
        Command::SetFade { seg, fade_in_us, fade_out_us } => {
            let loc = find_seg_mut(bundle, seg).ok_or(EditorError::SegmentNotFound(seg))?;
            let s = &mut bundle.scenes[loc.0].tracks[loc.1].segments[loc.2];
            if let Some(v) = fade_in_us {
                if v < 0 || v > s.target.duration {
                    return Err(EditorError::Invalid("fade_in_us out of range".to_owned()));
                }
                s.fade_in_us = v;
            }
            if let Some(v) = fade_out_us {
                if v < 0 || v > s.target.duration {
                    return Err(EditorError::Invalid("fade_out_us out of range".to_owned()));
                }
                s.fade_out_us = v;
            }
            Ok(())
        }
        Command::SetVisible { seg, visible } => {
            let loc = find_seg_mut(bundle, seg).ok_or(EditorError::SegmentNotFound(seg))?;
            bundle.scenes[loc.0].tracks[loc.1].segments[loc.2].visible = visible;
            Ok(())
        }
        Command::EffectSet { seg, effect_id, params, curves, lut, enabled } => {
            let loc = find_seg_mut(bundle, seg).ok_or(EditorError::SegmentNotFound(seg))?;
            let norm = cutora_effects::normalize_effect_id(&effect_id).to_owned();
            let def = cutora_effects::lookup_builtin(&norm).ok_or_else(|| {
                EditorError::Invalid(format!("unknown effect {effect_id}"))
            })?;
            let validated = cutora_effects::validate_params(&def, &params);
            // Curve validation (hsl-curves): known channels, flat [x,y,...]
            // polylines with sorted x in 0..1.
            for (key, pts) in &curves {
                if key != "sat" && key != "lum" {
                    return Err(EditorError::Invalid(format!(
                        "unknown curve {key:?} (fix: use \"sat\" or \"lum\")"
                    )));
                }
                if pts.len() < 4 || pts.len() % 2 != 0 {
                    return Err(EditorError::Invalid(format!(
                        "curve {key:?} needs an even list of [x, y, ...] with at least 2 points"
                    )));
                }
                let mut prev_x = f64::NEG_INFINITY;
                for pair in pts.chunks_exact(2) {
                    let (x, y) = (pair[0], pair[1]);
                    if !x.is_finite() || !y.is_finite() {
                        return Err(EditorError::Invalid(format!(
                            "curve {key:?} has a non-finite point"
                        )));
                    }
                    if !(0.0..=1.0).contains(&x) || !(0.0..=1.0).contains(&y) {
                        return Err(EditorError::Invalid(format!(
                            "curve {key:?} point ({x}, {y}) out of 0..1 (fix: clamp the points)"
                        )));
                    }
                    if x < prev_x {
                        return Err(EditorError::Invalid(format!(
                            "curve {key:?} x values must be sorted ascending"
                        )));
                    }
                    prev_x = x;
                }
            }
            // LUT validation: name + extension only (existence is checked by the
            // surface, which knows the job dir; render skips missing files).
            if let Some(lut) = &lut {
                let file = std::path::Path::new(lut)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("");
                if file.is_empty() || !file.to_lowercase().ends_with(".cube") {
                    return Err(EditorError::Invalid(format!(
                        "bad LUT {lut:?} (fix: use a file name ending in .cube, e.g. \"film.cube\")"
                    )));
                }
            }
            let s = &mut bundle.scenes[loc.0].tracks[loc.1].segments[loc.2];
            match s.effects.iter_mut().find(|e| cutora_effects::normalize_effect_id(&e.effect_id) == norm) {
                Some(e) => {
                    e.params = validated;
                    e.curves = curves;
                    if let Some(lut) = lut {
                        e.lut = lut;
                    }
                    e.enabled = enabled;
                }
                None => {
                    s.effects.push(cutora_model::EffectInstance {
                        effect_id: norm.clone(),
                        params: validated,
                        curves,
                        lut: lut.unwrap_or_default(),
                        enabled,
                        ..Default::default()
                    });
                    let ref_name = format!("effect:{norm}");
                    if !s.extra_refs.iter().any(|e| e == &ref_name) {
                        s.extra_refs.push(ref_name);
                    }
                }
            }
            Ok(())
        }
        Command::MaskAdd { seg, mask } => {
            if mask.width <= 0.0 || mask.height <= 0.0 || !mask.width.is_finite() || !mask.height.is_finite() {
                return Err(EditorError::Invalid("mask width/height must be > 0".to_owned()));
            }
            if !(0.0..=1.0).contains(&mask.feather) || !(0.0..=0.5).contains(&mask.round_corner) {
                return Err(EditorError::Invalid("mask feather must be 0..1, round_corner 0..0.5".to_owned()));
            }
            let loc = find_seg_mut(bundle, seg).ok_or(EditorError::SegmentNotFound(seg))?;
            bundle.scenes[loc.0].tracks[loc.1].segments[loc.2].masks.push(mask);
            Ok(())
        }
        Command::MaskClear { seg } => {
            let loc = find_seg_mut(bundle, seg).ok_or(EditorError::SegmentNotFound(seg))?;
            bundle.scenes[loc.0].tracks[loc.1].segments[loc.2].masks.clear();
            Ok(())
        }
        Command::SetTransition { seg, transition } => {
            let loc = find_seg_mut(bundle, seg).ok_or(EditorError::SegmentNotFound(seg))?;
            if loc.4 {
                let track_id = bundle.scenes[loc.0].tracks[loc.1].id;
                return Err(EditorError::TrackLocked(track_id));
            }
            // Swap in, validate, swap back on failure: a rejected transition
            // must leave the bundle untouched (no partial mutation).
            let old = bundle.scenes[loc.0].tracks[loc.1].segments[loc.2].transition_in.clone();
            bundle.scenes[loc.0].tracks[loc.1].segments[loc.2].transition_in = transition;
            if let Err(e) = check_transition(bundle, loc.0, loc.1, loc.2) {
                bundle.scenes[loc.0].tracks[loc.1].segments[loc.2].transition_in = old;
                return Err(e);
            }
            Ok(())
        }
        Command::SetText { seg, text } => {
            if let Some(t) = &text {
                if !cutora_textgfx::is_known_template(&t.template) {
                    return Err(EditorError::Invalid(format!(
                        "unknown text template {:?} (fix: use {} )",
                        t.template,
                        cutora_textgfx::list_templates()
                            .iter()
                            .map(|(id, _)| if id.is_empty() { "static" } else { id })
                            .collect::<Vec<_>>()
                            .join("|")
                    )));
                }
                if t.size_px <= 0.0 || !t.size_px.is_finite() {
                    return Err(EditorError::Invalid(
                        "text size_px must be > 0 (fix: pass --size 64)".to_owned(),
                    ));
                }
            }
            let loc = find_seg_mut(bundle, seg).ok_or(EditorError::SegmentNotFound(seg))?;
            bundle.scenes[loc.0].tracks[loc.1].segments[loc.2].text = text;
            Ok(())
        }
        Command::SetGroup { seg, group_id } => {
            let loc = find_seg_mut(bundle, seg).ok_or(EditorError::SegmentNotFound(seg))?;
            if !group_id.is_empty() {
                // The group must exist (empty clears to a plain clip).
                let si = loc.0;
                if !bundle.scenes[si].multicam.iter().any(|g| g.id == group_id) {
                    return Err(EditorError::Invalid(format!(
                        "unknown multicam group {group_id:?} (fix: create it with multicam-create first)"
                    )));
                }
            }
            bundle.scenes[loc.0].tracks[loc.1].segments[loc.2].group_id = group_id;
            Ok(())
        }
        Command::MultiCamCreate { group_id, name } => {
            let si = main_scene_idx(bundle)
                .ok_or_else(|| EditorError::Invalid("no scenes in project".to_owned()))?;
            if bundle.scenes[si].multicam.iter().any(|g| g.id == group_id) {
                return Err(EditorError::Invalid(format!(
                    "multicam group {group_id:?} already exists"
                )));
            }
            bundle.scenes[si].multicam.push(cutora_model::MultiCamGroup {
                id: group_id,
                name,
                angles: Vec::new(),
                switches: Vec::new(),
            });
            Ok(())
        }
        Command::MultiCamAddAngle { group_id, index, name, material_id, offset_us } => {
            let (si, gi) = find_group_mut(bundle, &group_id).ok_or_else(|| {
                EditorError::Invalid(format!(
                    "unknown multicam group {group_id:?} (fix: create it with multicam-create first)"
                ))
            })?;
            let group = &mut bundle.scenes[si].multicam[gi];
            if group.angles.iter().any(|a| a.index == index) {
                return Err(EditorError::Invalid(format!(
                    "angle {index} already exists in group {group_id:?}"
                )));
            }
            group.angles.push(cutora_model::CamAngle {
                index,
                name,
                material_id,
                offset_us,
            });
            group.angles.sort_by_key(|a| a.index);
            Ok(())
        }
        Command::MultiCamSwitch { group_id, angle, at_us } => {
            let at_us = cutora_time::MediaTime(at_us).round_to_frame(fps).0;
            if at_us < 0 {
                return Err(EditorError::Invalid(
                    "switch time must be >= 0 (fix: use an absolute timeline time)".to_owned(),
                ));
            }
            let (si, gi) = find_group_mut(bundle, &group_id).ok_or_else(|| {
                EditorError::Invalid(format!(
                    "unknown multicam group {group_id:?} (fix: create it with multicam-create first)"
                ))
            })?;
            let group = &mut bundle.scenes[si].multicam[gi];
            if group.angle(angle).is_none() {
                return Err(EditorError::Invalid(format!(
                    "unknown angle {angle} in group {group_id:?} (fix: add it with multicam-add-angle first)"
                )));
            }
            // Same timestamp replaces (one switch per instant, kept sorted).
            if let Some(existing) = group.switches.iter_mut().find(|s| s.at_us == at_us) {
                existing.angle = angle;
            } else {
                group.switches.push(cutora_model::SwitchPoint { at_us, angle });
                group.switches.sort_by_key(|s| s.at_us);
            }
            Ok(())
        }
        Command::MultiCamSetOffset { group_id, angle, offset_us } => {
            let (si, gi) = find_group_mut(bundle, &group_id).ok_or_else(|| {
                EditorError::Invalid(format!(
                    "unknown multicam group {group_id:?} (fix: create it with multicam-create first)"
                ))
            })?;
            let group = &mut bundle.scenes[si].multicam[gi];
            let a = group.angles.iter_mut().find(|a| a.index == angle).ok_or_else(|| {
                EditorError::Invalid(format!(
                    "unknown angle {angle} in group {group_id:?} (fix: add it with multicam-add-angle first)"
                ))
            })?;
            a.offset_us = offset_us;
            Ok(())
        }
        Command::TrackSet { track, muted, hidden, locked, name } => {
            let loc = find_track_mut(bundle, track).ok_or(EditorError::TrackNotFound(track))?;
            let t = &mut bundle.scenes[loc.0].tracks[loc.1];
            if let Some(v) = muted { t.muted = v; }
            if let Some(v) = hidden { t.hidden = v; }
            if let Some(v) = locked { t.locked = v; }
            if let Some(v) = name {
                if v.len() > 64 {
                    return Err(EditorError::Invalid("track name too long (max 64)".to_owned()));
                }
                t.name = v;
            }
            Ok(())
        }
    }
}

fn find_track_mut(
    bundle: &mut ProjectBundle,
    track: TrackId,
) -> Option<(usize, usize)> {
    for (si, scene) in bundle.scenes.iter().enumerate() {
        for (ti, t) in scene.tracks.iter().enumerate() {
            if t.id == track {
                return Some((si, ti));
            }
        }
    }
    None
}

/// Main scene index (falls back to scene 0 like track ops do).
fn main_scene_idx(bundle: &ProjectBundle) -> Option<usize> {
    bundle
        .scenes
        .iter()
        .position(|s| s.is_main)
        .or(if bundle.scenes.is_empty() { None } else { Some(0) })
}

/// Locate a multicam group on the main scene.
fn find_group_mut(
    bundle: &mut ProjectBundle,
    group_id: &str,
) -> Option<(usize, usize)> {
    let si = main_scene_idx(bundle)?;
    bundle.scenes.get(si)?.multicam.iter().position(|g| g.id == group_id).map(|gi| (si, gi))
}

fn would_overlap(
    bundle: &ProjectBundle,
    scene_idx: usize,
    track: TrackId,
    start: i64,
    dur: i64,
    exclude: Option<SegmentId>,
) -> bool {
    let end = start + dur;
    bundle.scenes[scene_idx]
        .tracks
        .iter()
        .find(|t| t.id == track)
        .map(|t| {
            t.segments.iter().any(|s| {
                if Some(s.id) == exclude {
                    return false;
                }
                s.target.start < end && start < s.target.end()
            })
        })
        .unwrap_or(false)
}
