//! Astryx's `Token`: a compact chip naming an entity inline.

use std::{cell::Cell, rc::Rc};

use asterism_tokens::TypeStyle;
use gpui::{
    AnyElement, App, ClickEvent, CursorStyle, ElementId, FocusHandle, InteractiveElement as _,
    IntoElement, MouseButton, ParentElement as _, Refineable as _, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, accesskit::HasPopup,
    prelude::FluentBuilder as _, px,
};

use crate::mirror::{self, div};

use super::{
    ElementSize, astryx_values,
    focus::{ControlFocus, hover_group},
    href::{MiddleClick as _, open_href},
    icon::{Glyph, current_color_icon},
    nested_press::NestedPress,
    pointer_through::pointer_through,
    truncate::truncated_line,
    wrapped_text::exact_line,
};
use crate::{
    AsterismStyled as _,
    aria::{Aria, read_id},
    fade::Fade,
    i18n::translate,
    theme::{ActiveTheme as _, ColorExt as _},
};

/// The color of a [`Token`]: the neutral fill or a decorative hue.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TokenColor {
    #[default]
    Default,
    Red,
    Orange,
    Yellow,
    Green,
    Teal,
    Cyan,
    Blue,
    Purple,
    Pink,
    Gray,
}

astryx_values!(TokenColor { Default => "default", Red => "red", Orange => "orange", Yellow => "yellow", Green => "green", Teal => "teal", Cyan => "cyan", Blue => "blue", Purple => "purple", Pink => "pink", Gray => "gray" });

/// A token's click or remove handler.
type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// A compact chip for an entity shown inline (a tag, a filter, a
/// recipient), as Astryx's `Token`. It can be an action (`on_click`), a link
/// (`href`) or plain, and removable (`on_remove`) in each case. An action or
/// link token tints on hover and press, takes focus as one control and
/// shows the focus outline around itself; its remove button is a control of
/// its own.
///
/// ```no_run
/// # use gpui_asterism::{Token, TokenColor};
/// Token::new("tag-design", "Design")
///     .color(TokenColor::Purple)
///     .on_remove(|_, _, _| println!("removed"));
/// ```
#[derive(IntoElement)]
pub struct Token {
    id: ElementId,
    label: SharedString,
    size: ElementSize,
    color: TokenColor,
    icon: Option<AnyElement>,
    disabled: bool,
    on_remove: Option<ClickHandler>,
    on_click: Option<ClickHandler>,
    href: Option<SharedString>,
    description: Option<SharedString>,
    end_content: Option<AnyElement>,
    label_hidden: bool,
    /// What a field around the token gives it: its accessible name, and the
    /// focus the field moves to it.
    name: Option<SharedString>,
    remove_name: Option<SharedString>,
    focus: Option<FocusHandle>,
    /// Whether the dialog its action opens is open.
    opens_dialog: Option<bool>,
    /// The opacity of what a disabled token is in, on top of its own.
    around: f32,
    style: StyleRefinement,
}

impl Token {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            size: ElementSize::Md,
            color: TokenColor::Default,
            icon: None,
            disabled: false,
            on_remove: None,
            on_click: None,
            href: None,
            description: None,
            end_content: None,
            label_hidden: false,
            name: None,
            remove_name: None,
            focus: None,
            opens_dialog: None,
            around: 1.0,
            style: StyleRefinement::default(),
        }
    }

    /// Fades a disabled token by `opacity` too, the opacity of the group
    /// around it: an `opacity` on that element would fade each of the token's
    /// layers apart.
    #[must_use]
    pub(super) fn faded_by(mut self, opacity: f32) -> Self {
        self.around = opacity;
        self
    }

    /// Names an action token `name` instead of its label.
    #[must_use]
    pub(super) fn named(mut self, name: SharedString) -> Self {
        self.name = Some(name);
        self
    }

    /// Names the remove button after `name` instead of the label.
    #[must_use]
    pub(super) fn remove_named(mut self, name: SharedString) -> Self {
        self.remove_name = Some(name);
        self
    }

    /// Says that the token's action opens a dialog, and whether it is
    /// `open`.
    #[must_use]
    pub(super) fn opens_dialog(mut self, open: bool) -> Self {
        self.opens_dialog = Some(open);
        self
    }

    /// Keeps an action token's focus in `focus`.
    #[must_use]
    pub(super) fn focus(mut self, focus: FocusHandle) -> Self {
        self.focus = Some(focus);
        self
    }

    /// The height: the theme's element size, less 8px.
    #[must_use]
    pub fn size(mut self, size: ElementSize) -> Self {
        self.size = size;
        self
    }

    #[must_use]
    pub fn color(mut self, color: TokenColor) -> Self {
        self.color = color;
        self
    }

    /// Drawn before the label, in the token's text color for an icon that
    /// paints in the current color.
    #[must_use]
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }

    /// A disabled token dims and ignores clicks; an action, link or remove
    /// button keeps its tab stop.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Adds a remove button after the label, named "Remove {label}".
    #[must_use]
    pub fn on_remove(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_remove = Some(Rc::new(handler));
        self
    }

    /// Runs on a click on the token (not its remove button), or on Enter
    /// or Space while it has focus.
    #[must_use]
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// Opens this URL on activation, after any `on_click`, unless its scheme
    /// is one Astryx blocks. A middle click opens it too.
    #[must_use]
    pub fn href(mut self, href: impl Into<SharedString>) -> Self {
        self.href = Some(href.into());
        self
    }

    /// A description for assistive technology.
    #[must_use]
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Drawn after the label, before the remove button.
    #[must_use]
    pub fn end_content(mut self, content: impl IntoElement) -> Self {
        self.end_content = Some(content.into_any_element());
        self
    }

    /// Hides the label, which still names the token for assistive
    /// technology.
    #[must_use]
    pub fn label_hidden(mut self, hidden: bool) -> Self {
        self.label_hidden = hidden;
        self
    }
}

impl Styled for Token {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Astryx's disabled token opacity.
const DISABLED_OPACITY: f32 = 0.5;
/// The remove button's box (16px in `Token.tsx`).
const REMOVE_SIZE: f32 = 16.0;
/// How far the remove button's hit area reaches past its box (its
/// `::after` at `inset: -4px`).
const REMOVE_HIT_SLOP: f32 = 4.0;
/// The close icon, Astryx Icon's `xsm` size (0.75rem).
const REMOVE_ICON_SIZE: f32 = 12.0;

impl RenderOnce for Token {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let icons = cx.theme().astryx().icons;
        let t = cx.tokens();
        let c = &t.color;
        let (bg, fg) = match self.color {
            TokenColor::Default => (c.neutral, c.text_primary),
            TokenColor::Red => (c.background_red, c.text_red),
            TokenColor::Orange => (c.background_orange, c.text_orange),
            TokenColor::Yellow => (c.background_yellow, c.text_yellow),
            TokenColor::Green => (c.background_green, c.text_green),
            TokenColor::Teal => (c.background_teal, c.text_teal),
            TokenColor::Cyan => (c.background_cyan, c.text_cyan),
            TokenColor::Blue => (c.background_blue, c.text_blue),
            TokenColor::Purple => (c.background_purple, c.text_purple),
            TokenColor::Pink => (c.background_pink, c.text_pink),
            TokenColor::Gray => (c.background_gray, c.text_gray),
        };
        // Astryx fades a disabled token with `opacity` on the whole token,
        // so its label covers its fill before both fade; GPUI paints what
        // that shows (see `Fade`).
        let fade = self
            .disabled
            .then(|| Fade::new(DISABLED_OPACITY * self.around, cx));
        let unfaded = fg;
        let (bg, fg, ring) = match fade {
            Some(fade) => (
                fade.color(bg),
                fade.over(fg, bg),
                fade.color(t.focus.outline_color),
            ),
            None => (bg, fg, t.focus.outline_color),
        };
        let faded = |element: AnyElement| match fade {
            Some(fade) => div()
                .flex()
                .flex_none()
                .opacity(fade.opacity)
                .text_color(unfaded.hsla())
                .child(element)
                .into_any_element(),
            None => element,
        };
        let type_style = TypeStyle {
            weight: t.font.weight.medium,
            ..t.text.supporting
        };
        let enabled = !self.disabled;
        let interactive = self.on_click.is_some() || self.href.is_some();
        let group = hover_group("token", &self.id);
        // The inner `<button>` or `<a>` of a clickable token, or of a link
        // with a remove button, holds the label as inline text, where
        // `text-overflow` does nothing: it clips a long one.
        let clips = match self.href {
            Some(_) => self.on_remove.is_some(),
            None => self.on_click.is_some(),
        };
        // The label of a token that is a control names it.
        let read = (!interactive)
            .then(|| read_id(&self.label, None, window, cx))
            .flatten();
        let label = || {
            if clips {
                return div()
                    .flex_none()
                    .child(exact_line(self.label.clone()).own_direction());
            }
            div()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .text_ellipsis()
                .child(
                    truncated_line(self.label.clone())
                        .own_direction()
                        .read_with(read.clone()),
                )
        };

        // An action or link token: its label sits in the control that takes
        // focus (Astryx's inner `<button>` or `<a>`), and the token rings
        // when that control has keyboard focus.
        let focus = interactive.then(|| match self.focus.clone() {
            Some(handle) => ControlFocus::with_handle(handle, false, window),
            None => ControlFocus::new(&self.id, false, window, cx),
        });
        let activate: Option<ClickHandler> = (interactive && enabled).then(|| {
            let (on_click, href) = (self.on_click.clone(), self.href.clone());
            Rc::new(
                move |event: &ClickEvent, window: &mut Window, cx: &mut App| {
                    if let Some(on_click) = &on_click {
                        on_click(event, window, cx);
                    }
                    if let Some(href) = &href {
                        open_href(href, cx);
                    }
                },
            ) as ClickHandler
        });
        let action = focus.as_ref().map(|focus| {
            mirror::Button::new((self.id.clone(), "action"))
                .track_focus(&focus.handle)
                .accessibility_label(self.name.clone().unwrap_or_else(|| self.label.clone()))
                .when(self.href.is_some(), |this| this.role(gpui::Role::Link))
                .when_some(self.description.clone(), |this, description| {
                    this.aria_description(description)
                })
                .when_some(self.opens_dialog, |this, open| {
                    this.aria_expanded(open)
                        .aria(|node| node.set_has_popup(HasPopup::Dialog))
                })
                .min_w_0()
                .justify_start()
                .overflow_hidden()
                .type_style(&type_style)
                .when(!self.label_hidden, |this| this.child(label()))
                .when(!enabled, Aria::aria_disabled)
                .when_some(activate.clone(), |this, activate| {
                    // The token leaves it the presses on the label.
                    this.middle_click_opens(self.href.clone())
                        .on_click(move |event, window, cx| activate(event, window, cx))
                })
        });
        let remove = self.on_remove.map(|on_remove| {
            let id = ElementId::from((self.id.clone(), "remove"));
            let remove_radius = t.radius.full.min(REMOVE_SIZE / 2.0);
            let focus = ControlFocus::new(&id, false, window, cx);
            let name = translate(
                cx,
                "@astryx.token.remove",
                &[(
                    "label",
                    self.remove_name.unwrap_or(self.label.clone()).into(),
                )],
            );
            let remove_group = hover_group("token-remove", &id);
            let (remove_hover, remove_pressed) = (c.overlay_hover.hsla(), c.overlay_pressed.hsla());
            // The button's box is its hit area; the 16px circle inside it
            // is what shows, takes the button's own hover and press, and
            // rings.
            mirror::Button::new(id)
                .group(remove_group.clone())
                .track_focus(&focus.handle)
                .accessibility_label(name)
                .when(!enabled, Aria::aria_disabled)
                .flex_none()
                .size(px(REMOVE_SIZE + 2.0 * REMOVE_HIT_SLOP))
                .m(px(-REMOVE_HIT_SLOP))
                .mr(px(-REMOVE_HIT_SLOP - t.space.s1))
                .when(enabled, |this| {
                    this.cursor(CursorStyle::PointingHand)
                        .on_click(move |event, window, cx| on_remove(event, window, cx))
                })
                .child(
                    div()
                        .id("circle")
                        .relative()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(REMOVE_SIZE))
                        .rounded(px(remove_radius))
                        .when(enabled, |this| {
                            this.group_hover(remove_group.clone(), move |s| s.bg(remove_hover))
                                .group_active(remove_group, move |s| s.bg(remove_pressed))
                        })
                        .child(current_color_icon(
                            Glyph::Close.of(icons),
                            REMOVE_ICON_SIZE,
                            0.0,
                        ))
                        .children(focus.ring(&t, ring, remove_radius, 0.0)),
                )
        });
        // Its action, its remove button and a control in its end content keep
        // their clicks.
        let nested = NestedPress::of(&self.id, window, cx);
        // Whether the left button is down on the token, wherever on it, as
        // CSS `:active` reaches the token from its action or remove button.
        // GPUI's own active state skips a press a focusable child claims.
        let pressing = window
            .use_keyed_state((self.id.clone(), "pressing"), cx, |_, _| {
                Rc::new(Cell::new(false))
            })
            .read(cx)
            .clone();
        let hover = interactive && enabled;
        let chip = div()
            .flex()
            .flex_grow(1.0)
            .min_w_0()
            .items_center()
            .gap(px(t.space.s1))
            .h(px(self.size.element(&t) - 8.0))
            .px(px(t.space.s2))
            .rounded(px(t.radius.inner))
            .overflow_hidden()
            .bg(bg.hsla())
            .when(hover, |this| {
                if pressing.get() {
                    this.bg(c.overlay_pressed.over(bg).hsla())
                } else {
                    this.group_hover(group.clone(), |s| s.bg(c.overlay_hover.over(bg).hsla()))
                }
            })
            .text_color(fg.hsla())
            .font_stack(cx.theme().body_font())
            .type_style(&type_style)
            .children(self.icon.map(faded))
            .map(|this| match action {
                Some(action) => this.child(action),
                None => this.when(!self.label_hidden, |this| this.child(label())),
            })
            // It shares the cut with the label, so a long one leaves the label
            // and the remove button in view. The clip has room for the focus
            // ring of a control in it.
            .children(self.end_content.map(|content| {
                let ring = px(t.focus.outline_width + t.focus.outline_offset);
                div()
                    .flex()
                    .items_center()
                    .min_w_0()
                    .overflow_hidden()
                    .p(ring)
                    .m(-ring)
                    .child(faded(content))
            }))
            .children(remove);
        let href = self.href.clone();
        let static_name = (!interactive && self.label_hidden).then(|| self.label.clone());
        let static_description = self.description.filter(|_| !interactive);
        let token = div()
            .id(self.id.clone())
            .group(group)
            .relative()
            .flex()
            .flex_none()
            .max_w_full()
            // Only an element with a role reaches assistive technology.
            .when(
                static_name.is_some() || static_description.is_some(),
                |this| this.role(Role::Group),
            )
            .when_some(static_name, |this, name| this.aria_label(name))
            .when_some(static_description, |this, description| {
                this.aria_description(description)
            })
            .when_some(activate, |this, activate| {
                let aux = nested.clone();
                let (down, up, up_out) = (pressing.clone(), pressing.clone(), pressing);
                this.cursor(CursorStyle::PointingHand)
                    .on_any_mouse_down(nested.watch())
                    .on_mouse_down(MouseButton::Left, move |_, window, _| {
                        down.set(true);
                        window.refresh();
                    })
                    .on_mouse_up(MouseButton::Left, move |_, window, _| {
                        up.set(false);
                        window.refresh();
                    })
                    .on_mouse_up_out(MouseButton::Left, move |_, window, _| {
                        up_out.set(false);
                        window.refresh();
                    })
                    .on_click(move |event, window, cx| {
                        if !nested.claimed(event) {
                            activate(event, window, cx);
                        }
                    })
                    .when_some(href, |this, href| {
                        this.on_middle_click(move |event, _, cx| {
                            if !aux.claimed(event) {
                                open_href(&href, cx);
                            }
                        })
                    })
            })
            .child(chip)
            .children(focus.and_then(|focus| focus.ring(&t, ring, t.radius.inner, 0.0)))
            .map(|mut this| {
                this.style().refine(&self.style);
                this
            });
        pointer_through(!enabled, token)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_builder() {
        let token = Token::new("t", "Design")
            .size(ElementSize::Lg)
            .color(TokenColor::Purple)
            .icon(div())
            .disabled(true)
            .on_remove(|_, _, _| {})
            .on_click(|_, _, _| {})
            .href("https://example.com")
            .description("A tag")
            .end_content(div())
            .label_hidden(true);
        assert_eq!(token.label.as_ref(), "Design");
        assert_eq!(token.size, ElementSize::Lg);
        assert_eq!(token.color, TokenColor::Purple);
        assert!(token.icon.is_some() && token.end_content.is_some());
        assert!(token.disabled && token.label_hidden);
        assert!(token.on_remove.is_some() && token.on_click.is_some());
        assert_eq!(token.href.as_deref(), Some("https://example.com"));
        assert_eq!(token.description.as_deref(), Some("A tag"));
    }
}
