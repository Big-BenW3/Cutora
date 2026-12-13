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
        for seg in &track.segments {
            if !seg.visible {
                continue;
            }
            if t.as_micros() < seg.target.start || t.as_micros() >= seg.target.end() {
                continue;
            }
            let local_us = t.as_micros() - seg.target.start;
            // Source timestamp with speed/reverse (mirrors MediaLibrary).
            let speed = if seg.speed.is_finite() && seg.speed > 0.0 { seg.speed } else { 1.0 };
            let mut src_offset = (local_us as f32 / speed).round() as i64;
            if seg.reverse {
                let src_dur = seg.source.as_ref().map(|s| s.duration).unwrap_or(seg.target.duration);
                src_offset = (src_dur as f32 / speed).round() as i64 - src_offset;
            }
            let src_us = seg.source.as_ref().map(|s| s.start).unwrap_or(0) + src_offset;
            // Resolve material (empty = generated text/sticker).
            let mat = bundle.materials.iter().find(|m| m.id == seg.material_id);
            // Audio lanes never produce video nodes.
            if track.track_type == cutora_model::scene::TrackType::Audio {
                continue;
            }
            let is_text_lane = matches!(
                track.track_type,
                cutora_model::scene::TrackType::TextManual | cutora_model::scene::TrackType::TextAuto
            );
            let (mut frame, generated_alpha) = if is_text_lane || seg.text.is_some() {
                let (f, a) = text_frame(seg, mat, canvas_w, canvas_h);
                (f, Some(a))
            } else if track.track_type == cutora_model::scene::TrackType::Sticker {
                (sticker_frame(seg, canvas_w / 4, canvas_h / 4), None)
            } else if let Some(m) = mat {
                if m.kind == cutora_model::MaterialKind::Audio {
                    continue;
                }
                match decode(seg, m, src_us.max(0)) {
                    Some(f) => (f, None),
                    None => (placeholder_frame_for(seg), None),
                }
            } else {
                (placeholder_frame_for(seg), None)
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
            let mask_alpha = if masks.iter().any(|m| m.enabled) {
                let base = fx_alpha.unwrap_or_else(|| vec![255u8; frame.width as usize * frame.height as usize]);
                Some(cutora_masks::apply_masks_to_alpha(&base, &masks, frame.width, frame.height))
            } else {
                fx_alpha
            };
            let (transform, mut alpha, _volume) = crate::eval_transform(seg, local_us);
            alpha *= crate::transform::fade_factor(seg, local_us);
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
fn text_frame(
    seg: &Segment,
    mat: Option<&cutora_model::Material>,
    canvas_w: u32,
    canvas_h: u32,
) -> (Frame, Vec<u8>) {
    // Text source: segment text > material content > material name.
    let content = seg
        .text
        .as_ref()
        .map(|t| (t.text.clone(), t.size_px, t.color, t.background, t.align.clone()))
        .or_else(|| {
            mat.filter(|m| m.kind == cutora_model::MaterialKind::Text).map(|m| {
                (
                    if m.content.is_empty() { m.name.clone() } else { m.content.clone() },
                    64.0,
                    [1.0, 1.0, 1.0, 1.0],
                    [0.0, 0.0, 0.0, 0.0],
                    "center".to_owned(),
                )
            })
        })
        .unwrap_or_else(|| ("".to_owned(), 64.0, [1.0, 1.0, 1.0, 1.0], [0.0, 0.0, 0.0, 0.0], "center".to_owned()));
    let (text, size_px, color, background, align) = content;
    let fg = [f32_to_u8(color[0]), f32_to_u8(color[1]), f32_to_u8(color[2])];
    let bg = [f32_to_u8(background[0]), f32_to_u8(background[1]), f32_to_u8(background[2])];
    let bg_opaque = background[3] >= 0.5;
    let rgb24 = cutora_textgfx::render_text_rgb(&text, canvas_w, canvas_h, fg, bg, &align, size_px);
    // Coverage: nothing when there is no text; opaque everywhere when the
    // background is opaque; text pixels only on a transparent background.
    let alpha = if text.is_empty() {
        vec![0u8; canvas_w as usize * canvas_h as usize]
    } else if bg_opaque {
        vec![255u8; canvas_w as usize * canvas_h as usize]
    } else {
        rgb24
            .chunks_exact(3)
            .map(|p| {
                if p[0] == bg[0] && p[1] == bg[1] && p[2] == bg[2] {
                    0u8
                } else {
                    255u8
                }
            })
            .collect()
    };
    (Frame { width: canvas_w, height: canvas_h, rgb24 }, alpha)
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
}
