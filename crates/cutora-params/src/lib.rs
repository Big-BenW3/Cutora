//! Parameter definitions + channel layouts + coercion (port of classic
//! `lib/params/index.ts`).
//!
//! Every animatable property is defined once here; inspector/CLI/MCP validate
//! through the same `coerce`. Colour is composite r/g/b/a shared, sRGB↔linear.

mod color;
mod coerce;
mod definition;

pub use color::{LinearRgba, Srgba};
pub use coerce::{coerce_param_value, parse_colour};
pub use definition::{
    ParamDefinition, ParamValue, ParamValues, ChannelValueKind, ChannelEasingMode,
    ChannelLayout, LeafChannelLayout, CompositeChannelLayout,
    number_channel_layout, boolean_channel_layout, string_channel_layout, color_channel_layout,
};

/// Errors from param coercion / validation.
#[derive(Debug, thiserror::Error)]
pub enum ParamsError {
    #[error("param {key}: {message}")]
    Invalid { key: String, message: String },
    #[error("unknown param {key}")]
    UnknownKey { key: String },
    #[error("bad value type for param {key}")]
    BadType { key: String },
}

pub type ParamsResult<T> = std::result::Result<T, ParamsError>;
