//! The status colors a theme leaves unset, computed to read on its own
//! surfaces (core's `statusRoleDerivation.ts` and `statusColor.ts`).

use alloc::vec::Vec;

use super::color::{Linear, byte, contrast, linear_to_srgb, luminance, srgb_to_linear};
use crate::{Color, Mode, Token, TokenValue, Tokens, themes};

/// WCAG 1.4.3, for text.
const TEXT_CONTRAST: f64 = 4.5;
/// What lightness is solved for, so that rounding stays above the minimum.
const SOLVED_CONTRAST: f64 = TEXT_CONTRAST + 0.08;

/// The tokens of one status.
struct Status {
    fill: Token,
    muted: Token,
    /// Drawn on the fill, on the surfaces, and on the muted fill.
    on: Token,
    text: Token,
    on_muted: Token,
}

const STATUSES: [Status; 4] = [
    Status {
        fill: Token::ColorInfo,
        muted: Token::ColorInfoMuted,
        on: Token::ColorOnInfo,
        text: Token::ColorTextInfo,
        on_muted: Token::ColorOnInfoMuted,
    },
    Status {
        fill: Token::ColorSuccess,
        muted: Token::ColorSuccessMuted,
        on: Token::ColorOnSuccess,
        text: Token::ColorTextSuccess,
        on_muted: Token::ColorOnSuccessMuted,
    },
    Status {
        fill: Token::ColorWarning,
        muted: Token::ColorWarningMuted,
        on: Token::ColorOnWarning,
        text: Token::ColorTextWarning,
        on_muted: Token::ColorOnWarningMuted,
    },
    Status {
        fill: Token::ColorError,
        muted: Token::ColorErrorMuted,
        on: Token::ColorOnError,
        text: Token::ColorTextError,
        on_muted: Token::ColorOnErrorMuted,
    },
];

/// The status colors to compute for a theme that sets `authored`, in light
/// and dark. `modes` holds what its other tokens resolve to.
pub(super) fn derive(
    authored: impl Fn(Token) -> bool,
    modes: [&Tokens; 2],
) -> Vec<(Token, [TokenValue; 2])> {
    let surface = authored(Token::ColorBackgroundSurface) || authored(Token::ColorBackgroundCard);
    let ink = authored(Token::ColorOnDark) || authored(Token::ColorOnLight);
    let mut out = Vec::new();
    for status in &STATUSES {
        let fill = authored(status.fill);
        let muted = authored(status.muted);
        let affected = [
            (status.on, fill || ink),
            (status.text, fill || surface),
            (status.on_muted, fill || muted || surface),
        ];
        if !affected
            .iter()
            .any(|&(token, affected)| affected && !authored(token))
        {
            continue;
        }
        let light = roles(status, modes[0], Mode::Light);
        let dark = roles(status, modes[1], Mode::Dark);
        for (i, (token, affected)) in affected.into_iter().enumerate() {
            if let (true, Some(light), Some(dark)) =
                (affected && !authored(token), light[i], dark[i])
            {
                out.push((token, [light, dark].map(TokenValue::Color)));
            }
        }
    }
    out
}

/// What is drawn on the fill, on the surfaces and on the muted fill; `None`
/// where no lightness of the status's hue reads.
fn roles(status: &Status, tokens: &Tokens, mode: Mode) -> [Option<Color>; 3] {
    let color = |tokens: &Tokens, token| match tokens.get(token) {
        TokenValue::Color(color) => Rgb::from(color),
        _ => Rgb::WHITE,
    };
    let source = color(tokens, status.fill);
    let hue = if Oklch::from(source).is_chromatic() {
        source
    } else {
        // Text on a gray status keeps core's hue for it.
        color(themes::DEFAULT.tokens(mode), status.fill)
    };
    let hue = Rgb { a: 1.0, ..hue };
    let surface = color(tokens, Token::ColorBackgroundSurface).over(Rgb::WHITE);
    let card = color(tokens, Token::ColorBackgroundCard).over(surface);
    let fill = source.over(surface);

    let more_contrast = |a: Rgb, b: Rgb| {
        if a.contrast(fill) >= b.contrast(fill) {
            a
        } else {
            b
        }
    };
    let ink = more_contrast(
        color(tokens, Token::ColorOnDark).over(fill),
        color(tokens, Token::ColorOnLight).over(fill),
    );
    let on = if ink.contrast(fill) >= TEXT_CONTRAST {
        ink
    } else {
        more_contrast(Rgb::WHITE, Rgb::BLACK)
    };
    let pale = color(tokens, status.muted).over(surface);
    [
        Some(on),
        solve_lightness(hue, &[surface, card]),
        solve_lightness(hue, &[pale]),
    ]
    .map(|role| role.map(Color::from))
}

/// `color` at the nearest lightness that reads on every backdrop.
fn solve_lightness(color: Rgb, backdrops: &[Rgb]) -> Option<Rgb> {
    let passes = |color: Rgb| {
        backdrops
            .iter()
            .all(|&backdrop| color.contrast(backdrop) >= SOLVED_CONTRAST)
    };
    if passes(color) {
        return Some(color);
    }
    let light: f64 = backdrops.iter().map(|b| b.luminance()).sum();
    let base = Oklch::from(color);
    let at = |lightness| Rgb::from(Oklch { lightness, ..base });
    // Away from the backdrops: from a lightness that fails to the end that
    // must pass.
    let mut fails = base.lightness;
    let mut reads = if light / backdrops.len() as f64 > 0.18 {
        0.0
    } else {
        1.0
    };
    let end = at(reads);
    if !passes(end) {
        return None;
    }
    for _ in 0..32 {
        let middle = (fails + reads) / 2.0;
        if passes(at(middle)) {
            reads = middle;
        } else {
            fails = middle;
        }
    }
    let solved = at(reads);
    Some(if passes(solved) { solved } else { end })
}

/// An sRGB color between the eight-bit ones: channels from 0 to 255, alpha
/// from 0 to 1.
#[derive(Clone, Copy)]
struct Rgb {
    r: f64,
    g: f64,
    b: f64,
    a: f64,
}

impl Rgb {
    const WHITE: Self = Self::gray(255.0);
    const BLACK: Self = Self::gray(0.0);

    const fn gray(level: f64) -> Self {
        Self {
            r: level,
            g: level,
            b: level,
            a: 1.0,
        }
    }

    fn over(self, under: Self) -> Self {
        let mix = |top: f64, under: f64| top * self.a + under * (1.0 - self.a);
        Self {
            r: mix(self.r, under.r),
            g: mix(self.g, under.g),
            b: mix(self.b, under.b),
            a: 1.0,
        }
    }

    fn linear(self) -> Linear {
        [self.r, self.g, self.b].map(srgb_to_linear)
    }

    fn luminance(self) -> f64 {
        luminance(self.linear())
    }

    fn contrast(self, other: Self) -> f64 {
        contrast(self.luminance(), other.luminance())
    }
}

impl From<Color> for Rgb {
    fn from(color: Color) -> Self {
        Self {
            r: color.r.into(),
            g: color.g.into(),
            b: color.b.into(),
            a: f64::from(color.a) / 255.0,
        }
    }
}

impl From<Rgb> for Color {
    /// The nearest opaque color.
    fn from(color: Rgb) -> Self {
        Self {
            r: byte(color.r),
            g: byte(color.g),
            b: byte(color.b),
            a: 0xFF,
        }
    }
}

#[derive(Clone, Copy)]
struct Oklch {
    lightness: f64,
    chroma: f64,
    /// In radians.
    hue: f64,
}

impl Oklch {
    /// Whether it reads as a hue rather than as a gray, black or white.
    fn is_chromatic(self) -> bool {
        self.chroma >= 0.03 && (0.2..=0.95).contains(&self.lightness)
    }

    fn linear(self) -> Linear {
        let (sin, cos) = (self.hue.sin(), self.hue.cos());
        let (a, b) = (self.chroma * cos, self.chroma * sin);
        let l = (self.lightness + 0.396_337_777_4 * a + 0.215_803_757_3 * b).powi(3);
        let m = (self.lightness - 0.105_561_345_8 * a - 0.063_854_172_8 * b).powi(3);
        let s = (self.lightness - 0.089_484_177_5 * a - 1.291_485_548 * b).powi(3);
        [
            4.076_741_662_1 * l - 3.307_711_591_3 * m + 0.230_969_929_2 * s,
            -1.268_438_004_6 * l + 2.609_757_401_1 * m - 0.341_319_396_5 * s,
            -0.004_196_086_3 * l - 0.703_418_614_7 * m + 1.707_614_701 * s,
        ]
    }
}

impl From<Rgb> for Oklch {
    fn from(color: Rgb) -> Self {
        let [r, g, b] = color.linear();
        let l = (0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b).cbrt();
        let m = (0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b).cbrt();
        let s = (0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b).cbrt();
        let a = 1.977_998_495_1 * l - 2.428_592_205 * m + 0.450_593_709_9 * s;
        let b = 0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766 * s;
        Self {
            lightness: 0.210_454_255_3 * l + 0.793_617_785 * m - 0.004_072_046_8 * s,
            chroma: a.hypot(b),
            hue: b.atan2(a),
        }
    }
}

impl From<Oklch> for Rgb {
    /// The color, its chroma reduced until sRGB can show it.
    fn from(color: Oklch) -> Self {
        let linear = core::iter::successors(Some(color.chroma), |chroma| Some(chroma * 0.9))
            .take(40)
            .map(|chroma| Oklch { chroma, ..color }.linear())
            .find(|linear| linear.iter().all(|c| (-1e-4..=1.0 + 1e-4).contains(c)))
            .unwrap_or_else(|| {
                Oklch {
                    chroma: 0.0,
                    ..color
                }
                .linear()
            });
        let [r, g, b] = linear.map(|c| linear_to_srgb(c.clamp(0.0, 1.0)));
        Self { r, g, b, a: 1.0 }
    }
}
