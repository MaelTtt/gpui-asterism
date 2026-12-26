//! Astryx's `CodeBlock`: read-only code in syntax colors, with a header,
//! line numbers and a copy button.

use std::{cell::Cell, ops::Range, rc::Rc, sync::Arc};

use asterism_tokens::{Color, Component, TypeStyle};
use gpui::{
    AnyElement, App, Bounds, CursorStyle, ElementId, Font, FontStyle, FontWeight, HighlightStyle,
    InteractiveElement as _, IntoElement, Length, ParentElement as _, Pixels, RenderOnce,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window,
    base::motion::{self, Transition},
    canvas, fill, point,
    prelude::FluentBuilder as _,
    px, size,
};

use crate::mirror::{self, Div, div, is_rtl, left_to_right};
use gpui_kit::base::SelectableText;

use super::{
    AstryxValue as _, ButtonVariant, ElementSize, IconButton, ScrollAxis, ScrollableArea,
    astryx_values,
    code_tokens::{TokenKind, tokenize},
    copied::{Copied, announcement},
    focus::ControlFocus,
    icon::{Glyph, current_color_icon, disclosure_chevron},
    wrapped_text::wrapped_text,
};
use crate::{
    AsterismStyled as _,
    i18n::translate,
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _},
};

/// The least a block shrinks to around short code (`min(100%, 400px)`).
const MIN_WIDTH: f32 = 400.0;
/// The fewest lines a collapsible block collapses (`collapsibleThreshold`).
const COLLAPSIBLE_THRESHOLD: usize = 10;
/// The side of the chevron's box (`styles.collapseChevron`), and of the
/// "xsm" icon in it.
const CHEVRON_BOX: f32 = 14.0;
const CHEVRON: f32 = 12.0;
/// The language of code that has none.
const PLAIN: &str = "plaintext";

/// The text size of a [`CodeBlock`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CodeBlockSize {
    Sm,
    #[default]
    Md,
}

astryx_values!(CodeBlockSize { Sm => "sm", Md => "md" });

/// How a [`CodeBlock`] sits on its surface.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CodeBlockContainer {
    /// A bordered, rounded box with the syntax background.
    #[default]
    Card,
    /// No border, corners or background: part of the card or panel around it.
    Section,
}

astryx_values!(CodeBlockContainer { Card => "card", Section => "section" });

/// Read-only code. It can be selected with the pointer as [`Text`] marked
/// [`selectable`](crate::Text::selectable) can, without its line numbers,
/// and its copy button copies all of it.
///
/// The [`language`](Self::language)s Astryx has a grammar for are drawn in
/// the theme's syntax colors, by their names or usual file extensions: Bash,
/// C, C++, CSS, Dockerfile, Go, GraphQL, Hack, HTML, Java, JavaScript, JSON,
/// Kotlin, Lua, Markdown, Objective-C, PHP, PowerShell, Python, Ruby, Rust,
/// SQL, Swift, Thrift, TOML, TypeScript and YAML. Another one only names the
/// block.
///
/// [`Text`]: crate::Text
#[derive(IntoElement)]
pub struct CodeBlock {
    id: ElementId,
    code: SharedString,
    language: SharedString,
    title: Option<SharedString>,
    language_label: bool,
    line_numbers: bool,
    start_line_number: usize,
    highlight_lines: Vec<usize>,
    copy_button: bool,
    on_copy: Option<Rc<dyn Fn(&SharedString, &mut Window, &mut App)>>,
    end_content: Option<AnyElement>,
    wrapped: bool,
    max_height: Option<Length>,
    collapsible: bool,
    collapsible_threshold: usize,
    size: CodeBlockSize,
    width: Option<Length>,
    min_width: Pixels,
    container: CodeBlockContainer,
}

impl CodeBlock {
    pub fn new(id: impl Into<ElementId>, code: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            code: code.into(),
            language: PLAIN.into(),
            title: None,
            language_label: true,
            line_numbers: false,
            start_line_number: 1,
            highlight_lines: Vec::new(),
            copy_button: true,
            on_copy: None,
            end_content: None,
            wrapped: false,
            max_height: None,
            collapsible: false,
            collapsible_threshold: COLLAPSIBLE_THRESHOLD,
            size: CodeBlockSize::default(),
            width: None,
            min_width: px(MIN_WIDTH),
            container: CodeBlockContainer::default(),
        }
    }

    /// The code's language by Astryx's name, such as `"json"`, which the
    /// header shows.
    #[must_use]
    pub fn language(mut self, language: impl Into<SharedString>) -> Self {
        self.language = language.into();
        self
    }

    /// A file name or label for the header.
    #[must_use]
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    /// Whether the header names the language (it does by default). A block
    /// with neither a title nor a language to name has no header, and its
    /// copy button sits beside the code.
    #[must_use]
    pub fn language_label(mut self, shown: bool) -> Self {
        self.language_label = shown;
        self
    }

    #[must_use]
    pub fn line_numbers(mut self, shown: bool) -> Self {
        self.line_numbers = shown;
        self
    }

    /// The first line's number, for code from the middle of a file; at
    /// least 1.
    #[must_use]
    pub fn start_line_number(mut self, number: usize) -> Self {
        self.start_line_number = number.max(1);
        self
    }

    /// The lines to mark, counted as the line numbers count them.
    #[must_use]
    pub fn highlight_lines(mut self, lines: impl IntoIterator<Item = usize>) -> Self {
        self.highlight_lines = lines.into_iter().collect();
        self
    }

    /// Whether a button copies the code (it does by default).
    #[must_use]
    pub fn copy_button(mut self, shown: bool) -> Self {
        self.copy_button = shown;
        self
    }

    /// Called with the code after the copy button copied it.
    #[must_use]
    pub fn on_copy(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_copy = Some(Rc::new(handler));
        self
    }

    /// Your own controls, just before the copy button.
    #[must_use]
    pub fn end_content(mut self, content: impl IntoElement) -> Self {
        self.end_content = Some(content.into_any_element());
        self
    }

    /// Wrap long lines instead of scrolling them.
    #[must_use]
    pub fn wrapped(mut self, wrapped: bool) -> Self {
        self.wrapped = wrapped;
        self
    }

    /// How tall the code grows before it scrolls, the header aside.
    #[must_use]
    pub fn max_height(mut self, max_height: impl Into<Length>) -> Self {
        self.max_height = Some(max_height.into());
        self
    }

    /// Makes the header a button that hides and shows the code, for code of
    /// [`collapsible_threshold`](Self::collapsible_threshold) lines or more.
    /// A block without a header does not collapse.
    #[must_use]
    pub fn collapsible(mut self, collapsible: bool) -> Self {
        self.collapsible = collapsible;
        self
    }

    /// The fewest lines a [`collapsible`](Self::collapsible) block
    /// collapses; 10 by default.
    #[must_use]
    pub fn collapsible_threshold(mut self, lines: usize) -> Self {
        self.collapsible_threshold = lines;
        self
    }

    /// The least a block without a [`width`](Self::width) shrinks to around
    /// short code, room allowing.
    #[must_use]
    pub(crate) fn min_width(mut self, width: Pixels) -> Self {
        self.min_width = width;
        self
    }

    #[must_use]
    pub fn size(mut self, size: CodeBlockSize) -> Self {
        self.size = size;
        self
    }

    /// The block's width. By default it fits its longest line, up to the
    /// width there is.
    #[must_use]
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = Some(width.into());
        self
    }

    #[must_use]
    pub fn container(mut self, container: CodeBlockContainer) -> Self {
        self.container = container;
        self
    }

    /// The language the header names, unless it is plain text.
    fn named_language(&self) -> Option<SharedString> {
        (self.language_label && self.language != PLAIN).then(|| self.language.clone())
    }

    fn collapses(&self) -> bool {
        let has_header = self.title.is_some() || self.named_language().is_some();
        let lines = shown(&self.code).split('\n').count();
        has_header && self.collapsible && lines >= self.collapsible_threshold
    }
}

/// What a block that collapses keeps across frames.
#[derive(Default)]
struct CollapseState {
    is_collapsed: bool,
    /// The code's height while all of it shows.
    height: Rc<Cell<Option<Pixels>>>,
}

/// A block that collapses, in this frame.
struct Collapse {
    is_collapsed: bool,
    /// How much of the code's height shows, from 0 to 1.
    shown: f32,
    height: Rc<Cell<Option<Pixels>>>,
}

impl Collapse {
    /// `viewport` cut to what shows of it. Hidden, it takes no focus and
    /// assistive technology skips it.
    fn body(&self, viewport: Div) -> Div {
        let whole = self.shown >= 1.0;
        let height = self.height.clone();
        let measure = canvas(
            move |bounds, _, _| {
                if whole {
                    height.set(Some(bounds.size.height));
                }
            },
            |_, (), _, _| {},
        )
        .absolute()
        .inset_0();
        let viewport = viewport.relative().child(measure);
        if whole {
            return viewport;
        }
        div()
            .flex()
            .flex_col()
            .flex_none()
            .overflow_hidden()
            .when_some(self.height.get(), |this, height| {
                this.h(height * self.shown)
            })
            .when(self.shown <= 0.0, |this| this.hidden())
            .child(viewport.flex_none())
    }
}

/// The lines Astryx shows: a last line break ends its line, and does not
/// start another. GPUI draws a tab four columns wide wherever it is; spaces
/// up to the next stop stand in for it.
fn shown(code: &SharedString) -> SharedString {
    let lines = code.strip_suffix('\n').unwrap_or(code);
    if !lines.contains('\t') {
        return if lines.len() == code.len() {
            code.clone()
        } else {
            SharedString::from(lines.to_owned())
        };
    }
    let mut spaced = String::with_capacity(lines.len() * 2);
    let mut column = 0;
    for c in lines.chars() {
        match c {
            '\t' => {
                let width = TAB_SIZE - column % TAB_SIZE;
                spaced.extend(std::iter::repeat_n(' ', width));
                column += width;
            }
            '\n' => {
                spaced.push(c);
                column = 0;
            }
            _ => {
                spaced.push(c);
                column += 1;
            }
        }
    }
    spaced.into()
}

/// The columns between tab stops (Astryx's `tabSize`).
const TAB_SIZE: usize = 2;

/// The tokens of the code last drawn, read again only when it changes.
#[derive(Default)]
struct Highlighted {
    code: SharedString,
    language: SharedString,
    tokens: Rc<[(Range<usize>, TokenKind)]>,
}

impl Highlighted {
    fn tokens(
        &mut self,
        code: &SharedString,
        language: &SharedString,
    ) -> Rc<[(Range<usize>, TokenKind)]> {
        if self.code != *code || self.language != *language {
            self.tokens = tokenize(code, language).into();
            self.code = code.clone();
            self.language = language.clone();
        }
        self.tokens.clone()
    }
}

/// Where the gutter's line numbers end and its divider stands, from the
/// code's left edge, or from its right one in a page that runs right to left:
/// the code itself runs left to right in any page.
#[derive(Clone, Copy)]
struct Gutter {
    rtl: bool,
    numbers_end: f32,
    divider: f32,
    divider_width: f32,
    number_color: Color,
    divider_color: Color,
}

/// What is painted under the code, by line: marked lines, the gutter's
/// numbers and its divider. A wrapped line has one number and one mark.
struct Lines {
    code: SharedString,
    wrapped: bool,
    first: usize,
    marked: Vec<usize>,
    mark: Color,
    gutter: Option<Gutter>,
    /// The code's padding: top, right and left.
    padding: [f32; 3],
}

impl Lines {
    fn paint(&self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
        let style = window.text_style();
        let rem = window.rem_size();
        let font_size = style.font_size.to_pixels(rem);
        let line_height = style.line_height_in_pixels(rem);
        let [top, right, left] = self.padding.map(px);
        let rows = self.wrapped.then(|| {
            let width = bounds.size.width - left - right;
            let run = style.to_run(self.code.len());
            window
                .text_system()
                .shape_text(self.code.clone(), font_size, &[run], Some(width), None)
                .map(|lines| {
                    lines
                        .iter()
                        .map(|line| line.wrap_boundaries().len() + 1)
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default()
        });
        let visible = window.content_mask().bounds;
        let mut y = bounds.top() + top;
        for (i, _) in self.code.split('\n').enumerate() {
            let rows = rows
                .as_ref()
                .and_then(|rows| rows.get(i).copied())
                .unwrap_or(1);
            let height = line_height * rows as f32;
            let (line_top, number) = (y, self.first + i);
            y += height;
            if y < visible.top() {
                continue;
            }
            if line_top > visible.bottom() {
                break;
            }
            if self.marked.contains(&number) {
                window.paint_quad(fill(
                    Bounds::new(
                        point(bounds.left(), line_top),
                        size(bounds.size.width, height),
                    ),
                    self.mark.hsla(),
                ));
            }
            if let Some(gutter) = &self.gutter {
                let text = SharedString::from(number.to_string());
                let mut run = style.to_run(text.len());
                run.color = gutter.number_color.hsla();
                let line = window
                    .text_system()
                    .shape_line(text, font_size, &[run], None);
                let x = if gutter.rtl {
                    bounds.right() - px(gutter.numbers_end)
                } else {
                    bounds.left() + px(gutter.numbers_end) - line.width()
                };
                let _ = line.paint(
                    point(x, line_top),
                    line_height,
                    gpui::TextAlign::Left,
                    None,
                    window,
                    cx,
                );
            }
        }
        if let Some(gutter) = &self.gutter {
            let x = if gutter.rtl {
                bounds.right() - px(gutter.divider + gutter.divider_width)
            } else {
                bounds.left() + px(gutter.divider)
            };
            window.paint_quad(fill(
                Bounds::new(
                    point(x, bounds.top()),
                    size(px(gutter.divider_width), bounds.size.height),
                ),
                gutter.divider_color.hsla(),
            ));
        }
    }
}

impl RenderOnce for CodeBlock {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let base = cx.tokens();
        let scoped = scoped_tokens(
            &base,
            Component::CodeBlock,
            &[
                ("size", self.size.astryx_name()),
                ("language", &self.language),
                ("container", self.container.astryx_name()),
            ],
            cx,
        );
        let t = scoped.clone().unwrap_or(base);
        let child = |name: &'static str| {
            ElementId::NamedChild(Arc::new(self.id.clone()), SharedString::from(name))
        };
        let language = self.named_language();
        let has_header = self.title.is_some() || language.is_some();
        let collapses = self.collapses();
        let collapse_state =
            window.use_keyed_state(child("collapse"), cx, |_, _| CollapseState::default());
        let collapse = collapse_state.update(cx, |state, _| {
            // Code that grows back to the threshold starts open.
            state.is_collapsed &= collapses;
            (state.is_collapsed, state.height.clone())
        });
        let collapse = collapses.then(|| {
            let (is_collapsed, height) = collapse;
            let (duration, ease) = (t.motion.duration.medium, t.motion.ease.standard);
            let shown = motion::transition(
                child("shown"),
                if is_collapsed { 0.0 } else { 1.0 },
                Transition::new(duration).ease(move |p| ease.ease(p)),
                window,
                cx,
            );
            Collapse {
                is_collapsed,
                shown,
                height,
            }
        });
        let border = t.size.border_width;
        let code_font = cx.theme().code_font().clone();
        let weight = t.font.weight.normal;
        // Each line takes the code's line height at the size's font size.
        let type_style = TypeStyle {
            size: match self.size {
                CodeBlockSize::Sm => t.text.supporting.size,
                CodeBlockSize::Md => t.text.code.size,
            },
            weight,
            leading: t.text.code.leading,
        };

        let code = shown(&self.code);
        let highlighted =
            window.use_keyed_state(child("tokens"), cx, |_, _| Highlighted::default());
        let tokens = highlighted.update(cx, |state, _| state.tokens(&code, &self.language));
        let colors = tokens
            .iter()
            .map(|(range, kind)| (range.clone(), HighlightStyle::color(kind.color(&t).hsla())))
            .collect::<Vec<_>>();

        let last_number = self.start_line_number + code.matches('\n').count();
        let gutter = self.line_numbers.then(|| {
            let font = Font {
                family: code_font.family.clone(),
                features: Default::default(),
                fallbacks: Some(code_font.fallbacks.clone()),
                weight: FontWeight(weight),
                style: FontStyle::Normal,
            };
            let text_system = window.text_system();
            let digit = text_system
                .ch_advance(text_system.resolve_font(&font), px(type_style.size))
                .map_or(type_style.size * 0.6, f32::from);
            let digits = last_number.to_string().len() as f32;
            let numbers_end = t.space.s4 + digits * digit;
            Gutter {
                rtl: is_rtl(),
                numbers_end,
                divider: numbers_end + t.space.s3,
                divider_width: border,
                number_color: t.color.syntax_punctuation,
                divider_color: t.color.border,
            }
        });
        let beside_gutter = gutter.map_or(t.space.s4, |gutter| {
            gutter.divider + gutter.divider_width + t.space.s4
        });
        let [right, left] = if is_rtl() {
            [beside_gutter, t.space.s4]
        } else {
            [t.space.s4, beside_gutter]
        };
        // Under a header without a divider, the code moves up into its space.
        let top = if has_header && gutter.is_none() {
            t.space.s3 - t.space.s2
        } else {
            t.space.s3
        };
        let lines = (gutter.is_some() || !self.highlight_lines.is_empty()).then(|| Lines {
            code: code.clone(),
            wrapped: self.wrapped,
            first: self.start_line_number,
            marked: self.highlight_lines,
            mark: t.color.accent_muted,
            gutter,
            padding: [top, right, left],
        });
        let content = || {
            div()
                .relative()
                .flex_1()
                .pt(px(top))
                .pb(px(t.space.s3))
                .pr(px(right))
                .pl(px(left))
                .font_stack(&code_font)
                .type_style(&type_style)
                .text_color(t.color.syntax_variable.hsla())
                .cursor_text()
                .children(lines.map(|lines| {
                    canvas(
                        |_, _, _| {},
                        move |bounds, (), window, cx| lines.paint(bounds, window, cx),
                    )
                    .absolute()
                    .inset_0()
                }))
                .child(
                    SelectableText::new("code", code)
                        .highlights(colors)
                        .in_paint_order(),
                )
        };

        let label = language
            .clone()
            .unwrap_or_else(|| translate(cx, "@astryx.codeBlock.code", &[]));
        let corner = match self.container {
            CodeBlockContainer::Card => (t.radius.element - border).max(0.0),
            CodeBlockContainer::Section => 0.0,
        };
        let viewport = div()
            .flex()
            .flex_col()
            .flex_auto()
            .min_w_0()
            .min_h_0()
            // Code scrolls and wraps left to right in every page.
            .child(left_to_right(|| {
                ScrollableArea::new(child("viewport"), label)
                    .axis(if self.wrapped {
                        ScrollAxis::Block
                    } else {
                        ScrollAxis::Both
                    })
                    .ring_inside([if has_header { 0.0 } else { corner }, corner])
                    .when_some(self.max_height, ScrollableArea::max_height)
                    .child(content())
            }));
        let viewport = match &collapse {
            Some(collapse) => collapse.body(viewport),
            None => viewport,
        };

        let copy = self.copy_button.then(|| {
            let id = child("copy");
            let state = Copied::of(&id, window, cx);
            let copied = state.read(cx).shown();
            let copied_label = translate(cx, "@astryx.codeBlock.copied", &[]);
            let copy_label = translate(cx, "@astryx.codeBlock.copyCode", &[]);
            let glyph = if copied { Glyph::Check } else { Glyph::Copy };
            // A small button's icon is "sm", 1rem.
            let rem = f32::from(window.rem_size());
            let (code, on_copy) = (self.code, self.on_copy);
            div()
                .relative()
                .child(
                    IconButton::new(
                        id.clone(),
                        if copied {
                            copied_label.clone()
                        } else {
                            copy_label.clone()
                        },
                        current_color_icon(glyph.of(cx.theme().astryx().icons), rem, 0.0),
                    )
                    .variant(ButtonVariant::Ghost)
                    .text_primary(t.color.syntax_comment)
                    .size(ElementSize::Sm)
                    // The check confirms the copy; the hint stays.
                    .tooltip(copy_label)
                    .on_click(move |_, window, cx| {
                        Copied::copy(&state, &code, cx);
                        if let Some(on_copy) = &on_copy {
                            on_copy(&code, window, cx);
                        }
                    }),
                )
                .when(copied, |this| this.child(announcement(id, copied_label)))
        });
        let controls = (copy.is_some() || self.end_content.is_some()).then(|| {
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(t.space.s1))
                .children(self.end_content)
                .children(copy)
        });

        let frame = match self.container {
            CodeBlockContainer::Card => border,
            CodeBlockContainer::Section => 0.0,
        };
        let block = div()
            .id(self.id.clone())
            .flex()
            .flex_col()
            .overflow_hidden()
            .when(self.container == CodeBlockContainer::Card, |this| {
                this.rounded(px(t.radius.element))
                    .border(px(border))
                    .border_color(t.color.border.hsla())
                    .bg(t.color.syntax_background.hsla())
            })
            .map(|this| {
                if has_header {
                    let title: SharedString = match (self.title, language) {
                        (Some(title), Some(language)) => format!("{title} — {language}").into(),
                        (title, language) => title.or(language).unwrap_or_default(),
                    };
                    let name = if title.trim().is_empty() {
                        translate(cx, "@astryx.codeBlock.code", &[])
                    } else {
                        title.clone()
                    };
                    let is_closed = collapse
                        .as_ref()
                        .is_some_and(|collapse| collapse.shown <= 0.0);
                    let title = div()
                        .flex_1()
                        .min_w_0()
                        .font_stack(&code_font)
                        .type_style(&t.text.supporting)
                        .font_weight(FontWeight(t.font.weight.medium))
                        .text_color(t.color.syntax_comment.hsla())
                        .child(wrapped_text(title));
                    let title = match &collapse {
                        None => title.into_any_element(),
                        Some(collapse) => {
                            let is_collapsed = collapse.is_collapsed;
                            let id = child("header");
                            let focus = ControlFocus::new(&id, false, window, cx);
                            let (duration, ease) = (t.motion.duration.fast, t.motion.ease.standard);
                            let turn = motion::transition(
                                child("chevron"),
                                if is_collapsed { 0.0 } else { 90.0 },
                                Transition::new(duration).ease(move |p| ease.ease(p)),
                                window,
                                cx,
                            );
                            let icons = cx.theme().astryx().icons;
                            mirror::Button::new(id)
                                .track_focus(&focus.handle)
                                .relative()
                                .flex()
                                .flex_1()
                                .items_center()
                                .min_w_0()
                                .cursor(CursorStyle::PointingHand)
                                .aria_expanded(!is_collapsed)
                                .accessibility_label(name)
                                .on_click(move |_, _, cx| {
                                    collapse_state.update(cx, |state, cx| {
                                        state.is_collapsed = !is_collapsed;
                                        cx.notify();
                                    });
                                })
                                .child(
                                    div()
                                        .flex()
                                        .flex_none()
                                        .items_center()
                                        .justify_center()
                                        .size(px(CHEVRON_BOX))
                                        .mr(px(t.space.s1))
                                        .text_color(t.color.syntax_comment.hsla())
                                        .child(disclosure_chevron(icons, CHEVRON, turn)),
                                )
                                .child(title)
                                .children(focus.ring(&t, t.focus.outline_color, 0.0, 0.0))
                                .into_any_element()
                        }
                    };
                    let header = div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_between()
                        .px(px(t.space.s4))
                        .py(px(t.space.s2))
                        // The header has the block's background again, which
                        // shows where a theme's is translucent.
                        .when(self.container == CodeBlockContainer::Card, |this| {
                            this.rounded_t(px(corner))
                                .when(is_closed, |this| this.rounded_b(px(corner)))
                                .bg(t.color.syntax_background.hsla())
                        })
                        .when(self.line_numbers, |this| {
                            this.border_b(px(border))
                                .border_color(t.color.border.hsla())
                        })
                        .child(title)
                        .children(controls);
                    this.child(header).child(viewport)
                } else {
                    // The controls keep to the first line, beside the code.
                    let first_line = 2.0 * t.space.s3 + type_style.line_height();
                    this.child(
                        div()
                            .flex()
                            .min_h_0()
                            .child(viewport)
                            .children(controls.map(|controls| {
                                controls.self_start().h(px(first_line)).mx(px(t.space.s2))
                            })),
                    )
                }
            });
        let block = match self.width {
            Some(width) => block.w(width).into_any_element(),
            None => div()
                .flex()
                .min_w_0()
                .max_w_full()
                .child(
                    block
                        .flex_initial()
                        .min_w_0()
                        // Asks for the least width without refusing to shrink.
                        .child(div().w(self.min_width - px(2.0 * frame)).h_0()),
                )
                .into_any_element(),
        };
        scope(scoped, block)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder() {
        let block = CodeBlock::new("config", "{}")
            .language("json")
            .title("theme.json")
            .line_numbers(true)
            .start_line_number(0)
            .highlight_lines([2, 3])
            .wrapped(true)
            .size(CodeBlockSize::Sm)
            .container(CodeBlockContainer::Section);
        assert_eq!(block.named_language().as_deref(), Some("json"));
        assert_eq!(block.title.as_deref(), Some("theme.json"));
        assert_eq!(block.start_line_number, 1, "line numbers start at 1");
        assert_eq!(block.highlight_lines, [2, 3]);
        assert!(block.line_numbers && block.wrapped && block.copy_button);
        assert_eq!(block.size, CodeBlockSize::Sm);
        assert_eq!(block.container, CodeBlockContainer::Section);
        assert_eq!(block.language_label(false).named_language(), None);
        assert_eq!(CodeBlock::new("plain", "a").named_language(), None);
    }

    #[test]
    fn long_code_under_a_header_collapses() {
        let block = |lines: usize| {
            CodeBlock::new("code", "a\n".repeat(lines))
                .language("rust")
                .collapsible(true)
        };
        assert!(!block(9).collapses());
        assert!(block(10).collapses(), "ten lines by default");
        assert!(block(2).collapsible_threshold(2).collapses());
        assert!(!block(10).collapsible(false).collapses());
        assert!(
            !block(10).language_label(false).collapses(),
            "nothing would open it again"
        );
    }

    #[test]
    fn one_last_line_break_shows_no_line() {
        assert_eq!(shown(&"a\n\n".into()), "a\n");
        assert_eq!(shown(&"a".into()), "a");
    }

    #[test]
    fn a_tab_reaches_the_next_stop() {
        assert_eq!(shown(&"\ta\tb\n\t\tcd\te".into()), "  a b\n    cd  e");
    }
}
