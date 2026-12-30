//! [Astryx](https://astryx.atmeta.com) design tokens as typed, `const` Rust
//! values.
//!
//! Every bundled theme is a `static` [`Theme`] holding a light and a dark
//! [`Tokens`]. Values are resolved at build time by Astryx core's own
//! resolver, so they match the web exactly (lengths are CSS pixels at a 16px
//! root, colors are 8-bit sRGB). This crate has no dependencies and no GPUI
//! dependency, so tools, tests and other renderers can use it too.
//!
//! ```
//! use asterism_tokens::{Mode, themes};
//!
//! let tokens = themes::NEUTRAL.tokens(Mode::Dark);
//! assert_eq!(tokens.space.s4, 16.0);
//! assert!(tokens.color.background_body.a > 0);
//! ```
//!
//! Themes also restyle single components (a pill-shaped button, a bordered
//! badge). [`Tokens::component`] looks those rules up for a component's props.
//! Only the components gpui-asterism ports have rules here ([`Component`]);
//! `data/tokens.json`, in the repository, keeps every theme's full set.
//!
//! The generated part lives in `generated.rs`; in the repository,
//! `cargo xtask export-tokens` regenerates it.
//!
//! Astryx is © Meta Platforms, Inc. and licensed under MIT. This crate is an
//! unofficial port and is not affiliated with or endorsed by Meta.

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;
#[cfg(any(feature = "audit", feature = "custom"))]
extern crate std;

#[cfg(feature = "custom")]
pub mod custom;
mod generated;

/// Which theme rule properties components ask for (the `audit` feature):
/// every exported rule should be read by the component it restyles.
#[cfg(feature = "audit")]
pub mod audit {
    use std::{cell::RefCell, collections::BTreeSet};

    /// What `ComponentStyle::scoped_tokens` reads: every token a theme scopes
    /// to the component (the properties starting with `--`).
    pub const SCOPED_TOKENS: &str = "--*";

    std::thread_local! {
        static READS: RefCell<BTreeSet<(&'static str, &'static str)>> =
            const { RefCell::new(BTreeSet::new()) };
    }

    pub(crate) fn record(component: &'static str, property: &'static str) {
        READS.with(|reads| {
            reads.borrow_mut().insert((component, property));
        });
    }

    /// The (component, property) names asked for on this thread since the
    /// last call.
    #[must_use]
    pub fn take() -> BTreeSet<(&'static str, &'static str)> {
        READS.with(|reads| core::mem::take(&mut *reads.borrow_mut()))
    }
}

use alloc::borrow::Cow;
use core::time::Duration;

pub use generated::*;

/// The bundled themes, by name.
pub mod themes {
    pub use crate::generated::bundled::*;

    /// A bundled theme by its Astryx name, such as `"neutral"`.
    /// Core's default theme is `"astryx"`.
    pub fn by_name(name: &str) -> Option<&'static crate::Theme> {
        ALL.iter().copied().find(|theme| theme.name == name)
    }
}

/// A light or dark color mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Mode {
    #[default]
    Light,
    Dark,
}

impl Mode {
    /// Both modes, light first.
    pub const ALL: [Self; 2] = [Self::Light, Self::Dark];

    /// The mode's name: `"light"` or `"dark"`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    /// The mode with the given [`name`](Self::name).
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|mode| mode.name() == name)
    }

    /// The other mode.
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            Self::Light => Self::Dark,
            Self::Dark => Self::Light,
        }
    }
}

/// An Astryx theme: a name, its status icons and one [`Tokens`] per [`Mode`].
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    /// The Astryx theme name, such as `"neutral"`.
    pub name: Cow<'static, str>,
    /// The npm package the theme was resolved from, or an app's own theme's
    /// file.
    pub package: &'static str,
    /// The version of that package, or the version of Astryx core that
    /// resolved an app's own theme.
    pub version: &'static str,
    /// The icons the theme's icon registry resolves for statuses.
    pub icons: &'static Icons,
    pub light: Tokens,
    pub dark: Tokens,
    /// Content on a dark surface (Astryx's `MediaTheme` with `mode="dark"`):
    /// the dark tokens, with the theme's `onDark` overrides (for a defined
    /// theme, primary text and icons and the accent in its on-dark color).
    pub on_dark: Tokens,
    /// Content on a light surface, as [`on_dark`](Self::on_dark) for
    /// `onLight`.
    pub on_light: Tokens,
    /// Which tokens follow others, for a theme derived from this one.
    pub links: Links,
}

/// The tokens a theme declares as references to others (`var()`), for each
/// of its [`Tokens`]. Their values are already resolved there; a theme made
/// from this one with other values resolves them again.
#[derive(Clone, Debug, PartialEq)]
pub struct Links {
    pub light: Cow<'static, [Link]>,
    pub dark: Cow<'static, [Link]>,
    /// Every token [`Theme::on_dark`] overrides, whether it follows another
    /// or not.
    pub on_dark: Cow<'static, [Link]>,
    pub on_light: Cow<'static, [Link]>,
    /// The status colors, and the colors those are measured against, that
    /// the theme sets itself. The status colors it leaves out are computed
    /// to read on its surfaces.
    pub authored: Cow<'static, [Token]>,
}

/// A token's declaration as a reference to another.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Link {
    pub token: Token,
    /// The token it follows; `None` for a surface's override that is a value
    /// of its own.
    pub source: Option<Token>,
    /// What a color's alpha is multiplied by on the way.
    pub alpha: f32,
}

impl Token {
    /// The token with the CSS name `name`, such as `"--color-accent"`.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|token| token.name() == name)
    }
}

/// The value of one [`Token`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TokenValue {
    Color(Color),
    /// A length in CSS pixels.
    Length(f32),
    /// A font weight, or a line height as a multiple of the font size.
    Number(f32),
    Families(&'static [&'static str]),
    Shadow(&'static [ShadowLayer]),
    Duration(Duration),
    Easing(CubicBezier),
}

impl TokenValue {
    /// Whether both are the same kind of value.
    #[must_use]
    pub fn same_kind(&self, other: &Self) -> bool {
        core::mem::discriminant(self) == core::mem::discriminant(other)
    }
}

/// The icons components draw from a theme's registry (Astryx's `getIcon`).
#[derive(Debug, PartialEq)]
pub struct Icons {
    pub success: Icon,
    pub error: Icon,
    pub warning: Icon,
    pub info: Icon,
    /// A dismiss button's cross.
    pub close: Icon,
    /// A disclosure toggle's chevron, pointing down.
    pub chevron_down: Icon,
    /// A scroll button's chevrons, pointing to the start and the end.
    pub chevron_left: Icon,
    pub chevron_right: Icon,
    /// Pagination's first and last page buttons.
    pub chevrons_left: Icon,
    pub chevrons_right: Icon,
    /// A number input's stepper chevron, pointing down; the increment
    /// button turns it half a turn (`numberInput:stepperDown`).
    pub stepper_down: Icon,
    /// A single-selection checkmark.
    pub check: Icon,
    /// A search field's magnifier.
    pub search: Icon,
    /// Table sort direction indicators.
    pub arrow_up: Icon,
    pub arrow_down: Icon,
    pub arrows_up_down: Icon,
    /// A table column's filter trigger.
    pub funnel: Icon,
    /// An external link's new-tab mark.
    pub external_link: Icon,
    /// An overflow menu's three dots.
    pub more_horizontal: Icon,
    /// A navigation drawer toggle's three lines.
    pub menu: Icon,
    /// A reorderable list row's grip.
    pub drag: Icon,
    /// A copy-to-clipboard button's glyph.
    pub copy: Icon,
    /// A date field's calendar toggle.
    pub calendar: Icon,
    /// A time field's clock.
    pub clock: Icon,
    /// A delivered or read chat message's two checks.
    pub check_double: Icon,
    /// A chat message's tool calls.
    pub wrench: Icon,
    /// A chat composer's stop button.
    pub stop: Icon,
    /// A file field's prompt.
    pub upload: Icon,
}

/// An icon as SVG path data on a square view box, painted with the current
/// color.
#[derive(Debug, PartialEq)]
pub struct Icon {
    /// The side of the view box, which starts at the origin.
    pub view_box: f32,
    pub paint: IconPaint,
    pub paths: &'static [&'static str],
}

/// How an icon's paths are painted.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum IconPaint {
    /// Filled, each path on its own.
    Fill {
        /// The even-odd fill rule, rather than nonzero.
        even_odd: bool,
    },
    /// Stroked, in view-box units.
    Stroke {
        width: f32,
        cap: StrokeCap,
        join: StrokeJoin,
    },
}

/// SVG `stroke-linecap`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrokeCap {
    Butt,
    Round,
    Square,
}

/// SVG `stroke-linejoin`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StrokeJoin {
    Miter,
    Round,
    Bevel,
}
impl Theme {
    /// The tokens for one mode.
    #[must_use]
    pub const fn tokens(&self, mode: Mode) -> &Tokens {
        match mode {
            Mode::Light => &self.light,
            Mode::Dark => &self.dark,
        }
    }
}

/// An 8-bit sRGB color with straight (not premultiplied) alpha.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    /// An opaque color from `0xRRGGBB`.
    ///
    /// # Panics
    ///
    /// In debug builds, panics if `hex` has more than six digits: a color
    /// with alpha is [`rgba`](Self::rgba)'s.
    #[must_use]
    pub const fn rgb(hex: u32) -> Self {
        debug_assert!(
            hex <= 0xFF_FFFF,
            "rgb takes 0xRRGGBB, not 0xRRGGBBAA; use rgba for alpha"
        );
        let [_, r, g, b] = hex.to_be_bytes();
        Self { r, g, b, a: 0xFF }
    }

    /// A color from `0xRRGGBBAA`.
    ///
    /// The last two digits are the alpha: six digits (`0xRRGGBB`) are
    /// [`rgb`](Self::rgb)'s.
    ///
    /// ```
    /// use asterism_tokens::Color;
    ///
    /// assert_eq!(Color::rgb(0x005B_5BD6), Color::rgba(0x5B5B_D6FF));
    /// assert_eq!(
    ///     Color::rgb(0x005B_5BD6),
    ///     Color::from_hex("#5B5BD6").unwrap()
    /// );
    /// ```
    #[must_use]
    pub const fn rgba(hex: u32) -> Self {
        let [r, g, b, a] = hex.to_be_bytes();
        Self { r, g, b, a }
    }

    /// A color from CSS hex notation: `#RGB`, `#RGBA`, `#RRGGBB` or
    /// `#RRGGBBAA`.
    #[must_use]
    pub fn from_hex(text: &str) -> Option<Self> {
        let digits = text.strip_prefix('#')?;
        if !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        let n = u32::from_str_radix(digits, 16).ok()?;
        let spread = |n: u32| {
            [12, 8, 4, 0]
                .into_iter()
                .fold(0, |out, shift| (out << 8) | (((n >> shift) & 0xF) * 0x11))
        };
        Some(Self::rgba(match digits.len() {
            3 => spread(n << 4 | 0xF),
            4 => spread(n),
            6 => n << 8 | 0xFF,
            8 => n,
            _ => return None,
        }))
    }

    /// The color in CSS hex notation, without an alpha when it is opaque.
    #[must_use]
    pub fn to_hex(self) -> alloc::string::String {
        let n = self.to_rgba();
        if self.a == 0xFF {
            alloc::format!("#{:06X}", n >> 8)
        } else {
            alloc::format!("#{n:08X}")
        }
    }

    /// The color as `0xRRGGBBAA`.
    #[must_use]
    pub const fn to_rgba(self) -> u32 {
        u32::from_be_bytes([self.r, self.g, self.b, self.a])
    }

    /// The same color with its alpha multiplied by `factor` (clamped to 0..=1).
    #[must_use]
    pub fn with_alpha_factor(self, factor: f32) -> Self {
        // `f32::round` needs std; the value is non-negative, so +0.5 rounds.
        let a = (f32::from(self.a) * factor.clamp(0.0, 1.0) + 0.5) as u8;
        Self { a, ..self }
    }
}

/// One layer of a CSS `box-shadow`, in CSS pixels.
///
/// An `inset` layer is a ring `spread` pixels wide drawn inside the border box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShadowLayer {
    pub x: f32,
    pub y: f32,
    pub blur: f32,
    pub spread: f32,
    pub inset: bool,
    pub color: Color,
}

/// A CSS `cubic-bezier()` easing curve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CubicBezier {
    pub x1: f32,
    pub y1: f32,
    pub x2: f32,
    pub y2: f32,
}

impl CubicBezier {
    /// The eased progress at linear progress `t` in `0..=1`.
    ///
    /// Solves the curve's x for `t` with Newton's method, falling back to
    /// bisection, as browsers do.
    #[must_use]
    pub fn ease(&self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        let (cx, bx, ax) = coefficients(self.x1, self.x2);
        let (cy, by, ay) = coefficients(self.y1, self.y2);
        let sample = |a: f32, b: f32, c: f32, s: f32| ((a * s + b) * s + c) * s;
        let slope = |a: f32, b: f32, c: f32, s: f32| (3.0 * a * s + 2.0 * b) * s + c;

        let mut s = t;
        for _ in 0..8 {
            let error = sample(ax, bx, cx, s) - t;
            if error.abs() < 1e-6 {
                return sample(ay, by, cy, s);
            }
            let d = slope(ax, bx, cx, s);
            if d.abs() < 1e-6 {
                break;
            }
            s -= error / d;
        }
        let (mut lo, mut hi) = (0.0_f32, 1.0_f32);
        s = t;
        for _ in 0..32 {
            let x = sample(ax, bx, cx, s);
            if (x - t).abs() < 1e-6 {
                break;
            }
            if x < t {
                lo = s;
            } else {
                hi = s;
            }
            s = (lo + hi) / 2.0;
        }
        sample(ay, by, cy, s)
    }
}

const fn coefficients(p1: f32, p2: f32) -> (f32, f32, f32) {
    let c = 3.0 * p1;
    let b = 3.0 * (p2 - p1) - c;
    let a = 1.0 - c - b;
    (c, b, a)
}

/// One rule a theme adds to a component (Astryx `theme.components`), with
/// its values resolved for one mode. Look rules up through
/// [`Tokens::component`] rather than reading them directly.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ComponentRule {
    /// Props the component must have, such as `("variant", "secondary")`.
    /// Empty for the component's `base` style.
    pub when: &'static [(&'static str, &'static str)],
    /// The interaction state the rule needs, such as `":hover"`.
    pub state: Option<&'static str>,
    pub declarations: &'static [Declaration],
}

impl ComponentRule {
    /// How specific the rule's selector is: more conditions win.
    fn specificity(&self) -> usize {
        self.when.len() + usize::from(self.state.is_some())
    }
}

/// A property and its resolved value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Declaration {
    pub property: Property,
    pub value: StyleValue,
}

/// A resolved CSS value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum StyleValue {
    Color(Color),
    /// The element's own text color with its alpha multiplied by the factor
    /// (`currentColor`, or `color-mix(in srgb, currentColor N%, transparent)`).
    CurrentColor(f32),
    /// A length in CSS pixels.
    Length(f32),
    /// A shorthand's lengths in CSS pixels, as written (one to four).
    Lengths(&'static [f32]),
    /// A unitless number: a font weight, or a line height as a multiple of
    /// the font size.
    Number(f32),
    Keyword(&'static str),
    Families(&'static [&'static str]),
    /// Shadow layers; none for `box-shadow: none`.
    Shadow(&'static [ShadowLayer]),
    /// The value of a token where the component is (`var()`), a color's
    /// alpha multiplied by the factor. [`ComponentStyle`] resolves it, so no
    /// lookup returns one.
    Token(Token, f32),
}

impl StyleValue {
    fn resolve(self, tokens: &Tokens) -> Option<Self> {
        let Self::Token(token, alpha) = self else {
            return Some(self);
        };
        Some(match tokens.get(token) {
            TokenValue::Color(color) if alpha == 1.0 => Self::Color(color),
            TokenValue::Color(color) => Self::Color(color.with_alpha_factor(alpha)),
            TokenValue::Length(px) => Self::Length(px),
            TokenValue::Number(n) => Self::Number(n),
            TokenValue::Families(families) => Self::Families(families),
            TokenValue::Shadow(layers) => Self::Shadow(layers),
            // No property a rule sets takes a time.
            TokenValue::Duration(_) | TokenValue::Easing(_) => return None,
        })
    }
}

impl Tokens {
    /// A component's theme styles for the given props, such as
    /// `&[("variant", "secondary"), ("size", "md")]`.
    ///
    /// Rules are matched as the browser matches Astryx's generated
    /// selectors: every condition must hold, more conditions win, and the
    /// later rule wins a tie.
    #[must_use]
    pub fn component<'a>(
        &'a self,
        component: Component,
        props: &'a [(&'a str, &'a str)],
    ) -> ComponentStyle<'a> {
        ComponentStyle {
            tokens: self,
            rules: self.components[component as usize],
            #[cfg(feature = "audit")]
            component,
            props,
            states: [None; 2],
        }
    }
}

/// A component's theme styles; see [`Tokens::component`].
#[derive(Clone, Copy, Debug)]
pub struct ComponentStyle<'a> {
    /// What the rules' token references read.
    tokens: &'a Tokens,
    rules: &'static [ComponentRule],
    #[cfg(feature = "audit")]
    component: Component,
    props: &'a [(&'a str, &'a str)],
    states: [Option<&'a str>; 2],
}

impl<'a> ComponentStyle<'a> {
    /// The same styles in an interaction state, such as `":hover"`: rules
    /// for that state apply on top of the resting ones. Calling it again
    /// adds a second state that holds at the same time, as a pressed control
    /// is also hovered: `.state(":hover").state(":active")`.
    ///
    /// # Panics
    ///
    /// On a third state.
    #[must_use]
    pub fn state(mut self, state: &'a str) -> Self {
        let free = self
            .states
            .iter_mut()
            .find(|s| s.is_none())
            .expect("at most two interaction states at once");
        *free = Some(state);
        self
    }

    /// The winning value of a property, if the theme sets it.
    #[must_use]
    pub fn get(&self, property: Property) -> Option<StyleValue> {
        #[cfg(feature = "audit")]
        audit::record(self.component.name(), property.name());
        let mut best: Option<(usize, StyleValue)> = None;
        for rule in self.rules {
            if !self.applies(rule) {
                continue;
            }
            for declaration in rule.declarations {
                if declaration.property == property
                    && best.is_none_or(|(b, _)| rule.specificity() >= b)
                {
                    best = Some((rule.specificity(), declaration.value));
                }
            }
        }
        best.and_then(|(_, value)| value.resolve(self.tokens))
    }

    /// Which of the component's rules apply, one bit each in rule order.
    /// Equal masks mean equal styles, so it keys a cache without allocating.
    ///
    /// # Panics
    ///
    /// If the component has more than 64 rules in one mode, which the
    /// tokens test rules out for the bundled themes.
    #[must_use]
    pub fn applying(&self) -> u64 {
        assert!(
            self.rules.len() <= 64,
            "more component rules than mask bits"
        );
        self.rules
            .iter()
            .enumerate()
            .filter(|(_, rule)| self.applies(rule))
            .fold(0, |mask, (i, _)| mask | 1 << i)
    }

    /// The tokens inside the component: `base` with the token overrides the
    /// theme scopes to it (such as a card variant's `--color-text-primary`),
    /// or `None` when the theme scopes none.
    ///
    /// # Panics
    ///
    /// If a scoped token is not a plain color token, which the token
    /// exporter rules out.
    #[must_use]
    pub fn scoped_tokens(&self, base: &Tokens) -> Option<Tokens> {
        #[cfg(feature = "audit")]
        audit::record(self.component.name(), audit::SCOPED_TOKENS);
        let mut scoped: Option<Tokens> = None;
        // Less specific rules first, in order within each specificity, so the
        // declaration that wins is written last.
        let most = self.rules.iter().map(ComponentRule::specificity).max();
        for level in 0..=most.unwrap_or(0) {
            for rule in self.rules {
                if rule.specificity() != level || !self.applies(rule) {
                    continue;
                }
                for declaration in rule.declarations {
                    let Property::Token(name) = declaration.property else {
                        continue;
                    };
                    let Some(StyleValue::Color(color)) = declaration.value.resolve(base) else {
                        panic!("scoped token {name} is not a plain color");
                    };
                    *scoped
                        .get_or_insert(*base)
                        .color_mut(name)
                        .expect("scoped tokens name color tokens") = color;
                }
            }
        }
        scoped
    }

    fn applies(&self, rule: &ComponentRule) -> bool {
        rule.when.iter().all(|c| self.props.contains(c))
            && rule.state.is_none_or(|s| self.states.contains(&Some(s)))
    }

    /// A color property. `current` is the element's text color, for
    /// `currentColor` values.
    #[must_use]
    pub fn color(&self, property: Property, current: Color) -> Option<Color> {
        match self.get(property)? {
            StyleValue::Color(color) => Some(color),
            StyleValue::CurrentColor(factor) => Some(current.with_alpha_factor(factor)),
            _ => None,
        }
    }

    /// A single length in CSS pixels.
    #[must_use]
    pub fn length(&self, property: Property) -> Option<f32> {
        match self.get(property)? {
            StyleValue::Length(px) => Some(px),
            StyleValue::Lengths([px]) => Some(*px),
            _ => None,
        }
    }

    /// A box shorthand (`padding`, `border-radius`) expanded to its four
    /// sides or corners in CSS order: top, right, bottom, left (or top-left,
    /// top-right, bottom-right, bottom-left).
    #[must_use]
    pub fn edges(&self, property: Property) -> Option<[f32; 4]> {
        match self.get(property)? {
            StyleValue::Length(a) => Some([a; 4]),
            StyleValue::Lengths([a]) => Some([*a; 4]),
            StyleValue::Lengths([a, b]) => Some([*a, *b, *a, *b]),
            StyleValue::Lengths([a, b, c]) => Some([*a, *b, *c, *b]),
            StyleValue::Lengths([a, b, c, d]) => Some([*a, *b, *c, *d]),
            _ => None,
        }
    }

    /// A logical pair (`padding-inline`, `padding-block`): start and end.
    #[must_use]
    pub fn pair(&self, property: Property) -> Option<[f32; 2]> {
        match self.get(property)? {
            StyleValue::Length(a) => Some([a; 2]),
            StyleValue::Lengths([a]) => Some([*a; 2]),
            StyleValue::Lengths([a, b]) => Some([*a, *b]),
            _ => None,
        }
    }

    /// A unitless number.
    #[must_use]
    pub fn number(&self, property: Property) -> Option<f32> {
        match self.get(property)? {
            StyleValue::Number(n) => Some(n),
            _ => None,
        }
    }

    /// A keyword, such as a `border-style`.
    #[must_use]
    pub fn keyword(&self, property: Property) -> Option<&'static str> {
        match self.get(property)? {
            StyleValue::Keyword(k) => Some(k),
            _ => None,
        }
    }

    /// A font family list.
    #[must_use]
    pub fn families(&self, property: Property) -> Option<&'static [&'static str]> {
        match self.get(property)? {
            StyleValue::Families(f) => Some(f),
            _ => None,
        }
    }

    /// Shadow layers, empty for `none`.
    #[must_use]
    pub fn shadow(&self, property: Property) -> Option<&'static [ShadowLayer]> {
        match self.get(property)? {
            StyleValue::Shadow(layers) => Some(layers),
            _ => None,
        }
    }
}
/// A type style: font size in pixels, numeric weight, and line height as a
/// multiple of the size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TypeStyle {
    pub size: f32,
    pub weight: f32,
    pub leading: f32,
}

impl TypeStyle {
    /// The line height in pixels.
    #[must_use]
    pub fn line_height(&self) -> f32 {
        self.size * self.leading
    }
}

/// How a locale writes dates and relative times: the patterns and words the
/// pinned Chrome's `Intl` uses for Astryx's formats, read by the token
/// exporter (`tools/token-export/dates.mjs`).
#[derive(Debug, PartialEq)]
pub struct DateLocale {
    /// The BCP 47 tag, such as `"fr-FR"`.
    pub locale: &'static str,
    pub patterns: DatePatterns,
    pub ranges: DateRangePatterns,
    /// Whether a month name that stands alone ([`DatePatterns::month_year`])
    /// starts with a capital, though `Intl` writes it as in running text.
    pub month_capitalized: bool,
    /// The names over Calendar's columns, Sunday first ("Sun").
    pub weekdays: [&'static str; 7],
    /// The name of a week number's field ("week").
    pub week: &'static str,
    /// How a zone's short name reads when it has none of its own.
    pub zone_offsets: ZoneOffsets,
    /// Every short zone name that is not its offset ("PDT", "CET"), as
    /// (IANA zone, offset in seconds, name), for each zone's offsets in
    /// January and July 2025.
    pub zone_names: &'static [(&'static str, i32, &'static str)],
    /// `Intl.RelativeTimeFormat` with `style: 'long'` ("3 hours ago").
    pub relative_long: RelativeUnits,
    /// With `style: 'narrow'` ("3h ago").
    pub relative_narrow: RelativeUnits,
    /// "now", in the long and narrow styles (`numeric: 'auto'`).
    pub now_long: &'static str,
    pub now_narrow: &'static str,
    /// "yesterday", in the long style.
    pub yesterday: &'static str,
    /// How a date typed in the locale reads.
    pub typed: DateLexicon,
    /// How a time typed in the locale reads.
    pub time: TimeLexicon,
}

/// What a typed time is made of in a locale besides its digits, English
/// aside: the symbols Astryx learns from the pinned Chrome's `Intl`
/// (`tools/token-export/typed-times.mjs`), in lower case.
#[derive(Debug, PartialEq)]
pub struct TimeLexicon {
    /// Whether the locale counts twelve hours, twice a day.
    pub twelve_hour: bool,
    /// What stands between two numbers of a time, besides ":".
    pub separators: &'static [&'static str],
    /// The words for a half of the day, longest first, and whether each is
    /// the afternoon.
    pub day_periods: &'static [(&'static str, bool)],
}

/// What a typed Gregorian date is made of in a locale, English included: the
/// lexicon Astryx's own parser learns from the pinned Chrome's `Intl`
/// (`tools/token-export/typed-dates.mjs`). Its texts are in the parser's
/// normal form: lower case, ASCII digits, no Latin accents.
#[derive(Debug, PartialEq)]
pub struct DateLexicon {
    /// The fields of a date written in numbers, in order.
    pub order: [DateField; 3],
    /// The fields of a date written with a month name, in order.
    pub name_order: [DateField; 3],
    /// Every word a date may hold, longest first.
    pub words: &'static [DateWord],
    /// The text before and after a month's number that marks it as one.
    pub month_templates: &'static [(&'static str, &'static str)],
    /// The punctuation a whole date may end with.
    pub trailers: &'static [&'static str],
    /// The punctuation the numbers of one date may mix.
    pub separators: &'static [&'static str],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DateField {
    Year,
    Month,
    Day,
}

/// A word of a [`DateLexicon`].
#[derive(Debug, PartialEq)]
pub struct DateWord {
    pub text: &'static str,
    pub meaning: DateWordMeaning,
    /// Whether a month or an era is a weekday's name too: French "mar."
    /// is March and Tuesday.
    pub weekday: bool,
}

impl DateWord {
    const fn new(text: &'static str, meaning: DateWordMeaning, weekday: bool) -> Self {
        Self {
            text,
            meaning,
            weekday,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DateWordMeaning {
    /// A month, from 1.
    Month(u8),
    CommonEra,
    BeforeCommonEra,
    /// A word after a year, such as "г.".
    YearMarker,
    /// A word that says nothing, such as "de" or a weekday.
    Filler,
}

/// CLDR date-time patterns (UTS #35 syntax), one per `Intl` option bag
/// Astryx formats a Gregorian instant with.
#[derive(Debug, PartialEq)]
pub struct DatePatterns {
    /// "Mar 21".
    pub date_short: &'static str,
    /// "Mar 21, 2025".
    pub date: &'static str,
    /// "March 21, 2025".
    pub date_long: &'static str,
    /// "Fri, Mar 21, 2025".
    pub date_weekday: &'static str,
    /// "Friday, March 21, 2025".
    pub date_full: &'static str,
    /// "March 2025".
    pub month_year: &'static str,
    /// "Mar 21, 2025, 2:51 PM".
    pub date_time: &'static str,
    /// `date_time` with the zone's short name.
    pub date_time_zone: &'static str,
    /// "2:51 PM".
    pub time: &'static str,
    /// `time` with the zone's short name.
    pub time_zone: &'static str,
    /// "2:51 PM", on twelve hours in every locale.
    pub clock_12: &'static str,
    /// "2:51:53 PM".
    pub clock_12_seconds: &'static str,
    /// "14:51", on twenty-four hours in every locale.
    pub clock_24: &'static str,
    /// "14:51:53".
    pub clock_24_seconds: &'static str,
    /// "March 21, 2025 at 2:51:53 PM UTC".
    pub full: &'static str,
    /// `full` with the zone's long name.
    pub full_long: &'static str,
}

/// How a locale writes two dates as one range, in the fields of
/// [`DatePatterns::date`]: the pattern filled in with the first date, then the
/// one filled in with the last ("Mar 3", then " – 5, 2025").
#[derive(Debug, PartialEq)]
pub struct DateRangePatterns {
    /// Two days of one month.
    pub days: (&'static str, &'static str),
    /// Days in two months of one year.
    pub months: (&'static str, &'static str),
    /// Days in two years.
    pub years: (&'static str, &'static str),
}

/// A zone's offset as its short name ("GMT-7", "UTC+5:30"), with `{h}` for
/// the hours and `{mm}` for two-digit minutes, in the locale's digits.
#[derive(Debug, PartialEq)]
pub struct ZoneOffsets {
    /// A zero offset.
    pub zero: &'static str,
    pub positive_hours: &'static str,
    pub positive_minutes: &'static str,
    pub negative_hours: &'static str,
    pub negative_minutes: &'static str,
}

/// Relative-time patterns for each unit Astryx counts in.
#[derive(Debug, PartialEq)]
pub struct RelativeUnits {
    pub second: RelativePatterns,
    pub minute: RelativePatterns,
    pub hour: RelativePatterns,
    pub day: RelativePatterns,
    pub month: RelativePatterns,
    pub year: RelativePatterns,
}

/// One unit's patterns by plural category, in the past and the future, with
/// `{0}` where the formatted count goes. Only the categories whole numbers
/// take are listed (Russian has no `other` for them), in CLDR order.
#[derive(Debug, PartialEq)]
pub struct RelativePatterns {
    pub past: &'static [(&'static str, &'static str)],
    pub future: &'static [(&'static str, &'static str)],
}

impl RelativePatterns {
    /// The pattern for a plural category, else the last one listed.
    #[must_use]
    pub fn pattern(&self, past: bool, category: &str) -> &'static str {
        let patterns = if past { self.past } else { self.future };
        patterns
            .iter()
            .find(|(c, _)| *c == category)
            .or(patterns.last())
            .map_or("{0}", |(_, pattern)| pattern)
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_theme_resolves_both_modes() {
        assert_eq!(themes::ALL.len(), 8);
        for theme in themes::ALL {
            assert_ne!(
                theme.light, theme.dark,
                "{} has identical modes",
                theme.name
            );
            for mode in [Mode::Light, Mode::Dark] {
                let t = theme.tokens(mode);
                assert_eq!(
                    t.color.background_body.a, 0xFF,
                    "{} body is opaque",
                    theme.name
                );
                assert!(t.text.body.size > 0.0 && t.text.body.leading > 0.0);
                assert!(t.size.element_sm < t.size.element_md);
                assert!(t.size.element_md < t.size.element_lg);
                assert!(!t.font.family.body.is_empty());
            }
        }
    }

    #[test]
    fn values_match_astryx_core_defaults() {
        let t = themes::DEFAULT.tokens(Mode::Light);
        assert_eq!(t.color.accent, Color::rgba(0x0064_E0FF));
        assert_eq!(t.space.s4, 16.0);
        assert_eq!(t.size.border_width, 1.0);
    }

    #[test]
    fn themes_are_found_by_name() {
        assert_eq!(themes::by_name("astryx"), Some(&themes::DEFAULT));
        assert_eq!(themes::by_name("y2k").map(|t| &*t.name), Some("y2k"));
        assert_eq!(themes::by_name("missing"), None);
    }

    #[test]
    fn color_round_trips() {
        let c = Color::rgba(0x1234_5678);
        assert_eq!((c.r, c.g, c.b, c.a), (0x12, 0x34, 0x56, 0x78));
        assert_eq!(c.to_rgba(), 0x1234_5678);
        assert_eq!(c.with_alpha_factor(0.5).a, 0x3C);
    }

    #[test]
    fn rgb_is_an_opaque_color() {
        assert_eq!(Color::rgb(0x005B_5BD6), Color::rgba(0x5B5B_D6FF));
        assert_eq!(Color::rgb(0x005B_5BD6), Color::from_hex("#5B5BD6").unwrap());
        assert_eq!(Color::rgb(0x005B_5BD6).to_rgba(), 0x5B5B_D6FF);
        assert_eq!(
            Color::rgb(0),
            Color {
                r: 0,
                g: 0,
                b: 0,
                a: 0xFF
            }
        );
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "use rgba")]
    fn rgb_rejects_a_value_with_alpha() {
        let _ = Color::rgb(0x5B5B_D6FF);
    }

    #[test]
    fn component_rules_cascade() {
        use Property::{BackgroundColor, BorderColor, BorderRadius, BorderWidth};
        let neutral = themes::NEUTRAL.tokens(Mode::Light);
        let destructive = neutral.component(
            Component::Button,
            &[("variant", "destructive"), ("size", "md")],
        );
        assert_eq!(
            destructive.color(BackgroundColor, Color::rgba(0)),
            Some(neutral.color.error_muted)
        );
        assert_eq!(
            neutral
                .component(Component::Button, &[("variant", "primary")])
                .get(BackgroundColor),
            None
        );
        assert!(
            themes::DEFAULT
                .light
                .components
                .iter()
                .all(|r| r.is_empty())
        );

        // Y2K: a variant rule beats the base rule; currentColor follows the text.
        let y2k = themes::Y2K.tokens(Mode::Light);
        let ghost = y2k.component(Component::Button, &[("variant", "ghost")]);
        assert_eq!(
            ghost.color(BorderColor, Color::rgba(0x1111_11FF)),
            Some(Color::rgba(0))
        );
        assert_eq!(ghost.length(BorderWidth), Some(1.0));
        assert_eq!(ghost.edges(BorderRadius), Some([0.0; 4]));
        let badge = y2k.component(Component::Badge, &[]);
        let text = Color::rgba(0x1020_30FF);
        assert_eq!(
            badge.color(BorderColor, text),
            Some(text.with_alpha_factor(0.3))
        );

        // Gothic: ghost hover only applies in the hover state.
        let gothic = themes::GOTHIC.tokens(Mode::Dark);
        let ghost = gothic.component(Component::Button, &[("variant", "ghost")]);
        assert_eq!(ghost.get(BackgroundColor), None);
        assert_eq!(
            ghost.state(":hover").color(BackgroundColor, Color::rgba(0)),
            Some(gothic.color.overlay_hover)
        );
        assert_ne!(ghost.applying(), ghost.state(":hover").applying());

        // Butter: a pressed secondary button is hovered too, and no
        // `:active` rule replaces its hover fill.
        let butter = themes::BUTTER.tokens(Mode::Light);
        let secondary = butter.component(Component::Button, &[("variant", "secondary")]);
        let hover = secondary.state(":hover").get(BackgroundColor);
        assert!(hover.is_some());
        assert_ne!(secondary.state(":active").get(BackgroundColor), hover);
        assert_eq!(
            secondary
                .state(":hover")
                .state(":active")
                .get(BackgroundColor),
            hover
        );
    }

    #[test]
    fn component_rules_fit_the_cache_mask() {
        for theme in themes::ALL {
            for mode in Mode::ALL {
                for rules in theme.tokens(mode).components {
                    assert!(rules.len() <= 64, "{} has over 64 rules", theme.name);
                }
            }
        }
    }

    #[test]
    fn component_names_are_astryx_targets() {
        assert_eq!(Component::Button.name(), "button");
        assert_eq!(Component::ProgressBarFill.name(), "progress-bar-fill");
        assert_eq!(Property::PaddingInline.name(), "padding-inline");
        assert_eq!(
            Property::Token("--color-text-primary").name(),
            "--color-text-primary"
        );
        for (i, component) in Component::ALL.into_iter().enumerate() {
            assert_eq!(component as usize, i, "ALL is in declaration order");
        }
    }

    #[test]
    fn scoped_tokens_override_colors_only_inside() {
        let y2k = themes::Y2K.tokens(Mode::Light);
        let blue = y2k
            .component(Component::Card, &[("variant", "blue")])
            .scoped_tokens(y2k)
            .expect("y2k scopes text colors to blue cards");
        assert_eq!(blue.color.text_primary, Color::rgba(0x2D24_1BFF));
        assert_eq!(blue.color.text_secondary, Color::rgba(0x5A51_46FF));
        assert_eq!(blue.color.background_card, y2k.color.background_card);
        assert_eq!(
            y2k.component(Component::Card, &[("variant", "transparent")])
                .scoped_tokens(y2k),
            None
        );
        let astryx = themes::DEFAULT.tokens(Mode::Dark);
        assert_eq!(
            astryx
                .component(Component::Card, &[("variant", "blue")])
                .scoped_tokens(astryx),
            None
        );
    }
    #[test]
    fn date_locales_hold_intl_patterns() {
        let en = DATE_LOCALES.iter().find(|l| l.locale == "en").unwrap();
        assert_eq!(en.patterns.date, "MMM' 'd', 'y");
        assert_eq!(en.relative_long.hour.pattern(true, "one"), "{0} hour ago");
        assert_eq!(en.relative_narrow.hour.pattern(false, "other"), "in {0}h");
        assert_eq!(en.yesterday, "yesterday");
        assert!(DATE_LOCALES.iter().any(|l| l.locale == "he-IL"));
        for locale in DATE_LOCALES {
            for unit in [&locale.relative_long.second, &locale.relative_narrow.year] {
                assert!(
                    !unit.past.is_empty() && !unit.future.is_empty(),
                    "{}",
                    locale.locale
                );
            }
        }
    }

    #[test]
    fn cubic_bezier_matches_endpoints_and_linear() {
        let linear = CubicBezier {
            x1: 0.0,
            y1: 0.0,
            x2: 1.0,
            y2: 1.0,
        };
        for t in [0.0, 0.25, 0.5, 0.75, 1.0] {
            assert!((linear.ease(t) - t).abs() < 1e-4);
        }
        let standard = themes::DEFAULT.light.motion.ease.standard;
        assert!(standard.ease(0.0).abs() < 1e-4);
        assert!((standard.ease(1.0) - 1.0).abs() < 1e-4);
        assert!(standard.ease(0.5) > 0.5, "standard easing decelerates");
    }
}
