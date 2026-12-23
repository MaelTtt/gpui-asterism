use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, IntoElement, Refineable as _, RenderOnce, StyleRefinement, Styled,
    Window, prelude::FluentBuilder as _,
};

use crate::{
    components::{
        Button, ButtonVariant, ElementSize,
        icon::{Glyph, IconSlot},
    },
    i18n::translate,
    theme::ActiveTheme as _,
};

type Handler = Rc<dyn Fn(&mut Window, &mut App)>;

/// A composer's round button, as Astryx's `ChatSendButton`: it sends the
/// message, or stops the answer while one is being written.
///
/// It is disabled until [`disabled(false)`](Self::disabled) says there is
/// something to send; the stop button never is.
///
/// ```no_run
/// # use gpui_asterism::*;
/// # let (draft, answering) = ("Hello", false);
/// ChatSendButton::new("send")
///     .disabled(draft.trim().is_empty())
///     .stop_shown(answering)
///     .on_send(|_, _| println!("sent"))
///     .on_stop(|_, _| println!("stopped"));
/// ```
#[derive(IntoElement)]
pub struct ChatSendButton {
    id: ElementId,
    stop_shown: bool,
    disabled: bool,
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
            stop_shown: false,
            disabled: true,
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
        self.stop_shown = stop_shown;
        self
    }

    /// Whether there is nothing to send. The stop button ignores it.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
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
    pub fn on_send(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_send = Some(Rc::new(handler));
        self
    }

    #[must_use]
    pub fn on_stop(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_stop = Some(Rc::new(handler));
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
        let (key, variant, icon, glyph, handler) = if self.stop_shown {
            (
                "@astryx.chatSendButton.stop",
                ButtonVariant::Secondary,
                self.stop_icon,
                Glyph::Stop,
                self.on_stop,
            )
        } else {
            (
                "@astryx.chatSendButton.send",
                ButtonVariant::Primary,
                self.send_icon,
                Glyph::ArrowUp,
                self.on_send,
            )
        };
        let icon = icon.unwrap_or_else(|| IconSlot::Glyph(glyph).resolve(window, cx));
        let style = self.style;
        Button::new(self.id, translate(cx, key, &[]))
            .variant(variant)
            .size(self.size)
            .icon(icon)
            .icon_only(true)
            .radius(cx.tokens().radius.full)
            .disabled(!self.stop_shown && self.disabled)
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
        assert!(button.disabled, "until there is something to send");
        assert_eq!(button.size, ElementSize::Md);
        let button = button
            .disabled(false)
            .stop_shown(true)
            .size(ElementSize::Sm)
            .send_icon("^")
            .stop_icon("x")
            .on_send(|_, _| {})
            .on_stop(|_, _| {});
        assert!(!button.disabled && button.stop_shown);
        assert_eq!(button.size, ElementSize::Sm);
        assert!(button.send_icon.is_some() && button.stop_icon.is_some());
        assert!(button.on_send.is_some() && button.on_stop.is_some());
    }
}
