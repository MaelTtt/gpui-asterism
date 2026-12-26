use std::rc::Rc;

use gpui::{
    App, ElementId, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window,
    prelude::FluentBuilder as _, px,
};

use crate::mirror::div;

use asterism_tokens::Color;

use super::composer_draft::utf16_len;
use crate::{
    AsterismStyled as _,
    components::{
        Badge, Button, ButtonVariant, ElementSize, HoverCard, PopoverAlignment, PopoverPlacement,
        scroll_chain::{ContainScroll as _, scroll_handle},
        wrapped_text::wrapped_text,
    },
    fade::Fade,
    i18n::translate,
    theme::{ActiveTheme as _, ColorExt as _},
};

/// The widest a preview is, and the tallest its text (Astryx's
/// `ChatPastedTextToken`).
const PREVIEW_WIDTH: f32 = 480.0;
const PREVIEW_HEIGHT: f32 = 240.0;

type Handler = Rc<dyn Fn(&mut Window, &mut App)>;

/// How long pasted text is: "240 chars", or "3 lines, 302 chars".
pub(super) fn pasted_text_label(text: &str, cx: &App) -> SharedString {
    translate(
        cx,
        "@astryx.chat.pastedText.label",
        &[
            ("lines", text.split('\n').count().into()),
            ("chars", utf16_len(text).into()),
        ],
    )
}

/// A long text pasted into a composer, as a chip that tells how long it is.
/// Resting the pointer on it shows the text. As Astryx's
/// `ChatPastedTextToken`.
#[derive(IntoElement)]
pub struct ChatPastedTextToken {
    id: ElementId,
    text: SharedString,
    on_expand: Option<Handler>,
    fade: Option<Fade>,
}

impl ChatPastedTextToken {
    pub fn new(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            on_expand: None,
            fade: None,
        }
    }

    /// Adds a button to the preview that asks to put the text itself in the
    /// chip's place.
    #[must_use]
    pub fn on_expand(mut self, handler: impl Fn(&(), &mut Window, &mut App) + 'static) -> Self {
        self.on_expand = Some(Rc::new(move |window, cx| handler(&(), window, cx)));
        self
    }

    /// Paints the chip as part of a faded group.
    pub(super) fn faded(mut self, fade: Option<Fade>) -> Self {
        self.fade = fade;
        self
    }
}

impl RenderOnce for ChatPastedTextToken {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let text_id: ElementId = (self.id.clone(), "text").into();
        let scroll = scroll_handle(&text_id, window, cx);
        let t = cx.tokens();
        let label = pasted_text_label(&self.text, cx);
        let preview = div()
            .flex()
            .flex_col()
            .gap(px(t.space.s2))
            .max_w(px(PREVIEW_WIDTH))
            .child(
                div()
                    .id(text_id)
                    .max_h(px(PREVIEW_HEIGHT))
                    .overflow_y_scroll()
                    .track_scroll(&scroll)
                    .contain_scroll(&scroll)
                    .type_style(&t.text.supporting)
                    .font_stack(cx.theme().code_font())
                    .text_color(t.color.text_primary.hsla())
                    .child(wrapped_text(self.text))
                    .show_scrollbar(&scroll),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(t.space.s2))
                    .child(
                        div()
                            .type_style(&t.text.supporting)
                            .text_color(t.color.text_secondary.hsla())
                            .child(wrapped_text(label.clone())),
                    )
                    .when_some(self.on_expand, |this, expand| {
                        this.child(
                            Button::new(
                                (self.id.clone(), "expand"),
                                translate(cx, "@astryx.chat.pastedText.expand", &[]),
                            )
                            .variant(ButtonVariant::Ghost)
                            .size(ElementSize::Sm)
                            .on_click(move |_, window, cx| expand(window, cx)),
                        )
                    }),
            );
        let badge = Badge::new(label).faded(self.fade.map(|fade| (fade, Color::rgba(0))));
        HoverCard::new(self.id, badge)
            .content(preview)
            .placement(PopoverPlacement::Above)
            .alignment(PopoverAlignment::Start)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder_sets_each_option() {
        let token = ChatPastedTextToken::new("paste", "one\ntwo");
        assert_eq!(token.text.as_ref(), "one\ntwo");
        assert!(token.on_expand.is_none());
        assert!(token.on_expand(|_, _, _| {}).on_expand.is_some());
    }
}
