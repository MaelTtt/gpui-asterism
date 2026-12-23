//! Themes made at runtime (the `custom` feature): Astryx's `defineTheme`
//! with `extends`, for the parts that are values.
//!
//! ```
//! use asterism_tokens::{Color, Token, TokenValue, custom::ThemeBuilder, themes};
//!
//! let theme = ThemeBuilder::new("acme", &themes::NEUTRAL)
//!     .accent(Color::rgba(0x7C3A_EDFF))
//!     .radius(4.0, 1.5)
//!     .set(Token::ColorBackgroundBody, TokenValue::Color(Color::rgba(0xFAFA_F9FF)))
//!     .build();
//! assert_eq!(theme.light.radius.element, 12.0);
//! assert_eq!(theme.light.focus.outline_color, theme.light.color.accent);
//! ```
//!
//! The scales are core's own, to the bit: `parity/scales.json` holds what
//! core makes of a range of inputs, and a test compares.

mod color;
#[cfg(feature = "file")]
mod file;
mod status;

#[cfg(feature = "file")]
pub use file::{
    ColorScale, CssValue, FontRole, Modes, RadiusScale, ThemeFile, ThemeFileError, TypeScale,
    Typography,
};

use alloc::{borrow::Cow, string::String, vec::Vec};
use core::time::Duration;
use std::sync::Mutex;

use crate::{Color, Link, Links, Mode, Theme, Token, TokenValue, Tokens};

/// How much of the accent's hue the neutral colors take.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "file",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "camelCase")
)]
pub enum NeutralStyle {
    Warm,
    #[default]
    Cool,
    Neutral,
}

/// How far text, icons and borders stand out from the surfaces.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "file",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "camelCase")
)]
pub enum Contrast {
    #[default]
    Standard,
    High,
}

/// How long animations take, in milliseconds. The shorter and longer
/// variants of each are its duration times and over `ratio`.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(
    feature = "file",
    derive(serde::Serialize, serde::Deserialize),
    serde(deny_unknown_fields)
)]
pub struct MotionScale {
    /// Hovers, toggles.
    pub fast: f32,
    /// Dialogs, panels.
    pub medium: f32,
    /// Spinners, progress; `None` keeps the base theme's.
    #[cfg_attr(
        feature = "file",
        serde(default, skip_serializing_if = "Option::is_none")
    )]
    pub slow: Option<f32>,
    /// Usually 0.65 to 0.85.
    pub ratio: f32,
}

/// Makes a theme from another, as Astryx's `defineTheme` does with
/// `extends`. What a scale generates replaces the base theme's tokens, and a
/// token [`set`](Self::set) on its own replaces what a scale generates; the
/// order of the calls does not matter. Tokens that follow others (the focus
/// ring, the accent) follow the new values, and so do the base theme's
/// component rules.
#[derive(Clone, Debug)]
#[must_use]
pub struct ThemeBuilder<'a> {
    name: Cow<'static, str>,
    base: &'a Theme,
    /// The accent in light and dark.
    accent: Option<[Color; 2]>,
    neutral_style: Option<NeutralStyle>,
    contrast: Option<Contrast>,
    radius: Option<[f64; 2]>,
    type_scale: Option<[f64; 2]>,
    motion: Option<MotionScale>,
    body_font: Option<&'static [&'static str]>,
    heading_font: Option<&'static [&'static str]>,
    code_font: Option<&'static [&'static str]>,
    /// Tokens set on their own, in light and dark.
    tokens: Vec<(Token, [Declared; 2])>,
}

/// What a token is declared as.
#[derive(Clone, Copy, Debug)]
enum Declared {
    Value(TokenValue),
    /// The value of another token, a color's alpha multiplied.
    Follows(Token, f32),
}

impl<'a> ThemeBuilder<'a> {
    /// A theme named `name` that starts as `base`.
    pub fn new(name: impl Into<Cow<'static, str>>, base: &'a Theme) -> Self {
        Self {
            name: name.into(),
            base,
            accent: None,
            neutral_style: None,
            contrast: None,
            radius: None,
            type_scale: None,
            motion: None,
            body_font: None,
            heading_font: None,
            code_font: None,
            tokens: Vec::new(),
        }
    }

    /// Generates the accent, and neutral colors of its hue (surfaces, text,
    /// borders), from one color. Its lightness and alpha do not matter: each
    /// mode takes the tone that reads on its surfaces. To use a color as it
    /// is, [`set`](Self::set) [`Token::ColorAccent`].
    pub fn accent(self, color: Color) -> Self {
        self.accents(color, color)
    }

    /// As [`accent`](Self::accent), from a color for each mode.
    pub fn accents(mut self, light: Color, dark: Color) -> Self {
        self.accent = Some([light, dark]);
        self
    }

    /// Generates the neutral colors with this much of the accent's hue.
    /// Without an accent, they take the hue of Astryx's default one.
    pub fn neutral_style(mut self, style: NeutralStyle) -> Self {
        self.neutral_style = Some(style);
        self
    }

    /// Generates the neutral colors at this contrast.
    pub fn contrast(mut self, contrast: Contrast) -> Self {
        self.contrast = Some(contrast);
        self
    }

    /// Generates the corner radii: `base` pixels (4 in Astryx's default)
    /// times 1 for inner corners, 2 for controls, 3 for containers and 7 for
    /// pages, all times `multiplier`. A multiplier of 0 squares every corner.
    pub fn radius(mut self, base: f32, multiplier: f32) -> Self {
        self.radius = Some([wide(base), wide(multiplier)]);
        self
    }

    /// Generates the font sizes, line heights and weights: body text at
    /// `base` pixels (14 in Astryx's default), each step up times `ratio`
    /// (1.2). A typeface the base theme sets for display text alone (Butter,
    /// Gothic and Y2K do) stays, where Astryx takes it back.
    pub fn type_scale(mut self, base: f32, ratio: f32) -> Self {
        self.type_scale = Some([wide(base), wide(ratio)]);
        self
    }

    /// Generates the animation durations.
    pub fn motion(mut self, scale: MotionScale) -> Self {
        self.motion = Some(scale);
        self
    }

    /// The font families of text, best first, and of headings unless
    /// [`heading_font`](Self::heading_font) sets theirs.
    ///
    /// Each distinct list of families stays in memory once, as a font loaded
    /// into the text system does.
    pub fn body_font<S: AsRef<str>>(mut self, families: impl IntoIterator<Item = S>) -> Self {
        self.body_font = Some(families_of(families));
        self
    }

    /// The font families of headings; see [`body_font`](Self::body_font).
    pub fn heading_font<S: AsRef<str>>(mut self, families: impl IntoIterator<Item = S>) -> Self {
        self.heading_font = Some(families_of(families));
        self
    }

    /// The font families of code; see [`body_font`](Self::body_font).
    pub fn code_font<S: AsRef<str>>(mut self, families: impl IntoIterator<Item = S>) -> Self {
        self.code_font = Some(families_of(families));
        self
    }

    /// Sets one token in both modes.
    ///
    /// # Panics
    ///
    /// If the token takes another kind of value, as [`TokenValue::same_kind`]
    /// tells from the base theme's.
    pub fn set(self, token: Token, value: TokenValue) -> Self {
        self.set_modes(token, value, value)
    }

    /// Sets one token, in light and in dark.
    ///
    /// # Panics
    ///
    /// As [`set`](Self::set).
    pub fn set_modes(mut self, token: Token, light: TokenValue, dark: TokenValue) -> Self {
        for value in [light, dark] {
            assert!(
                value.same_kind(&self.base.light.get(token)),
                "{} does not take {value:?}",
                token.name()
            );
        }
        self.tokens
            .push((token, [Declared::Value(light), Declared::Value(dark)]));
        self
    }

    /// Makes one token follow another in both modes (`var()`). Tokens that
    /// follow each other in a circle keep the base theme's values.
    ///
    /// # Panics
    ///
    /// If the tokens take different kinds of values.
    pub fn follow(mut self, token: Token, source: Token) -> Self {
        assert!(
            self.base
                .light
                .get(token)
                .same_kind(&self.base.light.get(source)),
            "{} cannot follow {}",
            token.name(),
            source.name()
        );
        self.tokens
            .push((token, [Declared::Follows(source, 1.0); 2]));
        self
    }

    /// The theme.
    #[must_use]
    pub fn build(&self) -> Theme {
        let base = self.base;
        let mut light = self.declared(Mode::Light);
        let mut dark = self.declared(Mode::Dark);
        let mut light_tokens = light.resolve(&base.light);
        let mut dark_tokens = dark.resolve(&base.dark);
        let authored = self.authored();
        let derived = status::derive(
            |token| authored.contains(&token),
            [&light_tokens, &dark_tokens],
        );
        if !derived.is_empty() {
            for (token, [on_light, on_dark]) in derived {
                light.value(token, on_light);
                dark.value(token, on_dark);
            }
            // Again, for the icons and borders that follow the text.
            light_tokens = light.resolve(&base.light);
            dark_tokens = dark.resolve(&base.dark);
        }
        // A surface is its side's mode, with the base theme's overrides, or
        // with core's when the base is core's own theme, which has none.
        let surface = |links: &Cow<'static, [Link]>, ink| {
            if links.is_empty() {
                MEDIA_OVERRIDES
                    .map(|token| Link {
                        token,
                        source: Some(ink),
                        alpha: 1.0,
                    })
                    .to_vec()
                    .into()
            } else {
                links.clone()
            }
        };
        let on_dark_links = surface(&base.links.on_dark, Token::ColorOnDark);
        let on_light_links = surface(&base.links.on_light, Token::ColorOnLight);
        let on_dark = on_media(&dark_tokens, &base.on_dark, &on_dark_links);
        let on_light = on_media(&light_tokens, &base.on_light, &on_light_links);
        Theme {
            name: self.name.clone(),
            package: base.package,
            version: base.version,
            icons: base.icons,
            light: light_tokens,
            dark: dark_tokens,
            on_dark,
            on_light,
            links: Links {
                light: light.links(),
                dark: dark.links(),
                on_dark: on_dark_links,
                on_light: on_light_links,
                authored: authored.into(),
            },
        }
    }

    fn generates_colors(&self) -> bool {
        self.accent.is_some() || self.neutral_style.is_some() || self.contrast.is_some()
    }

    /// What [`Links::authored`] lists, for this theme.
    fn authored(&self) -> Vec<Token> {
        let mut authored = self.base.links.authored.to_vec();
        if self.generates_colors() {
            authored.extend([Token::ColorBackgroundSurface, Token::ColorBackgroundCard]);
        }
        authored.extend(self.tokens.iter().map(|(token, _)| *token));
        authored.sort_unstable();
        authored.dedup();
        authored
    }

    /// Every token declared in one mode, in core's order of precedence.
    fn declared(&self, mode: Mode) -> Declarations {
        let mut out = Declarations::of(match mode {
            Mode::Light => &self.base.links.light,
            Mode::Dark => &self.base.links.dark,
        });
        if self.generates_colors() {
            self.colors(mode, &mut out);
        }
        if let Some([base, ratio]) = self.type_scale {
            type_scale(base, ratio, &mut out);
        }
        if let Some([base, multiplier]) = self.radius {
            let step = |steps: f64| round(base * steps * multiplier) as f32;
            for (token, px) in [
                (Token::RadiusNone, 0.0),
                (Token::RadiusInner, step(1.0)),
                (Token::RadiusElement, step(2.0)),
                (Token::RadiusContainer, step(3.0)),
                (Token::RadiusPage, step(7.0)),
                (Token::RadiusFull, 9999.0),
            ] {
                out.value(token, TokenValue::Length(px));
            }
        }
        if let Some(scale) = self.motion {
            motion_scale(scale, &mut out);
        }
        for (token, families) in [
            (Token::FontFamilyBody, self.body_font),
            (
                Token::FontFamilyHeading,
                self.heading_font.or(self.body_font),
            ),
            (Token::FontFamilyCode, self.code_font),
        ] {
            if let Some(families) = families {
                out.value(token, TokenValue::Families(families));
            }
        }
        for (token, declared) in &self.tokens {
            out.0[*token as usize] = Some(declared[mode as usize]);
        }
        out
    }

    fn colors(&self, mode: Mode, out: &mut Declarations) {
        let dark = mode == Mode::Dark;
        let scale = color::Scale::new(
            self.accent.map(|accents| accents[mode as usize]),
            self.neutral_style.unwrap_or_default(),
            self.contrast.unwrap_or_default(),
            dark,
        );
        if let Some([accent, on_accent]) = scale.accent {
            out.value(Token::ColorAccent, TokenValue::Color(accent));
            out.value(Token::ColorOnAccent, TokenValue::Color(on_accent));
            out.follows(
                Token::ColorAccentMuted,
                Token::ColorAccent,
                if dark { 0.25 } else { 0.2 },
            );
        }
        out.follows(Token::ColorTextAccent, Token::ColorAccent, 1.0);
        out.follows(Token::ColorIconAccent, Token::ColorAccent, 1.0);
        for (token, color) in [
            (Token::ColorNeutral, scale.neutral),
            (Token::ColorBackgroundSurface, scale.surface),
            (Token::ColorBackgroundCard, scale.surface),
            (Token::ColorBackgroundBody, scale.body),
            (Token::ColorBackgroundPopover, scale.popover),
            (Token::ColorBackgroundInverted, scale.inverted),
            (Token::ColorBackgroundMuted, scale.muted),
            (Token::ColorOverlay, scale.overlay),
            (Token::ColorOverlayHover, scale.overlay_hover),
            (Token::ColorOverlayPressed, scale.overlay_pressed),
            (Token::ColorTextPrimary, scale.text_primary),
            (Token::ColorIconPrimary, scale.text_primary),
            (Token::ColorTextSecondary, scale.text_secondary),
            (Token::ColorIconSecondary, scale.text_secondary),
            (Token::ColorTextDisabled, scale.text_disabled),
            (Token::ColorIconDisabled, scale.text_disabled),
            (Token::ColorBorder, scale.border),
            (Token::ColorBorderEmphasized, scale.border_emphasized),
            (Token::ColorBorderControl, scale.border_control),
            (Token::ColorSkeleton, scale.track),
            (Token::ColorTrack, scale.track),
            (Token::ColorShadow, scale.shadow),
            (Token::ColorTintHover, scale.tint_hover),
        ] {
            out.value(token, TokenValue::Color(color));
        }
    }
}

/// What every defined theme draws in the ink of a dark or light surface
/// (core's `defaultOnDarkTokens` and `defaultOnLightTokens`).
const MEDIA_OVERRIDES: [Token; 3] = [
    Token::ColorAccent,
    Token::ColorIconPrimary,
    Token::ColorTextPrimary,
];

/// What each token is declared as; `None` keeps the base theme's value.
struct Declarations([Option<Declared>; Token::COUNT]);

impl Declarations {
    fn of(links: &[Link]) -> Self {
        let mut out = Self([None; Token::COUNT]);
        for link in links {
            if let Some(source) = link.source {
                out.follows(link.token, source, link.alpha);
            }
        }
        out
    }

    fn value(&mut self, token: Token, value: TokenValue) {
        self.0[token as usize] = Some(Declared::Value(value));
    }

    fn follows(&mut self, token: Token, source: Token, alpha: f32) {
        self.0[token as usize] = Some(Declared::Follows(source, alpha));
    }

    fn resolve(&self, base: &Tokens) -> Tokens {
        let mut tokens = *base;
        let mut settled = [false; Token::COUNT];
        for token in Token::ALL {
            self.settle(token, &mut settled, &mut tokens);
        }
        tokens
    }

    /// Writes `token` to `tokens`, after the token it follows.
    fn settle(&self, token: Token, settled: &mut [bool; Token::COUNT], tokens: &mut Tokens) {
        if core::mem::replace(&mut settled[token as usize], true) {
            return;
        }
        let value = match self.0[token as usize] {
            None => return,
            Some(Declared::Value(value)) => value,
            Some(Declared::Follows(source, alpha)) => {
                self.settle(source, settled, tokens);
                match tokens.get(source) {
                    TokenValue::Color(color) if alpha != 1.0 => {
                        TokenValue::Color(color.with_alpha_factor(alpha))
                    }
                    value => value,
                }
            }
        };
        let set = tokens.set(token, value);
        debug_assert!(set, "{} takes another kind of value", token.name());
    }

    fn links(&self) -> Cow<'static, [Link]> {
        Token::ALL
            .into_iter()
            .filter_map(|token| match self.0[token as usize] {
                Some(Declared::Follows(source, alpha)) => Some(Link {
                    token,
                    source: Some(source),
                    alpha,
                }),
                _ => None,
            })
            .collect()
    }
}

/// The tokens on a dark or light surface: `mode`'s, with the overrides
/// `links` lists. `base` is that surface in the base theme.
fn on_media(mode: &Tokens, base: &Tokens, links: &[Link]) -> Tokens {
    let mut overrides = Declarations::of(links);
    for link in links.iter().filter(|link| link.source.is_none()) {
        overrides.value(link.token, base.get(link.token));
    }
    Tokens {
        components: base.components,
        ..overrides.resolve(mode)
    }
}

/// Core's `expandTypeScale`.
fn type_scale(base: f64, ratio: f64, out: &mut Declarations) {
    use Token as T;
    let size = |step: i32| round(base * ratio.powi(step)).max(1.0);
    let sizes = [
        T::FontSize4xs,
        T::FontSize3xs,
        T::FontSize2xs,
        T::FontSizeXs,
        T::FontSizeSm,
        T::FontSizeBase,
        T::FontSizeLg,
        T::FontSizeXl,
        T::FontSize2xl,
        T::FontSize3xl,
        T::FontSize4xl,
        T::FontSize5xl,
    ];
    for (token, step) in sizes.into_iter().zip(-5..) {
        out.value(token, TokenValue::Length(size(step) as f32));
    }
    let leading = |size: f64| {
        let target = if size < 20.0 {
            1.5
        } else if size < 32.0 {
            1.4
        } else {
            1.25
        };
        let height = (round(size * target / 4.0) * 4.0).max(((size + 4.0) / 4.0).ceil() * 4.0);
        (round(height / size * 10_000.0) / 10_000.0) as f32
    };
    let semibold = T::FontWeightSemibold;
    let medium = T::FontWeightMedium;
    let normal = T::FontWeightNormal;
    for (step, size_token, leading_token, weight_token, weight) in [
        (
            3,
            T::TextHeading1Size,
            T::TextHeading1Leading,
            T::TextHeading1Weight,
            semibold,
        ),
        (
            2,
            T::TextHeading2Size,
            T::TextHeading2Leading,
            T::TextHeading2Weight,
            semibold,
        ),
        (
            1,
            T::TextHeading3Size,
            T::TextHeading3Leading,
            T::TextHeading3Weight,
            semibold,
        ),
        (
            0,
            T::TextHeading4Size,
            T::TextHeading4Leading,
            T::TextHeading4Weight,
            semibold,
        ),
        (
            -1,
            T::TextHeading5Size,
            T::TextHeading5Leading,
            T::TextHeading5Weight,
            semibold,
        ),
        (
            -2,
            T::TextHeading6Size,
            T::TextHeading6Leading,
            T::TextHeading6Weight,
            semibold,
        ),
        (
            0,
            T::TextBodySize,
            T::TextBodyLeading,
            T::TextBodyWeight,
            normal,
        ),
        (
            1,
            T::TextLargeSize,
            T::TextLargeLeading,
            T::TextLargeWeight,
            semibold,
        ),
        (
            0,
            T::TextLabelSize,
            T::TextLabelLeading,
            T::TextLabelWeight,
            medium,
        ),
        (
            0,
            T::TextCodeSize,
            T::TextCodeLeading,
            T::TextCodeWeight,
            normal,
        ),
        (
            -1,
            T::TextSupportingSize,
            T::TextSupportingLeading,
            T::TextSupportingWeight,
            normal,
        ),
        (
            6,
            T::TextDisplay1Size,
            T::TextDisplay1Leading,
            T::TextDisplay1Weight,
            normal,
        ),
        (
            5,
            T::TextDisplay2Size,
            T::TextDisplay2Leading,
            T::TextDisplay2Weight,
            normal,
        ),
        (
            4,
            T::TextDisplay3Size,
            T::TextDisplay3Leading,
            T::TextDisplay3Weight,
            normal,
        ),
    ] {
        out.follows(size_token, sizes[(step + 5) as usize], 1.0);
        out.value(leading_token, TokenValue::Number(leading(size(step))));
        out.follows(weight_token, weight, 1.0);
    }
}

/// Core's `expandMotionScale`.
fn motion_scale(scale: MotionScale, out: &mut Declarations) {
    use Token as T;
    let ratio = wide(scale.ratio);
    let mut band = |ms: f32, [min, standard, max]: [Token; 3]| {
        let ms = wide(ms);
        for (token, ms) in [(min, ms * ratio), (standard, ms), (max, ms / ratio)] {
            // The cast sends a time below zero, or one over a ratio of zero,
            // to the nearest that there is.
            let ms = (round(ms / 5.0) * 5.0) as u32;
            out.value(
                token,
                TokenValue::Duration(Duration::from_millis(ms.into())),
            );
        }
    };
    band(
        scale.fast,
        [T::DurationFastMin, T::DurationFast, T::DurationFastMax],
    );
    band(
        scale.medium,
        [
            T::DurationMediumMin,
            T::DurationMedium,
            T::DurationMediumMax,
        ],
    );
    if let Some(slow) = scale.slow {
        band(
            slow,
            [T::DurationSlowMin, T::DurationSlow, T::DurationSlowMax],
        );
    }
}

/// The `f64` a decimal such as `1.2` is, rather than the nearest `f32`'s:
/// core multiplies the first, and the product may round the other way.
fn wide(n: f32) -> f64 {
    let decimal = f64::from(n);
    let rounded = round(decimal * 1e6) / 1e6;
    if rounded as f32 == n {
        rounded
    } else {
        decimal
    }
}

/// JavaScript's `Math.round`: halves go up.
fn round(n: f64) -> f64 {
    (n + 0.5).floor()
}

/// The one copy of a list of font families that lives as long as the
/// program, which is what [`Tokens`] holds.
fn families_of<S: AsRef<str>>(families: impl IntoIterator<Item = S>) -> &'static [&'static str] {
    static KNOWN: Mutex<Vec<&'static [&'static str]>> = Mutex::new(Vec::new());
    let families: Vec<S> = families.into_iter().collect();
    let mut known = KNOWN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(same) = known
        .iter()
        .find(|list| list.iter().copied().eq(families.iter().map(AsRef::as_ref)))
    {
        return same;
    }
    let list: Vec<&'static str> = families
        .iter()
        .map(|family| &*String::from(family.as_ref()).leak())
        .collect();
    let list: &'static [&'static str] = list.leak();
    known.push(list);
    list
}
