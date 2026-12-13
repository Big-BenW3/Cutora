//! Colour math: sRGB <-> linear RGBA, no external colour crate.

use serde::{Deserialize, Serialize};

/// Linear RGBA (values 0..1).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(from = "Srgba", into = "Srgba")]
pub struct LinearRgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

/// sRGB RGBA (values 0..1).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Srgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl LinearRgba {
    pub const BLACK: Self = Self { r: 0.0, g: 0.0, b: 0.0, a: 1.0 };
    pub const WHITE: Self = Self { r: 1.0, g: 1.0, b: 1.0, a: 1.0 };
    pub const MAGENTA: Self = Self { r: 1.0, g: 0.0, b: 1.0, a: 1.0 };
}

impl Srgba {
    /// Parse `#rrggbb` or `#rrggbbaa`.
    #[must_use]
    pub fn parse_hex(s: &str) -> Option<Self> {
        let s = s.trim_start_matches('#');
        let (hex, a) = if s.len() == 6 {
            (s, "ff")
        } else if s.len() == 8 {
            (&s[0..6], &s[6..8])
        } else {
            return None;
        };
        let r = u8::from_str_radix(&hex[0..2], 16).ok()? as f32 / 255.0;
        let g = u8::from_str_radix(&hex[2..4], 16).ok()? as f32 / 255.0;
        let b = u8::from_str_radix(&hex[4..6], 16).ok()? as f32 / 255.0;
        let a = u8::from_str_radix(a, 16).ok()? as f32 / 255.0;
        Some(Self { r, g, b, a })
    }
}

impl From<LinearRgba> for Srgba {
    fn from(l: LinearRgba) -> Self {
        Self {
            r: lin_to_srgb(l.r),
            g: lin_to_srgb(l.g),
            b: lin_to_srgb(l.b),
            a: l.a,
        }
    }
}

impl From<Srgba> for LinearRgba {
    fn from(s: Srgba) -> Self {
        Self {
            r: srgb_to_lin(s.r),
            g: srgb_to_lin(s.g),
            b: srgb_to_lin(s.b),
            a: s.a,
        }
    }
}

#[must_use]
fn srgb_to_lin(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

#[must_use]
fn lin_to_srgb(c: f32) -> f32 {
    if c <= 0.0031308 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn srgb_linear_round_trip() {
        let s = Srgba { r: 0.5, g: 0.2, b: 0.8, a: 1.0 };
        let l: LinearRgba = s.into();
        let back: Srgba = l.into();
        assert!((s.r - back.r).abs() < 0.001);
        assert!((s.g - back.g).abs() < 0.001);
        assert!((s.b - back.b).abs() < 0.001);
        assert!((s.a - back.a).abs() < 0.001);
    }

    #[test]
    fn parse_hex() {
        let s = Srgba::parse_hex("#FF007A").unwrap();
        assert!((s.r - 1.0).abs() < 0.001);
        assert!((s.g).abs() < 0.001);
        assert!((s.b - 0.478).abs() < 0.01);
        assert!((s.a - 1.0).abs() < 0.001);
    }
}
