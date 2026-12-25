//! The active Astryx theme, light and dark mode, and conversion of Astryx
//! token values into GPUI values.

#[cfg(feature = "fonts")]
use std::borrow::Cow;
use std::{cell::RefCell, collections::HashMap, ops::Deref, rc::Rc};

use asterism_tokens::{Color, Mode, ShadowLayer, Tokens, TypeStyle};
use gpui::{
    App, BoxShadow, FontFallbacks, FontWeight, Global, Hsla, Rgba, SharedString, WindowAppearance,
    base::{ScrollbarMotion, ScrollbarStyles, ScrollbarTheme},
    point, px,
};

/// The active Astryx theme: which theme, which mode, and whether the mode
/// follows the system appearance.
///
/// Read it with [`ActiveTheme::theme`] or [`ActiveTheme::tokens`]; change it
/// with [`Theme::set_theme`], [`Theme::set_mode`] and
/// [`Theme::follow_system`]. Each change refreshes every window and projects
/// the Astryx values into GPUI Kit's base theme, so foundation pieces such as
/// scrollbars and resize handles match.
#[derive(Clone, Debug)]
pub struct Theme {
    source: ThemeSource,
    /// The theme's tokens, handed out on every read: sharing them costs a
    /// count, and a theme that is replaced goes once nothing drawn with it
    /// is left.
    tokens: Rc<ModeTokens>,
    mode: Mode,
    follow_system: bool,
    fonts: Fonts,
}

#[derive(Debug)]
struct ModeTokens {
    light: Rc<Tokens>,
    dark: Rc<Tokens>,
    on_dark: Rc<Tokens>,
    on_light: Rc<Tokens>,
}

/// A theme to draw with: a `static` one, such as those in
/// [`tokens::themes`](crate::tokens::themes), or one made at runtime by
/// [`ThemeBuilder`](crate::tokens::custom::ThemeBuilder).
#[derive(Clone, Debug)]
pub enum ThemeSource {
    Static(&'static asterism_tokens::Theme),
    Shared(Rc<asterism_tokens::Theme>),
}

impl Deref for ThemeSource {
    type Target = asterism_tokens::Theme;

    fn deref(&self) -> &Self::Target {
        match self {
            Self::Static(theme) => theme,
            Self::Shared(theme) => theme,
        }
    }
}

impl From<&'static asterism_tokens::Theme> for ThemeSource {
    fn from(theme: &'static asterism_tokens::Theme) -> Self {
        Self::Static(theme)
    }
}

/// An item of [`tokens::themes::ALL`](crate::tokens::themes::ALL)'s iterator.
impl From<&&'static asterism_tokens::Theme> for ThemeSource {
    fn from(theme: &&'static asterism_tokens::Theme) -> Self {
        Self::Static(theme)
    }
}

impl From<asterism_tokens::Theme> for ThemeSource {
    fn from(theme: asterism_tokens::Theme) -> Self {
        Self::Shared(Rc::new(theme))
    }
}

impl From<Rc<asterism_tokens::Theme>> for ThemeSource {
    fn from(theme: Rc<asterism_tokens::Theme>) -> Self {
        Self::Shared(theme)
    }
}

/// GPUI-ready font families, resolved once per theme instead of per render.
#[derive(Clone, Debug)]
struct Fonts {
    body: FontStack,
    heading: FontStack,
    code: FontStack,
    /// Kept for families a component rule names.
    installed: Installed,
    /// Stacks resolved for component rules, by the address of their family
    /// list (static theme data).
    resolved: Rc<RefCell<HashMap<usize, FontStack>>>,
}

/// The families GPUI can draw with.
#[derive(Clone, Debug, Default)]
struct Installed {
    /// Those its text system lists, sorted.
    listed: Rc<[SharedString]>,
    /// Those of [`asterism_fonts`] it has been given, by their CSS names.
    bundled: Rc<[&'static str]>,
}

impl Installed {
    fn contains(&self, name: &str) -> bool {
        self.bundled.contains(&name)
            || self
                .listed
                .binary_search_by(|listed| listed.as_ref().cmp(name))
                .is_ok()
    }

    /// The name GPUI knows an installed family by, until its size is known
    /// (see [`cut_for_size`]).
    fn drawn_as(&self, name: SharedString) -> SharedString {
        #[cfg(feature = "fonts")]
        if self.bundled.contains(&name.as_ref())
            && let Some(family) = asterism_fonts::family(&name)
        {
            // Between Astryx's heading and display sizes.
            return family.cut(24.0).into();
        }
        name
    }
}

/// The family that draws `family`'s letters at this text size, if that takes
/// another: a font whose letters change with their size has an axis for it,
/// which browsers set (`font-optical-sizing`) and GPUI cannot.
pub(crate) fn cut_for_size(family: &str, size: f32) -> Option<&'static str> {
    #[cfg(feature = "fonts")]
    {
        let cut = asterism_fonts::family_of_cut(family)?.cut(size);
        (cut != family).then_some(cut)
    }
    #[cfg(not(feature = "fonts"))]
    {
        let _ = (family, size);
        None
    }
}

/// Whether [`asterism_fonts`] has this family, or it is one's cut: Astryx
/// draws it from a web font rather than an installed one.
pub(crate) fn is_bundled(family: &str) -> bool {
    #[cfg(feature = "fonts")]
    {
        asterism_fonts::family(family).is_some() || asterism_fonts::family_of_cut(family).is_some()
    }
    #[cfg(not(feature = "fonts"))]
    {
        let _ = family;
        false
    }
}

/// Every family a theme names, for text and in its component rules.
#[cfg(feature = "fonts")]
fn families_of(theme: &asterism_tokens::Theme) -> impl Iterator<Item = &'static str> {
    // Families are the same in both modes.
    let family = theme.light.font.family;
    let rules = theme.light.components.iter().copied().flatten();
    let ruled =
        rules
            .flat_map(|rule| rule.declarations)
            .filter_map(|declaration| match declaration.value {
                asterism_tokens::StyleValue::Families(families) => Some(families),
                _ => None,
            });
    [family.body, family.heading, family.code]
        .into_iter()
        .chain(ruled)
        .flatten()
        .copied()
}

/// Gives GPUI the bundled families the theme names, but for those it has
/// (`loaded`), and returns all it has then.
#[cfg(feature = "fonts")]
fn load_bundled(
    theme: &asterism_tokens::Theme,
    loaded: Rc<[&'static str]>,
    cx: &App,
) -> Rc<[&'static str]> {
    let mut missing: Vec<&'static asterism_fonts::Family> = Vec::new();
    for name in families_of(theme) {
        if !loaded.contains(&name)
            && !missing.iter().any(|family| family.name == name)
            && let Some(family) = asterism_fonts::family(name)
        {
            missing.push(family);
        }
    }
    if missing.is_empty() {
        return loaded;
    }
    let files = missing
        .iter()
        .flat_map(|family| family.files)
        .map(|file| Cow::Borrowed(*file))
        .collect();
    // Without them the stacks fall back to installed families.
    if cx.text_system().add_fonts(files).is_err() {
        return loaded;
    }
    loaded
        .iter()
        .copied()
        .chain(missing.iter().map(|family| family.name))
        .collect()
}

#[cfg(not(feature = "fonts"))]
fn load_bundled(
    _: &asterism_tokens::Theme,
    loaded: Rc<[&'static str]>,
    _: &App,
) -> Rc<[&'static str]> {
    loaded
}

fn listed_families(cx: &App) -> Rc<[SharedString]> {
    let mut names: Vec<SharedString> = cx
        .text_system()
        .all_font_names()
        .into_iter()
        .map(SharedString::from)
        .collect();
    names.sort();
    names.into()
}

/// A primary family and its fallbacks, as GPUI wants them.
#[derive(Clone, Debug)]
pub struct FontStack {
    pub family: SharedString,
    pub fallbacks: FontFallbacks,
}

impl FontStack {
    /// The weight to ask for so that `text` is drawn by the family a browser
    /// draws it with.
    ///
    /// GPUI's Linux text system asks for a fallback family at the weight of
    /// the primary's face and skips the family when it has no face of that
    /// very weight, for any installed font that does. A symbol a medium
    /// Poppins lacks is then not Liberation Sans's, which is regular or
    /// bold, but some monospace font's. This gives the weight of the
    /// family's nearest face, as CSS font matching picks it.
    pub(crate) fn weight_for(&self, text: &str, weight: f32, cx: &App) -> f32 {
        if !cfg!(any(target_os = "linux", target_os = "freebsd")) {
            return weight;
        }
        let fonts = cx.text_system();
        let face = |family: &SharedString, weight| {
            fonts.resolve_font(&gpui::Font {
                weight,
                ..gpui::font(family.clone())
            })
        };
        let wanted = FontWeight(weight);
        let has =
            |family: &SharedString, ch| fonts.advance(face(family, wanted), px(1.), ch).is_ok();
        let Some(missing) = text
            .chars()
            .find(|&ch| !ch.is_whitespace() && !has(&self.family, ch))
        else {
            return weight;
        };
        self.fallbacks
            .fallback_list()
            .iter()
            .map(|name| SharedString::from(name.clone()))
            .find(|family| has(family, missing))
            .and_then(|family| {
                let nearest = face(&family, wanted);
                [FontWeight::NORMAL, FontWeight::BOLD]
                    .into_iter()
                    .find(|&plain| face(&family, plain) == nearest)
            })
            .map_or(weight, |plain| plain.0)
    }

    /// The width a browser gives a text input nothing else sizes, in text of
    /// `size`: 20 average characters, the last as wide as the widest. The
    /// rounding is Chrome's, measured at 1x and 2x.
    pub(crate) fn default_input_width(&self, size: f32, scale: f32, cx: &App) -> f32 {
        const CHARS: f32 = 20.0;
        let size = size * scale;
        let installed = || {
            let font = gpui::font(self.family.clone());
            let widths = crate::components::skip_ink::char_widths(&font, cx);
            widths.map(|(average, widest)| (average * size, widest * size))
        };
        let widths = self.char_widths(size).or_else(installed);
        let (average, widest) = widths.unwrap_or_else(|| {
            // GPUI does not tell the average of an installed font, which is
            // near the width of a digit.
            let fonts = cx.text_system();
            let font = fonts.resolve_font(&gpui::font(self.family.clone()));
            let zero = fonts.ch_width(font, px(size));
            let widest = fonts.bounding_box(font, px(size)).size.width;
            (zero.map_or(size / 2.0, f32::from), f32::from(widest))
        });
        let average = average.max(average.round());
        ((CHARS - 1.0) * average + widest.round()).ceil() / scale
    }

    /// How wide the average character and the widest are at `size`, for a
    /// bundled family.
    #[cfg(feature = "fonts")]
    fn char_widths(&self, size: f32) -> Option<(f32, f32)> {
        let family = asterism_fonts::family(&self.family)
            .or_else(|| asterism_fonts::family_of_cut(&self.family))?;
        let widths = family.char_widths(size)?;
        Some((widths.average * size, widths.widest * size))
    }

    #[cfg(not(feature = "fonts"))]
    fn char_widths(&self, _: f32) -> Option<(f32, f32)> {
        None
    }
}

impl Fonts {
    /// `loaded`: the bundled families GPUI has been given.
    fn resolve(theme: &asterism_tokens::Theme, loaded: Rc<[&'static str]>, cx: &App) -> Self {
        let bundled = load_bundled(theme, loaded, cx);
        let listed = listed_families(cx);
        Self::among(Installed { listed, bundled }, Rc::default(), theme)
    }

    /// The fonts of another theme, among the same listed ones: listing
    /// those takes longer than all the rest of a theme change.
    fn with_theme(&self, theme: &asterism_tokens::Theme, cx: &App) -> Self {
        let bundled = load_bundled(theme, self.installed.bundled.clone(), cx);
        // A stack resolved before one of its families came is out of date.
        let resolved = if Rc::ptr_eq(&bundled, &self.installed.bundled) {
            self.resolved.clone()
        } else {
            Rc::default()
        };
        let listed = self.installed.listed.clone();
        Self::among(Installed { listed, bundled }, resolved, theme)
    }

    fn among(
        installed: Installed,
        resolved: Rc<RefCell<HashMap<usize, FontStack>>>,
        theme: &asterism_tokens::Theme,
    ) -> Self {
        // Families are the same in both modes.
        let family = &theme.light.font.family;
        let stack = |families| resolve_stack(&installed, &resolved, families);
        Self {
            body: stack(family.body),
            heading: stack(family.heading),
            code: stack(family.code),
            installed,
            resolved,
        }
    }

    fn stack(&self, families: &'static [&'static str]) -> FontStack {
        resolve_stack(&self.installed, &self.resolved, families)
    }
}

fn resolve_stack(
    installed: &Installed,
    resolved: &RefCell<HashMap<usize, FontStack>>,
    families: &'static [&'static str],
) -> FontStack {
    resolved
        .borrow_mut()
        .entry(families.as_ptr() as usize)
        .or_insert_with(|| {
            let is_installed = |name: &str| installed.contains(name);
            let stack = font_stack(families, &is_installed, platform_monospace());
            let fallbacks = stack.fallbacks.fallback_list().iter();
            FontStack {
                family: installed.drawn_as(stack.family),
                fallbacks: FontFallbacks::from_fonts(
                    fallbacks
                        .map(|name| installed.drawn_as(name.clone().into()).to_string())
                        .collect(),
                ),
            }
        })
        .clone()
}

impl Global for Theme {}

impl Theme {
    fn new(source: ThemeSource, mode: Mode, follow_system: bool, fonts: Fonts) -> Self {
        let tokens = ModeTokens {
            light: Rc::new(source.light),
            dark: Rc::new(source.dark),
            on_dark: Rc::new(source.on_dark),
            on_light: Rc::new(source.on_light),
        };
        Self {
            source,
            tokens: Rc::new(tokens),
            mode,
            follow_system,
            fonts,
        }
    }

    /// The same theme in another mode. Font families are the same in both
    /// modes, so they are reused.
    fn with_mode(&self, mode: Mode, follow_system: bool) -> Self {
        Self {
            mode,
            follow_system,
            ..self.clone()
        }
    }

    /// The active theme.
    #[must_use]
    pub fn global(cx: &App) -> &Self {
        cx.global::<Self>()
    }

    /// The Astryx theme in use.
    #[must_use]
    pub fn astryx(&self) -> &asterism_tokens::Theme {
        &self.source
    }

    /// The theme in use, to go back to with [`Theme::set_theme`].
    #[must_use]
    pub fn source(&self) -> &ThemeSource {
        &self.source
    }

    /// The tokens of the active theme in the active mode, ignoring any
    /// component's scoped overrides; components read
    /// [`ActiveTheme::tokens`] instead.
    #[must_use]
    pub fn tokens(&self) -> Rc<Tokens> {
        match self.mode {
            Mode::Light => self.tokens.light.clone(),
            Mode::Dark => self.tokens.dark.clone(),
        }
    }

    /// The tokens for content on a dark or light surface, whatever the
    /// active mode.
    #[must_use]
    pub fn surface_tokens(&self, surface: Mode) -> Rc<Tokens> {
        match surface {
            Mode::Light => self.tokens.on_light.clone(),
            Mode::Dark => self.tokens.on_dark.clone(),
        }
    }

    /// The active mode.
    #[must_use]
    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// Whether the mode follows the system light or dark appearance.
    #[must_use]
    pub fn follows_system(&self) -> bool {
        self.follow_system
    }

    /// The body font stack.
    #[must_use]
    pub fn body_font(&self) -> &FontStack {
        &self.fonts.body
    }

    /// The heading font stack.
    #[must_use]
    pub fn heading_font(&self) -> &FontStack {
        &self.fonts.heading
    }

    /// The code font stack.
    #[must_use]
    pub fn code_font(&self) -> &FontStack {
        &self.fonts.code
    }

    /// The font stack for a CSS family list, such as a theme rule's
    /// `font-family`, resolved against the installed fonts as a browser would.
    #[must_use]
    pub fn font_stack(&self, families: &'static [&'static str]) -> FontStack {
        self.fonts.stack(families)
    }

    /// Switch to another theme, keeping the mode: a bundled one, or one made
    /// at runtime.
    ///
    /// ```
    /// use gpui_asterism::{Theme, tokens::{Color, custom::ThemeBuilder, themes}};
    ///
    /// fn brand(accent: Color, cx: &mut gpui::App) {
    ///     let theme = ThemeBuilder::new("acme", &themes::NEUTRAL)
    ///         .accent(accent)
    ///         .radius(4.0, 1.5)
    ///         .build();
    ///     Theme::set_theme(theme, cx);
    /// }
    /// ```
    ///
    /// This is cheap enough to call for each step of a color picker's drag.
    /// The theme it replaces is freed.
    pub fn set_theme(theme: impl Into<ThemeSource>, cx: &mut App) {
        let source = theme.into();
        let current = Self::global(cx);
        let fonts = current.fonts.with_theme(&source, cx);
        let next = Self::new(source, current.mode, current.follow_system, fonts);
        Self::apply(next, cx);
    }

    /// The families a theme can name: the installed ones and, with the
    /// `fonts` feature, those that come with this crate, which load once a
    /// theme names them. Sorted.
    #[must_use]
    pub fn font_families(cx: &App) -> Vec<SharedString> {
        let names = listed_families(cx).to_vec();
        #[cfg(feature = "fonts")]
        let names = {
            let mut names = names;
            names.retain(|name| asterism_fonts::family_of_cut(name).is_none());
            names.extend(asterism_fonts::FAMILIES.iter().map(|f| f.name.into()));
            names.sort();
            names.dedup();
            names
        };
        names
    }

    /// Re-resolve the theme's font stacks against the installed fonts. Call
    /// after adding fonts of the app's own with
    /// `cx.text_system().add_fonts`.
    pub fn refresh_fonts(cx: &mut App) {
        let current = Self::global(cx);
        let loaded = current.fonts.installed.bundled.clone();
        let next = Self {
            fonts: Fonts::resolve(&current.source, loaded, cx),
            ..current.clone()
        };
        Self::apply(next, cx);
    }

    /// Use a fixed mode. This stops following the system appearance.
    pub fn set_mode(mode: Mode, cx: &mut App) {
        let next = Self::global(cx).with_mode(mode, false);
        Self::apply(next, cx);
    }

    /// Follow the system light or dark appearance again.
    pub fn follow_system(cx: &mut App) {
        let mode = mode_for(cx.window_appearance());
        let next = Self::global(cx).with_mode(mode, true);
        Self::apply(next, cx);
    }

    /// Adopt a window's appearance when the theme follows the system.
    /// [`crate::open_window`] calls this for you.
    pub fn sync_system_appearance(appearance: WindowAppearance, cx: &mut App) {
        let current = Self::global(cx);
        let mode = mode_for(appearance);
        if current.follow_system && current.mode != mode {
            let next = current.with_mode(mode, true);
            Self::apply(next, cx);
            // The effects of an app's startup wait for its first window, whose
            // appearance this may be. GPUI then merges the notification into
            // the one `init` queued, which goes out before observers added
            // since are active, so tell them again after the queue.
            cx.defer(|cx| {
                cx.global_mut::<Self>();
            });
        }
    }

    fn apply(theme: Self, cx: &mut App) {
        project_into_base(&theme, cx);
        let same_tokens = Rc::ptr_eq(&theme.tokens, &Self::global(cx).tokens);
        cx.set_global(theme);
        if !same_tokens {
            crate::scope::forget(cx);
        }
        cx.refresh_windows();
    }
}

pub(crate) fn init(cx: &mut App) {
    let source = ThemeSource::from(&asterism_tokens::themes::DEFAULT);
    let fonts = Fonts::resolve(&source, Rc::default(), cx);
    let theme = Theme::new(source, mode_for(cx.window_appearance()), true, fonts);
    project_into_base(&theme, cx);
    cx.set_global(theme);
}

fn mode_for(appearance: WindowAppearance) -> Mode {
    match appearance {
        WindowAppearance::Dark | WindowAppearance::VibrantDark => Mode::Dark,
        WindowAppearance::Light | WindowAppearance::VibrantLight => Mode::Light,
    }
}

/// GPUI Kit's base layer draws a few things itself (scrollbars, resize
/// handles, input frames). Give it Astryx's semantic values.
fn project_into_base(theme: &Theme, cx: &mut App) {
    let t = theme.tokens();
    let base = gpui::base::Theme::global_mut(cx);
    base.appearance = match theme.mode {
        Mode::Light => gpui::base::ThemeAppearance::Light,
        Mode::Dark => gpui::base::ThemeAppearance::Dark,
    };
    let tokens = &mut base.tokens;
    let c = &t.color;
    let colors = &mut tokens.colors;
    colors.background = c.background_body.hsla();
    colors.foreground = c.text_primary.hsla();
    colors.surface = c.background_surface.hsla();
    colors.surface_foreground = c.text_primary.hsla();
    colors.primary = c.accent.hsla();
    colors.primary_foreground = c.on_accent.hsla();
    colors.secondary = c.neutral.hsla();
    colors.secondary_foreground = c.text_primary.hsla();
    colors.muted = c.background_muted.hsla();
    colors.muted_foreground = c.text_secondary.hsla();
    colors.accent = c.accent_muted.hsla();
    colors.accent_foreground = c.text_primary.hsla();
    colors.destructive = c.error.hsla();
    colors.destructive_foreground = c.on_error.hsla();
    colors.border = c.border.hsla();
    colors.input = c.border_control.hsla();
    colors.ring = t.focus.outline_color.hsla();
    colors.selection = c.accent.with_alpha_factor(0.3).hsla();

    let r = &t.radius;
    tokens.radius.none = px(r.none);
    tokens.radius.sm = px(r.inner);
    tokens.radius.md = px(r.element);
    tokens.radius.lg = px(r.container);
    tokens.radius.xl = px(r.page);
    tokens.radius.full = px(r.full);

    let s = &t.space;
    tokens.spacing.xxs = px(s.s0_5);
    tokens.spacing.xs = px(s.s1);
    tokens.spacing.sm = px(s.s2);
    tokens.spacing.md = px(s.s3);
    tokens.spacing.lg = px(s.s4);
    tokens.spacing.xl = px(s.s6);
    tokens.spacing.xxl = px(s.s8);

    let typography = &mut tokens.typography;
    typography.sans = theme.fonts.body.family.clone();
    typography.mono = theme.fonts.code.family.clone();
    let text = |style: &TypeStyle| {
        let mut token = typography_token();
        token.size = px(style.size);
        token.line_height = px(style.line_height());
        token.weight = FontWeight(style.weight);
        token
    };
    typography.xs = text(&t.text.supporting);
    typography.sm = text(&t.text.label);
    typography.md = text(&t.text.body);
    typography.lg = text(&t.text.large);
    typography.xl = text(&t.text.heading_3);
    typography.mono_md = text(&t.text.code);

    tokens.shadow.sm = shadows(t.shadow.low);
    tokens.shadow.md = shadows(t.shadow.med);
    tokens.shadow.lg = shadows(t.shadow.high);

    // An app's own choice of when scrollbars show stays.
    let duration = &t.motion.duration;
    base.scrollbar = ScrollbarTheme::new()
        .with_mode(base.scrollbar.mode())
        .with_motion(
            ScrollbarMotion::default()
                .with_enter(duration.fast)
                .with_exit(duration.exit)
                .with_expand(duration.fast),
        )
        .with_styles(ScrollbarStyles::default().thumb(|thumb| thumb.radius(px(t.radius.full))));
}

fn typography_token() -> gpui::base::theme_tokens::TextStyleToken {
    gpui::base::theme_tokens::TextStyleToken::default()
}

/// Turn a CSS font-family stack into the GPUI family and fallbacks a browser
/// would use on this machine.
///
/// GPUI resolves only exact, installed family names, and when the primary
/// family is missing it falls back to its own stack at the default weight.
/// So each CSS family is kept only if it is installed, or replaced by an
/// installed metric-compatible family as Chrome does on Linux (Arial by
/// Liberation Sans). Apple's system font names and the `ui-*` generics
/// count only on macOS, as in Chrome elsewhere. The other CSS generics
/// expand to Chrome's default family for them (`serif` is Times New Roman,
/// `sans-serif` is Arial) and then the platform's usual families; with no
/// family left, Chrome draws its default serif font. `installed` answers
/// whether GPUI can load a family. `platform_mono` is the platform's own
/// order for `monospace`, tried before the usual families
/// ([`platform_monospace`]).
fn font_stack<'a>(
    families: &[&'a str],
    installed: &dyn Fn(&str) -> bool,
    platform_mono: &'a [String],
) -> FontStack {
    // GPUI's own name for the platform UI font. It always resolves on macOS
    // and Windows; on Linux GPUI maps it to IBM Plex Sans.
    const SYSTEM_UI: &str = ".SystemUIFont";
    // GPUI's Linux text system picks faces by their stored weight and does
    // not apply a variable font's weight axis, so a variable family (Adwaita
    // Sans, recent Cantarell) draws every weight as regular. Families that
    // usually ship as static faces come first.
    const SANS: &[&str] = &[
        SYSTEM_UI,
        "Segoe UI",
        "Ubuntu",
        "Noto Sans",
        "DejaVu Sans",
        "Liberation Sans",
        "Adwaita Sans",
        "Cantarell",
        "Helvetica",
        "Arial",
    ];
    // Chrome's fixed-width default is Courier on macOS, Consolas on Windows
    // and fontconfig's `monospace` on Linux (`platform_mono`). Distros
    // configure that differently; this is fontconfig's own default order
    // (60-latin.conf), for when it has no answer.
    const MONO: &[&str] = &[
        "Courier",
        "Menlo",
        "Consolas",
        "Cascadia Mono",
        "Noto Sans Mono",
        "DejaVu Sans Mono",
        "Inconsolata",
        "Liberation Mono",
        "Courier New",
        "Adwaita Mono",
        "Ubuntu Mono",
    ];
    const SERIF: &[&str] = &[
        "Times New Roman",
        "Times",
        "Liberation Serif",
        "Noto Serif",
        "DejaVu Serif",
        "Georgia",
    ];
    const SANS_DEFAULT: &str = "Arial";
    // Chrome's defaults for the decorative generics, drawn only if present.
    const CURSIVE: &[&str] = &["Comic Sans MS"];
    const FANTASY: &[&str] = &["Impact"];

    // Chrome accepts a fontconfig substitute only within these classes of
    // metric-compatible families (Skia's `SkFontConfigInterface_direct`).
    const METRIC_EQUIVALENTS: &[&[&str]] = &[
        &["Arial", "Arimo", "Liberation Sans"],
        &["Times New Roman", "Tinos", "Liberation Serif"],
        &["Courier New", "Cousine", "Liberation Mono"],
        &["Arial Narrow", "Liberation Sans Narrow"],
        &["Calibri", "Carlito"],
        &["Cambria", "Caladea"],
    ];

    let is_installed = |name: &str| {
        if name == SYSTEM_UI {
            cfg!(any(target_os = "macos", target_os = "windows")) || installed("IBM Plex Sans")
        } else {
            installed(name)
        }
    };
    let mut names: Vec<&'a str> = Vec::with_capacity(families.len() + 4);
    // An installed family, or its installed metric-compatible substitute.
    let resolve = |name: &'a str| -> Option<&'a str> {
        if is_installed(name) {
            return Some(name);
        }
        METRIC_EQUIVALENTS
            .iter()
            .find(|class| class.contains(&name))
            .and_then(|class| class.iter().copied().find(|&n| is_installed(n)))
    };
    let push = |names: &mut Vec<&'a str>, name: &'a str| {
        if let Some(name) = resolve(name)
            && !names.contains(&name)
        {
            names.push(name);
        }
    };
    let apple = cfg!(target_os = "macos");
    for family in families {
        match *family {
            "-apple-system" | "BlinkMacSystemFont" | "ui-sans-serif" => {
                if apple {
                    push(&mut names, SYSTEM_UI);
                }
            }
            "ui-monospace" if apple => {
                platform_mono.iter().for_each(|name| push(&mut names, name));
                MONO.iter().for_each(|&name| push(&mut names, name));
            }
            "ui-serif" if apple => SERIF.iter().for_each(|&name| push(&mut names, name)),
            "ui-monospace" | "ui-serif" | "ui-rounded" => {}
            "system-ui" => SANS.iter().for_each(|&name| push(&mut names, name)),
            "sans-serif" => {
                push(&mut names, SANS_DEFAULT);
                SANS.iter().for_each(|&name| push(&mut names, name));
            }
            "monospace" => {
                platform_mono.iter().for_each(|name| push(&mut names, name));
                MONO.iter().for_each(|&name| push(&mut names, name));
            }
            "serif" => SERIF.iter().for_each(|&name| push(&mut names, name)),
            "cursive" => CURSIVE.iter().for_each(|&name| push(&mut names, name)),
            "fantasy" => FANTASY.iter().for_each(|&name| push(&mut names, name)),
            other => push(&mut names, other),
        }
    }
    if names.is_empty() {
        SERIF.iter().for_each(|&name| push(&mut names, name));
    }
    let mut names = names.into_iter();
    FontStack {
        // Nothing installed: let GPUI pick its own fallback.
        family: names.next().unwrap_or(SYSTEM_UI).into(),
        fallbacks: FontFallbacks::from_fonts(names.map(str::to_owned).collect()),
    }
}
/// The families fontconfig prefers for `monospace`, best first, as Chrome
/// asks for its fixed-width default on Linux. Empty elsewhere, or when
/// fontconfig is unavailable.
fn platform_monospace() -> &'static [String] {
    static FAMILIES: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    FAMILIES.get_or_init(|| {
        #[cfg(target_os = "linux")]
        {
            use fontconfig::{FC_FAMILY, Fontconfig, Pattern, UnicodeCoverage};
            let sorted = || -> Option<Vec<String>> {
                let fc = Fontconfig::new()?;
                let mut pattern = Pattern::new(&fc).ok()?;
                pattern.add_string(FC_FAMILY, c"monospace").ok()?;
                // Runs fontconfig's substitutions itself; running them twice
                // reorders the families.
                let fonts = pattern.sort_fonts(UnicodeCoverage::Trim).ok()?;
                let mut families: Vec<String> = Vec::new();
                for font in fonts.iter() {
                    if let Ok(family) = font.get_string(FC_FAMILY)
                        && !families.iter().any(|f| f == family)
                    {
                        families.push(family.to_owned());
                    }
                }
                Some(families)
            };
            sorted().unwrap_or_default()
        }
        #[cfg(not(target_os = "linux"))]
        Vec::new()
    })
}

/// GPUI conversions and CSS color math for Astryx [`Color`]s.
pub trait ColorExt {
    /// The color as GPUI's [`Hsla`].
    fn hsla(self) -> Hsla;
    /// This color painted over `under` (CSS source-over compositing).
    #[must_use]
    fn over(self, under: Color) -> Color;
    /// CSS `color-mix(in srgb, self, other <amount>)`, `amount` in `0..=1`.
    #[must_use]
    fn mix(self, other: Color, amount: f32) -> Color;
}

impl ColorExt for Color {
    fn hsla(self) -> Hsla {
        Rgba {
            r: f32::from(self.r) / 255.0,
            g: f32::from(self.g) / 255.0,
            b: f32::from(self.b) / 255.0,
            a: f32::from(self.a) / 255.0,
        }
        .into()
    }

    fn over(self, under: Color) -> Color {
        let fa = f32::from(self.a) / 255.0;
        let ba = f32::from(under.a) / 255.0;
        let a = fa + ba * (1.0 - fa);
        if a <= 0.0 {
            return Color::rgba(0);
        }
        let channel = |f: u8, b: u8| {
            let v = (f32::from(f) * fa + f32::from(b) * ba * (1.0 - fa)) / a;
            v.round().clamp(0.0, 255.0) as u8
        };
        Color {
            r: channel(self.r, under.r),
            g: channel(self.g, under.g),
            b: channel(self.b, under.b),
            a: (a * 255.0).round() as u8,
        }
    }

    fn mix(self, other: Color, amount: f32) -> Color {
        // color-mix in srgb interpolates premultiplied channels.
        let p = amount.clamp(0.0, 1.0);
        let (sa, oa) = (f32::from(self.a) / 255.0, f32::from(other.a) / 255.0);
        let a = sa * (1.0 - p) + oa * p;
        if a <= 0.0 {
            return Color::rgba(0);
        }
        let channel = |s: u8, o: u8| {
            let v = (f32::from(s) * sa * (1.0 - p) + f32::from(o) * oa * p) / a;
            v.round().clamp(0.0, 255.0) as u8
        };
        Color {
            r: channel(self.r, other.r),
            g: channel(self.g, other.g),
            b: channel(self.b, other.b),
            a: (a * 255.0).round() as u8,
        }
    }
}

/// An Astryx shadow token as GPUI box shadows.
#[must_use]
pub fn shadows(layers: &[ShadowLayer]) -> Vec<BoxShadow> {
    layers
        .iter()
        .map(|layer| BoxShadow {
            color: layer.color.hsla(),
            offset: point(px(layer.x), px(layer.y)),
            // GPUI blurs with this standard deviation; a CSS blur radius is
            // twice the standard deviation.
            blur_radius: px(layer.blur / 2.0),
            spread_radius: px(layer.spread),
            inset: layer.inset,
        })
        .collect()
}

/// Read the active theme from any GPUI context.
pub trait ActiveTheme {
    /// The active [`Theme`].
    fn theme(&self) -> &Theme;

    /// The active tokens: the theme's values in the active mode, with the
    /// overrides an enclosing component scopes to its children (such as the
    /// text colors of a themed card variant).
    ///
    /// Reading them shares them: it copies and allocates nothing.
    fn tokens(&self) -> Rc<Tokens>;
}

impl ActiveTheme for App {
    #[inline]
    fn theme(&self) -> &Theme {
        Theme::global(self)
    }

    fn tokens(&self) -> Rc<Tokens> {
        crate::mirror::sync(self);
        crate::scope::current(self).unwrap_or_else(|| self.theme().tokens())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compositing_matches_css() {
        let white = Color::rgba(0xFFFF_FFFF);
        let half_black = Color::rgba(0x0000_0080);
        assert_eq!(half_black.over(white), Color::rgba(0x7F7F_7FFF));
        assert_eq!(Color::rgba(0).over(white), white);
        assert_eq!(
            white.mix(Color::rgba(0x0000_00FF), 0.5),
            Color::rgba(0x8080_80FF)
        );
    }

    #[test]
    fn font_stacks_resolve_like_a_browser() {
        let installed = |name: &str| ["Noto Sans", "DejaVu Sans Mono", "Arial"].contains(&name);
        let stack = font_stack(
            &["Figtree", "-apple-system", "Arial", "sans-serif"],
            &installed,
            &[],
        );
        if cfg!(target_os = "macos") {
            assert_eq!(stack.family.as_ref(), ".SystemUIFont");
        } else {
            assert_eq!(stack.family.as_ref(), "Arial");
        }

        // Linux Chrome takes a metric-compatible family for a missing one.
        let installed = |name: &str| ["Noto Sans", "Liberation Sans"].contains(&name);
        let stack = font_stack(&["Helvetica", "Arial", "sans-serif"], &installed, &[]);
        assert_eq!(stack.family.as_ref(), "Liberation Sans");
        if cfg!(target_os = "linux") {
            assert_eq!(stack.fallbacks.fallback_list(), ["Noto Sans"]);
        }

        let installed = |name: &str| ["Noto Sans", "DejaVu Sans Mono"].contains(&name);
        let stack = font_stack(&["SF Mono", "Monaco", "monospace"], &installed, &[]);
        assert_eq!(stack.family.as_ref(), "DejaVu Sans Mono");
        assert!(stack.fallbacks.fallback_list().is_empty());

        // The platform's `monospace` order wins over the usual one, as on
        // Ubuntu, where fontconfig prefers DejaVu Sans Mono.
        let installed = |name: &str| ["Noto Sans Mono", "DejaVu Sans Mono"].contains(&name);
        let ubuntu = ["DejaVu Sans Mono".to_owned(), "Noto Sans Mono".to_owned()];
        let stack = font_stack(&["SF Mono", "monospace"], &installed, &ubuntu);
        assert_eq!(stack.family.as_ref(), "DejaVu Sans Mono");
        assert_eq!(stack.fallbacks.fallback_list(), ["Noto Sans Mono"]);
        let stack = font_stack(&["SF Mono", "monospace"], &installed, &[]);
        assert_eq!(stack.family.as_ref(), "Noto Sans Mono");

        let stack = font_stack(&["Missing"], &|_| false, &[]);
        assert_eq!(stack.family.as_ref(), ".SystemUIFont");
    }
}
