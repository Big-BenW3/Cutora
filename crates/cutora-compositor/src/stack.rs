//! Effect + mask stack application (CPU).
//!
//! Order per clip: grade -> blur -> chroma/background -> bloom, then masks.
//! Returns the processed frame plus an optional coverage mask.

use cutora_effects::{BackgroundMode, ChromaParams, GradeParams};
use cutora_media::Frame;

/// Apply the effect stack in place; returns optional alpha 0..255.
///
/// `None` = fully opaque (no keying/background effect present).
/// `lut` resolves a LUT file name (see [`cutora_model::EffectInstance::lut`])
/// to a parsed table; missing/unparseable LUTs are skipped by the caller.
#[must_use]
pub fn apply_effect_stack(
    frame: &mut Frame,
    effects: &[cutora_model::EffectInstance],
    lut: &dyn Fn(&str) -> Option<cutora_effects::Lut3D>,
) -> Option<Vec<u8>> {
    let mut alpha: Option<Vec<u8>> = None;
    for fx in effects {
        if !fx.enabled {
            continue;
        }
        let id = cutora_effects::normalize_effect_id(&fx.effect_id);
        match id {
            "grade" => {
                let p = GradeParams::from_map(&fx.params);
                cutora_effects::apply_grade(&mut frame.rgb24, &p);
            }
            "sharpen" => {
                let radius = fx.params.get("radius").copied().unwrap_or(2.0) as f32;
                let amount = fx.params.get("amount").copied().unwrap_or(0.8) as f32;
                cutora_effects::apply_sharpen(&mut frame.rgb24, frame.width, frame.height, radius, amount);
            }
            "denoise" => {
                let strength = fx.params.get("strength").copied().unwrap_or(0.5) as f32;
                cutora_effects::apply_denoise(&mut frame.rgb24, frame.width, frame.height, strength);
            }
            "vignette" => {
                let strength = fx.params.get("strength").copied().unwrap_or(0.5) as f32;
                let softness = fx.params.get("softness").copied().unwrap_or(0.6) as f32;
                cutora_effects::apply_vignette(&mut frame.rgb24, frame.width, frame.height, strength, softness);
            }
            "mosaic" => {
                let block = fx.params.get("block_size").copied().unwrap_or(12.0).round().max(2.0) as u32;
                cutora_effects::apply_mosaic(&mut frame.rgb24, frame.width, frame.height, block);
            }
            "hsl-curves" => {
                let shift = fx.params.get("hue_shift").copied().unwrap_or(0.0) as f32;
                let empty: Vec<f64> = Vec::new();
                let sat = fx.curves.get("sat").unwrap_or(&empty);
                let lum = fx.curves.get("lum").unwrap_or(&empty);
                cutora_effects::apply_hsl_curves(&mut frame.rgb24, shift, sat, lum);
            }
            "lut" => {
                if fx.lut.is_empty() {
                    continue;
                }
                if let Some(table) = lut(&fx.lut) {
                    cutora_effects::apply_lut(&mut frame.rgb24, &table);
                }
                // Missing LUTs are warned about once by the resolver; skipping
                // here keeps the frame (identity) instead of failing the render.
            }
            "gaussian-blur" | "blur" => {
                let sigma = fx.params.get("sigma").copied().unwrap_or(8.0) as f32;
                cutora_effects::apply_blur(&mut frame.rgb24, frame.width, frame.height, sigma);
            }
            "chroma-key" => {
                let p = ChromaParams::from_map(&fx.params);
                let mut a = cutora_effects::chroma_alpha(&frame.rgb24, frame.width, frame.height, &p);
                cutora_effects::despill(&mut frame.rgb24, &a, &p);
                // Combine with any earlier alpha (multiply).
                if let Some(prev) = alpha.take() {
                    for (o, n) in a.iter_mut().zip(prev.iter()) {
                        *o = ((*o as u32 * *n as u32) / 255) as u8;
                    }
                }
                alpha = Some(a);
            }
            "background-blur" | "background-remove" | "background-replace" => {
                let p = ChromaParams::from_map(&fx.params);
                let a = cutora_effects::chroma_alpha(&frame.rgb24, frame.width, frame.height, &p);
                cutora_effects::despill(&mut frame.rgb24, &a, &p);
                let sigma = fx.params.get("sigma").copied().unwrap_or(12.0) as f32;
                let (mode, colour) = if id == "background-blur" {
                    (BackgroundMode::Blur, [0, 0, 0])
                } else if id == "background-replace" {
                    let r = fx.params.get("bg_r").copied().unwrap_or(0.1) * 255.0;
                    let g = fx.params.get("bg_g").copied().unwrap_or(0.1) * 255.0;
                    let b = fx.params.get("bg_b").copied().unwrap_or(0.1) * 255.0;
                    (BackgroundMode::Colour, [r as u8, g as u8, b as u8])
                } else {
                    (BackgroundMode::Remove, [0, 0, 0])
                };
                let bg = cutora_effects::composite_background(
                    &frame.rgb24,
                    frame.width,
                    frame.height,
                    &a,
                    mode,
                    sigma,
                    colour,
                );
                frame.rgb24 = bg;
                // Background modes are self-compositing; downstream alpha stays opaque
                // unless a later chroma pass keys again. Merge multiplicatively anyway.
                if let Some(prev) = alpha.take() {
                    let mut merged = a.clone();
                    for (o, n) in merged.iter_mut().zip(prev.iter()) {
                        *o = ((*o as u32 * *n as u32) / 255) as u8;
                    }
                    alpha = Some(merged);
                } else if id == "background-remove" {
                    // Transparent background must survive to the blender.
                    alpha = Some(a);
                }
            }
            "bloom" => {
                // Cheap CPU bloom: blur a bright-pass copy and screen it back.
                let strength = fx.params.get("strength").copied().unwrap_or(0.6).clamp(0.0, 1.0) as f32;
                if strength > 0.0 {
                    let mut glow = frame.rgb24.clone();
                    // Bright-pass: push dark pixels down.
                    for px in glow.chunks_exact_mut(3) {
                        let luma = (0.2126 * px[0] as f32 + 0.7152 * px[1] as f32 + 0.0722 * px[2] as f32) / 255.0;
                        let k = ((luma - 0.6) / 0.4).clamp(0.0, 1.0);
                        px[0] = (px[0] as f32 * k) as u8;
                        px[1] = (px[1] as f32 * k) as u8;
                        px[2] = (px[2] as f32 * k) as u8;
                    }
                    let radius = fx.params.get("radius").copied().unwrap_or(8.0) as f32;
                    cutora_effects::apply_blur(&mut glow, frame.width, frame.height, radius);
                    for (dst, src) in frame.rgb24.iter_mut().zip(glow.iter()) {
                        let d = *dst as f32 / 255.0;
                        let s = *src as f32 / 255.0 * strength;
                        // Screen blend.
                        *dst = ((1.0 - (1.0 - d) * (1.0 - s)) * 255.0).round().clamp(0.0, 255.0) as u8;
                    }
                }
            }
            _ => {
                // Unknown effect id: ignore (forward-compatible with future V1 additions).
            }
        }
    }
    alpha
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn green_frame() -> Frame {
        let mut rgb24 = Vec::with_capacity(4 * 4 * 3);
        for _ in 0..16 {
            rgb24.extend_from_slice(&[0, 255, 0]);
        }
        Frame { width: 4, height: 4, rgb24 }
    }

    #[test]
    fn chroma_stack_returns_transparent_alpha() {
        let mut f = green_frame();
        let fx = cutora_model::EffectInstance {
            effect_id: "chroma-key".into(),
            params: HashMap::new(),
            enabled: true,
            ..Default::default()
        };
        let alpha = apply_effect_stack(&mut f, &[fx], &|_| None).unwrap();
        assert!(alpha.iter().all(|&a| a == 0));
    }

    #[test]
    fn disabled_effects_skipped() {
        let mut f = green_frame();
        let fx = cutora_model::EffectInstance {
            effect_id: "chroma-key".into(),
            params: HashMap::new(),
            enabled: false,
            ..Default::default()
        };
        assert!(apply_effect_stack(&mut f, &[fx], &|_| None).is_none());
    }

    #[test]
    fn unknown_effect_ignored() {
        let mut f = green_frame();
        let before = f.rgb24.clone();
        let fx = cutora_model::EffectInstance {
            effect_id: "future-effect".into(),
            params: HashMap::new(),
            enabled: true,
            ..Default::default()
        };
        assert!(apply_effect_stack(&mut f, &[fx], &|_| None).is_none());
        assert_eq!(f.rgb24, before);
    }

    #[test]
    fn sharpen_vignette_denoise_mosaic_apply() {
        let mut f = green_frame();
        let before = f.rgb24.clone();
        for (id, params) in [
            ("sharpen", HashMap::from([("radius".to_owned(), 2.0), ("amount".to_owned(), 1.0)])),
            ("denoise", HashMap::from([("strength".to_owned(), 1.0)])),
            ("vignette", HashMap::from([("strength".to_owned(), 1.0), ("softness".to_owned(), 0.6)])),
            ("mosaic", HashMap::from([("block_size".to_owned(), 2.0)])),
        ] {
            let fx = cutora_model::EffectInstance {
                effect_id: id.into(),
                params,
                enabled: true,
                ..Default::default()
            };
            assert!(apply_effect_stack(&mut f, &[fx], &|_| None).is_none());
        }
        // Vignette darkens corners of a solid frame; mosaic keeps size.
        assert_ne!(f.rgb24, before);
        assert_eq!(f.rgb24.len(), before.len());
    }

    #[test]
    fn hsl_curves_and_lut_apply() {
        let mut f = Frame { width: 2, height: 1, rgb24: vec![200, 30, 30, 30, 200, 30] };
        let fx = cutora_model::EffectInstance {
            effect_id: "hsl-curves".into(),
            params: HashMap::from([("hue_shift".to_owned(), 0.5)]),
            enabled: true,
            ..Default::default()
        };
        assert!(apply_effect_stack(&mut f, &[fx], &|_| None).is_none());
        // Hue shift by 0.5 turns red toward cyan.
        assert!(f.rgb24[2] > f.rgb24[0], "{:?}", &f.rgb24[0..3]);
        // LUT via resolver.
        let mut g = Frame { width: 1, height: 1, rgb24: vec![255, 0, 0] };
        let fx = cutora_model::EffectInstance {
            effect_id: "lut".into(),
            params: HashMap::new(),
            lut: "film.cube".into(),
            enabled: true,
            ..Default::default()
        };
        let lut = cutora_effects::parse_cube("TITLE x\nLUT_3D_SIZE 2\n0 0 0\n0 0 1\n0 1 0\n0 1 1\n1 0 0\n1 0 1\n1 1 0\n1 1 1\n").unwrap();
        assert!(apply_effect_stack(&mut g, &[fx], &|name| (name == "film.cube").then(|| lut.clone())).is_none());
        assert!(g.rgb24[0] > 250);
        // Missing LUT renders identity.
        let mut h = Frame { width: 1, height: 1, rgb24: vec![10, 20, 30] };
        let before = h.rgb24.clone();
        let fx = cutora_model::EffectInstance {
            effect_id: "lut".into(),
            params: HashMap::new(),
            lut: "gone.cube".into(),
            enabled: true,
            ..Default::default()
        };
        assert!(apply_effect_stack(&mut h, &[fx], &|_| None).is_none());
        assert_eq!(h.rgb24, before);
        // Empty LUT name is skipped.
        let mut k = Frame { width: 1, height: 1, rgb24: vec![10, 20, 30] };
        let fx = cutora_model::EffectInstance {
            effect_id: "lut".into(),
            params: HashMap::new(),
            enabled: true,
            ..Default::default()
        };
        assert!(apply_effect_stack(&mut k, &[fx], &|_| panic!("must not resolve")).is_none());
    }

    #[test]
    fn grade_identity_keeps_frame() {
        let mut f = Frame { width: 2, height: 1, rgb24: vec![10, 20, 30, 40, 50, 60] };
        let before = f.rgb24.clone();
        let fx = cutora_model::EffectInstance {
            effect_id: "grade".into(),
            params: HashMap::new(),
            enabled: true,
            ..Default::default()
        };
        assert!(apply_effect_stack(&mut f, &[fx], &|_| None).is_none());
        assert_eq!(f.rgb24, before);
    }
}
