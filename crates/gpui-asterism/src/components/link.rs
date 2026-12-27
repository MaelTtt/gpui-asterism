//! Astryx's `Link`: text that navigates or runs an action.

use std::{cell::RefCell, rc::Rc};

use asterism_tokens::{Color, Component, Property};
use gpui::{
    App, ClickEvent, CursorStyle, ElementId, Hitbox, HitboxBehavior, InteractiveElement as _,
    IntoElement, ParentElement as _, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, canvas, prelude::FluentBuilder as _, px,
};

use crate::{
    aria::{Aria as _, ControlStates},
    mirror,
};

use super::{
    AstryxValue as _, Text, TextColor, TextRole, TextSize, TextWeight, Tooltip,
    focus::ControlFocus,
    href::{MiddleClick as _, open_href},
    icon::{Glyph, current_color_icon},
    pointer_through::pointer_through,
    selection::link_menu,
    tooltip::content_area,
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
///
/// ```no_run
/// # use gpui_asterism::*;
/// Link::new("docs", "Read the docs").href("https://gpui.rs").external(true);
/// Link::new("resend", "Send it again").on_click(|_, _, _| println!("sent"));
/// ```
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
    min_height: Option<f32>,
    states: ControlStates,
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
            min_height: None,
            states: ControlStates::default(),
        }
    }

    /// Announces `states` and looks the same.
    #[must_use]
    pub(super) fn announces(mut self, states: ControlStates) -> Self {
        self.states = states;
        self
    }

    /// The least height it takes a press over, its text centered in it.
    #[must_use]
    pub(super) fn min_height(mut self, height: f32) -> Self {
        self.min_height = Some(height);
        self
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
    /// Tells it from its siblings.
    pub(super) fn id(&self) -> &ElementId {
        &self.id
    }

    /// The words it shows.
    pub(super) fn content(&self) -> SharedString {
        self.content.clone()
    }

    /// `content` in the type its words are set in.
    pub(super) fn typed(&self, content: SharedString) -> Text {
        Text::new(content)
            .role(self.role)
            .color(TextColor::Inherit)
            .when_some(self.weight, Text::weight)
            .when_some(self.size, Text::size)
    }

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
        let (href, on_click) = (self.href.clone(), self.on_click.clone());
        let underline = self.underline;
        // The link's own box, which the label's underline reads its hover
        // from (Astryx underlines the whole link on hover).
        let hitbox: Rc<RefCell<Option<Hitbox>>> = Rc::default();
        let label_hitbox = hitbox.clone();
        let inline_ring = (self.inline && focus.visible).then(|| {
            (
                t.focus.outline_color.hsla(),
                t.focus.outline_width,
                t.focus.outline_offset + t.focus.outline_width,
            )
        });
        let label = self
            .typed(self.content.clone())
            .silent()
            .max_lines(self.max_lines)
            .min_w_0()
            .underline_when(move |window| {
                let hovered = || {
                    let hitbox = label_hitbox.borrow();
                    hitbox.as_ref().is_some_and(|it| it.is_hovered(window))
                };
                underline || (enabled && hovered())
            })
            .when_some(inline_ring, |this, (color, width, outset)| {
                this.overlay(
                    canvas(
                        |_, _, _| {},
                        move |bounds, (), window, _| {
                            window.paint_quad(gpui::quad(
                                content_area(bounds, window).dilate(px(outset)),
                                px(0.0),
                                gpui::transparent_black(),
                                px(width),
                                color,
                                gpui::BorderStyle::Solid,
                            ));
                        },
                    )
                    .absolute()
                    .inset_0()
                    .into_any_element(),
                )
            });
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
        let link = mirror::Button::new(self.id.clone())
            .track_focus(&focus.handle)
            .disabled(self.disabled)
            .relative()
            .flex()
            .items_center()
            .justify_start()
            .max_w_full()
            .when_some(self.min_height, |this, height| this.min_h(px(height)))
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
                    .middle_click_opens(href.clone())
                    .on_click(move |event, window, cx| {
                        if let Some(on_click) = &on_click {
                            on_click(event, window, cx);
                        }
                        if let Some(href) = &href {
                            open_href(href, cx);
                        }
                    })
            })
            .when(self.href.is_some(), |this| this.role(Role::Link))
            .accessibility_label(name)
            .when(self.states != ControlStates::default(), |this| {
                let states = self.states;
                this.aria(move |node| states.write(node))
            })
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
        let link = match self.href.filter(|_| enabled) {
            Some(href) => link_menu(self.id.clone(), link, href, window, cx).into_any_element(),
            None => pointer_through(!enabled, link),
        };
        match self.tooltip {
            Some(tooltip) => Tooltip::new((self.id, "tooltip"), link)
                .content(tooltip)
                .into_any_element(),
            None => link.into_any_element(),
        }
    }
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
