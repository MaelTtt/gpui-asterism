use std::time::Duration;

use asterism_tokens::{CubicBezier, TypeStyle};
use gpui::{
    AnyElement, App, ElementId, InteractiveElement as _, IntoElement, ParentElement as _,
    Refineable as _, RenderOnce, Role, StatefulInteractiveElement as _, StyleRefinement, Styled,
    Window, prelude::FluentBuilder as _, px,
};

use crate::mirror::div;

use super::{ChatMessageSender, MessageContext};
use crate::{
    AsterismStyled as _,
    components::{
        astryx_values,
        icon::{Glyph, current_color_icon},
        wrapped_text::{exact_line, read_content, wrapped_text},
    },
    container::current_scoped,
    i18n::translate,
    theme::{ActiveTheme as _, ColorExt as _},
};

/// Astryx's `xsm` icon size.
const ICON_SIZE: f32 = 12.0;

/// How long a message being sent takes to fade to half and back
/// (`animationDuration` in Astryx's ChatMessageMetadata.tsx).
const PULSE: Duration = Duration::from_millis(1500);

/// CSS `ease-in-out`.
const EASE_IN_OUT: CubicBezier = CubicBezier {
    x1: 0.42,
    y1: 0.0,
    x2: 0.58,
    y2: 1.0,
};

/// How far a message has got, for [`ChatMessageMetadata::status`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChatMessageStatus {
    Sending,
    Sent,
    Delivered,
    Read,
    /// It could not be sent.
    Error,
}

astryx_values!(ChatMessageStatus {
    Sending => "sending",
    Sent => "sent",
    Delivered => "delivered",
    Read => "read",
    Error => "error",
});

impl ChatMessageStatus {
    fn glyph(self) -> Glyph {
        match self {
            Self::Sending => Glyph::Clock,
            Self::Sent => Glyph::Check,
            Self::Delivered | Self::Read => Glyph::CheckDouble,
            Self::Error => Glyph::Error,
        }
    }

    fn message_key(self) -> &'static str {
        match self {
            Self::Sending => "@astryx.chat.status.sending",
            Self::Sent => "@astryx.chat.status.sent",
            Self::Delivered => "@astryx.chat.status.delivered",
            Self::Read => "@astryx.chat.status.read",
            Self::Error => "@astryx.chat.status.failed",
        }
    }
}

/// The line under a message, as Astryx's `ChatMessageMetadata`: when it was
/// sent, a footer and how far it has got, with dots between them. In a
/// user's message it reads from the end of the line. It draws nothing
/// without any of the three.
#[derive(IntoElement)]
pub struct ChatMessageMetadata {
    id: ElementId,
    timestamp: Option<AnyElement>,
    footer: Option<AnyElement>,
    status: Option<ChatMessageStatus>,
    style: StyleRefinement,
}

impl ChatMessageMetadata {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            timestamp: None,
            footer: None,
            status: None,
            style: StyleRefinement::default(),
        }
    }

    /// Text or a [`Timestamp`](crate::Timestamp).
    #[must_use]
    pub fn timestamp(mut self, timestamp: impl IntoElement) -> Self {
        self.timestamp = Some(timestamp.into_any_element());
        self
    }

    /// Anything else about the message: the model, reactions, a copy button.
    #[must_use]
    pub fn footer(mut self, footer: impl IntoElement) -> Self {
        self.footer = Some(footer.into_any_element());
        self
    }

    #[must_use]
    pub fn status(mut self, status: ChatMessageStatus) -> Self {
        self.status = Some(status);
        self
    }
}

impl Styled for ChatMessageMetadata {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// The opacity `elapsed` into the pulse of a message being sent.
fn pulse_at(elapsed: Duration) -> f32 {
    let at = (elapsed.as_secs_f32() / PULSE.as_secs_f32()).fract() * 2.0;
    // Each half of the keyframes eases on its own.
    if at < 1.0 {
        1.0 - 0.5 * EASE_IN_OUT.ease(at)
    } else {
        0.5 + 0.5 * EASE_IN_OUT.ease(at - 1.0)
    }
}

impl RenderOnce for ChatMessageMetadata {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.timestamp.is_none() && self.footer.is_none() && self.status.is_none() {
            return gpui::Empty.into_any_element();
        }
        let t = cx.tokens();
        let user = current_scoped::<MessageContext>(cx)
            .is_some_and(|message| message.sender == ChatMessageSender::User);
        let status = self.status.map(|status| {
            let label = translate(cx, status.message_key(), &[]);
            let description = translate(
                cx,
                "@astryx.chat.messageAriaLabel",
                &[("status", label.to_lowercase().into())],
            );
            let pulses = status == ChatMessageStatus::Sending && !cx.reduce_motion();
            let opacity = pulses.then(|| {
                let now = cx.background_executor().now();
                let started = window.use_keyed_state(
                    ElementId::from((self.id.clone(), "pulse")),
                    cx,
                    |_, _| now,
                );
                window.request_animation_frame();
                pulse_at(now.saturating_duration_since(*started.read(cx)))
            });
            div()
                .id(ElementId::from((self.id.clone(), "status")))
                .role(Role::Label)
                .aria_label(description)
                .flex()
                .items_center()
                .gap(px(t.space.s1))
                .when(status == ChatMessageStatus::Error, |this| {
                    this.text_color(t.color.text_error.hsla())
                })
                .when_some(opacity, Styled::opacity)
                .child(current_color_icon(
                    status.glyph().of(cx.theme().astryx().icons),
                    ICON_SIZE,
                    0.0,
                ))
                .child(wrapped_text(label).said_elsewhere())
        });
        let after_timestamp =
            self.timestamp.is_some() && (self.footer.is_some() || status.is_some());
        let after_footer = self.footer.is_some() && status.is_some();
        let style = self.style;
        let dot = || exact_line("·").said_elsewhere();
        div()
            .flex()
            .when(user, Styled::flex_row_reverse)
            .items_center()
            .gap(px(t.space.s1))
            .mt(px(t.space.s1))
            .type_style(&TypeStyle {
                weight: t.font.weight.normal,
                ..t.text.supporting
            })
            .text_color(t.color.text_secondary.hsla())
            .children(self.timestamp.map(|time| read_content(time, window, cx)))
            .when(after_timestamp, |this| this.child(dot()))
            .children(self.footer.map(|footer| read_content(footer, window, cx)))
            .when(after_footer, |this| this.child(dot()))
            .children(status)
            .map(|mut this| {
                this.style().refine(&style);
                this
            })
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder_sets_each_option() {
        let metadata = ChatMessageMetadata::new("meta")
            .timestamp("2:30 PM")
            .footer("Edited")
            .status(ChatMessageStatus::Read);
        assert!(metadata.timestamp.is_some());
        assert!(metadata.footer.is_some());
        assert_eq!(metadata.status, Some(ChatMessageStatus::Read));
    }

    #[test]
    fn a_message_being_sent_fades_to_half_and_back() {
        let ms = Duration::from_millis;
        assert!((pulse_at(ms(0)) - 1.0).abs() < 1e-3);
        assert!((pulse_at(ms(375)) - 0.75).abs() < 1e-3);
        assert!((pulse_at(ms(750)) - 0.5).abs() < 1e-3);
        assert!((pulse_at(ms(1125)) - 0.75).abs() < 1e-3);
        assert!((pulse_at(ms(1500)) - 1.0).abs() < 1e-3);
    }
}
