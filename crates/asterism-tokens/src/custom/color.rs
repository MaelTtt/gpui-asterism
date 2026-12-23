//! Astryx's color scale: tones of an accent's hue (core's `hct.ts`,
//! `contrast.ts` and `expandColorScale.ts`).
//!
//! The math is in `f64` and in core's order of operations, so that a color
//! rounds to the same eight bits.

use super::{Contrast, NeutralStyle};
use crate::Color;

/// Core's default accent, whose hue neutrals take without an accent.
const DEFAULT_ACCENT: Color = Color::rgba(0x0064_E0FF);

/// A color's hue in degrees and its chroma. Its tone is never read: a scale
/// sets its own.
#[derive(Clone, Copy)]
struct Seed {
    hue: f64,
    chroma: f64,
}

/// Red, green and blue in linear light, from 0 to 1.
pub(super) type Linear = [f64; 3];

/// A channel from 0 to 255 in linear light.
pub(super) fn srgb_to_linear(c: f64) -> f64 {
    let s = c / 255.0;
    if s <= 0.04045 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}

/// The channel, from 0 to 255 when sRGB has it, of one in linear light.
pub(super) fn linear_to_srgb(c: f64) -> f64 {
    let s = if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    };
    s * 255.0
}

/// The nearest byte, halves going up as in JavaScript's `Math.round`.
pub(super) fn byte(channel: f64) -> u8 {
    (channel.clamp(0.0, 255.0) + 0.5).floor() as u8
}

fn linear(color: Color) -> Linear {
    [color.r, color.g, color.b].map(|c| srgb_to_linear(c.into()))
}

/// WCAG 2's relative luminance.
pub(super) fn luminance([r, g, b]: Linear) -> f64 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// The WCAG 2 contrast ratio of two luminances.
pub(super) fn contrast(a: f64, b: f64) -> f64 {
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

const D65: [f64; 3] = [0.95047, 1.0, 1.08883];
const DELTA: f64 = 6.0 / 29.0;

fn lab_f(t: f64) -> f64 {
    if t > DELTA * DELTA * DELTA {
        t.cbrt()
    } else {
        t / (3.0 * DELTA * DELTA) + 4.0 / 29.0
    }
}

fn lab_f_inv(t: f64) -> f64 {
    if t > DELTA {
        t * t * t
    } else {
        3.0 * DELTA * DELTA * (t - 4.0 / 29.0)
    }
}

impl Seed {
    fn of(color: Color) -> Self {
        let [r, g, b] = linear(color);
        let x = 0.412_456_4 * r + 0.357_576_1 * g + 0.180_437_5 * b;
        let y = 0.212_672_9 * r + 0.715_152_2 * g + 0.072_175 * b;
        let z = 0.019_333_9 * r + 0.119_192 * g + 0.950_304_1 * b;
        let [fx, fy, fz] = [lab_f(x / D65[0]), lab_f(y / D65[1]), lab_f(z / D65[2])];
        let (a, b) = (500.0 * (fx - fy), 200.0 * (fy - fz));
        let hue = b.atan2(a) * 180.0 / core::f64::consts::PI;
        Self {
            hue: if hue < 0.0 { hue + 360.0 } else { hue },
            chroma: (a * a + b * b).sqrt(),
        }
    }

    /// The seed's hue at another chroma.
    const fn with_chroma(self, chroma: f64) -> Self {
        Self {
            hue: self.hue,
            chroma,
        }
    }

    /// The color at `tone` (CIE lightness, 0 to 100), its chroma reduced
    /// until sRGB can show it.
    fn tone(self, tone: u8) -> Color {
        if tone == 0 {
            return Color::rgba(0x0000_00FF);
        }
        if tone >= 100 {
            return Color::rgba(0xFFFF_FFFF);
        }
        let tone = f64::from(tone);
        let (sin, cos) = {
            let hue = self.hue * core::f64::consts::PI / 180.0;
            (hue.sin(), hue.cos())
        };
        let (mut low, mut high) = (0.0, self.chroma);
        let mut best = Color::rgba(0x0000_00FF);
        for _ in 0..16 {
            let chroma = (low + high) / 2.0;
            if let Some(color) = in_gamut(cos * chroma, sin * chroma, tone) {
                best = color;
                low = chroma;
            } else {
                high = chroma;
            }
        }
        best
    }

    /// The first tone from `start` on, by `step`, that contrasts with
    /// `background` as a boundary must (WCAG 1.4.11: 3 to 1).
    fn contrasting(self, start: u8, step: i8, background: Color) -> Color {
        let mut tone = start;
        let mut color = self.tone(tone);
        let background = luminance(linear(background));
        while contrast(luminance(linear(color)), background) < 3.0 {
            let Some(next) = tone.checked_add_signed(step).filter(|&t| t <= 100) else {
                break;
            };
            tone = next;
            color = self.tone(tone);
        }
        color
    }
}

/// The sRGB color of a CIE Lab one, if sRGB has it (within core's tolerance).
fn in_gamut(a: f64, b: f64, l: f64) -> Option<Color> {
    let fy = (l + 16.0) / 116.0;
    let x = lab_f_inv(a / 500.0 + fy) * D65[0];
    let y = lab_f_inv(fy) * D65[1];
    let z = lab_f_inv(fy - b / 200.0) * D65[2];
    let linear = [
        3.240_454_2 * x - 1.537_138_5 * y - 0.498_531_4 * z,
        -0.969_266 * x + 1.876_010_8 * y + 0.041_556 * z,
        0.055_643_4 * x - 0.204_025_9 * y + 1.057_225_2 * z,
    ];
    let bytes = linear.map(|c| byte(linear_to_srgb(c)));
    linear
        .into_iter()
        .zip(bytes)
        .all(|(exact, byte)| (srgb_to_linear(byte.into()) - exact).abs() <= 0.02)
        .then(|| Color {
            r: bytes[0],
            g: bytes[1],
            b: bytes[2],
            a: 0xFF,
        })
}

fn alpha(color: Color, alpha: f64) -> Color {
    Color {
        a: byte(alpha * 255.0),
        ..color
    }
}

/// The colors an accent generates in one mode. Tokens that follow the accent
/// itself are references (`ThemeBuilder`), not colors.
pub(super) struct Scale {
    /// The accent and what is drawn on it, when a seed was given.
    pub(super) accent: Option<[Color; 2]>,
    pub(super) neutral: Color,
    pub(super) surface: Color,
    pub(super) body: Color,
    pub(super) popover: Color,
    pub(super) inverted: Color,
    pub(super) muted: Color,
    pub(super) overlay: Color,
    pub(super) overlay_hover: Color,
    pub(super) overlay_pressed: Color,
    pub(super) text_primary: Color,
    pub(super) text_secondary: Color,
    pub(super) text_disabled: Color,
    pub(super) border: Color,
    pub(super) border_emphasized: Color,
    pub(super) border_control: Color,
    pub(super) track: Color,
    pub(super) shadow: Color,
    pub(super) tint_hover: Color,
}

impl Scale {
    pub(super) fn new(
        accent: Option<Color>,
        style: NeutralStyle,
        contrast: Contrast,
        dark: bool,
    ) -> Self {
        let seed = Seed::of(accent.unwrap_or(DEFAULT_ACCENT));
        let (chroma, variant_chroma) = match style {
            NeutralStyle::Warm => (7.0, 10.0),
            NeutralStyle::Cool => (5.0, 8.0),
            NeutralStyle::Neutral => (3.0, 6.0),
        };
        let vivid = seed.with_chroma(seed.chroma.max(48.0));
        let neutral = seed.with_chroma(chroma);
        let variant = seed.with_chroma(variant_chroma);
        let high = contrast == Contrast::High;
        let hairline = if high { 0.2 } else { 0.1 };

        if dark {
            let surface = neutral.tone(10);
            let white = neutral.tone(100);
            let border = variant.contrasting(if high { 50 } else { 30 }, 1, surface);
            Self {
                accent: accent.map(|_| [vivid.tone(80), vivid.tone(20)]),
                neutral: alpha(neutral.tone(90), 0.2),
                surface,
                body: neutral.tone(5),
                popover: neutral.tone(20),
                inverted: neutral.tone(99),
                muted: alpha(surface, 0.5),
                overlay: alpha(surface, 0.6),
                overlay_hover: alpha(white, 0.05),
                overlay_pressed: alpha(white, 0.1),
                text_primary: neutral.tone(if high { 99 } else { 90 }),
                text_secondary: variant.tone(if high { 80 } else { 70 }),
                text_disabled: variant.tone(40),
                border: alpha(neutral.tone(95), hairline),
                border_emphasized: border,
                border_control: border,
                track: variant.tone(30),
                shadow: alpha(neutral.tone(0), 0.3),
                tint_hover: Color::rgba(0xFFFF_FFFF),
            }
        } else {
            let ink = neutral.tone(10);
            let surface = neutral.tone(99);
            let body = neutral.tone(95);
            let start = if high { 50 } else { 70 };
            Self {
                accent: accent.map(|_| [vivid.tone(40), vivid.tone(100)]),
                neutral: alpha(ink, 0.1),
                surface,
                body,
                popover: surface,
                inverted: ink,
                muted: alpha(ink, 0.05),
                overlay: alpha(ink, 0.4),
                overlay_hover: alpha(ink, 0.05),
                overlay_pressed: alpha(ink, 0.1),
                text_primary: neutral.tone(if high { 0 } else { 10 }),
                text_secondary: variant.tone(if high { 20 } else { 30 }),
                text_disabled: variant.tone(60),
                border: alpha(ink, hairline),
                border_emphasized: variant.contrasting(start, -1, surface),
                border_control: variant.contrasting(start, -1, body),
                track: variant.tone(70),
                shadow: alpha(neutral.tone(0), 0.1),
                tint_hover: Color::rgba(0x0000_00FF),
            }
        }
    }
}
