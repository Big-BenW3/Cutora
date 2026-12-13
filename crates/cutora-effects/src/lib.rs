//! Effect definitions + shader registry (port of classic `lib/effects/definitions`).
//!
//! `resolveEffectPasses` is ALWAYS called — never read `.passes` directly.
//! New effect = 1 definition + 1 `.wgsl` + 1 registry line; desktop/CLI/MCP inherit.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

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
    _build: &str,
    _params: &[(String, f64)],
    _registry: &ShaderRegistry,
) -> EffectResult<Vec<Pass>> {
    Err(EffectsError::Effect("unknown".to_owned(), "build_passes not wired".to_owned()))
}

/// Built-in effect catalogue (V1 subset).
pub fn builtin_definitions() -> Vec<EffectDefinition> {
    vec![
        EffectDefinition {
            effect_type: "gaussian-blur".to_owned(),
            name: "Gaussian Blur".to_owned(),
            keywords: vec!["blur".to_owned()],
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
            params: vec![],
            passes: Some(vec![
                Pass { shader: ShaderId(1), uniforms: vec![("extract".into(), vec![1.0])] },
                Pass { shader: ShaderId(2), uniforms: vec![("blur_h".into(), vec![4.0, 2.0])] },
                Pass { shader: ShaderId(3), uniforms: vec![("blur_v".into(), vec![4.0, 2.0])] },
                Pass { shader: ShaderId(4), uniforms: vec![("composite".into(), vec![1.0])] },
            ]),
            build_passes: None,
        },
    ]
}
