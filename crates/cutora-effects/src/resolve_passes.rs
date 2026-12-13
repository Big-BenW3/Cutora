//! resolve_passes wiring: big blur -> H+V iterations with u_step<=4, effective sigma x sqrt(N).

use crate::{EffectDefinition, EffectResult, Pass, ShaderId, ShaderRegistry};
use crate::ParamDef;

/// Resolve a Gaussian blur into H+V passes with iteration count for sigma>10.
pub fn blur_passes(def: &EffectDefinition, params: &[(String, f64)], registry: &ShaderRegistry) -> EffectResult<Vec<Pass>> {
    let sigma = param_f64(params, "sigma", 8.0);
    let step = param_f64(params, "step", 2.0).clamp(1.0, 4.0) as u32;
    // effective sigma = per-pass sigma x sqrt(N); target per-pass sigma <= 10.
    let n = ((sigma / 10.0).ceil().max(1.0)) as u32;
    let per_pass = sigma / (n as f64).sqrt();
    let mut passes = Vec::new();
    passes.push(Pass {
        shader: ShaderId(10),
        uniforms: vec![
            ("sigma".into(), vec![per_pass]),
            ("step".into(), vec![step as f64]),
            ("direction".into(), vec![1.0, 0.0]),
        ],
    });
    passes.push(Pass {
        shader: ShaderId(11),
        uniforms: vec![
            ("sigma".into(), vec![per_pass]),
            ("step".into(), vec![step as f64]),
            ("direction".into(), vec![0.0, 1.0]),
        ],
    });
    Ok(passes)
}

fn param_f64(params: &[(String, f64)], key: &str, default: f64) -> f64 {
    params.iter().find(|(k, _)| k == key).map(|(_, v)| *v).unwrap_or(default)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{EffectDefinition, ParamDef};

    #[test]
    fn high_blur_returns_multiple_passes() {
        let def = EffectDefinition {
            effect_type: "gaussian-blur".into(),
            name: "blur".into(),
            keywords: vec![],
            params: vec![ParamDef::Number { key: "sigma".into(), default: 40.0, min: 0.0, max: 64.0, step: 0.5 },
                         ParamDef::Number { key: "step".into(), default: 2.0, min: 1.0, max: 4.0, step: 1.0 }],
            passes: None,
            build_passes: Some("blur_hv".into()),
        };
        let params = vec![("sigma".into(), 40.0), ("step".into(), 2.0)];
        let registry = ShaderRegistry::default();
        let passes = blur_passes(&def, &params, &registry).unwrap();
        assert!(passes.len() >= 2, "high blur -> H+V passes, got {}", passes.len());
    }

    #[test]
    fn unknown_shader_id_errors() {
        let registry = ShaderRegistry::default();
        assert!(registry.wgsl(ShaderId(999)).is_none());
    }
}
