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
                    // Head trim advances source.start, target.start moves.
                    if let Some(src) = s.source.as_mut() {
                        src.start += delta;
                        src.duration -= delta;
                    }
                }
                Edge::Tail => {
                    let new_end = to_us;
                    let new_dur = new_end - s.target.start;
                    if new_dur <= 0 {
                        return Err(EditorError::Invalid("trim empties clip".to_owned()));
                    }
                    s.target.duration = new_dur;
                    if let Some(src) = s.source.as_mut() {
                        src.duration = new_dur;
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
            let left_dur = at_us - orig.target.start;
            let right_dur = orig.target.end() - at_us;
            let mut left = orig.clone();
            left.target.duration = left_dur;
            if let Some(src) = left.source.as_mut() {
                src.duration = left_dur;
            }
            // Out-animations rebase: kept inside keyframes (no-op here, documented).
            let mut right = orig;
            right.id = SegmentId::new();
            right.target.start = at_us;
            right.target.duration = right_dur;
            if let Some(src) = right.source.as_mut() {
                src.start += left_dur;
                src.duration = right_dur;
            }
            track.segments[loc.2] = left;
            track.segments.insert(loc.2 + 1, right);
            track.segments.sort_by_key(|s| s.target.start);
            Ok(())
        }
        Command::Move { seg, to_us, to_track } => {
            let to_us = cutora_time::MediaTime(to_us).round_to_frame(fps).0;
            let loc = find_seg_mut(bundle, seg).ok_or(EditorError::SegmentNotFound(seg))?;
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
                Ok(())
            } else {
                let dur = bundle.scenes[loc.0].tracks[loc.1].segments[loc.2].target.duration;
                let track_id = bundle.scenes[loc.0].tracks[loc.1].id;
                if would_overlap(bundle, loc.0, track_id, to_us, dur, Some(seg)) {
                    return Err(EditorError::OverlapRejected("destination occupied".to_owned()));
                }
                bundle.scenes[loc.0].tracks[loc.1].segments[loc.2].target.start = to_us;
                bundle.scenes[loc.0].tracks[loc.1].segments.sort_by_key(|s| s.target.start);
                Ok(())
            }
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
            bundle.scenes[loc.0].tracks[loc.1].segments.push(seg);
            bundle.scenes[loc.0].tracks[loc.1]
                .segments
                .sort_by_key(|s| s.target.start);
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
            if !s.extra_refs.iter().any(|e| e == &effect_id) {
                s.extra_refs.push(effect_id);
            }
            Ok(())
        }
        Command::EffectDetach { seg, effect_id } => {
            let loc = find_seg_mut(bundle, seg).ok_or(EditorError::SegmentNotFound(seg))?;
            let s = &mut bundle.scenes[loc.0].tracks[loc.1].segments[loc.2];
            let before = s.extra_refs.len();
            s.extra_refs.retain(|e| e != &effect_id);
            if s.extra_refs.len() == before {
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
