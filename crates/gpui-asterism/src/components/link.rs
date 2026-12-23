//! Astryx's `Link`: text that navigates or runs an action.

use std::{cell::RefCell, rc::Rc};

use asterism_tokens::{Color, Component, Property};
use gpui::{
    App, Bounds, ClickEvent, CursorStyle, ElementId, Hitbox, HitboxBehavior, Hsla,
    InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Point, RenderOnce, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window, WrappedLine, base, canvas,
    point, prelude::FluentBuilder as _, px,
};

use super::{
    AstryxValue as _, Text, TextColor, TextRole, TextSize, TextWeight, Tooltip,
    focus::ControlFocus,
    icon::{Glyph, current_color_icon},
    tooltip::{chrome_ascent_descent, chrome_baseline, content_area},
};
use crate::{
    AsterismStyled as _,
    i18n::translate,
    theme::{ActiveTheme as _, ColorExt as _},
};

type OnClick = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// How much of the hover tint a link's color takes on hover (Astryx's
/// `linkColorStyles`: `color-mix(in srgb, <color>, --color-tint-hover 15%)`).
const HOVER_TINT: f32 = 0.15;
/// A disabled link's opacity (`styles.disabled` in Astryx's `Link.tsx`).
const DISABLED_OPACITY: f32 = 0.5;

/// A run of text that opens a URL or runs an action, as Astryx's `Link`: the
/// accent text color by default, underlined on hover (or always, with
/// [`underline`](Self::underline)), with a pressed overlay and the focus
/// outline.
///
/// With an [`href`](Self::href) it is a link that opens the URL when
/// clicked; without one it is a button styled as a link, for an
/// [`on_click`](Self::on_click) action. An [`external`](Self::external) link
/// shows the external-link icon and tells assistive technology it opens in
/// a new tab.
#[derive(IntoElement)]
pub struct Link {
    id: ElementId,
    content: SharedString,
    label: Option<SharedString>,
    href: Option<SharedString>,
    on_click: Option<OnClick>,
    underline: bool,
    disabled: bool,
    external: bool,
    new_tab_label: Option<SharedString>,
    tooltip: Option<SharedString>,
    standalone: bool,
    role: TextRole,
    weight: Option<TextWeight>,
    size: Option<TextSize>,
    max_lines: usize,
    color: TextColor,
    /// A plain inline anchor, as Astryx draws a timestamp's: no pressed
    /// overlay, and the outline around the text's content area as Chrome
    /// draws an inline element's.
    inline: bool,
}

impl Link {
    /// A link showing `content`, which also names it.
    pub fn new(id: impl Into<ElementId>, content: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            content: content.into(),
            label: None,
            href: None,
            on_click: None,
            underline: false,
            disabled: false,
            external: false,
            new_tab_label: None,
            tooltip: None,
            standalone: false,
            role: TextRole::Body,
            weight: None,
            size: None,
            max_lines: 0,
            color: TextColor::Accent,
            inline: false,
        }
    }

    /// Its accessible name, when the text shown does not describe it.
    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into()).filter(|l| !l.is_empty());
        self
    }

    /// The URL it opens when clicked.
    #[must_use]
    pub fn href(mut self, href: impl Into<SharedString>) -> Self {
        self.href = Some(href.into());
        self
    }

    /// Runs on click, before an [`href`](Self::href) opens.
    #[must_use]
    pub fn on_click(
        mut self,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(on_click));
        self
    }

    /// Underlined at rest too, not only on hover.
    #[must_use]
    pub fn underline(mut self, underline: bool) -> Self {
        self.underline = underline;
        self
    }

    /// Faded, and neither opens its URL nor runs its action.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Opens in a new tab: it shows the external-link icon and adds the
    /// [`new_tab_label`](Self::new_tab_label) to its accessible name.
    #[must_use]
    pub fn external(mut self, external: bool) -> Self {
        self.external = external;
        self
    }

    /// What assistive technology hears after an external link's name;
    /// "(opens in new tab)" in the current locale by default.
    #[must_use]
    pub fn new_tab_label(mut self, label: impl Into<SharedString>) -> Self {
        self.new_tab_label = Some(label.into());
        self
    }

    /// Shown in a tooltip above it on hover and keyboard focus.
    #[must_use]
    pub fn tooltip(mut self, tooltip: impl Into<SharedString>) -> Self {
        self.tooltip = Some(tooltip.into()).filter(|t| !t.is_empty());
        self
    }

    /// Stands on its own rather than inside a run of text: it sets the body
    /// size and line height, which an [`Inherit`](TextRole::Inherit) role
    /// then takes.
    #[must_use]
    pub fn standalone(mut self, standalone: bool) -> Self {
        self.standalone = standalone;
        self
    }

    /// The text's type style: body by default.
    #[must_use]
    pub fn role(mut self, role: TextRole) -> Self {
        self.role = role;
        self
    }

    /// Overrides the type style's weight.
    #[must_use]
    pub fn weight(mut self, weight: TextWeight) -> Self {
        self.weight = Some(weight);
        self
    }

    /// A font size from Astryx's scale over the type style's.
    #[must_use]
    pub fn size(mut self, size: TextSize) -> Self {
        self.size = Some(size);
        self
    }

    /// Show at most this many lines of text, as [`Text::max_lines`].
    #[must_use]
    pub fn max_lines(mut self, lines: usize) -> Self {
        self.max_lines = lines;
        self
    }

    /// The text color: accent by default.
    #[must_use]
    pub fn color(mut self, color: TextColor) -> Self {
        self.color = color;
        self
    }
}

impl Link {
    /// Draws it as a plain inline anchor (a timestamp's): no pressed
    /// overlay, and the focus outline around the text's content area, the
    /// font's rounded ascent and descent, rather than its line box.
    #[must_use]
    pub(crate) fn inline(mut self, inline: bool) -> Self {
        self.inline = inline;
        self
    }
}

impl RenderOnce for Link {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = ControlFocus::new(&self.id, self.disabled, window, cx);
        let theme = cx.theme();
        let t = cx.tokens();
        let c = &t.color;
        let base_color: Option<Color> = match self.color {
            TextColor::Primary => Some(c.text_primary),
            TextColor::Secondary | TextColor::Placeholder => Some(c.text_secondary),
            TextColor::Disabled => Some(c.text_disabled),
            TextColor::Accent => Some(c.text_accent),
            TextColor::Inherit => None,
        };
        let props = [("color", self.color.astryx_name())];
        let themed = t.component(Component::Link, &props);
        let color = base_color.map(|base| themed.color(Property::Color, base).unwrap_or(base));
        // Only the primary, secondary and accent colors take the hover tint.
        let hover = match self.color {
            TextColor::Primary | TextColor::Secondary | TextColor::Accent => {
                color.map(|color| color.mix(c.tint_hover, HOVER_TINT))
            }
            _ => None,
        };
        let pressed = c.overlay_pressed.hsla();
        let enabled = !self.disabled;
        let rem = f32::from(window.rem_size());
        let external_icon = self.external && self.href.is_some();
        let name = self.label.clone().unwrap_or_else(|| self.content.clone());
        let name: SharedString = if external_icon {
            let new_tab = self
                .new_tab_label
                .clone()
                .unwrap_or_else(|| translate(cx, "@astryx.link.newTab", &[]));
            format!("{name} {new_tab}").into()
        } else {
            name
        };
        let href = self.href.clone();
        let on_click = self.on_click.clone();
        let underline = self.underline;
        // The link's own box, which the label's underline reads its hover
        // from (Astryx underlines the whole link on hover).
        let hitbox: Rc<RefCell<Option<Hitbox>>> = Rc::default();
        let content = self.content.clone();
        let wrap = self.max_lines != 1;
        let label_hitbox = hitbox.clone();
        let inline_ring = (self.inline && focus.visible).then(|| {
            (
                t.focus.outline_color.hsla(),
                t.focus.outline_width,
                t.focus.outline_offset + t.focus.outline_width,
            )
        });
        let label = Text::new(self.content)
            .role(self.role)
            .color(TextColor::Inherit)
            .when_some(self.weight, Text::weight)
            .when_some(self.size, Text::size)
            .max_lines(self.max_lines)
            .min_w_0()
            .overlay(
                canvas(
                    |_, _, _| {},
                    move |bounds, (), window, _| {
                        let hovered = enabled
                            && label_hitbox
                                .borrow()
                                .as_ref()
                                .is_some_and(|hitbox| hitbox.is_hovered(window));
                        if underline || hovered {
                            paint_chrome_decoration(
                                &content,
                                bounds,
                                Decoration::Underline,
                                wrap,
                                window,
                            );
                        }
                        if let Some((color, width, outset)) = inline_ring {
                            window.paint_quad(gpui::quad(
                                content_area(bounds, window).dilate(px(outset)),
                                px(0.0),
                                gpui::transparent_black(),
                                px(width),
                                color,
                                gpui::BorderStyle::Solid,
                            ));
                        }
                    },
                )
                .absolute()
                .inset_0()
                .into_any_element(),
            );
        // Disabled fades the color itself rather than the group, so the
        // underline, which GPUI draws with its alpha applied twice, can be
        // given the faded alpha too.
        let fade = |color: Color| {
            let mut color = color.hsla();
            if self.disabled {
                color.a *= DISABLED_OPACITY;
            }
            color
        };
        let link = base::Button::new(self.id.clone())
            .track_focus(&focus.handle)
            .disabled(self.disabled)
            .relative()
            .flex()
            .items_center()
            .max_w_full()
            .gap(px(t.space.s0_5))
            .when(self.standalone, |this| {
                this.font_stack(theme.body_font()).type_style(&t.text.body)
            })
            .when_some(color, |this, color| this.text_color(fade(color)))
            .when(self.disabled && color.is_none(), |this| {
                this.opacity(DISABLED_OPACITY)
            })
            .when(enabled, |this| {
                this.cursor(CursorStyle::PointingHand)
                    .when_some(hover, |this, hover| {
                        this.hover(move |s| s.text_color(hover.hsla()))
                    })
                    .when(!self.inline, |this| this.active(move |s| s.bg(pressed)))
                    .on_click(move |event, window, cx| {
                        if let Some(on_click) = &on_click {
                            on_click(event, window, cx);
                        }
                        if let Some(href) = &href {
                            cx.open_url(href);
                        }
                    })
            })
            .when(self.href.is_some(), |this| this.role(Role::Link))
            .accessibility_label(name)
            .when_some(self.tooltip.clone(), |this, tooltip| {
                this.aria_description(tooltip)
            })
            .child(label)
            .when(external_icon, |this| {
                // Icon size `xsm`, 0.75rem, in the link's color.
                this.child(current_color_icon(
                    Glyph::ExternalLink.of(theme.astryx().icons),
                    0.75 * rem,
                    0.0,
                ))
            })
            .child(
                canvas(
                    move |bounds, window, _| {
                        *hitbox.borrow_mut() =
                            Some(window.insert_hitbox(bounds, HitboxBehavior::Normal));
                    },
                    |_, (), _, _| {},
                )
                .absolute()
                .inset_0(),
            )
            .when(!self.inline, |this| {
                this.children(focus.ring(&t, t.focus.outline_color, 0.0, 0.0))
            });
        match self.tooltip {
            Some(tooltip) => Tooltip::new((self.id, "tooltip"), link)
                .content(tooltip)
                .into_any_element(),
            None => link.into_any_element(),
        }
    }
}

/// A solid line [`paint_chrome_decoration`] draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Decoration {
    Underline,
    LineThrough,
}

/// Paints `text`'s solid underline or line-through in the current text
/// style as Chrome does on Linux: `text-decoration-thickness: auto` is a
/// tenth of the font size, `text-underline-offset: auto` puts an underline
/// that thickness's half (at least a pixel) below the baseline
/// (`ComputeUnderlineOffsetAuto` in Blink's text_decoration_offset.cc), a
/// line-through is centered two thirds of the font's rounded ascent below
/// the text's top (`SetLineThroughLineData` in text_decoration_info.cc), and
/// the rect is snapped to whole pixels with its thickness rounded down
/// (`SnapYAxis` in decoration_line_painter.cc). Each wrapped line gets its
/// own, without the spaces it ends with; with `wrap` off the text is one
/// line, which `bounds` clips.
pub(crate) fn paint_chrome_decoration(
    text: &SharedString,
    bounds: Bounds<Pixels>,
    decoration: Decoration,
    wrap: bool,
    window: &mut Window,
) {
    let style = window.text_style();
    let rem = window.rem_size();
    let font_size = style.font_size.to_pixels(rem);
    // Unrounded, as Chrome lays the lines out; GPUI's
    // `line_height_in_pixels` rounds to a whole pixel.
    let line_height = f32::from(style.line_height.to_pixels(style.font_size, rem));
    let text_system = window.text_system().clone();
    let font_id = text_system.resolve_font(&style.font());
    let ascent = f32::from(text_system.ascent(font_id, font_size));
    let descent = f32::from(text_system.descent(font_id, font_size)).abs();
    let baseline = chrome_baseline(line_height, ascent, descent);
    let Ok(lines) = text_system.shape_text(
        text.clone(),
        font_size,
        &[style.to_run(text.len())],
        wrap.then_some(bounds.size.width),
        None,
    ) else {
        return;
    };
    let mut row = 0.0;
    for line in &lines {
        for width in line_widths(line) {
            decoration.paint(
                point(
                    bounds.left(),
                    px(f32::from(bounds.top()) + row * line_height + baseline),
                ),
                width.min(f32::from(bounds.size.width)),
                f32::from(font_size),
                chrome_ascent_descent(ascent, descent).0,
                style.color,
                window,
            );
            row += 1.0;
        }
    }
}

impl Decoration {
    /// Paints the line `width` pixels along the baseline from `origin`, for
    /// a font `font_size` tall with this rounded `ascent`, as
    /// [`paint_chrome_decoration`] describes.
    pub(crate) fn paint(
        self,
        origin: Point<Pixels>,
        width: f32,
        font_size: f32,
        ascent: f32,
        color: Hsla,
        window: &mut Window,
    ) {
        if width <= 0.0 {
            return;
        }
        let thickness = (font_size / 10.0).max(1.0);
        let offset = match self {
            Self::Underline => (thickness / 2.0).ceil().max(1.0),
            Self::LineThrough => -ascent / 3.0 - thickness / 2.0,
        };
        let top = (f32::from(origin.y) + offset + 0.5).floor();
        // gpui_renderer_wgpu's shader applies a straight underline's alpha
        // twice (`fs_underline`), so it gets the square root.
        let color = Hsla {
            a: color.a.sqrt(),
            ..color
        };
        window.paint_underline(
            point(origin.x, px(top)),
            px(width),
            &gpui::UnderlineStyle {
                thickness: px(thickness.floor()),
                color: Some(color),
                wavy: false,
            },
        );
    }
}

/// The width of each line `line` wraps into, up to its last glyph that is
/// not a space.
fn line_widths(line: &WrappedLine) -> Vec<f32> {
    let layout = &line.unwrapped_layout;
    let glyphs: Vec<(f32, usize)> = layout
        .runs
        .iter()
        .flat_map(|run| run.glyphs.iter())
        .map(|glyph| (f32::from(glyph.position.x), glyph.index))
        .collect();
    let mut starts = vec![0];
    for boundary in line.wrap_boundaries() {
        let before: usize = layout.runs[..boundary.run_ix]
            .iter()
            .map(|run| run.glyphs.len())
            .sum();
        starts.push(before + boundary.glyph_ix);
    }
    let width = f32::from(layout.width);
    let text = line.text.as_ref();
    starts
        .iter()
        .enumerate()
        .map(|(i, &start)| {
            let end = starts.get(i + 1).copied().unwrap_or(glyphs.len());
            let ink = (start..end).rev().find(|&g| {
                !text
                    .get(glyphs[g].1..)
                    .is_some_and(|rest| rest.starts_with(char::is_whitespace))
            });
            let Some(last) = ink else {
                return 0.0;
            };
            let right = glyphs.get(last + 1).map_or(width, |&(x, _)| x);
            let left = glyphs.get(start).map_or(0.0, |&(x, _)| x);
            right - left
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder_sets_each_option() {
        let link = Link::new("docs", "Documentation")
            .label("Read the docs")
            .href("https://example.com")
            .on_click(|_, _, _| {})
            .underline(true)
            .disabled(true)
            .external(true)
            .new_tab_label("(new tab)")
            .tooltip("Opens the docs")
            .standalone(true)
            .role(TextRole::Large)
            .weight(TextWeight::Bold)
            .size(TextSize::Lg)
            .max_lines(1)
            .color(TextColor::Secondary);
        assert_eq!(link.content.as_ref(), "Documentation");
        assert_eq!(link.label.as_deref(), Some("Read the docs"));
        assert_eq!(link.href.as_deref(), Some("https://example.com"));
        assert!(link.on_click.is_some());
        assert!(link.underline && link.disabled && link.external && link.standalone);
        assert_eq!(link.new_tab_label.as_deref(), Some("(new tab)"));
        assert_eq!(link.tooltip.as_deref(), Some("Opens the docs"));
        assert_eq!(link.role, TextRole::Large);
        assert_eq!(link.weight, Some(TextWeight::Bold));
        assert_eq!(link.size, Some(TextSize::Lg));
        assert_eq!(link.max_lines, 1);
        assert_eq!(link.color, TextColor::Secondary);
        assert_eq!(Link::new("l", "x").color, TextColor::Accent);
    }
}
