//! Coercion: snap to step, clamp, option check, colour parse.
//! Same fn used by inspector / CLI / MCP.

use crate::{
    definition::{ParamDefinition, ParamValue},
    ParamsError, ParamsResult,
};

/// Coerce a raw user value against a definition.
///
/// # Errors
/// Returns [`ParamsError`] when the value cannot be coerced.
pub fn coerce_param_value(
    def: &ParamDefinition,
    raw: ParamValue,
) -> ParamsResult<ParamValue> {
    match (def, raw) {
        (ParamDefinition::Number { min, max, step, .. }, ParamValue::Number(v)) => {
            let v = snap_to_step(v, *step);
            let v = clamp(v, *min, *max);
            Ok(ParamValue::Number(v))
        }
        (ParamDefinition::Boolean { .. }, ParamValue::Boolean(v)) => Ok(ParamValue::Boolean(v)),
        (ParamDefinition::Boolean { .. }, ParamValue::Number(v)) => {
            Ok(ParamValue::Boolean(v != 0.0))
        }
        (ParamDefinition::Text { .. }, ParamValue::String(s)) => {
            Ok(ParamValue::String(s))
        }
        (ParamDefinition::Color { .. }, ParamValue::Colour(c)) => Ok(ParamValue::Colour(c)),
        (ParamDefinition::Color { .. }, ParamValue::String(s)) => {
            let c = parse_colour(&s).ok_or(ParamsError::Invalid {
                key: color_key(def),
                message: format!("cannot parse colour {s:?}"),
            })?;
            Ok(ParamValue::Colour(c))
        }
        (ParamDefinition::Select { options, .. }, ParamValue::String(s)) => {
            if options.iter().any(|o| o == &s) {
                Ok(ParamValue::String(s))
            } else {
                Err(ParamsError::Invalid {
                    key: select_key(def),
                    message: format!("{s:?} not in options {options:?}"),
                })
            }
        }
        (ParamDefinition::Select { options, .. }, ParamValue::Number(n)) => {
            let idx = n as usize;
            if idx < options.len() {
                Ok(ParamValue::String(options[idx].clone()))
            } else {
                Err(ParamsError::Invalid {
                    key: select_key(def),
                    message: format!("index {n} out of range"),
                })
            }
        }
        (ParamDefinition::Font { .. }, ParamValue::String(s)) => Ok(ParamValue::String(s)),
        (def, _val) => Err(ParamsError::BadType {
            key: definition_key(def),
        }),
    }
}

fn definition_key(def: &ParamDefinition) -> String {
    match def {
        ParamDefinition::Number { key, .. } => key.clone(),
        ParamDefinition::Boolean { key, .. } => key.clone(),
        ParamDefinition::Text { key, .. } => key.clone(),
        ParamDefinition::Color { key, .. } => key.clone(),
        ParamDefinition::Select { key, .. } => key.clone(),
        ParamDefinition::Font { key, .. } => key.clone(),
    }
}

fn snap_to_step(v: f64, step: Option<f64>) -> f64 {
    match step {
        Some(s) if s > 0.0 => (v / s).round() * s,
        _ => v,
    }
}

fn clamp(v: f64, min: Option<f64>, max: Option<f64>) -> f64 {
    let v = min.map_or(v, |m| v.max(m));
    max.map_or(v, |m| v.min(m))
}

fn color_key(def: &ParamDefinition) -> String {
    match def {
        ParamDefinition::Color { key } => key.clone(),
        _ => "color".into(),
    }
}

fn select_key(def: &ParamDefinition) -> String {
    match def {
        ParamDefinition::Select { key, .. } => key.clone(),
        _ => "select".into(),
    }
}

/// Parse `#rrggbb` / `#rrggbbaa` / `rgba(r,g,b,a)` into linear RGBA [f32;4].
#[must_use]
pub fn parse_colour(s: &str) -> Option<[f32; 4]> {
    let s = s.trim();
    if let Some(hex) = s.strip_prefix('#') {
        let sr = crate::color::Srgba::parse_hex(hex)?;
        let lin: crate::color::LinearRgba = sr.into();
        return Some([lin.r, lin.g, lin.b, lin.a]);
    }
    if let Some(inner) = s.strip_prefix("rgba(").and_then(|x| x.strip_suffix(')')) {
        let parts: Vec<&str> = inner.split(',').collect();
        if parts.len() == 4 {
            let r: f32 = parts[0].trim().parse().ok()?;
            let g: f32 = parts[1].trim().parse().ok()?;
            let b: f32 = parts[2].trim().parse().ok()?;
            let a: f32 = parts[3].trim().parse().ok()?;
            let sr = crate::color::Srgba {
                r: r / 255.0,
                g: g / 255.0,
                b: b / 255.0,
                a,
            };
            let lin: crate::color::LinearRgba = sr.into();
            return Some([lin.r, lin.g, lin.b, lin.a]);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::definition::*;

    #[test]
    fn volume_clamps() {
        let def = ParamDefinition::Number {
            key: "volume".into(),
            min: Some(0.0),
            max: Some(2.0),
            step: Some(0.1),
            display_multiplier: None,
            unit: None,
            short_label: None,
            keyframable: true,
            dependencies: None,
        };
        assert_eq!(
            coerce_param_value(&def, ParamValue::Number(5.0)).unwrap(),
            ParamValue::Number(2.0)
        );
        assert_eq!(
            coerce_param_value(&def, ParamValue::Number(-1.0)).unwrap(),
            ParamValue::Number(0.0)
        );
        // 1.23 with step 0.1 -> ~1.2
        let v = coerce_param_value(&def, ParamValue::Number(1.23)).unwrap();
        assert!(matches!(v, ParamValue::Number(n) if (n - 1.2).abs() < 0.001));
    }

    #[test]
    fn bad_select_rejected() {
        let def = ParamDefinition::Select {
            key: "easing".into(),
            options: vec!["line".into(), "bezier".into(), "hold".into()],
        };
        assert!(coerce_param_value(&def, ParamValue::String("snap".into())).is_err());
        assert!(coerce_param_value(&def, ParamValue::String("line".into())).is_ok());
    }

    #[test]
    fn colour_parse() {
        let c = parse_colour("#FF007A").unwrap();
        assert!((c[0] - 1.0).abs() < 0.001);
        let c = parse_colour("rgba(255,0,122,1)").unwrap();
        assert!((c[3] - 1.0).abs() < 0.001);
        assert!(parse_colour("notacolor").is_none());
    }
}
