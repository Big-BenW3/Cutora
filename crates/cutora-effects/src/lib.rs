//! Effect definitions + shader registry (port of classic `lib/effects/definitions`).
//!
//! `resolveEffectPasses` is ALWAYS called — never read `.passes` directly.
//! New effect = 1 definition + 1 `.wgsl` + 1 registry line; desktop/CLI/MCP inherit.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub mod cpu;
mod resolve_passes;

pub use cpu::{
    BackgroundMode, ChromaParams, GradeParams, Lut3D, apply_blur, apply_denoise, apply_grade,
    apply_hsl_curves, apply_lut, apply_mosaic, apply_sharpen, apply_vignette, chroma_alpha,
    composite_background, despill, parse_cube,
};

/// Stable effect shader id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ShaderId(pub u32);

/// One render pass.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pass {
    pub shader: ShaderId,
    /// uniforms serialised as `[n]` to match classic normalizeUniformValue.
    pub uniforms: Vec<(String, Vec<f64>)>,
}

/// Effect definition.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EffectDefinition {
    pub effect_type: String,
    pub name: String,
    pub keywords: Vec<String>,
    pub params: Vec<crate::ParamDef>,
    /// `passes` static list OR `build_passes` dynamic (mutually exclusive).
    #[serde(default)]
    pub passes: Option<Vec<Pass>>,
    #[serde(default)]
    pub build_passes: Option<String>, // name of build_passes fn, resolved at registry
}

/// Parameter definition (number/boolean/colour/select).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind")]
pub enum ParamDef {
    Number {
        key: String,
        default: f64,
        min: f64,
        max: f64,
        step: f64,
    },
    Boolean { key: String, default: bool },
    Colour { key: String, default: [f32; 4] },
    Select { key: String, default: String, options: Vec<String> },
}

/// Errors.
#[derive(Debug, thiserror::Error)]
pub enum EffectsError {
    #[error("unknown shader id {0:?}")]
    UnknownShader(ShaderId),
    #[error("effect {0}: {1}")]
    Effect(String, String),
}

pub type EffectResult<T> = std::result::Result<T, EffectsError>;

/// Shader registry: ShaderId -> WGSL source (precompiled pipeline at surface).
pub struct ShaderRegistry {
    shaders: HashMap<ShaderId, String>,
}

impl ShaderRegistry {
    pub fn new() -> Self {
        Self { shaders: HashMap::new() }
    }
    pub fn register(&mut self, id: ShaderId, wgsl: String) {
        self.shaders.insert(id, wgsl);
    }
    #[must_use]
    pub fn wgsl(&self, id: ShaderId) -> Option<&String> {
        self.shaders.get(&id)
    }
}

impl Default for ShaderRegistry {
    fn default() -> Self {
        Self::new()
    }
}

/// Always resolve passes through this (never read `def.passes` directly).
pub fn resolve_effect_passes(
    def: &EffectDefinition,
    params: &[(String, f64)],
    registry: &ShaderRegistry,
    w: u32,
    h: u32,
) -> EffectResult<Vec<Pass>> {
    let _ = (w, h);
    if let Some(passes) = &def.passes {
        return Ok(passes.clone());
    }
    if let Some(build) = &def.build_passes {
        return resolve_build_passes(build, params, registry);
    }
    Err(EffectsError::Effect(
        def.name.clone(),
        "no passes or build_passes".to_owned(),
    ))
}

fn resolve_build_passes(
    build: &str,
    params: &[(String, f64)],
    registry: &ShaderRegistry,
) -> EffectResult<Vec<Pass>> {
    match build {
        "blur_hv" => crate::resolve_passes::blur_passes(
            &EffectDefinition {
                effect_type: "gaussian-blur".into(),
                name: "Gaussian Blur".into(),
                keywords: vec![],
                params: vec![],
                passes: None,
                build_passes: None,
            },
            params,
            registry,
        ),
        other => Err(EffectsError::Effect(
            other.to_owned(),
            "unknown build_passes (fix: use blur_hv or a static pass list)".to_owned(),
        )),
    }
}

/// Built-in effect catalogue (V1: blur, bloom, chroma-key, background, grade,
/// sharpen, denoise, vignette, mosaic, hsl-curves, lut).
pub fn builtin_definitions() -> Vec<EffectDefinition> {
    vec![
        EffectDefinition {
            effect_type: "gaussian-blur".to_owned(),
            name: "Gaussian Blur".to_owned(),
            keywords: vec!["blur".to_owned(), "soften".to_owned()],
            params: vec![
                ParamDef::Number { key: "sigma".into(), default: 8.0, min: 0.0, max: 64.0, step: 0.5 },
                ParamDef::Number { key: "step".into(), default: 2.0, min: 1.0, max: 4.0, step: 1.0 },
            ],
            passes: None,
            build_passes: Some("blur_hv".into()),
        },
        EffectDefinition {
            effect_type: "bloom".to_owned(),
            name: "Bloom".to_owned(),
            keywords: vec!["glow".to_owned()],
            params: vec![
                ParamDef::Number { key: "strength".into(), default: 0.6, min: 0.0, max: 1.0, step: 0.05 },
                ParamDef::Number { key: "radius".into(), default: 8.0, min: 0.0, max: 32.0, step: 0.5 },
            ],
            passes: Some(vec![
                Pass { shader: ShaderId(1), uniforms: vec![("extract".into(), vec![1.0])] },
                Pass { shader: ShaderId(2), uniforms: vec![("blur_h".into(), vec![4.0, 2.0])] },
                Pass { shader: ShaderId(3), uniforms: vec![("blur_v".into(), vec![4.0, 2.0])] },
                Pass { shader: ShaderId(4), uniforms: vec![("composite".into(), vec![1.0])] },
            ]),
            build_passes: None,
        },
        EffectDefinition {
            effect_type: "chroma-key".to_owned(),
            name: "Chroma Key".to_owned(),
            keywords: vec!["green".to_owned(), "screen".to_owned(), "key".to_owned()],
            params: vec![
                ParamDef::Colour { key: "key".into(), default: [0.0, 1.0, 0.0, 1.0] },
                ParamDef::Number { key: "similarity".into(), default: 0.4, min: 0.0, max: 1.0, step: 0.01 },
                ParamDef::Number { key: "smoothness".into(), default: 0.15, min: 0.0, max: 1.0, step: 0.01 },
                ParamDef::Number { key: "spill".into(), default: 0.5, min: 0.0, max: 1.0, step: 0.01 },
            ],
            passes: Some(vec![
                Pass { shader: ShaderId(20), uniforms: vec![("key".into(), vec![0.0, 1.0, 0.0])] },
            ]),
            build_passes: None,
        },
        EffectDefinition {
            effect_type: "background-blur".to_owned(),
            name: "Background Blur".to_owned(),
            keywords: vec!["background".to_owned(), "portrait".to_owned(), "blur".to_owned()],
            params: vec![
                ParamDef::Number { key: "similarity".into(), default: 0.4, min: 0.0, max: 1.0, step: 0.01 },
                ParamDef::Number { key: "smoothness".into(), default: 0.15, min: 0.0, max: 1.0, step: 0.01 },
                ParamDef::Number { key: "sigma".into(), default: 12.0, min: 0.0, max: 64.0, step: 0.5 },
            ],
            passes: Some(vec![
                Pass { shader: ShaderId(20), uniforms: vec![("key".into(), vec![0.0, 1.0, 0.0])] },
                Pass { shader: ShaderId(21), uniforms: vec![("sigma".into(), vec![12.0])] },
            ]),
            build_passes: None,
        },
        EffectDefinition {
            effect_type: "background-remove".to_owned(),
            name: "Background Remove".to_owned(),
            keywords: vec!["background".to_owned(), "remove".to_owned(), "transparent".to_owned()],
            params: vec![
                ParamDef::Number { key: "similarity".into(), default: 0.4, min: 0.0, max: 1.0, step: 0.01 },
                ParamDef::Number { key: "smoothness".into(), default: 0.15, min: 0.0, max: 1.0, step: 0.01 },
            ],
            passes: Some(vec![
                Pass { shader: ShaderId(20), uniforms: vec![("key".into(), vec![0.0, 1.0, 0.0])] },
            ]),
            build_passes: None,
        },
        EffectDefinition {
            effect_type: "grade".to_owned(),
            name: "Colour Grade".to_owned(),
            keywords: vec!["color".to_owned(), "grade".to_owned(), "exposure".to_owned()],
            params: vec![
                ParamDef::Number { key: "exposure".into(), default: 0.0, min: -3.0, max: 3.0, step: 0.1 },
                ParamDef::Number { key: "brightness".into(), default: 0.0, min: -1.0, max: 1.0, step: 0.01 },
                ParamDef::Number { key: "contrast".into(), default: 1.0, min: 0.0, max: 2.0, step: 0.05 },
                ParamDef::Number { key: "saturation".into(), default: 1.0, min: 0.0, max: 2.0, step: 0.05 },
                ParamDef::Number { key: "warmth".into(), default: 0.0, min: -1.0, max: 1.0, step: 0.05 },
                ParamDef::Number { key: "temperature".into(), default: 0.0, min: -1.0, max: 1.0, step: 0.05 },
                ParamDef::Number { key: "tint".into(), default: 0.0, min: -1.0, max: 1.0, step: 0.05 },
            ],
            passes: Some(vec![
                Pass { shader: ShaderId(30), uniforms: vec![("grade".into(), vec![0.0, 1.0, 1.0, 0.0])] },
            ]),
            build_passes: None,
        },
        EffectDefinition {
            effect_type: "sharpen".to_owned(),
            name: "Sharpen".to_owned(),
            keywords: vec!["sharpen".to_owned(), "detail".to_owned(), "unsharp".to_owned()],
            params: vec![
                ParamDef::Number { key: "radius".into(), default: 2.0, min: 0.0, max: 16.0, step: 0.5 },
                ParamDef::Number { key: "amount".into(), default: 0.8, min: 0.0, max: 2.0, step: 0.05 },
            ],
            passes: Some(vec![
                Pass { shader: ShaderId(31), uniforms: vec![("sharpen".into(), vec![2.0, 0.8])] },
            ]),
            build_passes: None,
        },
        EffectDefinition {
            effect_type: "denoise".to_owned(),
            name: "Denoise".to_owned(),
            keywords: vec!["denoise".to_owned(), "noise".to_owned(), "smooth".to_owned()],
            params: vec![
                ParamDef::Number { key: "strength".into(), default: 0.5, min: 0.0, max: 1.0, step: 0.05 },
            ],
            passes: Some(vec![
                Pass { shader: ShaderId(32), uniforms: vec![("denoise".into(), vec![0.5])] },
            ]),
            build_passes: None,
        },
        EffectDefinition {
            effect_type: "vignette".to_owned(),
            name: "Vignette".to_owned(),
            keywords: vec!["vignette".to_owned(), "corners".to_owned(), "frame".to_owned()],
            params: vec![
                ParamDef::Number { key: "strength".into(), default: 0.5, min: 0.0, max: 1.0, step: 0.05 },
                ParamDef::Number { key: "softness".into(), default: 0.6, min: 0.01, max: 1.0, step: 0.05 },
            ],
            passes: Some(vec![
                Pass { shader: ShaderId(33), uniforms: vec![("vignette".into(), vec![0.5, 0.6])] },
            ]),
            build_passes: None,
        },
        EffectDefinition {
            effect_type: "mosaic".to_owned(),
            name: "Mosaic".to_owned(),
            keywords: vec!["mosaic".to_owned(), "pixelate".to_owned(), "censor".to_owned(), "blur".to_owned()],
            params: vec![
                ParamDef::Number { key: "block_size".into(), default: 12.0, min: 2.0, max: 128.0, step: 1.0 },
            ],
            passes: Some(vec![
                Pass { shader: ShaderId(34), uniforms: vec![("mosaic".into(), vec![12.0])] },
            ]),
            build_passes: None,
        },
        EffectDefinition {
            effect_type: "hsl-curves".to_owned(),
            name: "HSL Curves".to_owned(),
            keywords: vec!["hsl".to_owned(), "curves".to_owned(), "color".to_owned(), "grade".to_owned()],
            params: vec![
                ParamDef::Number { key: "hue_shift".into(), default: 0.0, min: -1.0, max: 1.0, step: 0.01 },
            ],
            passes: Some(vec![
                Pass { shader: ShaderId(35), uniforms: vec![("hsl".into(), vec![0.0])] },
            ]),
            build_passes: None,
        },
        EffectDefinition {
            effect_type: "lut".to_owned(),
            name: "3D LUT".to_owned(),
            keywords: vec!["lut".to_owned(), "cube".to_owned(), "color".to_owned(), "film".to_owned()],
            params: vec![],
            passes: Some(vec![
                Pass { shader: ShaderId(36), uniforms: vec![("lut".into(), vec![1.0])] },
            ]),
            build_passes: None,
        },
    ]
}

/// Strip the `effect:` prefix callers use (`effect:chroma-key` -> `chroma-key`).
#[must_use]
pub fn normalize_effect_id(id: &str) -> &str {
    id.strip_prefix("effect:").unwrap_or(id)
}

/// Find a built-in definition by id (prefix-tolerant).
#[must_use]
pub fn lookup_builtin(effect_id: &str) -> Option<EffectDefinition> {
    let want = normalize_effect_id(effect_id);
    builtin_definitions().into_iter().find(|d| d.effect_type == want)
}

/// Validate + clamp a param map against its definition.
/// Unknown keys are dropped; out-of-range numbers are clamped to [min, max].
#[must_use]
pub fn validate_params(
    def: &EffectDefinition,
    params: &std::collections::HashMap<String, f64>,
) -> std::collections::HashMap<String, f64> {
    let mut out = std::collections::HashMap::new();
    for p in &def.params {
        match p {
            ParamDef::Number { key, default, min, max, .. } => {
                let v = params.get(key).copied().unwrap_or(*default);
                out.insert(key.clone(), v.clamp(*min, *max));
            }
            ParamDef::Boolean { key, default } => {
                // Booleans arrive as 0.0/1.0 in the generic map.
                let v = params.get(key).copied().unwrap_or(if *default { 1.0 } else { 0.0 });
                out.insert(key.clone(), if v >= 0.5 { 1.0 } else { 0.0 });
            }
            ParamDef::Colour { key, default } => {
                // Packed as 4 keys `<key>_r/g/b/a`; keep scalar sentinel here.
                let _ = (key, default);
            }
            ParamDef::Select { key, default, options } => {
                let _ = (options, default);
                // Selects are validated at the surface; keep default sentinel.
                out.insert(key.clone(), 0.0);
            }
        }
    }
    // Preserve colour channel keys (key_r/g/b/a, etc.) verbatim, clamped 0..1.
    for (k, v) in params {
        if k.ends_with("_r") || k.ends_with("_g") || k.ends_with("_b") || k.ends_with("_a") {
            out.insert(k.clone(), v.clamp(0.0, 1.0));
        }
    }
    out
}
