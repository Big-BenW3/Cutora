//! Cutora theme — semantic color tokens, GPUI-independent.
//!
//! Light: white background + magenta `#E6007A` primary.
//! Dark: black `#0A0A0B` background + magenta `#FF2D9A` primary.
//!
//! No paywall badges or locked-quality patterns. Magenta is the signature color.

/// 8-bit RGBA color (0.0–1.0 floats).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rgba {
    /// Red channel.
    pub r: f32,
    /// Green channel.
    pub g: f32,
    /// Blue channel.
    pub b: f32,
    /// Alpha channel.
    pub a: f32,
}

impl Rgba {
    /// Build from 8-bit channels.
    #[must_use]
    pub const fn from_rgb8(r: u8, g: u8, b: u8) -> Self {
        Self {
            r: r as f32 / 255.0,
            g: g as f32 / 255.0,
            b: b as f32 / 255.0,
            a: 1.0,
        }
    }

    /// Parse `#rrggbb` or `#rrggbbaa`. Returns opaque black on bad input.
    #[must_use]
    pub fn from_hex(s: &str) -> Self {
        let s = s.trim_start_matches('#');
        let (hex, a) = if s.len() == 6 {
            (s, "ff")
        } else if s.len() == 8 {
            (&s[0..6], &s[6..8])
        } else {
            return Self { r: 0.0, g: 0.0, b: 0.0, a: 1.0 };
        };
        let channel = |h: &str| u8::from_str_radix(h, 16).unwrap_or(0) as f32 / 255.0;
        Self {
            r: channel(&hex[0..2]),
            g: channel(&hex[2..4]),
            b: channel(&hex[4..6]),
            a: channel(a),
        }
    }

    /// Relative luminance (sRGB) for contrast checks.
    #[must_use]
    pub fn luminance(self) -> f32 {
        0.2126 * self.r + 0.7152 * self.g + 0.0722 * self.b
    }
}

/// Signature magenta (light mode) `#E6007A`.
pub const PRIMARY_LIGHT: Rgba = Rgba::from_rgb8(0xE6, 0x00, 0x7A);
/// Signature magenta (dark mode) `#FF2D9A`.
pub const PRIMARY_DARK: Rgba = Rgba::from_rgb8(0xFF, 0x2D, 0x9A);
/// Light background `#FFFFFF`.
pub const BACKGROUND_LIGHT: Rgba = Rgba::from_rgb8(0xFF, 0xFF, 0xFF);
/// Dark background `#0A0A0B`.
pub const BACKGROUND_DARK: Rgba = Rgba::from_rgb8(0x0A, 0x0A, 0x0B);
/// Foreground text on light (near-black).
pub const FOREGROUND_LIGHT: Rgba = Rgba::from_rgb8(0x1A, 0x1A, 0x1A);
/// Foreground text on dark (near-white).
pub const FOREGROUND_DARK: Rgba = Rgba::from_rgb8(0xF5, 0xF5, 0xF7);
/// Borders on light.
pub const BORDER_LIGHT: Rgba = Rgba::from_rgb8(0xD4, 0xD4, 0xD8);
/// Borders on dark.
pub const BORDER_DARK: Rgba = Rgba::from_rgb8(0x2A, 0x2A, 0x2E);

/// Light or dark appearance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Appearance {
    /// White background.
    Light,
    /// Black background.
    Dark,
}

impl Appearance {
    /// Signature color for this appearance.
    #[must_use]
    pub fn primary(self) -> Rgba {
        match self {
            Appearance::Light => PRIMARY_LIGHT,
            Appearance::Dark => PRIMARY_DARK,
        }
    }

    /// Window background for this appearance.
    #[must_use]
    pub fn background(self) -> Rgba {
        match self {
            Appearance::Light => BACKGROUND_LIGHT,
            Appearance::Dark => BACKGROUND_DARK,
        }
    }

    /// Body text for this appearance.
    #[must_use]
    pub fn foreground(self) -> Rgba {
        match self {
            Appearance::Light => FOREGROUND_LIGHT,
            Appearance::Dark => FOREGROUND_DARK,
        }
    }

    /// Hairline borders for this appearance.
    #[must_use]
    pub fn border(self) -> Rgba {
        match self {
            Appearance::Light => BORDER_LIGHT,
            Appearance::Dark => BORDER_DARK,
        }
    }
}

/// Semantic color tokens (mirrors OpenCut `SemanticColors`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SemanticColors {
    /// Window background.
    pub background: Rgba,
    /// Body text.
    pub foreground: Rgba,
    /// Signature actions (export button, active states).
    pub primary: Rgba,
    /// Secondary fills.
    pub secondary: Rgba,
    /// Muted text.
    pub muted: Rgba,
    /// Accent highlights (same as primary in Cutora).
    pub accent: Rgba,
    /// Destructive actions.
    pub destructive: Rgba,
    /// Hairlines.
    pub border: Rgba,
    /// Text field fills.
    pub input: Rgba,
    /// Focus rings.
    pub ring: Rgba,
}

impl SemanticColors {
    /// Light appearance tokens.
    #[must_use]
    pub fn light() -> Self {
        Self {
            background: BACKGROUND_LIGHT,
            foreground: FOREGROUND_LIGHT,
            primary: PRIMARY_LIGHT,
            secondary: Rgba::from_hex("#F3E8FF"),
            muted: Rgba::from_hex("#71717A"),
            accent: PRIMARY_LIGHT,
            destructive: Rgba::from_hex("#E11D48"),
            border: BORDER_LIGHT,
            input: BACKGROUND_LIGHT,
            ring: PRIMARY_LIGHT,
        }
    }

    /// Dark appearance tokens.
    #[must_use]
    pub fn dark() -> Self {
        Self {
            background: BACKGROUND_DARK,
            foreground: FOREGROUND_DARK,
            primary: PRIMARY_DARK,
            secondary: Rgba::from_hex("#4C1D6E"),
            muted: Rgba::from_hex("#A1A1AA"),
            accent: PRIMARY_DARK,
            destructive: Rgba::from_hex("#F43F5E"),
            border: BORDER_DARK,
            input: Rgba::from_hex("#1A1A1A"),
            ring: PRIMARY_DARK,
        }
    }
}

/// Theme with colors + corner radius.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Theme {
    /// Semantic tokens.
    pub colors: SemanticColors,
    /// Corner radius px.
    pub radius: f32,
}

impl Theme {
    /// Light theme.
    #[must_use]
    pub fn light() -> Self {
        Self {
            colors: SemanticColors::light(),
            radius: 8.0,
        }
    }

    /// Dark theme.
    #[must_use]
    pub fn dark() -> Self {
        Self {
            colors: SemanticColors::dark(),
            radius: 8.0,
        }
    }

    /// Theme for an appearance.
    #[must_use]
    pub fn for_appearance(app: Appearance) -> Self {
        match app {
            Appearance::Light => Self::light(),
            Appearance::Dark => Self::dark(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brand_tokens_are_magenta() {
        for primary in [PRIMARY_LIGHT, PRIMARY_DARK] {
            // Magenta: strong red, present blue, almost no green.
            assert!(primary.r > 0.85, "r={}", primary.r);
            assert!(primary.g < 0.25, "g={}", primary.g);
            assert!(primary.b > 0.35, "b={}", primary.b);
            // Signature check: red must dominate blue.
            assert!(primary.r >= primary.b, "r={} b={}", primary.r, primary.b);
        }
    }

    #[test]
    fn light_is_white_dark_is_black() {
        assert_eq!(BACKGROUND_LIGHT, Rgba::from_hex("#FFFFFF"));
        assert_eq!(BACKGROUND_DARK, Rgba::from_hex("#0A0A0B"));
        assert!(BACKGROUND_LIGHT.luminance() > 0.9);
        assert!(BACKGROUND_DARK.luminance() < 0.05);
    }

    #[test]
    fn primaries_differ_per_appearance() {
        assert_ne!(PRIMARY_LIGHT, PRIMARY_DARK);
        assert_eq!(Appearance::Light.primary(), PRIMARY_LIGHT);
        assert_eq!(Appearance::Dark.primary(), PRIMARY_DARK);
    }

    #[test]
    fn foreground_contrasts_background() {
        for app in [Appearance::Light, Appearance::Dark] {
            let bg = app.background().luminance();
            let fg = app.foreground().luminance();
            assert!((bg - fg).abs() > 0.5, "app={app:?} bg={bg} fg={fg}");
        }
    }

    #[test]
    fn hex_endpoints() {
        assert_eq!(Rgba::from_hex("#000000"), Rgba::from_rgb8(0, 0, 0));
        assert_eq!(Rgba::from_hex("#FFFFFF"), Rgba::from_rgb8(255, 255, 255));
        assert_eq!(Rgba::from_hex("#FF007A"), Rgba::from_rgb8(0xFF, 0x00, 0x7A));
        assert_eq!(Rgba::from_hex("#E6007A"), PRIMARY_LIGHT);
    }

    #[test]
    fn theme_radius_and_tokens() {
        for theme in [Theme::light(), Theme::dark()] {
            assert_eq!(theme.radius, 8.0);
            assert_eq!(theme.colors.accent, theme.colors.primary);
            assert_eq!(theme.colors.ring, theme.colors.primary);
        }
        assert_eq!(Theme::for_appearance(Appearance::Light), Theme::light());
        assert_eq!(Theme::for_appearance(Appearance::Dark), Theme::dark());
    }
}
