//! Inspector — selection-driven sections built from `params` definitions.
//!
//! Sections are never hard-coded per clip: the inspector builds widgets from
//! the same [`cutora_params::ParamDefinition`] registry that CLI/MCP coerce
//! through, so a new property appears everywhere at once.

use cutora_model::scene::TrackType;
use cutora_params::{ParamDefinition, ParamValue};

/// Inspector section for the current selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InspectorSection {
    /// Empty state ("click a clip").
    Empty,
    /// Scale / transform / rotation / alpha / speed.
    Video,
    /// Volume / fades / pan.
    Audio,
    /// Font / size / spacing / border / shadow.
    Text,
    /// Effect sliders (one per `EffectDefinition.params`).
    Effect,
    /// Mask shape + feather + stroke.
    Mask,
    /// Constant vs curve speed.
    Speed,
}

/// Sections for a lane type.
#[must_use]
pub fn sections_for(track: TrackType) -> Vec<InspectorSection> {
    match track {
        TrackType::VideoMain | TrackType::VideoOverlay => {
            vec![InspectorSection::Video, InspectorSection::Effect, InspectorSection::Mask, InspectorSection::Speed]
        }
        TrackType::MultiCam => {
            vec![InspectorSection::Video, InspectorSection::Effect, InspectorSection::Mask, InspectorSection::Speed]
        }
        TrackType::Audio => vec![InspectorSection::Audio],
        TrackType::TextManual | TrackType::TextAuto => {
            vec![InspectorSection::Text, InspectorSection::Effect]
        }
        TrackType::Sticker => vec![InspectorSection::Video, InspectorSection::Effect, InspectorSection::Mask],
        TrackType::Effect => vec![InspectorSection::Effect],
    }
}

/// Whether a section is advanced-gated (hidden until relevant clip + toggle).
#[must_use]
pub fn is_advanced_section(section: InspectorSection) -> bool {
    matches!(
        section,
        InspectorSection::Effect | InspectorSection::Mask | InspectorSection::Speed
    )
}

/// Visible sections under progressive disclosure.
/// Basic sections always show; advanced show when `advanced` is on.
#[must_use]
pub fn visible_sections(track: TrackType, advanced: bool) -> Vec<InspectorSection> {
    sections_for(track)
        .into_iter()
        .filter(|s| advanced || !is_advanced_section(*s))
        .collect()
}

/// Advanced feature ids gated behind the toggle.
#[must_use]
pub fn advanced_features() -> Vec<&'static str> {
    vec!["optical-flow", "lut", "multicam", "vocal-isolate", "hsl-curves"]
}

/// One generated widget row.
#[derive(Debug, Clone, PartialEq)]
pub struct ParamWidget {
    /// Param key (e.g. `volume`, `sigma`).
    pub key: String,
    /// Human label.
    pub label: String,
    /// Whether a keyframe diamond is shown.
    pub keyframable: bool,
    /// Current coerced value.
    pub value: ParamValue,
}

/// Build widgets for a section from definitions + current values.
/// Values that fail coercion keep their definition default and are reported.
pub fn widgets_for(
    defs: &[ParamDefinition],
    values: &[(String, ParamValue)],
) -> (Vec<ParamWidget>, Vec<String>) {
    let mut widgets = Vec::new();
    let mut errors = Vec::new();
    for def in defs {
        let key = def_key(def);
        let raw = values.iter().find(|(k, _)| k == &key).map(|(_, v)| v.clone());
        let default = default_for(def);
        match raw {
            None => widgets.push(ParamWidget {
                key: key.clone(),
                label: label_for(&key),
                keyframable: is_keyframable(def),
                value: default,
            }),
            Some(v) => match cutora_params::coerce_param_value(def, v) {
                Ok(coerced) => widgets.push(ParamWidget {
                    key: key.clone(),
                    label: label_for(&key),
                    keyframable: is_keyframable(def),
                    value: coerced,
                }),
                Err(e) => {
                    errors.push(format!("{key}: {e}"));
                    widgets.push(ParamWidget {
                        key: key.clone(),
                        label: label_for(&key),
                        keyframable: is_keyframable(def),
                        value: default,
                    });
                }
            },
        }
    }
    (widgets, errors)
}

fn def_key(def: &ParamDefinition) -> String {
    match def {
        ParamDefinition::Number { key, .. } => key.clone(),
        ParamDefinition::Boolean { key } => key.clone(),
        ParamDefinition::Text { key } => key.clone(),
        ParamDefinition::Color { key } => key.clone(),
        ParamDefinition::Select { key, .. } => key.clone(),
        ParamDefinition::Font { key } => key.clone(),
    }
}

fn is_keyframable(def: &ParamDefinition) -> bool {
    matches!(def, ParamDefinition::Number { keyframable: true, .. })
}

fn default_for(def: &ParamDefinition) -> ParamValue {
    match def {
        ParamDefinition::Number { .. } => ParamValue::Number(0.0),
        ParamDefinition::Boolean { .. } => ParamValue::Boolean(false),
        ParamDefinition::Text { .. }
        | ParamDefinition::Select { .. }
        | ParamDefinition::Font { .. } => ParamValue::String(String::new()),
        ParamDefinition::Color { .. } => ParamValue::Colour([1.0, 1.0, 1.0, 1.0]),
    }
}

fn label_for(key: &str) -> String {
    key.replace('_', " ")
}

/// Animated text template ids for the desktop text panel gallery.
/// Same registry as CLI `--template` and MCP `element_set_text.template`.
#[must_use]
pub fn text_template_options() -> Vec<(String, String)> {
    cutora_textgfx::list_templates()
        .iter()
        .map(|(id, desc)| {
            let label = if id.is_empty() { "static".to_owned() } else { (*id).to_owned() };
            (label, (*desc).to_owned())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn video_defs() -> Vec<ParamDefinition> {
        vec![
            ParamDefinition::Number {
                key: "volume".into(),
                min: Some(0.0),
                max: Some(2.0),
                step: Some(0.1),
                display_multiplier: None,
                unit: None,
                short_label: None,
                keyframable: true,
                dependencies: None,
            },
            ParamDefinition::Select {
                key: "easing".into(),
                options: vec!["line".into(), "bezier".into(), "hold".into()],
            },
        ]
    }

    #[test]
    fn sections_cover_every_lane() {
        assert!(sections_for(TrackType::VideoMain).contains(&InspectorSection::Video));
        assert!(sections_for(TrackType::Audio).contains(&InspectorSection::Audio));
        assert!(sections_for(TrackType::TextManual).contains(&InspectorSection::Text));
        assert!(sections_for(TrackType::Effect).contains(&InspectorSection::Effect));
        // Every lane yields at least one section (never a dead inspector).
        for lane in [
            TrackType::VideoMain,
            TrackType::VideoOverlay,
            TrackType::MultiCam,
            TrackType::TextManual,
            TrackType::TextAuto,
            TrackType::Audio,
            TrackType::Sticker,
            TrackType::Effect,
        ] {
            assert!(!sections_for(lane).is_empty(), "{lane:?}");
        }
    }

    #[test]
    fn progressive_disclosure_hides_advanced() {
        let basic = visible_sections(TrackType::VideoMain, false);
        assert!(basic.contains(&InspectorSection::Video));
        assert!(!basic.contains(&InspectorSection::Effect));
        let full = visible_sections(TrackType::VideoMain, true);
        assert!(full.contains(&InspectorSection::Effect));
        assert!(full.contains(&InspectorSection::Mask));
        assert!(!advanced_features().is_empty());
    }

    #[test]
    fn widgets_coerce_and_report() {
        let defs = video_defs();
        let (widgets, errors) = widgets_for(
            &defs,
            &[("volume".into(), ParamValue::Number(5.0)), ("easing".into(), ParamValue::String("snap".into()))],
        );
        assert_eq!(widgets.len(), 2);
        // Volume clamped to max through the same coerce CLI/MCP use.
        assert_eq!(widgets[0].value, ParamValue::Number(2.0));
        assert!(widgets[0].keyframable);
        // Bad select falls back to default and is reported.
        assert_eq!(errors.len(), 1);
        assert!(errors[0].contains("easing"));
    }

    #[test]
    fn widgets_missing_values_use_defaults() {
        let defs = video_defs();
        let (widgets, errors) = widgets_for(&defs, &[]);
        assert_eq!(widgets.len(), 2);
        assert!(errors.is_empty());
        assert_eq!(widgets[0].value, ParamValue::Number(0.0));
    }

    #[test]
    fn text_templates_cover_registry() {
        let opts = text_template_options();
        assert!(opts.iter().any(|(id, _)| id == "static"));
        for id in ["pop", "fade", "slide-up", "slide-left", "bounce", "typewriter"] {
            assert!(opts.iter().any(|(o, _)| o == id), "missing {id}");
        }
    }
}
