//! The Themes page: a theme to change while the whole gallery draws with it,
//! and to take away as JSON or Rust.

mod rust;

use gpui_asterism::{
    prelude::FluentBuilder as _,
    tokens::{
        Color, Token, TokenValue, Tokens,
        custom::{
            Contrast, CssValue, FontRole, Modes, NeutralStyle, RadiusScale, ThemeBuilder,
            ThemeFile, ThemeFileError, TypeScale,
        },
        themes,
    },
    *,
};

use crate::site::is_narrow;

const CONTROLS_WIDTH: Pixels = px(320.0);

/// How many matches a search shows.
const MATCHES: usize = 6;

/// How many stretches of hue the strip below the hue slider is painted in.
const HUES: usize = 24;

/// How far a slider's thumb center stays from its ends, as the strip below
/// it must to line up.
const THUMB_INSET: Pixels = px(10.0);

/// The color tokens the preview shows, for a press to set them.
const SWATCHES: [(Token, &str); 12] = [
    (Token::ColorAccent, "Accent"),
    (Token::ColorBackgroundBody, "Body"),
    (Token::ColorBackgroundSurface, "Surface"),
    (Token::ColorBackgroundCard, "Card"),
    (Token::ColorBackgroundMuted, "Muted"),
    (Token::ColorBorder, "Border"),
    (Token::ColorTextPrimary, "Text"),
    (Token::ColorTextSecondary, "Secondary text"),
    (Token::ColorNeutral, "Neutral"),
    (Token::ColorSuccess, "Success"),
    (Token::ColorWarning, "Warning"),
    (Token::ColorError, "Error"),
];

/// A token set on its own, as typed.
struct TokenEdit {
    token: Token,
    light: SharedString,
    /// Empty for the light value.
    dark: SharedString,
    /// What is wrong with each. The theme keeps the last values that fit.
    mistakes: [Option<SharedString>; 2],
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    Preview,
    Json,
    Rust,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Font {
    Body,
    Heading,
    Code,
}

impl Font {
    const ALL: [Self; 3] = [Self::Body, Self::Heading, Self::Code];

    fn label(self) -> &'static str {
        match self {
            Self::Body => "Body font",
            Self::Heading => "Heading font",
            Self::Code => "Code font",
        }
    }

    fn role(self, file: &ThemeFile) -> &Option<FontRole> {
        match self {
            Self::Body => &file.typography.body,
            Self::Heading => &file.typography.heading,
            Self::Code => &file.typography.code,
        }
    }
}

/// The theme being made and the page that shows it.
pub(crate) struct ThemeEditor {
    /// The theme, with only values that fit: it always builds.
    file: ThemeFile,
    tokens: Vec<TokenEdit>,
    /// The hue the slider is at, which a gray accent does not have.
    hue: f32,
    accent: SharedString,
    accent_mistaken: bool,
    /// Each [`Font`]'s family as typed.
    fonts: [SharedString; 3],
    installed: Vec<SharedString>,
    token_query: SharedString,
    /// The light and dark accents that hues around the circle give.
    strip: Vec<[Hsla; 2]>,
    view: View,
    controls_scroll: ScrollHandle,
    main_scroll: ScrollHandle,
    /// The preview's own controls.
    follow: bool,
    notes: SharedString,
    rollout: f32,
}

fn hue_color(hue: f32) -> Color {
    let color = Rgba::from(hsla(hue / 360.0, 0.9, 0.5, 1.0));
    let [r, g, b] = [color.r, color.g, color.b].map(|c| (c * 255.0).round() as u8);
    Color { r, g, b, a: 0xFF }
}

fn hue_of(color: Color) -> f32 {
    (color.hsla().h * 360.0).round()
}

/// A slider's value, without what its steps leave in the last digits.
fn hundredths(value: f32) -> f32 {
    (value * 100.0).round() / 100.0
}

/// `value` as a theme file has it. A shadow cannot be written out, so a
/// token's own is a reference to it.
fn css(token: Token, value: TokenValue) -> String {
    match value {
        TokenValue::Color(color) => color.to_hex(),
        TokenValue::Length(px) => format!("{px}px"),
        TokenValue::Number(n) => n.to_string(),
        TokenValue::Duration(time) => format!("{}ms", time.as_secs_f64() * 1000.0),
        TokenValue::Easing(c) => format!("cubic-bezier({}, {}, {}, {})", c.x1, c.y1, c.x2, c.y2),
        TokenValue::Shadow(_) => format!("var({})", token.name()),
        TokenValue::Families(names) => names
            .iter()
            .map(|name| format!("{name:?}"))
            .collect::<Vec<_>>()
            .join(", "),
    }
}

fn typed(text: &str) -> CssValue {
    let text = text.trim();
    match text.parse::<f32>() {
        Ok(n) if n.is_finite() => CssValue::Number(n),
        _ => CssValue::Text(text.to_owned()),
    }
}

fn text_of(value: &CssValue) -> SharedString {
    match value {
        CssValue::Number(n) => n.to_string().into(),
        CssValue::Text(text) => text.clone().into(),
    }
}

/// Up to [`MATCHES`] of `names` that hold every word of `query`.
fn matches<'a>(
    names: impl IntoIterator<Item = &'a str>,
    query: &str,
    fits: impl Fn(&str) -> bool,
) -> Vec<&'a str> {
    let query = query.to_lowercase();
    let words: Vec<&str> = query.split_whitespace().collect();
    if words.is_empty() {
        return Vec::new();
    }
    names
        .into_iter()
        .filter(|name| {
            let name = name.to_lowercase();
            words.iter().all(|word| name.contains(word)) && fits(&name)
        })
        .take(MATCHES)
        .collect()
}

impl ThemeEditor {
    /// An editor that starts from the bundled theme in use, or from the one
    /// the theme in use was made from.
    pub(crate) fn new(main_scroll: ScrollHandle, cx: &App) -> Self {
        let strip = (0..=HUES)
            .map(|step| {
                let accent = hue_color(360.0 * step as f32 / HUES as f32);
                let theme = ThemeBuilder::new("", &themes::DEFAULT)
                    .accent(accent)
                    .build();
                [theme.light, theme.dark].map(|tokens| tokens.color.accent.hsla())
            })
            .collect();
        let mut editor = Self {
            file: ThemeFile::new("my-theme", "astryx"),
            tokens: Vec::new(),
            hue: 0.0,
            accent: SharedString::default(),
            accent_mistaken: false,
            fonts: Default::default(),
            installed: Theme::font_families(cx),
            token_query: SharedString::default(),
            strip,
            view: View::Preview,
            controls_scroll: ScrollHandle::new(),
            main_scroll,
            follow: true,
            notes: SharedString::default(),
            rollout: 40.0,
        };
        editor.start_from_active(cx);
        editor
    }

    fn start_from_active(&mut self, cx: &App) {
        let active = cx.theme().astryx();
        let base = themes::ALL
            .iter()
            .find(|theme| theme.package == active.package)
            .map_or("astryx", |theme| &*theme.name);
        self.fill(ThemeFile::new(self.file.name.clone(), base));
    }

    /// Edits `file` from here on, without drawing with it.
    ///
    /// # Errors
    ///
    /// If it gives no theme.
    pub(crate) fn open(
        &mut self,
        file: ThemeFile,
        cx: &mut Context<'_, Self>,
    ) -> Result<(), ThemeFileError> {
        file.build()?;
        self.fill(file);
        cx.notify();
        Ok(())
    }

    /// Fills the controls from a file that builds.
    fn fill(&mut self, file: ThemeFile) {
        self.tokens = file
            .tokens
            .iter()
            .filter_map(|(name, values)| {
                let (light, dark) = match values {
                    Modes::Both(value) => (text_of(value), SharedString::default()),
                    Modes::Each([light, dark]) => (text_of(light), text_of(dark)),
                };
                Some(TokenEdit {
                    token: Token::from_name(name)?,
                    light,
                    dark,
                    mistakes: [None, None],
                })
            })
            .collect();
        self.fonts = Font::ALL.map(|font| {
            font.role(&file)
                .as_ref()
                .map(|role| role.family.clone().into())
                .unwrap_or_default()
        });
        self.file = file;
        self.fill_accent();
    }

    fn fill_accent(&mut self) {
        let accent = self.file.color.accent.as_ref();
        self.accent = accent
            .map(|accent| accent.each()[0].clone().into())
            .unwrap_or_default();
        self.accent_mistaken = false;
        self.hue = Color::from_hex(self.accent.trim()).map_or_else(
            || {
                themes::by_name(&self.file.extends)
                    .map_or(0.0, |base| hue_of(base.light.color.accent))
            },
            hue_of,
        );
    }

    pub(crate) fn name(&self) -> SharedString {
        self.file.name.clone().into()
    }

    /// Whether anything differs from the bundled theme it started from.
    pub(crate) fn edited(&self) -> bool {
        self.file != ThemeFile::new(self.file.name.clone(), self.file.extends.clone())
            || !self.tokens.is_empty()
    }

    /// Draws with the theme, or takes the one in use for its start while
    /// there is nothing to lose.
    pub(crate) fn enter(&mut self, cx: &mut Context<'_, Self>) {
        if self.edited() {
            self.apply(cx);
        } else {
            self.start_from_active(cx);
            cx.notify();
        }
    }

    pub(crate) fn apply(&mut self, cx: &mut Context<'_, Self>) {
        match themes::by_name(&self.file.extends) {
            Some(base) if !self.edited() => Theme::set_theme(base, cx),
            _ => {
                let theme = self.file.build().expect("the file only has what fits");
                Theme::set_theme(theme, cx);
            }
        }
        cx.notify();
    }

    fn change(&mut self, cx: &mut Context<'_, Self>, change: impl FnOnce(&mut ThemeFile)) {
        change(&mut self.file);
        self.apply(cx);
    }

    fn set_hue(&mut self, hue: f32, cx: &mut Context<'_, Self>) {
        self.hue = hue;
        let hex = hue_color(hue).to_hex();
        self.accent = hex.clone().into();
        self.accent_mistaken = false;
        self.change(cx, |file| file.color.accent = Some(Modes::Both(hex)));
    }

    fn type_accent(&mut self, text: &SharedString, cx: &mut Context<'_, Self>) {
        self.accent = text.clone();
        let hex = text.trim();
        if hex.is_empty() {
            self.accent_mistaken = false;
            self.change(cx, |file| file.color.accent = None);
        } else if let Some(color) = Color::from_hex(hex) {
            self.accent_mistaken = false;
            self.hue = hue_of(color);
            let hex = hex.to_owned();
            self.change(cx, |file| file.color.accent = Some(Modes::Both(hex)));
        } else {
            self.accent_mistaken = true;
            cx.notify();
        }
    }

    /// Takes a font once its whole name is there: each list of families a
    /// theme has had stays in memory.
    fn type_font(&mut self, font: Font, text: &SharedString, cx: &mut Context<'_, Self>) {
        self.fonts[font as usize] = text.clone();
        let name = text.trim();
        let role = if name.is_empty() {
            None
        } else if let Some(family) = self
            .installed
            .iter()
            .find(|installed| installed.eq_ignore_ascii_case(name))
        {
            let generic = if font == Font::Code {
                "monospace"
            } else {
                "sans-serif"
            };
            Some(FontRole {
                family: family.to_string(),
                fallbacks: Some(generic.to_owned()),
            })
        } else {
            cx.notify();
            return;
        };
        self.change(cx, |file| {
            let typography = &mut file.typography;
            match font {
                Font::Body => typography.body = role,
                Font::Heading => typography.heading = role,
                Font::Code => typography.code = role,
            }
        });
    }

    /// Sets a token on its own, at the value it has.
    fn add_token(&mut self, token: Token, cx: &mut Context<'_, Self>) {
        self.token_query = SharedString::default();
        if self.tokens.iter().all(|edit| edit.token != token) {
            let theme = cx.theme().astryx();
            let [light, dark] = [&theme.light, &theme.dark]
                .map(|tokens| SharedString::from(css(token, tokens.get(token))));
            self.tokens.push(TokenEdit {
                token,
                dark: if dark == light {
                    SharedString::default()
                } else {
                    dark
                },
                light,
                mistakes: [None, None],
            });
        }
        self.controls_scroll.scroll_to_bottom();
        self.take_token(token, cx);
    }

    fn type_token(
        &mut self,
        token: Token,
        dark: bool,
        text: &SharedString,
        cx: &mut Context<'_, Self>,
    ) {
        if let Some(edit) = self.tokens.iter_mut().find(|edit| edit.token == token) {
            *if dark {
                &mut edit.dark
            } else {
                &mut edit.light
            } = text.clone();
        }
        self.take_token(token, cx);
    }

    fn remove_token(&mut self, token: Token, cx: &mut Context<'_, Self>) {
        self.tokens.retain(|edit| edit.token != token);
        self.change(cx, |file| {
            file.tokens.remove(token.name());
        });
    }

    /// Draws with a token as typed if it fits, or else with what it was.
    fn take_token(&mut self, token: Token, cx: &mut Context<'_, Self>) {
        let Some(edit) = self.tokens.iter_mut().find(|edit| edit.token == token) else {
            return;
        };
        let name = token.name();
        let check = |text: &SharedString| {
            if text.trim().is_empty() {
                return Some("Type a value, or remove the token".into());
            }
            let mut alone = ThemeFile::new("", self.file.extends.clone());
            alone
                .tokens
                .insert(name.to_owned(), Modes::Both(typed(text)));
            match alone.build() {
                Ok(_) => None,
                Err(ThemeFileError::Value { reason, .. }) => Some(reason.into()),
                Err(error) => Some(error.to_string().into()),
            }
        };
        let same = edit.dark.trim().is_empty();
        edit.mistakes = [
            check(&edit.light),
            if same { None } else { check(&edit.dark) },
        ];
        if edit.mistakes != [None, None] {
            cx.notify();
            return;
        }
        let light = typed(&edit.light);
        let value = if same {
            Modes::Both(light)
        } else {
            Modes::Each([light, typed(&edit.dark)])
        };
        self.change(cx, |file| {
            file.tokens.insert(name.to_owned(), value);
        });
    }

    // ----- Controls -----

    /// A titled group of controls, with a button that takes its changes
    /// back while there are any.
    fn section(
        title: &'static str,
        reset: Option<(&'static str, fn(&mut Self))>,
        cx: &mut Context<'_, Self>,
    ) -> Div {
        let t = cx.tokens();
        div()
            .flex()
            .flex_col()
            .gap(px(t.space.s3))
            .py(px(t.space.s4))
            .border_t(px(t.size.border_width))
            .border_color(t.color.border.hsla())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .h(px(t.size.element_sm))
                    .child(Heading::new(4, title))
                    .children(reset.map(|(label, reset)| {
                        Button::new(label, label)
                            .variant(ButtonVariant::Ghost)
                            .size(ElementSize::Sm)
                            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                reset(this);
                                this.apply(cx);
                            }))
                    })),
            )
    }

    fn color_controls(&self, cx: &mut Context<'_, Self>) -> Div {
        let t = cx.tokens();
        let dark = cx.theme().mode() == Mode::Dark;
        let color = &self.file.color;
        let changed = *color != Default::default() || self.accent_mistaken;
        let hues = self.strip.windows(2).map(|ends| {
            let [from, to] = [ends[0], ends[1]].map(|accents| accents[usize::from(dark)]);
            div().flex_1().h_full().bg(linear_gradient(
                90.0,
                linear_color_stop(from, 0.0),
                linear_color_stop(to, 1.0),
            ))
        });
        // Without a color of its own, a theme has the base's neutrals, which
        // no choice here gives.
        let generated = *color != Default::default();
        let neutrals = match color.neutral_style.unwrap_or_default() {
            _ if !generated => "",
            NeutralStyle::Warm => "warm",
            NeutralStyle::Cool => "cool",
            NeutralStyle::Neutral => "neutral",
        };
        let contrast = match color.contrast.unwrap_or_default() {
            _ if !generated => "",
            Contrast::Standard => "standard",
            Contrast::High => "high",
        };
        let label = |text: &'static str| Text::new(text).role(TextRole::Label);
        Self::section(
            "Color",
            changed.then_some(("Reset color", |this| {
                this.file.color = Default::default();
                this.fill_accent();
            })),
            cx,
        )
        .child(
            TextInput::new("theme-accent", "Accent")
                .size(ElementSize::Sm)
                .placeholder("#RRGGBB")
                .value(self.accent.clone())
                .start_icon(
                    div()
                        .size(px(14.0))
                        .rounded(px(t.radius.inner))
                        .bg(t.color.accent.hsla()),
                )
                .when(self.accent_mistaken, |this| {
                    this.status(InputStatus::error("Type a hex color, such as #7C3AED"))
                })
                .on_change(cx.listener(|this, text: &SharedString, _, cx| {
                    this.type_accent(text, cx);
                })),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(t.space.s1))
                .child(
                    Slider::new("theme-hue", "Hue")
                        .min(0.0)
                        .max(360.0)
                        .value(self.hue)
                        .format_value(|hue| format!("{hue:.0}°").into())
                        .on_change(cx.listener(|this, hue: &SliderValue, _, cx| {
                            this.set_hue(hue.end(), cx);
                        })),
                )
                .child(
                    div()
                        .flex()
                        .mx(THUMB_INSET)
                        .h(px(t.space.s2))
                        .children(hues),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(t.space.s1))
                .child(label("Neutrals"))
                .child(
                    SegmentedControl::new("theme-neutrals", "Neutrals")
                        .size(ElementSize::Sm)
                        .layout(SegmentedControlLayout::Fill)
                        .value(neutrals)
                        .items([
                            SegmentedControlItem::new("warm", "Warm"),
                            SegmentedControlItem::new("cool", "Cool"),
                            SegmentedControlItem::new("neutral", "Gray"),
                        ])
                        .on_change(cx.listener(|this, style: &SharedString, _, cx| {
                            let style = match style.as_ref() {
                                "warm" => NeutralStyle::Warm,
                                "cool" => NeutralStyle::Cool,
                                _ => NeutralStyle::Neutral,
                            };
                            this.change(cx, |file| file.color.neutral_style = Some(style));
                        })),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(t.space.s1))
                .child(label("Contrast"))
                .child(
                    SegmentedControl::new("theme-contrast", "Contrast")
                        .size(ElementSize::Sm)
                        .layout(SegmentedControlLayout::Fill)
                        .value(contrast)
                        .items([
                            SegmentedControlItem::new("standard", "Standard"),
                            SegmentedControlItem::new("high", "High"),
                        ])
                        .on_change(cx.listener(|this, contrast: &SharedString, _, cx| {
                            let contrast = if contrast == "high" {
                                Contrast::High
                            } else {
                                Contrast::Standard
                            };
                            this.change(cx, |file| file.color.contrast = Some(contrast));
                        })),
                ),
        )
    }

    fn corner_controls(&self, cx: &mut Context<'_, Self>) -> Div {
        let t = cx.tokens();
        let set = self.file.radius;
        // Controls take twice the base.
        let base = set.map_or(4.0, |radius| radius.base);
        let roundness = set.map_or(t.radius.element / (base * 2.0), |radius| radius.multiplier);
        Self::section(
            "Corners",
            set.is_some()
                .then_some(("Reset corners", |this| this.file.radius = None)),
            cx,
        )
        .child(
            Slider::new("theme-roundness", "Roundness")
                .min(0.0)
                .max(3.0)
                .step(0.05)
                .value(roundness)
                .value_display(SliderValueDisplay::Text)
                .format_value(|n| format!("{:.0}%", n * 100.0).into())
                .on_change(cx.listener(move |this, value: &SliderValue, _, cx| {
                    let multiplier = hundredths(value.end());
                    this.change(cx, |file| {
                        file.radius = Some(RadiusScale { base, multiplier });
                    });
                })),
        )
    }

    fn type_controls(&self, cx: &mut Context<'_, Self>) -> Div {
        let t = cx.tokens();
        let typography = &self.file.typography;
        let scale = typography.scale.unwrap_or(TypeScale {
            base: t.text.body.size,
            ratio: 1.2,
        });
        let changed = *typography != Default::default()
            || self.fonts.iter().any(|name| !name.trim().is_empty());
        let mut fonts = Vec::new();
        for font in Font::ALL {
            fonts.push(self.font_control(font, &t, cx));
        }
        Self::section(
            "Type",
            changed.then_some(("Reset type", |this| {
                this.file.typography = Default::default();
                this.fonts = Default::default();
            })),
            cx,
        )
        .child(
            Slider::new("theme-text-size", "Text size")
                .min(11.0)
                .max(20.0)
                .step(0.5)
                .value(scale.base)
                .value_display(SliderValueDisplay::Text)
                .format_value(|px| format!("{px}px").into())
                .on_change(cx.listener(move |this, value: &SliderValue, _, cx| {
                    let base = hundredths(value.end());
                    this.change(cx, |file| {
                        file.typography.scale = Some(TypeScale { base, ..scale });
                    });
                })),
        )
        .child(
            Slider::new("theme-type-ratio", "Steps between sizes")
                .min(1.0)
                .max(1.5)
                .step(0.01)
                .value(scale.ratio)
                .value_display(SliderValueDisplay::Text)
                .format_value(|ratio| format!("×{ratio:.2}").into())
                .on_change(cx.listener(move |this, value: &SliderValue, _, cx| {
                    let ratio = hundredths(value.end());
                    this.change(cx, |file| {
                        file.typography.scale = Some(TypeScale { ratio, ..scale });
                    });
                })),
        )
        .children(fonts)
    }

    fn font_control(&self, font: Font, t: &Tokens, cx: &mut Context<'_, Self>) -> Div {
        let text = &self.fonts[font as usize];
        let taken = match font.role(&self.file) {
            Some(role) => role.family.eq_ignore_ascii_case(text.trim()),
            None => text.trim().is_empty(),
        };
        let found = if taken {
            Vec::new()
        } else {
            matches(self.installed.iter().map(AsRef::as_ref), text, |_| true)
        };
        let missing = !taken && found.is_empty();
        let theme = cx.theme();
        let current = match font {
            Font::Body => theme.body_font(),
            Font::Heading => theme.heading_font(),
            Font::Code => theme.code_font(),
        }
        .family
        .clone();
        let mut names = Vec::new();
        for name in found {
            let name = SharedString::from(name.to_owned());
            names.push(
                Button::new(
                    SharedString::from(format!("theme-font-{}-{name}", font as usize)),
                    name.clone(),
                )
                .variant(ButtonVariant::Ghost)
                .size(ElementSize::Sm)
                .justify_start()
                .w_full()
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.type_font(font, &name, cx);
                })),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap(px(t.space.s1))
            .child(
                TextInput::new(("theme-font", font as usize), font.label())
                    .size(ElementSize::Sm)
                    .placeholder(current)
                    .has_clear(true)
                    .value(text.clone())
                    .when(missing, |this| {
                        this.status(InputStatus::error("No installed font has this name"))
                    })
                    .on_change(cx.listener(move |this, text: &SharedString, _, cx| {
                        this.type_font(font, text, cx);
                    })),
            )
            .children(names)
    }

    fn token_controls(&self, cx: &mut Context<'_, Self>) -> Div {
        let t = cx.tokens();
        let set = |name: &str| self.tokens.iter().any(|edit| edit.token.name() == name);
        // Fonts have their own controls.
        let found = matches(
            Token::ALL
                .iter()
                .filter(|token| !matches!(t.get(**token), TokenValue::Families(_)))
                .map(|token| token.name()),
            &self.token_query,
            |name| !set(name),
        );
        let mut names = Vec::new();
        for name in &found {
            let Some(token) = Token::from_name(name) else {
                continue;
            };
            names.push(
                Button::new(
                    SharedString::from(format!("theme-add-{name}")),
                    name.to_string(),
                )
                .variant(ButtonVariant::Ghost)
                .size(ElementSize::Sm)
                .justify_start()
                .w_full()
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.add_token(token, cx);
                })),
            );
        }
        let mut edits = Vec::new();
        for edit in &self.tokens {
            edits.push(Self::token_control(edit, &t, cx));
        }
        let nothing_found = found.is_empty() && !self.token_query.trim().is_empty();
        Self::section(
            "Single tokens",
            (!self.tokens.is_empty()).then_some(("Reset tokens", |this| {
                this.tokens.clear();
                this.file.tokens.clear();
            })),
            cx,
        )
        .children(edits)
        .child(
            TextInput::new("theme-token", "Add a token")
                .size(ElementSize::Sm)
                .description("Or press a color in the preview")
                .placeholder("Such as card or shadow")
                .start_icon_named("search")
                .has_clear(true)
                .value(self.token_query.clone())
                .when(nothing_found, |this| {
                    this.status(InputStatus::warning("No other token has this in its name"))
                })
                .on_change(cx.listener(|this, text: &SharedString, _, cx| {
                    this.token_query = text.clone();
                    cx.notify();
                })),
        )
        .children(names)
    }

    fn token_control(edit: &TokenEdit, t: &Tokens, cx: &mut Context<'_, Self>) -> Div {
        let token = edit.token;
        let name = token.name();
        let fonts = matches!(t.get(token), TokenValue::Families(_));
        let mut fields = Vec::new();
        for (dark, value) in [(false, &edit.light), (true, &edit.dark)] {
            let mode = if dark { "dark" } else { "light" };
            fields.push(
                TextInput::new(
                    SharedString::from(format!("theme-{mode}-{name}")),
                    format!("{name} in {mode} mode"),
                )
                .label_hidden(true)
                .size(ElementSize::Sm)
                .start_icon(if dark { "☾" } else { "☀" })
                .placeholder(if dark { "As in light mode" } else { "" })
                .read_only(fonts)
                .value(value.clone())
                .when_some(edit.mistakes[usize::from(dark)].clone(), |this, mistake| {
                    this.status(InputStatus::error(mistake))
                })
                .on_change(cx.listener(move |this, text: &SharedString, _, cx| {
                    this.type_token(token, dark, text, cx);
                })),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap(px(t.space.s1))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(Text::new(name).role(TextRole::Code).max_lines(1))
                    .child(
                        IconButton::new(
                            SharedString::from(format!("theme-remove-{name}")),
                            format!("Remove {name}"),
                            "×",
                        )
                        .variant(ButtonVariant::Ghost)
                        .size(ElementSize::Sm)
                        .on_click(cx.listener(
                            move |this, _: &ClickEvent, _, cx| {
                                this.remove_token(token, cx);
                            },
                        )),
                    ),
            )
            .children(fields)
    }

    fn controls(&self, narrow: bool, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let t = cx.tokens();
        div()
            .id("theme-controls")
            .flex_none()
            .map(|this| {
                if narrow {
                    this.w_full().h(relative(0.45))
                } else {
                    this.w(CONTROLS_WIDTH).h_full()
                }
            })
            .overflow_y_scroll()
            .track_scroll(&self.controls_scroll)
            .contain_scroll(&self.controls_scroll)
            .restrict_scroll_to_axis()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .px(px(t.space.s4))
                    .pb(px(t.space.s6))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(t.space.s3))
                            .py(px(t.space.s4))
                            .child(
                                TextInput::new("theme-name", "Name")
                                    .size(ElementSize::Sm)
                                    .value(self.name())
                                    .on_change(cx.listener(|this, name: &SharedString, _, cx| {
                                        this.change(cx, |file| file.name = name.to_string());
                                    })),
                            )
                            .child(
                                Selector::new("theme-base", "Start from")
                                    .size(ElementSize::Sm)
                                    .value(self.file.extends.clone())
                                    .options(themes::ALL.iter().map(|theme| {
                                        SelectorOption::new(&*theme.name, &*theme.name)
                                    }))
                                    .on_change(cx.listener(|this, base: &SharedString, _, cx| {
                                        this.file.extends = base.to_string();
                                        if this.file.color.accent.is_none() {
                                            this.fill_accent();
                                        }
                                        this.apply(cx);
                                    })),
                            ),
                    )
                    .child(self.color_controls(cx))
                    .child(self.corner_controls(cx))
                    .child(self.type_controls(cx))
                    .child(self.token_controls(cx)),
            )
            .show_scrollbar(&self.controls_scroll)
    }

    // ----- Preview -----

    fn swatches(cx: &mut Context<'_, Self>) -> impl IntoElement {
        let t = cx.tokens();
        let swatches: Vec<_> = SWATCHES
            .into_iter()
            .map(|(token, label)| {
                let TokenValue::Color(color) = t.get(token) else {
                    unreachable!("{} is a color", token.name());
                };
                let ring = t.focus.outline_color.hsla();
                let width = px(t.focus.outline_width);
                base::Button::new(SharedString::from(format!("theme-swatch-{}", token.name())))
                    .accessibility_label(format!("Set {}", token.name()))
                    .flex()
                    .flex_col()
                    .items_stretch()
                    .min_w_0()
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.add_token(token, cx);
                    }))
                    .rounded(px(t.radius.element))
                    .focus_visible(move |style| style.border(width).border_color(ring))
                    .child(
                        div()
                            .h(px(56.0))
                            .mb(px(t.space.s1))
                            .rounded(px(t.radius.element))
                            .border(px(t.size.border_width))
                            .border_color(t.color.border.hsla())
                            .bg(color.hsla()),
                    )
                    .child(
                        Text::new(label)
                            .role(TextRole::Supporting)
                            .weight(TextWeight::Medium)
                            .max_lines(1),
                    )
                    .child(
                        Text::new(color.to_hex())
                            .role(TextRole::Supporting)
                            .color(TextColor::Secondary)
                            .max_lines(1),
                    )
            })
            .collect();
        div()
            .grid()
            .grid_cols(6)
            .gap(px(t.space.s3))
            .children(swatches)
    }

    fn type_specimen(t: &Tokens) -> impl IntoElement {
        let line = |name: &'static str, size: f32, sample: AnyElement| {
            div()
                .flex()
                .items_baseline()
                .gap(px(t.space.s4))
                .child(
                    div().flex_none().w(px(120.0)).child(
                        Text::new(format!("{name} {size}"))
                            .role(TextRole::Supporting)
                            .color(TextColor::Secondary)
                            .max_lines(1),
                    ),
                )
                .child(div().flex_1().min_w_0().child(sample))
        };
        let sample = "Pack my box with five dozen jugs";
        let heading = |level| Heading::new(level, sample).max_lines(1).into_any_element();
        let text = |role| Text::new(sample).role(role).max_lines(1).into_any_element();
        div()
            .flex()
            .flex_col()
            .gap(px(t.space.s2))
            .child(line(
                "Display",
                t.text.display_3.size,
                text(TextRole::Display3),
            ))
            .child(line("Heading 1", t.text.heading_1.size, heading(1)))
            .child(line("Heading 3", t.text.heading_3.size, heading(3)))
            .child(line("Body", t.text.body.size, text(TextRole::Body)))
            .child(line(
                "Supporting",
                t.text.supporting.size,
                text(TextRole::Supporting),
            ))
            .child(line("Code", t.text.code.size, text(TextRole::Code)))
    }

    fn corner_specimen(t: &Tokens) -> impl IntoElement {
        let corner = |name: &'static str, radius: f32| {
            div()
                .flex()
                .flex_col()
                .gap(px(t.space.s1))
                .child(
                    div()
                        .size(px(64.0))
                        .border_t(px(2.0))
                        .border_l(px(2.0))
                        .border_color(t.color.accent.hsla())
                        .bg(t.color.accent_muted.hsla())
                        .rounded_tl(px(radius.min(64.0))),
                )
                .child(
                    Text::new(name)
                        .role(TextRole::Supporting)
                        .weight(TextWeight::Medium),
                )
                .child(
                    Text::new(format!("{radius}px"))
                        .role(TextRole::Supporting)
                        .color(TextColor::Secondary),
                )
        };
        div()
            .flex()
            .gap(px(t.space.s6))
            .child(corner("Inner", t.radius.inner))
            .child(corner("Control", t.radius.element))
            .child(corner("Card", t.radius.container))
            .child(corner("Page", t.radius.page))
    }

    fn components(&self, t: &Tokens, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let column = || {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(px(t.space.s4))
        };
        let build = |id: &'static str, label, variant, state: &'static str| {
            ListItem::new(id, label)
                .description(state)
                .start_content(StatusDot::new(
                    SharedString::from(format!("{id}-dot")),
                    variant,
                    state,
                ))
        };
        div()
            .flex()
            .gap(px(t.space.s4))
            .child(
                column()
                    .child(
                        Banner::new("theme-banner", BannerStatus::Info, "Release 2.4 is ready")
                            .description("Publish it when the last build has passed."),
                    )
                    .child(
                        Card::new().child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(t.space.s4))
                                .child(Heading::new(3, "Publish a release"))
                                .child(
                                    TextInput::new("theme-notes", "What changed")
                                        .placeholder("Faster lists, new themes")
                                        .value(self.notes.clone())
                                        .on_change(cx.listener(
                                            |this, text: &SharedString, _, cx| {
                                                this.notes = text.clone();
                                                cx.notify();
                                            },
                                        )),
                                )
                                .child(
                                    Slider::new("theme-rollout", "Send to")
                                        .value(self.rollout)
                                        .value_display(SliderValueDisplay::Text)
                                        .format_value(|n| format!("{n:.0}% of users").into())
                                        .on_change(cx.listener(
                                            |this, value: &SliderValue, _, cx| {
                                                this.rollout = value.end();
                                                cx.notify();
                                            },
                                        )),
                                )
                                .child(
                                    Switch::new("theme-follow", "Tell me when it is out")
                                        .checked(self.follow)
                                        .on_change(cx.listener(|this, on: &bool, _, cx| {
                                            this.follow = *on;
                                            cx.notify();
                                        })),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .gap(px(t.space.s2))
                                        .child(
                                            Button::new("theme-publish", "Publish")
                                                .variant(ButtonVariant::Primary),
                                        )
                                        .child(Button::new("theme-save", "Save draft"))
                                        .child(
                                            Button::new("theme-discard", "Discard")
                                                .variant(ButtonVariant::Ghost),
                                        ),
                                ),
                        ),
                    ),
            )
            .child(
                column()
                    .child(
                        Card::new().child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(t.space.s3))
                                .child(Heading::new(3, "Builds"))
                                .child(ProgressBar::new("theme-progress", "macOS, 64%").value(64.0))
                                .child(
                                    List::new("theme-builds")
                                        .item(build(
                                            "theme-build-linux",
                                            "Linux",
                                            StatusDotVariant::Success,
                                            "Passed in 4 min",
                                        ))
                                        .item(build(
                                            "theme-build-windows",
                                            "Windows",
                                            StatusDotVariant::Error,
                                            "Two tests failed",
                                        ))
                                        .item(build(
                                            "theme-build-android",
                                            "Android",
                                            StatusDotVariant::Neutral,
                                            "Waiting for a machine",
                                        )),
                                ),
                        ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(t.space.s2))
                            .child(Badge::new("Draft"))
                            .child(Badge::new("New").variant(BadgeVariant::Info))
                            .child(Badge::new("Passed").variant(BadgeVariant::Success))
                            .child(Badge::new("Slow").variant(BadgeVariant::Warning))
                            .child(Badge::new("Failed").variant(BadgeVariant::Error)),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(t.space.s1))
                            .child(Text::new(
                                "Text sits on the page like this, with a quieter line below it.",
                            ))
                            .child(
                                Text::new("Last published three weeks ago")
                                    .role(TextRole::Supporting)
                                    .color(TextColor::Secondary),
                            ),
                    ),
            )
    }

    fn preview(&self, t: &Tokens, cx: &mut Context<'_, Self>) -> Div {
        let part = |title: &'static str| {
            div()
                .flex()
                .flex_col()
                .gap(px(t.space.s3))
                .child(Heading::new(4, title))
        };
        div()
            .flex()
            .flex_col()
            .gap(px(t.space.s8))
            .child(self.components(t, cx))
            .child(part("Colors").child(Self::swatches(cx)))
            .child(part("Type").child(Self::type_specimen(t)))
            .child(part("Corners").child(Self::corner_specimen(t)))
    }

    fn export(&self, cx: &mut Context<'_, Self>) -> Div {
        let t = cx.tokens();
        let (title, language, code, note) = if self.view == View::Json {
            (
                "theme.json",
                "json",
                self.file.to_json(),
                "Save it as theme.json and draw with it with Theme::load_file, or \
                 Theme::watch_file to follow each save. The app needs no recompilation.",
            )
        } else {
            let theme = self.file.build().expect("the file only has what fits");
            (
                "theme.rs",
                "rust",
                rust::source(&self.file, &theme),
                "The theme as part of the app, with nothing to read at runtime.",
            )
        };
        div()
            .flex()
            .flex_col()
            .gap(px(t.space.s4))
            .child(Text::new(note).color(TextColor::Secondary))
            .child(
                CodeBlock::new(title, code)
                    .title(title)
                    .language(language)
                    .line_numbers(true)
                    .width(relative(1.0)),
            )
    }
}

impl Render for ThemeEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let t = cx.tokens();
        let narrow = is_narrow(window);
        let edited = self.edited();
        // The app can change the theme too.
        if !edited && cx.theme().astryx().name != self.file.extends {
            self.start_from_active(cx);
        }
        let tab = match self.view {
            View::Preview => "preview",
            View::Json => "json",
            View::Rust => "rust",
        };
        let content = match self.view {
            View::Preview => self.preview(&t, cx),
            View::Json | View::Rust => self.export(cx),
        };
        div()
            .flex()
            .when(narrow, Styled::flex_col)
            .size_full()
            .border_t(px(t.size.border_width))
            .border_color(t.color.border.hsla())
            .child(self.controls(narrow, cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .bg(t.color.background_body.hsla())
                    .map(|this| {
                        let width = px(t.size.border_width);
                        if narrow {
                            this.border_t(width)
                        } else {
                            this.border_l(width)
                        }
                    })
                    .border_color(t.color.border.hsla())
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_between()
                            .px(px(t.space.s6))
                            .py(px(t.space.s2))
                            // Back by a tab's padding, so that the first
                            // label is in line with the content.
                            .child(
                                div().ml(px(-t.space.s3)).child(
                                    TabList::new("theme-view")
                                        .label("View")
                                        .size(ElementSize::Sm)
                                        .value(tab)
                                        .tab(Tab::new("preview", "Preview"))
                                        .tab(Tab::new("json", "JSON"))
                                        .tab(Tab::new("rust", "Rust"))
                                        .on_change(cx.listener(
                                            |this, tab: &SharedString, _, cx| {
                                                this.view = match tab.as_ref() {
                                                    "json" => View::Json,
                                                    "rust" => View::Rust,
                                                    _ => View::Preview,
                                                };
                                                this.main_scroll.set_offset(Point::default());
                                                cx.notify();
                                            },
                                        )),
                                ),
                            )
                            .child(
                                Button::new("theme-reset", "Reset all")
                                    .size(ElementSize::Sm)
                                    .disabled(!edited)
                                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                        this.fill(ThemeFile::new(
                                            this.file.name.clone(),
                                            this.file.extends.clone(),
                                        ));
                                        this.apply(cx);
                                    })),
                            ),
                    )
                    .child(
                        div()
                            .id("theme-main")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .track_scroll(&self.main_scroll)
                            .contain_scroll(&self.main_scroll)
                            .restrict_scroll_to_axis()
                            .child(
                                div()
                                    .px(px(t.space.s6))
                                    .pt(px(t.space.s4))
                                    .pb(px(t.space.s10))
                                    .child(content),
                            )
                            .show_scrollbar(&self.main_scroll),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    // Not `super::*`, whose `test` is GPUI's.
    use super::{Modes, ThemeFile, Token, css, hue_color, hue_of, matches, themes, typed};

    #[test]
    fn every_token_can_be_typed_as_it_is_shown() {
        for theme in themes::ALL {
            let mut file = ThemeFile::new("same", &*theme.name);
            for token in Token::ALL {
                let [light, dark] =
                    [&theme.light, &theme.dark].map(|tokens| typed(&css(token, tokens.get(token))));
                file.tokens
                    .insert(token.name().to_owned(), Modes::Each([light, dark]));
            }
            let made = file.build().unwrap();
            for token in Token::ALL {
                for (made, theme) in [(&made.light, &theme.light), (&made.dark, &theme.dark)] {
                    assert_eq!(made.get(token), theme.get(token), "{}", token.name());
                }
            }
        }
    }

    #[test]
    fn a_search_finds_names_by_their_words() {
        let names = [
            "--color-text-red",
            "--color-background-red",
            "--radius-page",
        ];
        assert_eq!(
            matches(names, "red BACK", |_| true),
            ["--color-background-red"]
        );
        assert_eq!(matches(names, "red", |name| name.contains("text")).len(), 1);
        assert!(matches(names, " ", |_| true).is_empty());
    }

    #[test]
    fn a_hue_survives_its_hex_color() {
        for hue in 0..360 {
            let hue = hue as f32;
            let back = hue_of(hue_color(hue));
            assert!((back - hue).abs() <= 1.0, "{hue} came back as {back}");
        }
    }
}
