use std::rc::Rc;

use asterism_tokens::Color;
use gpui::{
    AnyElement, App, BoxShadow, CursorStyle, ElementId, FocusHandle, FontWeight,
    InteractiveElement as _, IntoElement, MouseButton, ParentElement as _, Refineable as _,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled,
    Window, point, prelude::FluentBuilder as _, px,
};

use crate::{aria::Aria as _, mirror::div};

use super::{
    ChatComposerInput, ChatComposerInputHandle, ChatDensity, ChatSendButton,
    composer_draft::trim,
    composer_input::{ComposerContext, TextHandler},
};
use crate::{
    AsterismStyled as _,
    components::{
        Elevation, astryx_values, drop_shadows,
        focus::outline,
        icon::{Glyph, current_color_icon},
        padding_box,
        wrapped_text::{wrapped_content, wrapped_text},
    },
    container::{ButtonRadius, publish_scoped},
    fade,
    theme::{ActiveTheme as _, ColorExt as _, shadows},
};

type Handler = Rc<dyn Fn(&mut Window, &mut App)>;

/// Astryx's `styles.rootDisabled`.
const DISABLED_OPACITY: f32 = 0.6;
/// Astryx's `styles.header` and `styles.footer`.
const HEADER_HEIGHT: f32 = 28.0;
const FOOTER_HEIGHT: f32 = 32.0;
/// Astryx's `Icon` at `md`.
const STATUS_ICON: f32 = 20.0;

/// What a [`ChatComposer`]'s status tells of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChatComposerStatus {
    Error,
    Warning,
}

astryx_values!(ChatComposerStatus {
    Error => "error",
    Warning => "warning",
});

/// Where a [`ChatComposer`] shows its status.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChatComposerStatusPosition {
    Top,
    #[default]
    Bottom,
}

astryx_values!(ChatComposerStatusPosition {
    Top => "top",
    Bottom => "bottom",
});

/// Where a message is written and sent from, as Astryx's `ChatComposer`: an
/// input and a send button, with room for a drawer, actions and a status.
///
/// It keeps the message itself, unless given a [`value`](Self::value), and
/// clears it once sent. A press beside the input focuses it.
///
/// ```no_run
/// # use gpui_asterism::*;
/// ChatComposer::new("composer")
///     .placeholder("Ask anything")
///     .footer_action(
///         Button::new("attach", "Attach").variant(ButtonVariant::Ghost),
///     )
///     .on_submit(|message, _, _| println!("{message}"));
/// ```
#[derive(IntoElement)]
pub struct ChatComposer {
    id: ElementId,
    value: Option<SharedString>,
    placeholder: Option<SharedString>,
    disabled: bool,
    stop_shown: bool,
    density: ChatDensity,
    elevation: Elevation,
    drawer: Option<AnyElement>,
    header_actions: Vec<AnyElement>,
    header_context: Vec<AnyElement>,
    input: Option<AnyElement>,
    footer_actions: Vec<AnyElement>,
    send_actions: Vec<AnyElement>,
    send_button: Option<AnyElement>,
    status: Option<(ChatComposerStatus, SharedString)>,
    status_position: ChatComposerStatusPosition,
    on_change: Option<TextHandler>,
    on_submit: Option<TextHandler>,
    on_stop: Option<Handler>,
    style: StyleRefinement,
}

impl ChatComposer {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            value: None,
            placeholder: None,
            disabled: false,
            stop_shown: false,
            density: ChatDensity::default(),
            elevation: Elevation::Low,
            drawer: None,
            header_actions: Vec::new(),
            header_context: Vec::new(),
            input: None,
            footer_actions: Vec::new(),
            send_actions: Vec::new(),
            send_button: None,
            status: None,
            status_position: ChatComposerStatusPosition::default(),
            on_change: None,
            on_submit: None,
            on_stop: None,
            style: StyleRefinement::default(),
        }
    }

    /// Controls the message; [`on_change`](Self::on_change) then asks for
    /// the next one, empty once it is sent.
    #[must_use]
    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = Some(value.into());
        self
    }

    /// "Type a message…" by default, translated.
    #[must_use]
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    /// Fades it and takes no edits or presses, but for the stop button.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Shows the stop button in place of the send button.
    #[must_use]
    pub fn stop_shown(mut self, stop_shown: bool) -> Self {
        self.stop_shown = stop_shown;
        self
    }

    /// Compact tightens it; the other two look alike, as in Astryx.
    #[must_use]
    pub fn density(mut self, density: ChatDensity) -> Self {
        self.density = density;
        self
    }

    /// `Low` by default, raised further under the pointer or with focus.
    /// `None` lies flat, with a border.
    #[must_use]
    pub fn elevation(mut self, elevation: Elevation) -> Self {
        self.elevation = elevation;
        self
    }

    /// What the message carries, above the composer: a
    /// [`ChatComposerDrawer`](super::ChatComposerDrawer).
    #[must_use]
    pub fn drawer(mut self, drawer: impl IntoElement) -> Self {
        self.drawer = Some(drawer.into_any_element());
        self
    }

    /// Adds an action above the input, such as a small icon button.
    #[must_use]
    pub fn header_action(mut self, action: impl IntoElement) -> Self {
        self.header_actions.push(action.into_any_element());
        self
    }

    /// Adds information above the input, at its end.
    #[must_use]
    pub fn header_context(mut self, context: impl IntoElement) -> Self {
        self.header_context.push(context.into_any_element());
        self
    }

    /// An input in place of the default one: a [`ChatComposerInput`] with
    /// triggers, which takes the composer's value and placeholder.
    #[must_use]
    pub fn input(mut self, input: impl IntoElement) -> Self {
        self.input = Some(input.into_any_element());
        self
    }

    /// Adds an action below the input, such as a medium button.
    #[must_use]
    pub fn footer_action(mut self, action: impl IntoElement) -> Self {
        self.footer_actions.push(action.into_any_element());
        self
    }

    /// Adds an action beside the send button.
    #[must_use]
    pub fn send_action(mut self, action: impl IntoElement) -> Self {
        self.send_actions.push(action.into_any_element());
        self
    }

    /// In place of the default button. A [`ChatSendButton`] in it sends the
    /// composer's message.
    #[must_use]
    pub fn send_button(mut self, button: impl IntoElement) -> Self {
        self.send_button = Some(button.into_any_element());
        self
    }

    /// Tells what is wrong, below the composer or above it.
    #[must_use]
    pub fn status(mut self, status: ChatComposerStatus, message: impl Into<SharedString>) -> Self {
        self.status = Some((status, message.into()));
        self
    }

    #[must_use]
    pub fn status_position(mut self, position: ChatComposerStatusPosition) -> Self {
        self.status_position = position;
        self
    }

    #[must_use]
    pub fn on_change(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Called with the message, without the space around it. An empty one is
    /// not sent.
    #[must_use]
    pub fn on_submit(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_submit = Some(Rc::new(handler));
        self
    }

    #[must_use]
    pub fn on_stop(mut self, handler: impl Fn(&(), &mut Window, &mut App) + 'static) -> Self {
        self.on_stop = Some(Rc::new(move |window, cx| handler(&(), window, cx)));
        self
    }
}

impl Styled for ChatComposer {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

struct ShellState {
    draft: SharedString,
    input: ChatComposerInputHandle,
    body: FocusHandle,
    /// Around the input, whatever it is.
    area: FocusHandle,
    hovered: bool,
    editing: bool,
    /// Whether the input took focus from the keyboard. Typing after a click
    /// does not count, so it is noted as focus arrives.
    ring: bool,
}

/// `part`, out of the pointer's reach while `blocked`.
fn reachable(blocked: bool, part: impl IntoElement) -> AnyElement {
    if !blocked {
        return part.into_any_element();
    }
    div()
        .relative()
        .flex()
        .flex_col()
        .min_w_0()
        .child(part)
        .child(div().absolute().inset_0().block_mouse_except_scroll())
        .into_any_element()
}

impl RenderOnce for ChatComposer {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        let c = &t.color;
        let disabled = self.disabled;
        let flat = self.elevation == Elevation::None;
        let radius = t.radius.chat;
        let corners = [radius; 4];

        let state = window.use_keyed_state(self.id.clone(), cx, |_, cx| ShellState {
            draft: SharedString::default(),
            input: ChatComposerInputHandle::default(),
            body: cx.focus_handle(),
            area: cx.focus_handle(),
            hovered: false,
            editing: false,
            ring: false,
        });
        let (body_focus, area_focus) = {
            let state = state.read(cx);
            (state.body.clone(), state.area.clone())
        };
        let focused = body_focus.contains_focused(window, cx);
        let editing = area_focus.contains_focused(window, cx);
        let keyboard = window.last_input_was_keyboard();
        let (draft, input, hovered, ring) = state.update(cx, |state, _| {
            if editing != state.editing {
                state.editing = editing;
                state.ring = editing && keyboard;
            }
            (
                state.draft.clone(),
                state.input.clone(),
                state.hovered && !disabled,
                state.ring && !disabled,
            )
        });

        let uncontrolled = self.value.is_none();
        let value = self.value.unwrap_or(draft);
        let update: TextHandler = {
            let state = state.clone();
            let on_change = self.on_change;
            Rc::new(move |value, window, cx| {
                if uncontrolled {
                    state.update(cx, |state, cx| {
                        state.draft = value.clone();
                        cx.notify();
                    });
                }
                if let Some(handler) = &on_change {
                    handler(value, window, cx);
                }
            })
        };
        let submit: TextHandler = {
            let update = update.clone();
            let on_submit = self.on_submit;
            Rc::new(move |value, window, cx| {
                let message = trim(value);
                if message.is_empty() || disabled {
                    return;
                }
                if let Some(handler) = &on_submit {
                    handler(&message.to_owned().into(), window, cx);
                }
                update(&SharedString::default(), window, cx);
            })
        };
        let context = ComposerContext {
            can_send: !disabled && !trim(&value).is_empty(),
            value,
            placeholder: self.placeholder,
            disabled,
            stop_shown: self.stop_shown,
            on_change: update,
            on_submit: submit,
            on_stop: self.on_stop,
            input: input.clone(),
        };

        let status_position = self.status_position;
        let status = self.status.map(|(status, message)| {
            let (fill, ink, glyph, role) = match status {
                ChatComposerStatus::Error => {
                    (c.error_muted, c.on_error_muted, Glyph::Error, Role::Alert)
                }
                ChatComposerStatus::Warning => (
                    c.warning_muted,
                    c.on_warning_muted,
                    Glyph::Warning,
                    Role::Status,
                ),
            };
            let icons = &cx.theme().astryx().icons;
            // It reaches one radius under the composer's rounded corners.
            div()
                .id((self.id.clone(), "status"))
                .role(role)
                .aria_label(message.clone())
                .aria_live(status == ChatComposerStatus::Error)
                .flex()
                .items_center()
                .gap(px(t.space.s2))
                .px(px(t.space.s4))
                .map(|this| match status_position {
                    ChatComposerStatusPosition::Top => this
                        .pt(px(t.space.s3))
                        .pb(px(t.space.s3 + radius))
                        .mb(px(-radius))
                        .rounded_t(px(radius)),
                    ChatComposerStatusPosition::Bottom => this
                        .pt(px(t.space.s3 + radius))
                        .pb(px(t.space.s3))
                        .mt(px(-radius))
                        .rounded_b(px(radius)),
                })
                .bg(fill.hsla())
                .text_color(ink.hsla())
                .font_stack(cx.theme().body_font())
                .type_style(&t.text.supporting)
                .font_weight(FontWeight(t.font.weight.normal))
                .child(div().flex_none().child(current_color_icon(
                    glyph.of(icons),
                    STATUS_ICON,
                    0.0,
                )))
                .child(div().min_w_0().child(wrapped_text(message)))
        });
        let (above, below) = match status_position {
            ChatComposerStatusPosition::Top => (status, None),
            ChatComposerStatusPosition::Bottom => (None, status),
        };

        let header =
            (!self.header_actions.is_empty() || !self.header_context.is_empty()).then(|| {
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(t.space.s2))
                    .min_h(px(HEADER_HEIGHT))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(t.space.s1))
                            .children(self.header_actions),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(t.space.s2))
                            .ml_auto()
                            .text_size(px(t.text.supporting.size))
                            .line_height(px(t.text.supporting.line_height()))
                            .text_color(c.text_secondary.hsla())
                            .children(self.header_context.into_iter().map(wrapped_content)),
                    )
            });
        let area =
            div()
                .track_focus(&area_focus)
                .flex()
                .flex_col()
                .child(self.input.unwrap_or_else(|| {
                    ChatComposerInput::new((self.id.clone(), "input")).into_any_element()
                }));
        let footer = div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(t.space.s2))
            .min_h(px(FOOTER_HEIGHT))
            .child(reachable(
                disabled,
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(t.space.s1))
                    .min_w_0()
                    .children(self.footer_actions),
            ))
            .child(
                div().flex_none().child(reachable(
                    disabled && !self.stop_shown,
                    div()
                        .flex()
                        .items_center()
                        .gap(px(t.space.s1))
                        .children(self.send_actions)
                        .child(self.send_button.unwrap_or_else(|| {
                            ChatSendButton::new((self.id.clone(), "send")).into_any_element()
                        })),
                )),
            );

        let compact = self.density == ChatDensity::Compact;
        let (pad, gap) = if compact {
            (t.space.s2, t.space.s1)
        } else {
            (t.space.s3, t.space.s2)
        };
        let border = if flat { t.size.border_width } else { 0.0 };
        let inner_ring = |color: Color| {
            vec![BoxShadow {
                color: color.hsla(),
                offset: point(px(0.0), px(0.0)),
                blur_radius: px(0.0),
                spread_radius: px(2.0),
                inset: true,
            }]
        };
        let (inset, outset): (Vec<_>, Vec<_>) = match (flat, focused, hovered) {
            (true, true, _) => inner_ring(c.accent_muted),
            (true, false, true) => inner_ring(c.border_control.with_alpha_factor(0.3)),
            (true, false, false) => Vec::new(),
            (false, false, false) => shadows(self.elevation.layers(&t)),
            (false, ..) => shadows(t.shadow.med),
        }
        .into_iter()
        .partition(|shadow| shadow.inset);
        let content = div()
            .flex()
            .flex_col()
            .gap(px(gap))
            .children(header.map(|header| reachable(disabled, header)))
            .child(reachable(disabled, area))
            .child(footer);
        let (hovers, pressed) = (state.clone(), state);
        let body = div()
            .id((self.id.clone(), "body"))
            .track_focus(&body_focus)
            .relative()
            .flex()
            .flex_col()
            .p(px(pad - border))
            .rounded(px(radius))
            .bg(c.background_popover.hsla())
            .when(flat, |this| {
                this.border(px(border))
                    .border_color(if focused { c.accent } else { c.border_control }.hsla())
            })
            .when(!outset.is_empty(), |this| {
                this.child(drop_shadows(outset, corners, border))
            })
            .when(!inset.is_empty(), |this| {
                this.child(padding_box(border, corners).shadow(inset))
            })
            .on_hover(move |&over, _, cx| {
                hovers.update(cx, |state, cx| {
                    if state.hovered != over {
                        state.hovered = over;
                        cx.notify();
                    }
                });
            })
            .capture_any_mouse_down(move |_, _, cx| {
                pressed.update(cx, |state, cx| {
                    if state.ring {
                        state.ring = false;
                        cx.notify();
                    }
                });
            })
            .when(!disabled, |this| {
                this.cursor(CursorStyle::IBeam).on_mouse_down(
                    MouseButton::Left,
                    move |_, window, cx| {
                        // A control that took the press has the focus.
                        if !window.default_prevented() {
                            input.focus_at_end(window, cx);
                            window.prevent_default();
                        }
                    },
                )
            })
            .child(fade::publish_backdrop(c.background_popover, content, cx))
            .when(ring, |this| {
                this.child(outline(
                    &t,
                    t.focus.outline_color,
                    corners,
                    [border; 4],
                    t.focus.outline_offset,
                ))
            });

        // Astryx's `--_button-radius`: concentric with the composer.
        let button_radius = ButtonRadius(t.radius.element.max(radius - t.space.s3));
        let style = self.style;
        let root = div()
            .id(self.id)
            .flex()
            .flex_col()
            .when(disabled, |this| this.opacity(DISABLED_OPACITY))
            .children(above)
            .children(self.drawer.map(|drawer| reachable(disabled, drawer)))
            // Reversed, for the composer to paint over the status it covers
            // the edge of.
            .child(div().flex().flex_col_reverse().children(below).child(body))
            .map(|mut this| {
                this.style().refine(&style);
                this
            });
        publish_scoped(context, publish_scoped(button_radius, root))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder_sets_each_option() {
        let composer = ChatComposer::new("composer");
        assert_eq!(composer.elevation, Elevation::Low);
        assert_eq!(composer.density, ChatDensity::Balanced);
        assert_eq!(composer.status_position, ChatComposerStatusPosition::Bottom);

        let composer = composer
            .value("Hello")
            .placeholder("Ask")
            .disabled(true)
            .stop_shown(true)
            .density(ChatDensity::Compact)
            .elevation(Elevation::None)
            .drawer("drawer")
            .header_action("a")
            .header_context("b")
            .input("input")
            .footer_action("c")
            .footer_action("d")
            .send_action("e")
            .send_button("send")
            .status(ChatComposerStatus::Error, "Not sent")
            .status_position(ChatComposerStatusPosition::Top)
            .on_change(|_, _, _| {})
            .on_submit(|_, _, _| {})
            .on_stop(|_, _, _| {});
        assert_eq!(composer.value.as_deref(), Some("Hello"));
        assert_eq!(composer.placeholder.as_deref(), Some("Ask"));
        assert!(composer.disabled && composer.stop_shown);
        assert_eq!(composer.density, ChatDensity::Compact);
        assert_eq!(composer.elevation, Elevation::None);
        assert!(composer.drawer.is_some() && composer.input.is_some());
        assert_eq!(composer.header_actions.len(), 1);
        assert_eq!(composer.header_context.len(), 1);
        assert_eq!(composer.footer_actions.len(), 2);
        assert_eq!(composer.send_actions.len(), 1);
        assert!(composer.send_button.is_some());
        assert_eq!(
            composer.status,
            Some((ChatComposerStatus::Error, "Not sent".into()))
        );
        assert_eq!(composer.status_position, ChatComposerStatusPosition::Top);
        assert!(composer.on_change.is_some() && composer.on_submit.is_some());
        assert!(composer.on_stop.is_some());
    }
}
