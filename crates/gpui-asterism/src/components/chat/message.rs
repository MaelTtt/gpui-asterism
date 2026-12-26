use std::{cell::Cell, rc::Rc};

use asterism_tokens::TypeStyle;
use gpui::{
    AlignItems, AnyElement, App, Bounds, Display, Element, ElementId, FlexDirection,
    GlobalElementId, InspectorElementId, InteractiveElement as _, IntoElement, LayoutId,
    ParentElement, Pixels, Refineable as _, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Style, StyleRefinement, Styled, Window,
    prelude::FluentBuilder as _, px, relative, size,
};

use crate::mirror::{self, div};

use super::{
    ChatDensity, ChatMessageSender, ListContext, MessageContext, anchor::Placed,
    layout::Conversation,
};
use crate::{
    AsterismStyled as _,
    components::{AstryxValue as _, wrapped_text::wrapped_text},
    container::{current_scoped, publish_scoped},
    i18n::translate,
    theme::{ActiveTheme as _, ColorExt as _},
};

/// One message of a conversation, as Astryx's `ChatMessage`: its
/// [sender](ChatMessageSender) places it in the line and styles the
/// [`ChatMessageBubble`](crate::ChatMessageBubble)s in it.
///
/// ```
/// # use gpui_asterism::*;
/// ChatMessage::new("reply", ChatMessageSender::Assistant)
///     .avatar(Avatar::new("reply-avatar").name("Navi"))
///     .child(
///         ChatMessageBubble::new()
///             .name("Navi")
///             .metadata(ChatMessageMetadata::new("reply-meta").timestamp("2:30 PM"))
///             .child("Hello!"),
///     );
/// ```
///
/// It takes any content. What is not a bubble sits flush with the message's
/// edge; a ghost bubble around it lines it up with the text of the others.
#[derive(IntoElement)]
pub struct ChatMessage {
    id: ElementId,
    sender: ChatMessageSender,
    avatar: Option<AnyElement>,
    name: Option<SharedString>,
    metadata: Option<AnyElement>,
    density: Option<ChatDensity>,
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl ChatMessage {
    pub fn new(id: impl Into<ElementId>, sender: ChatMessageSender) -> Self {
        Self {
            id: id.into(),
            sender,
            avatar: None,
            name: None,
            metadata: None,
            density: None,
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// Shown beside the message, but not beside a system one.
    #[must_use]
    pub fn avatar(mut self, avatar: impl IntoElement) -> Self {
        self.avatar = Some(avatar.into_any_element());
        self
    }

    /// The sender's name, above the content and the message's accessible
    /// name. When the content starts with a bubble, give the name to the
    /// [bubble](crate::ChatMessageBubble::name), which lines it up with its
    /// text. A system message shows none.
    #[must_use]
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Shown below the content, usually a
    /// [`ChatMessageMetadata`](crate::ChatMessageMetadata). When the content
    /// ends with a bubble, give it to the
    /// [bubble](crate::ChatMessageBubble::metadata) instead. A system
    /// message shows none.
    #[must_use]
    pub fn metadata(mut self, metadata: impl IntoElement) -> Self {
        self.metadata = Some(metadata.into_any_element());
        self
    }

    /// The spacing in the message, over its list's.
    #[must_use]
    pub fn density(mut self, density: ChatDensity) -> Self {
        self.density = Some(density);
        self
    }
}

impl ParentElement for ChatMessage {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for ChatMessage {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for ChatMessage {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let places = current_scoped::<Conversation>(cx).and_then(|conversation| {
            *conversation.last.borrow_mut() = Some(self.id.clone());
            conversation.places
        });
        let t = cx.tokens();
        let sender = self.sender;
        let system = sender == ChatMessageSender::System;
        let density = self
            .density
            .or_else(|| current_scoped::<ListContext>(cx).map(|list| list.density))
            .unwrap_or_default();
        let name = self.name.filter(|name| !system && !name.is_empty());
        let label = name.clone().unwrap_or_else(|| {
            translate(
                cx,
                "@astryx.chatMessage.messageFrom",
                &[("sender", sender.astryx_name().into())],
            )
        });
        let named = Rc::new(Cell::new(false));
        let context = MessageContext {
            sender,
            density,
            named: named.clone(),
        };
        let align = move |this: crate::mirror::Div| match sender {
            ChatMessageSender::User => this.items_end(),
            ChatMessageSender::Assistant => this.items_start(),
            ChatMessageSender::System => this.items_center(),
        };
        let parts = align(div().flex().flex_col())
            .min_w_0()
            .w_full()
            .gap(px(density.part_gap(&t)))
            .children(self.children);
        let column = align(div().flex().flex_col())
            .flex_1()
            .min_w_0()
            .when(system, |this| this.max_w(relative(0.9)))
            .when_some(name, |this, name| {
                this.child(
                    div()
                        .type_style(&TypeStyle {
                            weight: t.font.weight.semibold,
                            ..t.text.supporting
                        })
                        .text_color(t.color.text_secondary.hsla())
                        .mb(px(t.space.s1))
                        .child(wrapped_text(name)),
                )
            })
            .child(parts)
            .children(self.metadata.filter(|_| !system));
        let content = publish_scoped(context, column);
        let gap = match density {
            ChatDensity::Compact => t.space.s1_5,
            ChatDensity::Balanced => t.space.s2,
            ChatDensity::Spacious => t.space.s3,
        };
        let row = MessageRow {
            avatar: self
                .avatar
                .filter(|_| !system)
                .map(|avatar| div().flex_none().child(avatar)),
            content,
            reversed: sender == ChatMessageSender::User,
            centered: system,
            gap: px(gap),
            named,
            name_height: px(t.space.s5),
        };
        let style = self.style;
        let message = div()
            .id(self.id.clone())
            .role(Role::Article)
            .aria_label(label)
            .flex()
            .w_full()
            .child(row)
            .map(|mut this| {
                this.style().refine(&style);
                this
            })
            .into_any_element();
        match places {
            Some(places) => Placed {
                id: self.id,
                places,
                child: message,
            }
            .into_any_element(),
            None => message,
        }
    }
}

/// A message's avatar beside its content. The avatar starts at the first
/// bubble when that one has a name above it, which is only known once the
/// content has rendered: so the content is laid out first.
struct MessageRow {
    avatar: Option<crate::mirror::Div>,
    content: AnyElement,
    reversed: bool,
    centered: bool,
    gap: Pixels,
    named: Rc<Cell<bool>>,
    name_height: Pixels,
}

impl Element for MessageRow {
    type RequestLayoutState = Option<AnyElement>;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let content = std::mem::replace(&mut self.content, gpui::Empty.into_any_element());
        self.content = mirror::child(content);
        let content = self.content.request_layout(window, cx);
        let offset = if self.named.get() {
            self.name_height
        } else {
            px(0.0)
        };
        let mut avatar = self
            .avatar
            .take()
            .map(|avatar| mirror::child(avatar.mt(offset).into_any_element()));
        let ids = avatar
            .as_mut()
            .map(|avatar| avatar.request_layout(window, cx))
            .into_iter()
            .chain([content])
            .collect::<Vec<_>>();
        let mut style = Style {
            display: Display::Flex,
            flex_direction: if self.reversed {
                FlexDirection::RowReverse
            } else {
                FlexDirection::Row
            },
            align_items: Some(AlignItems::FlexStart),
            justify_content: self.centered.then_some(gpui::JustifyContent::Center),
            gap: size(self.gap.into(), self.gap.into()),
            ..Style::default()
        };
        style.size.width = relative(1.0).into();
        style.min_size.width = px(0.0).into();
        (window.request_layout(style, ids, cx), avatar)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        avatar: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) {
        mirror::inside(bounds, || {
            if let Some(avatar) = avatar {
                avatar.prepaint(window, cx);
            }
            self.content.prepaint(window, cx);
        });
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        avatar: &mut Self::RequestLayoutState,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(avatar) = avatar {
            avatar.paint(window, cx);
        }
        self.content.paint(window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder_sets_each_option() {
        let message = ChatMessage::new("m", ChatMessageSender::User)
            .avatar("A")
            .name("Ada")
            .metadata("2:30 PM")
            .density(ChatDensity::Compact)
            .child("Hello");
        assert_eq!(message.sender, ChatMessageSender::User);
        assert!(message.avatar.is_some());
        assert_eq!(message.name.as_deref(), Some("Ada"));
        assert!(message.metadata.is_some());
        assert_eq!(message.density, Some(ChatDensity::Compact));
        assert_eq!(message.children.len(), 1);
    }
}
