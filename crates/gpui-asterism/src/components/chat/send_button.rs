use std::rc::Rc;

use asterism_tokens::{Component, Property};
use gpui::{
    AnyElement, App, ElementId, IntoElement, Refineable as _, RenderOnce, StyleRefinement, Styled,
    Window, prelude::FluentBuilder as _,
};

use super::composer_input::ComposerContext;
use crate::{
    components::{
        Button, ButtonVariant, ElementSize,
        icon::{Glyph, IconSlot},
    },
    container::current_scoped,
    i18n::translate,
    theme::ActiveTheme as _,
};

type Handler = Rc<dyn Fn(&mut Window, &mut App)>;

/// A composer's round button, as Astryx's `ChatSendButton`: it sends the
/// message, or stops the answer while one is being written.
///
/// It is disabled until [`disabled(false)`](Self::disabled) says there is
/// something to send; the stop button never is. Inside a
/// [`ChatComposer`](super::ChatComposer) it sends the composer's message, and
/// what is not set here comes from the composer.
///
/// ```no_run
/// # use gpui_asterism::*;
/// # let (draft, answering) = ("Hello", false);
/// ChatSendButton::new("send")
///     .disabled(draft.trim().is_empty())
///     .stop_shown(answering)
///     .on_send(|_, _, _| println!("sent"))
///     .on_stop(|_, _, _| println!("stopped"));
/// ```
#[derive(IntoElement)]
pub struct ChatSendButton {
    id: ElementId,
    stop_shown: Option<bool>,
    disabled: Option<bool>,
    size: ElementSize,
    send_icon: Option<AnyElement>,
    stop_icon: Option<AnyElement>,
    on_send: Option<Handler>,
    on_stop: Option<Handler>,
    style: StyleRefinement,
}

impl ChatSendButton {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            stop_shown: None,
            disabled: None,
            size: ElementSize::Md,
            send_icon: None,
            stop_icon: None,
            on_send: None,
            on_stop: None,
            style: StyleRefinement::default(),
        }
    }

    /// Shows the stop button in place of the send button.
    #[must_use]
    pub fn stop_shown(mut self, stop_shown: bool) -> Self {
        self.stop_shown = Some(stop_shown);
        self
    }

    /// Whether there is nothing to send. The stop button ignores it.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = Some(disabled);
        self
    }

    /// `Md` by default; Astryx has `Sm` and `Md`.
    #[must_use]
    pub fn size(mut self, size: ElementSize) -> Self {
        self.size = size;
        self
    }

    /// In place of the theme's upward arrow.
    #[must_use]
    pub fn send_icon(mut self, icon: impl IntoElement) -> Self {
        self.send_icon = Some(icon.into_any_element());
        self
    }

    /// In place of the theme's square.
    #[must_use]
    pub fn stop_icon(mut self, icon: impl IntoElement) -> Self {
        self.stop_icon = Some(icon.into_any_element());
        self
    }

    #[must_use]
    pub fn on_send(mut self, handler: impl Fn(&(), &mut Window, &mut App) + 'static) -> Self {
        self.on_send = Some(Rc::new(move |window, cx| handler(&(), window, cx)));
        self
    }

    #[must_use]
    pub fn on_stop(mut self, handler: impl Fn(&(), &mut Window, &mut App) + 'static) -> Self {
        self.on_stop = Some(Rc::new(move |window, cx| handler(&(), window, cx)));
        self
    }
}

impl Styled for ChatSendButton {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for ChatSendButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let context = current_scoped::<ComposerContext>(cx);
        let around = context.as_ref();
        let t = cx.tokens();
        let props: &[_] = if around.is_some() {
            &[("within", "chat-composer")]
        } else {
            &[]
        };
        let radius = t
            .component(Component::ChatSendButton, props)
            .edges(Property::BorderRadius)
            .map_or(t.radius.full, |[radius, ..]| radius);
        let stop_shown = self
            .stop_shown
            .or(around.map(|context| context.stop_shown))
            .unwrap_or_default();
        let disabled = self
            .disabled
            .unwrap_or(!around.is_some_and(|context| context.can_send));
        let on_stop = self
            .on_stop
            .or_else(|| around.and_then(|context| context.on_stop.clone()));
        let on_send = self.on_send.or_else(|| {
            context.map(|context| -> Handler {
                Rc::new(move |window, cx| (context.on_submit)(&context.value, window, cx))
            })
        });
        let (key, variant, icon, glyph, handler) = if stop_shown {
            (
                "@astryx.chatSendButton.stop",
                ButtonVariant::Secondary,
                self.stop_icon,
                Glyph::Stop,
                on_stop,
            )
        } else {
            (
                "@astryx.chatSendButton.send",
                ButtonVariant::Primary,
                self.send_icon,
                Glyph::ArrowUp,
                on_send,
            )
        };
        let icon = icon.unwrap_or_else(|| IconSlot::Glyph(glyph).resolve(window, cx));
        let style = self.style;
        Button::new(self.id, translate(cx, key, &[]))
            .variant(variant)
            .size(self.size)
            .icon(icon)
            .icon_only(true)
            .radius(radius)
            .disabled(!stop_shown && disabled)
            .when_some(handler, |this, handler| {
                this.on_click(move |_, window, cx| handler(window, cx))
            })
            .map(|mut this| {
                this.style().refine(&style);
                this
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder_sets_each_option() {
        let button = ChatSendButton::new("send");
        assert_eq!((button.disabled, button.stop_shown), (None, None));
        assert_eq!(button.size, ElementSize::Md);
        let button = button
            .disabled(false)
            .stop_shown(true)
            .size(ElementSize::Sm)
            .send_icon("^")
            .stop_icon("x")
            .on_send(|_, _, _| {})
            .on_stop(|_, _, _| {});
        assert_eq!(
            (button.disabled, button.stop_shown),
            (Some(false), Some(true))
        );
        assert_eq!(button.size, ElementSize::Sm);
        assert!(button.send_icon.is_some() && button.stop_icon.is_some());
        assert!(button.on_send.is_some() && button.on_stop.is_some());
    }
}
