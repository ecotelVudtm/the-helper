use helper_domain::bot::ThemeTint;
use helper_domain::config::GlassPreset;

/// Linear RGBA color (`0.0..=1.0`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const fn rgba(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    pub const fn from_rgb_u8(r: u8, g: u8, b: u8, a: f32) -> Self {
        Self {
            r: r as f32 / 255.0,
            g: g as f32 / 255.0,
            b: b as f32 / 255.0,
            a,
        }
    }

    pub fn with_alpha(self, alpha: f32) -> Self {
        Self {
            a: (self.a * alpha).clamp(0.0, 1.0),
            ..self
        }
    }

    pub fn from_tint_accent(tint: ThemeTint) -> Self {
        Self {
            r: (tint.r + (1.0 - tint.r) * 0.28).clamp(0.0, 1.0),
            g: (tint.g + (1.0 - tint.g) * 0.28).clamp(0.0, 1.0),
            b: (tint.b + (1.0 - tint.b) * 0.28).clamp(0.0, 1.0),
            a: 0.96,
        }
    }
}

/// Core color palette tokens for Liquid Glass aesthetics.
pub struct ColorTokens;

impl ColorTokens {
    pub const TEXT_PRIMARY: Color = Color::from_rgb_u8(245, 249, 255, 0.96);
    pub const TEXT_MUTED: Color = Color::from_rgb_u8(205, 224, 245, 0.72);
    pub const ACCENT_WATER: Color = Color::from_rgb_u8(56, 189, 248, 1.0);
    pub const ACCENT_GLOW: Color = Color::from_rgb_u8(125, 211, 252, 0.92);
    pub const STATUS_ACTIVE: Color = Color::from_rgb_u8(52, 211, 153, 1.0);
    pub const STATUS_IDLE: Color = Color::from_rgb_u8(148, 163, 184, 0.75);
    pub const CONTROL_BG: Color = Color::from_rgb_u8(15, 23, 42, 0.62);
    pub const CONTROL_HOVER: Color = Color::from_rgb_u8(255, 255, 255, 0.16);
    pub const BORDER_SUBTLE: Color = Color::from_rgb_u8(255, 255, 255, 0.24);
}

/// Optical material parameters for the Liquid Glass droplet & screen frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlassMaterial {
    pub body_top: Color,
    pub body_bottom: Color,
    pub rim_top: Color,
    pub rim_bottom: Color,
    pub sheen: Color,
    pub caustic: Color,
}

impl GlassMaterial {
    pub fn from_preset(preset: GlassPreset, opacity: f32) -> Self {
        Self::from_preset_and_tint(preset, opacity, ThemeTint::default())
    }

    pub fn from_preset_and_tint(preset: GlassPreset, opacity: f32, tint: ThemeTint) -> Self {
        let op = opacity.clamp(0.35, 1.0);
        let tr = tint.r.clamp(0.05, 0.96);
        let tg = tint.g.clamp(0.05, 0.96);
        let tb = tint.b.clamp(0.05, 0.96);

        let top = Color::rgba(
            (tr + (1.0 - tr) * 0.42).clamp(0.0, 1.0),
            (tg + (1.0 - tg) * 0.42).clamp(0.0, 1.0),
            (tb + (1.0 - tb) * 0.42).clamp(0.0, 1.0),
            0.80 * op,
        );
        let bottom = Color::rgba(
            (tr * 0.48).clamp(0.02, 0.90),
            (tg * 0.48).clamp(0.02, 0.90),
            (tb * 0.48).clamp(0.02, 0.90),
            0.90 * op,
        );
        let caustic = Color::rgba(
            (tr + (1.0 - tr) * 0.48).clamp(0.0, 1.0),
            (tg + (1.0 - tg) * 0.48).clamp(0.0, 1.0),
            (tb + (1.0 - tb) * 0.48).clamp(0.0, 1.0),
            0.60,
        );
        let rim_top = Color::rgba(
            (tr + (1.0 - tr) * 0.80).clamp(0.0, 1.0),
            (tg + (1.0 - tg) * 0.80).clamp(0.0, 1.0),
            (tb + (1.0 - tb) * 0.80).clamp(0.0, 1.0),
            0.84,
        );
        let rim_bottom = Color::rgba(
            (tr + (1.0 - tr) * 0.25).clamp(0.0, 1.0),
            (tg + (1.0 - tg) * 0.25).clamp(0.0, 1.0),
            (tb + (1.0 - tb) * 0.25).clamp(0.0, 1.0),
            0.55,
        );

        match preset {
            GlassPreset::Liquid => Self {
                body_top: top,
                body_bottom: bottom,
                rim_top,
                rim_bottom,
                sheen: Color::from_rgb_u8(255, 255, 255, 0.65),
                caustic,
            },
            GlassPreset::Crystal => Self {
                body_top: Color::rgba(tr * 0.42, tg * 0.42, tb * 0.42, 0.66 * op),
                body_bottom: Color::rgba(tr * 0.20, tg * 0.20, tb * 0.20, 0.78 * op),
                rim_top,
                rim_bottom: rim_bottom.with_alpha(0.45),
                sheen: Color::from_rgb_u8(255, 255, 255, 0.48),
                caustic: caustic.with_alpha(0.40),
            },
            GlassPreset::Frosted => Self {
                body_top: Color::rgba(tr * 0.28 + 0.06, tg * 0.28 + 0.06, tb * 0.28 + 0.08, 0.88 * op),
                body_bottom: Color::rgba(tr * 0.14 + 0.03, tg * 0.14 + 0.03, tb * 0.14 + 0.05, 0.94 * op),
                rim_top: rim_top.with_alpha(0.40),
                rim_bottom: rim_bottom.with_alpha(0.24),
                sheen: Color::from_rgb_u8(255, 255, 255, 0.24),
                caustic: caustic.with_alpha(0.24),
            },
        }
    }
}

pub struct Spacing;
impl Spacing {
    pub const XS: f32 = 4.0;
    pub const SM: f32 = 8.0;
    pub const MD: f32 = 12.0;
    pub const LG: f32 = 16.0;
}

pub struct Radius;
impl Radius {
    pub const SM: f32 = 8.0;
    pub const MD: f32 = 14.0;
    pub const SCREEN: f32 = 18.0;
    pub const PILL: f32 = 999.0;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAlign {
    Start,
    Center,
    End,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TextStyle {
    pub size: f32,
    pub weight: u16,
    pub color: Color,
    pub align: TextAlign,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            size: 12.5,
            weight: 500,
            color: ColorTokens::TEXT_PRIMARY,
            align: TextAlign::Start,
        }
    }
}
