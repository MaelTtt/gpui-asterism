use asterism_tokens::{Component, TypeStyle};
use gpui::{
    AnyElement, App, IntoElement, ParentElement as _, Refineable as _, RenderOnce, SharedString,
    StyleRefinement, Styled, Window, prelude::FluentBuilder as _, px,
};

use crate::mirror::div;

use crate::{
    AsterismStyled as _,
    components::{AstryxValue as _, Divider, astryx_values, wrapped_text::wrapped_text},
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _},
};

/// The look of a [`ChatSystemMessage`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ChatSystemMessageVariant {
    #[default]
    Default,
    /// Between two rules, for a date.
    Divider,
}

astryx_values!(ChatSystemMessageVariant { Default => "default", Divider => "divider" });

/// A muted line in the middle of a conversation that no one sent, as
/// Astryx's `ChatSystemMessage`: a date, or someone joining.
///
/// ```
/// # use gpui_asterism::*;
/// ChatSystemMessage::new("Today").variant(ChatSystemMessageVariant::Divider);
/// ```
#[derive(IntoElement)]
pub struct ChatSystemMessage {
    content: SharedString,
    variant: ChatSystemMessageVariant,
    icon: Option<AnyElement>,
    style: StyleRefinement,
}

impl ChatSystemMessage {
    pub fn new(content: impl Into<SharedString>) -> Self {
        Self {
            content: content.into(),
            variant: ChatSystemMessageVariant::default(),
            icon: None,
            style: StyleRefinement::default(),
        }
    }

    #[must_use]
    pub fn variant(mut self, variant: ChatSystemMessageVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Before the text; the divider variant shows none.
    #[must_use]
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }
}

impl Styled for ChatSystemMessage {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for ChatSystemMessage {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let base = cx.tokens();
        let props = [("variant", self.variant.astryx_name())];
        let scoped = scoped_tokens(&base, Component::ChatSystemMessage, &props, cx);
        let t = scoped.clone().unwrap_or(base);
        let style = self.style;
        let root = match self.variant {
            ChatSystemMessageVariant::Divider => div()
                .w_full()
                .child(Divider::horizontal().label(self.content)),
            ChatSystemMessageVariant::Default => div()
                .flex()
                .items_center()
                .justify_center()
                .w_full()
                .gap(px(t.space.s2))
                .py(px(t.space.s1))
                .font_stack(cx.theme().body_font())
                .type_style(&TypeStyle {
                    weight: t.font.weight.normal,
                    ..t.text.supporting
                })
                .text_color(t.color.text_secondary.hsla())
                .text_center()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .min_w_0()
                        .gap(px(t.space.s1_5))
                        .when_some(self.icon, |this, icon| {
                            this.child(div().flex().flex_none().items_center().child(icon))
                        })
                        .child(
                            div()
                                .min_w_0()
                                .child(wrapped_text(self.content).read(window, cx)),
                        ),
                ),
        }
        .map(|mut this| {
            this.style().refine(&style);
            this
        });
        scope(scoped, root)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder_sets_each_option() {
        let message = ChatSystemMessage::new("Today")
            .variant(ChatSystemMessageVariant::Divider)
            .icon("*");
        assert_eq!(message.content, "Today");
        assert_eq!(message.variant, ChatSystemMessageVariant::Divider);
        assert!(message.icon.is_some());
    }
}
