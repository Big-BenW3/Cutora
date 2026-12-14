//! Scene builder: active segments at playhead T -> ordered draw nodes.
//!
//! `build_scene` is the headless-compatible entry (placeholder frames, but
//! real transforms/effects/masks so layout is WYSIWYG). `build_scene_with`
//! takes a decode closure so CLI/export/MCP/desktop inject real FFmpeg frames
//! (or stub frames in tests) without the compositor touching the filesystem.

use crate::{DrawNode, Transform};
use cutora_media::Frame;
use cutora_model::{ProjectBundle, scene::Segment};
use cutora_time::MediaTime;

/// Build draw nodes with placeholder frames (no decode).
/// Transforms, fades, effects (grade/blur) and masks still apply, so the
/// layout matches the real render; chroma/background keys produce alpha but
/// operate on the dark placeholder.
pub fn build_scene(bundle: &ProjectBundle, scene_id: &str, t: MediaTime) -> Vec<DrawNode> {
    build_scene_with(bundle, scene_id, t, &|seg, _mat, _src_us| {
        Some(placeholder_frame_for(seg))
    })
}

/// Build draw nodes with an injected decoder.
///
/// The closure receives `(segment, material, source_us)` and returns the raw
/// decoded frame (or `None` to fall back to placeholder/text generation).
/// Audio-only segments are skipped (no video node). LUT effects resolve to
/// identity (no LUT files); use [`build_scene_with_luts`] for real LUTs.
pub fn build_scene_with<F>(bundle: &ProjectBundle, scene_id: &str, t: MediaTime, decode: &F) -> Vec<DrawNode>
where
    F: Fn(&Segment, &cutora_model::Material, i64) -> Option<Frame>,
{
    build_scene_with_luts(bundle, scene_id, t, decode, &|_| None)
}

/// Build draw nodes with an injected decoder + LUT resolver.
///
/// `lut` maps an [`cutora_model::EffectInstance::lut`] file name to a parsed
/// table (see [`MediaLibrary::lut`]); `None` renders the `lut` effect as
/// identity.
pub fn build_scene_with_luts<F, L>(
    bundle: &ProjectBundle,
    scene_id: &str,
    t: MediaTime,
    decode: &F,
    lut: &L,
) -> Vec<DrawNode>
where
    F: Fn(&Segment, &cutora_model::Material, i64) -> Option<Frame>,
    L: Fn(&str) -> Option<cutora_effects::Lut3D>,
{
    let mut nodes = Vec::new();
    let scene = match bundle.scenes.iter().find(|s| s.id == scene_id) {
        Some(s) => s,
        None => return nodes,
    };
    let canvas_w = bundle.project.canvas.width.max(1);
    let canvas_h = bundle.project.canvas.height.max(1);
    for track in &scene.tracks {
        if track.hidden {
            continue;
        }
        for (ci, seg) in track.segments.iter().enumerate() {
            if !seg.visible {
                continue;
            }
            if t.as_micros() < seg.target.start || t.as_micros() >= seg.target.end() {
                continue;
            }
            let local_us = t.as_micros() - seg.target.start;
            // MultiCam lanes resolve the live angle's material (+ sync offset);
            // all other lanes use the segment's own material (missing materials
            // fall back to placeholders downstream).
            let (mat, src_us): (Option<&cutora_model::Material>, i64) =
                if track.track_type == cutora_model::scene::TrackType::MultiCam {
                    match multicam_source(bundle, scene, seg, t.as_micros(), local_us) {
                        Some((m, s)) => (Some(m), s),
                        None => continue,
                    }
                } else {
                    let mat = bundle.materials.iter().find(|m| m.id == seg.material_id);
                    (mat, source_us_for(seg, local_us))
                };
            let Some((mut frame, generated_alpha)) =
                generate_frame(track.track_type, seg, mat, src_us, local_us, decode, canvas_w, canvas_h)
            else {
                continue;
            };
            // Effect stack (may replace the frame for background modes + alpha).
            let mut fx_alpha = crate::apply_effect_stack(&mut frame, &seg.effects, lut);
            // Text transparency: combine generated alpha with effect alpha.
            if let Some(ta) = generated_alpha {
                fx_alpha = Some(match fx_alpha {
                    Some(ea) => ea.iter().zip(ta.iter()).map(|(&e, &t)| ((e as u32 * t as u32) / 255) as u8).collect(),
                    None => ta,
                });
            }
            // Mask stack (keyframed per mask).
            let masks = crate::eval_masks(seg, local_us);
            let mut mask_alpha = if masks.iter().any(|m| m.enabled) {
                let base = fx_alpha.unwrap_or_else(|| vec![255u8; frame.width as usize * frame.height as usize]);
                Some(cutora_masks::apply_masks_to_alpha(&base, &masks, frame.width, frame.height))
            } else {
                fx_alpha
            };
            let (transform, mut alpha, _volume) = crate::eval_transform(seg, local_us);
            alpha *= crate::transform::fade_factor(seg, local_us);
            // Transition into the head: blends from the abutting left neighbour
            // (dissolve/wipe) or from black/white (fades).
            if let Some(tr) = seg.transition_in.as_ref() {
                if tr.duration_us > 0 && local_us < tr.duration_us {
                    apply_transition(
                        tr,
                        local_us,
                        bundle,
                        scene,
                        track,
                        ci,
                        decode,
                        lut,
                        canvas_w,
                        canvas_h,
                        &mut frame,
                        &mut mask_alpha,
                        &mut alpha,
                        &mut nodes,
                    );
                }
            }
            nodes.push(DrawNode {
                seg_id: seg.id,
                track_type: track.track_type,
                frame,
                transform,
                alpha,
                mask_alpha,
                render_index: seg.render_index,
            });
        }
    }
    // Painter's order: track order wins, then explicit render_index.
    nodes.sort_by_key(|n| (n.render_index, n.track_type as i8));
    nodes
}

/// Map clip-local `local_us` to a source timestamp (speed + reverse aware).
fn source_us_for(seg: &Segment, local_us: i64) -> i64 {
    let speed = if seg.speed.is_finite() && seg.speed > 0.0 { seg.speed } else { 1.0 };
    let mut src_offset = (local_us as f32 / speed).round() as i64;
    if seg.reverse {
        let src_dur = seg.source.as_ref().map(|s| s.duration).unwrap_or(seg.target.duration);
        src_offset = (src_dur as f32 / speed).round() as i64 - src_offset;
    }
    seg.source.as_ref().map(|s| s.start).unwrap_or(0) + src_offset
}

/// Decode or generate the raw frame for one segment (no effects/masks yet).
/// Returns `None` for audio-only lanes/materials (caller skips the node),
/// otherwise the frame plus generated coverage alpha for text.
/// `local_us` drives text entrance templates.
fn generate_frame<F>(
    track_type: cutora_model::scene::TrackType,
    seg: &Segment,
    mat: Option<&cutora_model::Material>,
    src_us: i64,
    local_us: i64,
    decode: &F,
    canvas_w: u32,
    canvas_h: u32,
) -> Option<(Frame, Option<Vec<u8>>)>
where
    F: Fn(&Segment, &cutora_model::Material, i64) -> Option<Frame>,
{
    use cutora_model::scene::TrackType;
    // Audio lanes never produce video nodes.
    if track_type == TrackType::Audio {
        return None;
    }
    let is_text_lane = matches!(
        track_type,
        TrackType::TextManual | TrackType::TextAuto
    );
    if is_text_lane || seg.text.is_some() {
        let (f, a) = text_frame(seg, mat, canvas_w, canvas_h, local_us);
        Some((f, Some(a)))
    } else if track_type == TrackType::Sticker {
        Some((sticker_frame(seg, canvas_w / 4, canvas_h / 4), None))
    } else if let Some(m) = mat {
        if matches!(
            m.kind,
            cutora_model::MaterialKind::Audio
                | cutora_model::MaterialKind::Music
                | cutora_model::MaterialKind::Sfx
        ) {
            return None;
        }
        Some(match decode(seg, m, src_us.max(0)) {
            Some(f) => (f, None),
            None => (placeholder_frame_for(seg), None),
        })
    } else {
        Some((placeholder_frame_for(seg), None))
    }
}

/// Resolve a MultiCam lane segment to the live angle's material + source time.
/// Returns `None` when the group, angle or material is missing (caller skips;
/// persist validation flags such timelines).
fn multicam_source<'a>(
    bundle: &'a ProjectBundle,
    scene: &cutora_model::scene::Scene,
    seg: &Segment,
    timeline_us: i64,
    local_us: i64,
) -> Option<(&'a cutora_model::Material, i64)> {
    let group = scene.multicam.iter().find(|g| g.id == seg.group_id)?;
    let angle = group.angle(group.angle_at(timeline_us))?;
    let mat = bundle.materials.iter().find(|m| m.id == angle.material_id)?;
    Some((mat, source_us_for(seg, local_us) + angle.offset_us))
}

/// Process a neighbour tail frame through its own effect + mask stacks.
/// Returns the frame, the segment (for transform/alpha eval) and its coverage
/// mask (`None` = fully opaque).
fn neighbour_tail_frame<F, L>(
    bundle: &ProjectBundle,
    scene: &cutora_model::scene::Scene,
    track: &cutora_model::scene::Track,
    neighbour: &Segment,
    decode: &F,
    lut: &L,
    canvas_w: u32,
    canvas_h: u32,
) -> Option<(Frame, Segment, Option<Vec<u8>>)>
where
    F: Fn(&Segment, &cutora_model::Material, i64) -> Option<Frame>,
    L: Fn(&str) -> Option<cutora_effects::Lut3D>,
{
    if neighbour.target.duration <= 0 {
        return None;
    }
    // Last frame of the neighbour (one microsecond before its end).
    let tail_local = (neighbour.target.duration - 1).max(0);
    let tail_timeline = neighbour.target.start + tail_local;
    let (mat, src_us) = if track.track_type == cutora_model::scene::TrackType::MultiCam {
        let (m, s) = multicam_source(bundle, scene, neighbour, tail_timeline, tail_local)?;
        (Some(m), s)
    } else {
        let mat = bundle.materials.iter().find(|m| m.id == neighbour.material_id);
        (mat, source_us_for(neighbour, tail_local))
    };
    let (mut frame, gen_alpha) = generate_frame(
        track.track_type,
        neighbour,
        mat,
        src_us,
        tail_local,
        decode,
        canvas_w,
        canvas_h,
    )?;
    let mut fx_alpha = crate::apply_effect_stack(&mut frame, &neighbour.effects, lut);
    if let Some(ta) = gen_alpha {
        fx_alpha = Some(match fx_alpha {
            Some(ea) => ea.iter().zip(ta.iter()).map(|(&e, &t)| ((e as u32 * t as u32) / 255) as u8).collect(),
            None => ta,
        });
    }
    let masks = crate::eval_masks(neighbour, tail_local);
    let mask_alpha = if masks.iter().any(|m| m.enabled) {
        let base = fx_alpha.unwrap_or_else(|| vec![255u8; frame.width as usize * frame.height as usize]);
        Some(cutora_masks::apply_masks_to_alpha(&base, &masks, frame.width, frame.height))
    } else {
        fx_alpha
    };
    Some((frame, neighbour.clone(), mask_alpha))
}

/// Apply a head transition: blends `frame`/`mask_alpha`/`alpha` in place and
/// pushes the neighbour under-node for dissolve/wipe. Fades need no neighbour.
#[allow(clippy::too_many_arguments)]
fn apply_transition<F, L>(
    tr: &cutora_model::TransitionSpec,
    local_us: i64,
    bundle: &ProjectBundle,
    scene: &cutora_model::scene::Scene,
    track: &cutora_model::scene::Track,
    ci: usize,
    decode: &F,
    lut: &L,
    canvas_w: u32,
    canvas_h: u32,
    frame: &mut Frame,
    mask_alpha: &mut Option<Vec<u8>>,
    alpha: &mut f32,
    nodes: &mut Vec<DrawNode>,
) where
    F: Fn(&Segment, &cutora_model::Material, i64) -> Option<Frame>,
    L: Fn(&str) -> Option<cutora_effects::Lut3D>,
{
    use cutora_model::TransitionKind;
    let p = (local_us as f32 / tr.duration_us.max(1) as f32).clamp(0.0, 1.0);
    match tr.kind {
        TransitionKind::FadeBlack | TransitionKind::FadeWhite => {
            let fill = if tr.kind == TransitionKind::FadeBlack { 0u8 } else { 255u8 };
            for px in frame.rgb24.chunks_exact_mut(3) {
                for c in 0..3 {
                    let v = px[c] as f32;
                    px[c] = (v * p + fill as f32 * (1.0 - p)).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
        TransitionKind::Dissolve
        | TransitionKind::WipeLeft
        | TransitionKind::WipeRight
        | TransitionKind::WipeUp
        | TransitionKind::WipeDown => {
            // Abutting left neighbour required; without one the cut stays hard
            // (persist validation rejects such timelines, this is a fallback).
            let neighbour = (ci > 0).then(|| &track.segments[ci - 1]).filter(|n| {
                n.visible && n.target.end() == track.segments[ci].target.start
            });
            let Some(neighbour) = neighbour else { return };
            let Some((nframe, nseg, nmask)) =
                neighbour_tail_frame(bundle, scene, track, neighbour, decode, lut, canvas_w, canvas_h)
            else {
                return;
            };
            if nframe.width == 0 || nframe.height == 0 || nframe.rgb24.is_empty() {
                return;
            }
            // Scale neighbour to our frame size when dimensions differ; its
            // mask is resolution-dependent, so an ill-fitting mask is dropped
            // rather than stretched (avoids smeared edges).
            let (nframe, nmask) = if nframe.width != frame.width || nframe.height != frame.height {
                (fit_frame(&nframe, frame.width, frame.height), None)
            } else {
                (nframe, nmask)
            };
            let tail = nseg.target.duration.max(1) - 1;
            let (ntr, nalpha, _) = crate::eval_transform(&nseg, tail);
            let nalpha = nalpha * crate::transform::fade_factor(&nseg, tail);
            if tr.kind == TransitionKind::Dissolve {
                // Blend neighbour tail under us; split alpha across both nodes.
                // Neighbour mask coverage folds into its alpha first.
                let nalpha = match nmask {
                    Some(m) => {
                        let mean: u32 = m.iter().map(|&v| v as u32).sum::<u32>() / m.len().max(1) as u32;
                        nalpha * (mean as f32 / 255.0)
                    }
                    None => nalpha,
                };
                nodes.push(DrawNode {
                    seg_id: nseg.id,
                    track_type: track.track_type,
                    frame: nframe,
                    transform: ntr,
                    alpha: nalpha * (1.0 - p),
                    mask_alpha: None,
                    render_index: track.segments[ci].render_index - 1,
                });
                *alpha *= p;
            } else {
                // Wipe: neighbour under us at full alpha; main masked to the
                // revealed region.
                nodes.push(DrawNode {
                    seg_id: nseg.id,
                    track_type: track.track_type,
                    frame: nframe,
                    transform: ntr,
                    alpha: nalpha,
                    mask_alpha: nmask,
                    render_index: track.segments[ci].render_index - 1,
                });
                let w = frame.width as usize;
                let h = frame.height as usize;
                let mut wipe = vec![0u8; w * h];
                for y in 0..h {
                    for x in 0..w {
                        let reveal = match tr.kind {
                            TransitionKind::WipeLeft => (x as f32 + 0.5) / w as f32,
                            TransitionKind::WipeRight => 1.0 - (x as f32 + 0.5) / w as f32,
                            TransitionKind::WipeUp => (y as f32 + 0.5) / h as f32,
                            _ => 1.0 - (y as f32 + 0.5) / h as f32,
                        };
                        wipe[y * w + x] = if reveal <= p { 255 } else { 0 };
                    }
                }
                *mask_alpha = Some(match mask_alpha.take() {
                    Some(base) => base
                        .iter()
                        .zip(wipe.iter())
                        .map(|(&b, &m)| ((b as u32 * m as u32) / 255) as u8)
                        .collect(),
                    None => wipe,
                });
            }
        }
    }
}

/// Nearest-neighbour fit of one RGB24 frame to `w`x`h` (transition blend).
fn fit_frame(src: &Frame, w: u32, h: u32) -> Frame {
    if w == 0 || h == 0 || src.width == 0 || src.height == 0 || src.rgb24.is_empty() {
        return Frame { width: w, height: h, rgb24: vec![0u8; w as usize * h as usize * 3] };
    }
    let mut out = vec![0u8; w as usize * h as usize * 3];
    for y in 0..h as usize {
        for x in 0..w as usize {
            let sx = (x as u64 * src.width as u64 / w as u64).min(src.width as u64 - 1) as usize;
            let sy = (y as u64 * src.height as u64 / h as u64).min(src.height as u64 - 1) as usize;
            let sbase = (sy * src.width as usize + sx) * 3;
            let dbase = (y * w as usize + x) * 3;
            out[dbase..dbase + 3].copy_from_slice(&src.rgb24[sbase..sbase + 3]);
        }
    }
    Frame { width: w, height: h, rgb24: out }
}

/// Dark placeholder so missing media is visible but never panics.
fn placeholder_frame_for(seg: &Segment) -> Frame {
    let _ = seg;
    Frame {
        width: 320,
        height: 180,
        rgb24: {
            let mut v = Vec::with_capacity(320 * 180 * 3);
            for _ in 0..(320 * 180) {
                v.extend_from_slice(&[0x1A, 0x1A, 0x1A]);
            }
            v
        },
    }
}

fn f32_to_u8(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// Render a text segment to a full-canvas frame + coverage alpha.
/// Applies the segment's entrance template (`TextContent.template`) at
/// `local_us`: typewriter reveals chars, other templates modulate alpha and
/// shift the block (slide-up/bounce rise, slide-left offset).
fn text_frame(
    seg: &Segment,
    mat: Option<&cutora_model::Material>,
    canvas_w: u32,
    canvas_h: u32,
    local_us: i64,
) -> (Frame, Vec<u8>) {
    // Text source: segment text > material content > material name.
    let content = seg
        .text
        .as_ref()
        .map(|t| (t.text.clone(), t.size_px, t.color, t.background, t.align.clone(), t.template.clone()))
        .or_else(|| {
            mat.filter(|m| m.kind == cutora_model::MaterialKind::Text).map(|m| {
                (
                    if m.content.is_empty() { m.name.clone() } else { m.content.clone() },
                    64.0,
                    [1.0, 1.0, 1.0, 1.0],
                    [0.0, 0.0, 0.0, 0.0],
                    "center".to_owned(),
                    String::new(),
                )
            })
        })
        .unwrap_or_else(|| ("".to_owned(), 64.0, [1.0, 1.0, 1.0, 1.0], [0.0, 0.0, 0.0, 0.0], "center".to_owned(), String::new()));
    let (raw_text, size_px, color, background, align, template) = content;
    let template = if cutora_textgfx::is_known_template(&template) { template } else { String::new() };
    let progress = cutora_textgfx::entrance_progress(local_us);
    let text = cutora_textgfx::typewriter_reveal(&raw_text, &template, progress);
    let fg = [f32_to_u8(color[0]), f32_to_u8(color[1]), f32_to_u8(color[2])];
    let bg = [f32_to_u8(background[0]), f32_to_u8(background[1]), f32_to_u8(background[2])];
    let bg_opaque = background[3] >= 0.5;
    let mut rgb24 = cutora_textgfx::render_text_rgb(&text, canvas_w, canvas_h, fg, bg, &align, size_px);
    // Template motion: shift pixels (slide-up/bounce rise vertically,
    // slide-left horizontally). Shift by whole pixels, filling with bg.
    let (alpha_mul, rise) = cutora_textgfx::alpha_and_rise(&template, progress);
    let dx = cutora_textgfx::slide_left_offset(&template, progress, canvas_w);
    let dy = rise as i32;
    if dx != 0 || dy != 0 {
        shift_rgb_in_place(&mut rgb24, canvas_w, canvas_h, dx, -dy, bg);
    }
    // Coverage: nothing when there is no text; opaque everywhere when the
    // background is opaque; text pixels only on a transparent background.
    // Entrance alpha multiplies coverage.
    let mut alpha = if text.is_empty() {
        vec![0u8; canvas_w as usize * canvas_h as usize]
    } else if bg_opaque {
        vec![(alpha_mul * 255.0).round().clamp(0.0, 255.0) as u8; canvas_w as usize * canvas_h as usize]
    } else {
        rgb24
            .chunks_exact(3)
            .map(|p| {
                if p[0] == bg[0] && p[1] == bg[1] && p[2] == bg[2] {
                    0u8
                } else {
                    (alpha_mul * 255.0).round().clamp(0.0, 255.0) as u8
                }
            })
            .collect()
    };
    if dx != 0 || dy != 0 {
        shift_alpha_in_place(&mut alpha, canvas_w, canvas_h, dx, -dy);
    }
    (Frame { width: canvas_w, height: canvas_h, rgb24 }, alpha)
}

/// Shift an RGB24 buffer by (dx, dy) px, filling vacated pixels with `fill`.
fn shift_rgb_in_place(buf: &mut [u8], w: u32, h: u32, dx: i32, dy: i32, fill: [u8; 3]) {
    if dx == 0 && dy == 0 {
        return;
    }
    let (w, h) = (w as usize, h as usize);
    if buf.len() < w * h * 3 {
        return;
    }
    let src = buf.to_vec();
    for y in 0..h {
        for x in 0..w {
            let sx = x as i32 - dx;
            let sy = y as i32 - dy;
            let dst = (y * w + x) * 3;
            if sx >= 0 && sy >= 0 && (sx as usize) < w && (sy as usize) < h {
                let sbase = (sy as usize * w + sx as usize) * 3;
                buf[dst..dst + 3].copy_from_slice(&src[sbase..sbase + 3]);
            } else {
                buf[dst..dst + 3].copy_from_slice(&fill);
            }
        }
    }
}

/// Shift a coverage mask by (dx, dy) px, filling with 0.
fn shift_alpha_in_place(buf: &mut [u8], w: u32, h: u32, dx: i32, dy: i32) {
    if dx == 0 && dy == 0 {
        return;
    }
    let (w, h) = (w as usize, h as usize);
    if buf.len() < w * h {
        return;
    }
    let src = buf.to_vec();
    for y in 0..h {
        for x in 0..w {
            let sx = x as i32 - dx;
            let sy = y as i32 - dy;
            buf[y * w + x] = if sx >= 0 && sy >= 0 && (sx as usize) < w && (sy as usize) < h {
                src[sy as usize * w + sx as usize]
            } else {
                0
            };
        }
    }
}

/// Sticker: solid tinted frame (shape detail lives in masks/effects).
fn sticker_frame(_seg: &Segment, w: u32, h: u32) -> Frame {
    let w = w.max(2);
    let h = h.max(2);
    let mut rgb24 = Vec::with_capacity(w as usize * h as usize * 3);
    for _ in 0..(w * h) {
        rgb24.extend_from_slice(&[0x00, 0xD1, 0xFF]);
    }
    Frame { width: w, height: h, rgb24 }
}

#[allow(dead_code)]
fn _transform_default() -> Transform {
    Transform::default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use cutora_model::scene::{Scene, TimeRange, Track, TrackType};

    fn bundle_one_seg(seg: Segment, track_type: TrackType) -> ProjectBundle {
        let mut b = ProjectBundle::default();
        b.project.canvas.width = 64;
        b.project.canvas.height = 32;
        b.scenes.push(Scene {
            id: "s1".into(),
            name: "main".into(),
            is_main: true,
            tracks: vec![Track {
                track_type,
                name: "T".into(),
                segments: vec![seg],
                ..Default::default()
            }],
            ..Default::default()
        });
        b
    }

    #[test]
    fn text_segment_produces_text_pixels() {
        let seg = Segment {
            target: TimeRange { start: 0, duration: 1_000_000 },
            text: Some(cutora_model::TextContent {
                text: "Hi".into(),
                ..Default::default()
            }),
            ..Default::default()
        };
        let b = bundle_one_seg(seg, TrackType::TextManual);
        let nodes = build_scene(&b, "s1", MediaTime(500_000));
        assert_eq!(nodes.len(), 1);
        assert_eq!((nodes[0].frame.width, nodes[0].frame.height), (64, 32));
        // Non-blank: at least one non-black pixel.
        assert!(nodes[0].frame.rgb24.chunks_exact(3).any(|p| p != [0, 0, 0]));
    }

    #[test]
    fn hidden_track_skipped() {
        let seg = Segment {
            target: TimeRange { start: 0, duration: 1_000_000 },
            ..Default::default()
        };
        let mut b = bundle_one_seg(seg, TrackType::VideoMain);
        b.scenes[0].tracks[0].hidden = true;
        assert!(build_scene(&b, "s1", MediaTime(500_000)).is_empty());
    }

    #[test]
    fn empty_text_renders_nothing() {
        let seg = Segment {
            target: TimeRange { start: 0, duration: 1_000_000 },
            text: Some(cutora_model::TextContent {
                text: String::new(),
                ..Default::default()
            }),
            ..Default::default()
        };
        let b = bundle_one_seg(seg, TrackType::TextManual);
        let nodes = build_scene(&b, "s1", MediaTime(500_000));
        assert_eq!(nodes.len(), 1);
        let mask = nodes[0].mask_alpha.as_ref().unwrap();
        assert!(mask.iter().all(|&a| a == 0));
    }

    #[test]
    fn chroma_on_placeholder_produces_alpha() {
        use std::collections::HashMap;
        let seg = Segment {
            target: TimeRange { start: 0, duration: 1_000_000 },
            effects: vec![cutora_model::EffectInstance {
                effect_id: "background-remove".into(),
                params: HashMap::new(),
                enabled: true,
                ..Default::default()
            }],
            ..Default::default()
        };
        let b = bundle_one_seg(seg, TrackType::VideoMain);
        let nodes = build_scene(&b, "s1", MediaTime(100_000));
        assert_eq!(nodes.len(), 1);
        assert!(nodes[0].mask_alpha.is_some());
    }

    fn two_abutting_red_blue() -> ProjectBundle {
        // Two abutting clips: red 0..1s, blue 1..2s (placeholder frames are
        // dark, so decode closures paint solid colours by material id).
        let mut b = ProjectBundle::default();
        b.project.canvas.width = 8;
        b.project.canvas.height = 4;
        b.materials.push(cutora_model::Material {
            id: "red".into(),
            kind: cutora_model::MaterialKind::Video,
            path: "assets/video/red.mp4".into(),
            duration_us: 1_000_000,
            name: "red".into(),
            ..Default::default()
        });
        b.materials.push(cutora_model::Material {
            id: "blue".into(),
            kind: cutora_model::MaterialKind::Video,
            path: "assets/video/blue.mp4".into(),
            duration_us: 1_000_000,
            name: "blue".into(),
            ..Default::default()
        });
        let mut segs = Vec::new();
        for (i, (mat, start)) in [("red", 0), ("blue", 1_000_000)].into_iter().enumerate() {
            let _ = i;
            segs.push(Segment {
                material_id: mat.into(),
                target: TimeRange { start, duration: 1_000_000 },
                source: Some(TimeRange { start: 0, duration: 1_000_000 }),
                ..Default::default()
            });
        }
        b.scenes.push(Scene {
            id: "s1".into(),
            name: "main".into(),
            is_main: true,
            tracks: vec![Track {
                track_type: TrackType::VideoMain,
                name: "MAIN".into(),
                segments: segs,
                ..Default::default()
            }],
            ..Default::default()
        });
        b
    }

    fn solid_decode(seg: &Segment, _mat: &cutora_model::Material, _src: i64) -> Option<Frame> {
        let rgb = if seg.material_id == "red" { [255, 0, 0] } else { [0, 0, 255] };
        let mut rgb24 = Vec::with_capacity(8 * 4 * 3);
        for _ in 0..(8 * 4) {
            rgb24.extend_from_slice(&rgb);
        }
        Some(Frame { width: 8, height: 4, rgb24 })
    }

    #[test]
    fn dissolve_blends_neighbour_and_main_by_progress() {
        let mut b = two_abutting_red_blue();
        b.scenes[0].tracks[0].segments[1].transition_in = Some(cutora_model::TransitionSpec {
            kind: cutora_model::TransitionKind::Dissolve,
            duration_us: 400_000,
        });
        // 100ms into a 400ms dissolve (p = 0.25): two nodes.
        let nodes = build_scene_with(&b, "s1", MediaTime(1_100_000), &solid_decode);
        assert_eq!(nodes.len(), 2);
        let under = nodes.iter().find(|n| n.render_index == -1).unwrap();
        let main = nodes.iter().find(|n| n.render_index == 0).unwrap();
        assert!((under.alpha - 0.75).abs() < 0.01, "under alpha {}", under.alpha);
        assert!((main.alpha - 0.25).abs() < 0.01, "main alpha {}", main.alpha);
        // Composited pixel is a red/blue blend, not pure either.
        let rgba = crate::compose_frame(&nodes, 8, 4).unwrap();
        let px = &rgba[0..3];
        assert!(px[0] > 0 && px[2] > 0, "{px:?}");
    }

    #[test]
    fn wipe_reveals_from_left() {
        let mut b = two_abutting_red_blue();
        b.scenes[0].tracks[0].segments[1].transition_in = Some(cutora_model::TransitionSpec {
            kind: cutora_model::TransitionKind::WipeLeft,
            duration_us: 400_000,
        });
        let nodes = build_scene_with(&b, "s1", MediaTime(1_100_000), &solid_decode);
        assert_eq!(nodes.len(), 2);
        // Left quarter revealed (main/blue), right still neighbour (red).
        let rgba = crate::compose_frame(&nodes, 8, 4).unwrap();
        let left = &rgba[0..3];
        let right = &rgba[28..31]; // pixel x=7, y=0
        assert!(left[2] > left[0], "left should be blue: {left:?}");
        assert!(right[0] > right[2], "right should be red: {right:?}");
    }

    #[test]
    fn fade_from_black_ramps_frame() {
        let mut b = two_abutting_red_blue();
        // Fade on the first clip: no neighbour needed.
        b.scenes[0].tracks[0].segments[0].transition_in = Some(cutora_model::TransitionSpec {
            kind: cutora_model::TransitionKind::FadeBlack,
            duration_us: 400_000,
        });
        let nodes = build_scene_with(&b, "s1", MediaTime(100_000), &solid_decode);
        assert_eq!(nodes.len(), 1);
        let rgba = crate::compose_frame(&nodes, 8, 4).unwrap();
        // p = 0.25 -> mostly black.
        assert!(rgba[0] < 100, "{:?}", &rgba[0..3]);
        let nodes = build_scene_with(&b, "s1", MediaTime(400_000), &solid_decode);
        let rgba = crate::compose_frame(&nodes, 8, 4).unwrap();
        assert!(rgba[0] > 200, "{:?}", &rgba[0..3]);
    }

    #[test]
    fn transition_without_neighbour_stays_hard_cut() {
        // Dissolve on the very first clip (no abutting neighbour): fallback.
        let mut b = two_abutting_red_blue();
        b.scenes[0].tracks[0].segments[0].transition_in = Some(cutora_model::TransitionSpec {
            kind: cutora_model::TransitionKind::Dissolve,
            duration_us: 200_000,
        });
        let nodes = build_scene_with(&b, "s1", MediaTime(100_000), &solid_decode);
        assert_eq!(nodes.len(), 1);
        let rgba = crate::compose_frame(&nodes, 8, 4).unwrap();
        assert_eq!(&rgba[0..3], &[255, 0, 0]);
    }

    fn multicam_bundle() -> ProjectBundle {
        use cutora_model::{CamAngle, MultiCamGroup, SwitchPoint};
        let mut b = ProjectBundle::default();
        b.project.canvas.width = 8;
        b.project.canvas.height = 4;
        for (id, rgb) in [("red", [255u8, 0, 0]), ("blue", [0u8, 0, 255])] {
            let _ = rgb;
            b.materials.push(cutora_model::Material {
                id: id.into(),
                kind: cutora_model::MaterialKind::Video,
                path: format!("assets/video/{id}.mp4"),
                duration_us: 2_000_000,
                name: id.into(),
                ..Default::default()
            });
        }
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
                    CamAngle { index: 0, name: "wide".into(), material_id: "red".into(), offset_us: 0 },
                    CamAngle { index: 1, name: "close".into(), material_id: "blue".into(), offset_us: 0 },
                ],
                switches: vec![
                    SwitchPoint { at_us: 0, angle: 0 },
                    SwitchPoint { at_us: 1_000_000, angle: 1 },
                ],
            }],
            ..Default::default()
        });
        b
    }

    fn angle_decode(seg: &Segment, mat: &cutora_model::Material, _src: i64) -> Option<Frame> {
        // Paint by resolved material id (proves angle_at wiring).
        let rgb = if mat.id == "red" { [255u8, 0, 0] } else { [0u8, 0, 255] };
        let _ = seg;
        let mut rgb24 = Vec::with_capacity(8 * 4 * 3);
        for _ in 0..(8 * 4) {
            rgb24.extend_from_slice(&rgb);
        }
        Some(Frame { width: 8, height: 4, rgb24 })
    }

    #[test]
    fn multicam_resolves_live_angle() {
        let b = multicam_bundle();
        // Before switch: red.
        let nodes = build_scene_with(&b, "s1", MediaTime(500_000), &angle_decode);
        assert_eq!(nodes.len(), 1);
        let rgba = crate::compose_frame(&nodes, 8, 4).unwrap();
        assert_eq!(&rgba[0..3], &[255, 0, 0]);
        // After switch: blue.
        let nodes = build_scene_with(&b, "s1", MediaTime(1_500_000), &angle_decode);
        assert_eq!(nodes.len(), 1);
        let rgba = crate::compose_frame(&nodes, 8, 4).unwrap();
        assert_eq!(&rgba[0..3], &[0, 0, 255]);
    }

    #[test]
    fn multicam_missing_group_skips_node() {
        let mut b = multicam_bundle();
        b.scenes[0].multicam.clear();
        let nodes = build_scene_with(&b, "s1", MediaTime(500_000), &angle_decode);
        assert!(nodes.is_empty());
    }

    fn text_bundle(template: &str) -> ProjectBundle {
        let mut b = ProjectBundle::default();
        b.project.canvas.width = 64;
        b.project.canvas.height = 32;
        b.scenes.push(Scene {
            id: "s1".into(),
            name: "main".into(),
            is_main: true,
            tracks: vec![Track {
                track_type: TrackType::TextManual,
                name: "T".into(),
                segments: vec![Segment {
                    target: TimeRange { start: 0, duration: 1_000_000 },
                    text: Some(cutora_model::TextContent {
                        text: "Hi".into(),
                        template: template.into(),
                        ..Default::default()
                    }),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        });
        b
    }

    #[test]
    fn fade_template_ramps_coverage() {
        let b = text_bundle("fade");
        // Entrance start: nearly transparent.
        let early = build_scene(&b, "s1", MediaTime(10_000));
        let late = build_scene(&b, "s1", MediaTime(900_000));
        assert_eq!(early.len(), 1);
        assert_eq!(late.len(), 1);
        let ea = early[0].mask_alpha.as_ref().unwrap();
        let la = late[0].mask_alpha.as_ref().unwrap();
        let emax: u8 = *ea.iter().max().unwrap();
        let lmax: u8 = *la.iter().max().unwrap();
        assert!(emax < lmax, "early max {emax} vs late max {lmax}");
        assert_eq!(lmax, 255);
    }

    #[test]
    fn typewriter_reveals_fewer_chars_early() {
        let b = text_bundle("typewriter");
        let early = build_scene(&b, "s1", MediaTime(10_000));
        let late = build_scene(&b, "s1", MediaTime(900_000));
        let count_covered = |nodes: &Vec<DrawNode>| -> usize {
            nodes[0].mask_alpha.as_ref().unwrap().iter().filter(|&&v| v > 0).count()
        };
        assert!(count_covered(&early) < count_covered(&late));
    }

    #[test]
    fn static_template_is_full_from_head() {
        let b = text_bundle("");
        let nodes = build_scene(&b, "s1", MediaTime(10_000));
        let max: u8 = *nodes[0].mask_alpha.as_ref().unwrap().iter().max().unwrap();
        assert_eq!(max, 255);
    }

    #[test]
    fn music_sfx_materials_skip_video() {
        for kind in [cutora_model::MaterialKind::Music, cutora_model::MaterialKind::Sfx] {
            let mut b = ProjectBundle::default();
            b.project.canvas.width = 8;
            b.project.canvas.height = 4;
            b.materials.push(cutora_model::Material {
                id: "m".into(),
                kind,
                path: "assets/audio/x.wav".into(),
                duration_us: 1_000_000,
                name: "x".into(),
                ..Default::default()
            });
            b.scenes.push(Scene {
                id: "s1".into(),
                name: "main".into(),
                is_main: true,
                tracks: vec![Track {
                    track_type: TrackType::VideoMain,
                    name: "V".into(),
                    segments: vec![Segment {
                        material_id: "m".into(),
                        target: TimeRange { start: 0, duration: 1_000_000 },
                        source: Some(TimeRange { start: 0, duration: 1_000_000 }),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            });
            let nodes = build_scene_with(&b, "s1", MediaTime(100_000), &|_, _, _| {
                panic!("audio-like material must not decode")
            });
            assert!(nodes.is_empty());
        }
    }
}
