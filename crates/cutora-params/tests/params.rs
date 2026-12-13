//! Headless integration tests for cutora-params public API surface.

use cutora_params::{
    coerce_param_value, parse_colour, ParamDefinition, ParamValue, ParamsError,
    number_channel_layout, color_channel_layout, string_channel_layout,
    LinearRgba, Srgba,
};

fn volume_def() -> ParamDefinition {
    ParamDefinition::Number {
        key: "volume".to_owned(),
        min: Some(0.0),
        max: Some(2.0),
        step: Some(0.1),
        display_multiplier: None,
        unit: None,
        short_label: None,
        keyframable: true,
        dependencies: None,
    }
}

#[test]
fn coerce_volume_clamps_to_max() {
    let def = volume_def();
    assert_eq!(
        coerce_param_value(&def, ParamValue::Number(5.0)).unwrap(),
        ParamValue::Number(2.0)
    );
}

#[test]
fn coerce_volume_clamps_to_min() {
    let def = volume_def();
    assert_eq!(
        coerce_param_value(&def, ParamValue::Number(-1.0)).unwrap(),
        ParamValue::Number(0.0)
    );
}

#[test]
fn coerce_volume_snaps_to_step() {
    let def = volume_def();
    let v = coerce_param_value(&def, ParamValue::Number(1.23)).unwrap();
    assert!(matches!(v, ParamValue::Number(n) if (n - 1.2).abs() < 0.001));
}

#[test]
fn coerce_boolean_from_number() {
    let def = ParamDefinition::Boolean { key: "mute".to_owned() };
    assert_eq!(
        coerce_param_value(&def, ParamValue::Number(0.0)).unwrap(),
        ParamValue::Boolean(false)
    );
    assert_eq!(
        coerce_param_value(&def, ParamValue::Number(1.0)).unwrap(),
        ParamValue::Boolean(true)
    );
    assert_eq!(
        coerce_param_value(&def, ParamValue::Boolean(true)).unwrap(),
        ParamValue::Boolean(true)
    );
}

#[test]
fn coerce_select_accepts_option_and_index() {
    let def = ParamDefinition::Select {
        key: "easing".to_owned(),
        options: vec!["line".to_owned(), "bezier".to_owned(), "hold".to_owned()],
    };
    assert_eq!(
        coerce_param_value(&def, ParamValue::String("bezier".to_owned())).unwrap(),
        ParamValue::String("bezier".to_owned())
    );
    assert_eq!(
        coerce_param_value(&def, ParamValue::Number(1.0)).unwrap(),
        ParamValue::String("bezier".to_owned())
    );
    assert!(coerce_param_value(&def, ParamValue::String("snap".to_owned())).is_err());
    assert!(coerce_param_value(&def, ParamValue::Number(99.0)).is_err());
}

#[test]
fn coerce_colour_from_hex_and_rgba() {
    let def = ParamDefinition::Color { key: "tint".to_owned() };
    let c = coerce_param_value(&def, ParamValue::String("#FF007A".to_owned())).unwrap();
    assert!(matches!(c, ParamValue::Colour(col) if col[0] > 0.99));
    let c = coerce_param_value(&def, ParamValue::String("rgba(255,0,122,1)".to_owned())).unwrap();
    assert!(matches!(c, ParamValue::Colour(col) if (col[3] - 1.0).abs() < 0.001));
    assert!(coerce_param_value(&def, ParamValue::String("notacolor".to_owned())).is_err());
}

#[test]
fn coerce_text_and_font() {
    let def = ParamDefinition::Text { key: "content".to_owned() };
    assert_eq!(
        coerce_param_value(&def, ParamValue::String("hello".to_owned())).unwrap(),
        ParamValue::String("hello".to_owned())
    );
    let def = ParamDefinition::Font { key: "font".to_owned() };
    assert_eq!(
        coerce_param_value(&def, ParamValue::String("Arial".to_owned())).unwrap(),
        ParamValue::String("Arial".to_owned())
    );
}

#[test]
fn coerce_bad_type_errors() {
    let def = volume_def();
    let err = coerce_param_value(&def, ParamValue::String("loud".to_owned())).unwrap_err();
    assert!(matches!(err, ParamsError::BadType { .. }));
}

#[test]
fn channel_layouts_are_distinct() {
    assert!(matches!(number_channel_layout(), cutora_params::ChannelLayout::Leaf(_)));
    assert!(matches!(color_channel_layout(), cutora_params::ChannelLayout::Composite(_)));
    assert!(matches!(string_channel_layout(), cutora_params::ChannelLayout::Leaf(_)));
}

#[test]
fn linear_rgba_constants() {
    assert_eq!(LinearRgba::BLACK, LinearRgba { r: 0.0, g: 0.0, b: 0.0, a: 1.0 });
    assert_eq!(LinearRgba::WHITE, LinearRgba { r: 1.0, g: 1.0, b: 1.0, a: 1.0 });
    assert_eq!(LinearRgba::MAGENTA, LinearRgba { r: 1.0, g: 0.0, b: 1.0, a: 1.0 });
}

#[test]
fn srgba_parse_hex() {
    let s = Srgba::parse_hex("#FF007A").unwrap();
    assert!((s.r - 1.0).abs() < 0.001);
    assert!(s.g.abs() < 0.001);
    assert!((s.b - 0.478).abs() < 0.01);
    assert!((s.a - 1.0).abs() < 0.001);
    assert!(Srgba::parse_hex("#GGGGGG").is_none());
    assert!(Srgba::parse_hex("#FFF").is_none());
}

#[test]
fn parse_colour_public_api() {
    let c = parse_colour("#FF007A").unwrap();
    assert!((c[0] - 1.0).abs() < 0.001);
    let c = parse_colour("rgba(255,0,122,1)").unwrap();
    assert!((c[3] - 1.0).abs() < 0.001);
    assert!(parse_colour("notacolor").is_none());
    assert!(parse_colour("").is_none());
}
