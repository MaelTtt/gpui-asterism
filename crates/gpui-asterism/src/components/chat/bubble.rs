use gpui::{
    AnyElement, App, Corners, IntoElement, Length, ParentElement, Pixels, Refineable as _,
    RenderOnce, Size, StyleRefinement, Styled, Window, canvas, fill, prelude::FluentBuilder as _,
    px, relative,
};

use crate::mirror::{div, turned_corners};

use super::{ChatDensity, ChatMessageSender, MessageContext};
use crate::{
    AsterismStyled as _,
    aria::read_as,
    components::{
        astryx_values,
        search_list::plain_text,
        wrapped_text::{read_content, wrapped_content},
    },
    container::current_scoped,
    theme::{ActiveTheme as _, ColorExt as _},
};

/// A bubble is at most this share of its message's width, or
/// [`MAX_WIDTH_FLOOR`] when that is wider (`maxWidth: 'max(80%, 280px)'` in
/// Astryx's ChatMessageBubble.tsx).
const MAX_WIDTH: f32 = 0.8;
const MAX_WIDTH_FLOOR: f32 = 280.0;

/// The look of a [`ChatMessageBubble`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ChatMessageBubbleVariant {
    #[default]
    Filled,
    /// No background, but the same inline padding, so its content lines up
    /// with the filled bubbles' text.
    Ghost,
}

astryx_values!(ChatMessageBubbleVariant { Filled => "filled", Ghost => "ghost" });

/// Where a [`ChatMessageBubble`] stands among bubbles sent one after the
/// other: the corners between them, on the sender's side, are tighter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChatBubbleGroup {
    First,
    Middle,
    Last,
}

astryx_values!(ChatBubbleGroup { First => "first", Middle => "middle", Last => "last" });

/// The bubble around a message's text, as Astryx's `ChatMessageBubble`. It
/// takes its side and density from the [`ChatMessage`](crate::ChatMessage)
/// around it.
///
/// A bubble is as wide as its content, up to 80% of the message or 280
/// pixels. [`width`](Self::width) replaces that cap: a ghost bubble with a
/// width of `relative(1.0)` gives a card or an attachment the whole message.
#[derive(IntoElement)]
pub struct ChatMessageBubble {
    variant: ChatMessageBubbleVariant,
    name: Option<AnyElement>,
    metadata: Option<AnyElement>,
    group: Option<ChatBubbleGroup>,
    width: Option<Length>,
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl Default for ChatMessageBubble {
    fn default() -> Self {
        Self::new()
    }
}

impl ChatMessageBubble {
    pub fn new() -> Self {
        Self {
            variant: ChatMessageBubbleVariant::default(),
            name: None,
            metadata: None,
            group: None,
            width: None,
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    #[must_use]
    pub fn variant(mut self, variant: ChatMessageBubbleVariant) -> Self {
        self.variant = variant;
        self
    }

    /// The sender's name, above the bubble and in line with its text. Put it
    /// on a message's first bubble.
    #[must_use]
    pub fn name(mut self, name: impl IntoElement) -> Self {
        self.name = Some(name.into_any_element());
        self
    }

    /// Shown below the bubble and in line with its text, usually a
    /// [`ChatMessageMetadata`](crate::ChatMessageMetadata). Put it on a
    /// message's last bubble.
    #[must_use]
    pub fn metadata(mut self, metadata: impl IntoElement) -> Self {
        self.metadata = Some(metadata.into_any_element());
        self
    }

    /// The bubble's place in a run of them; a bubble on its own has none.
    #[must_use]
    pub fn group(mut self, group: ChatBubbleGroup) -> Self {
        self.group = Some(group);
        self
    }

    /// The bubble's width, in place of the cap on its content's.
    #[must_use]
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = Some(width.into());
        self
    }
}

impl ParentElement for ChatMessageBubble {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for ChatMessageBubble {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// A bubble's corner radii: top-left, top-right, bottom-right, bottom-left.
fn corners(
    sender: ChatMessageSender,
    group: Option<ChatBubbleGroup>,
    full: f32,
    tight: f32,
) -> [f32; 4] {
    let (top, bottom) = match group {
        None => (full, full),
        Some(ChatBubbleGroup::First) => (full, tight),
        Some(ChatBubbleGroup::Middle) => (tight, tight),
        Some(ChatBubbleGroup::Last) => (tight, full),
    };
    if sender == ChatMessageSender::User {
        [full, top, bottom, full]
    } else {
        [top, full, full, bottom]
    }
}

/// `radii` scaled down together until the two along each side of a box of
/// `size` fit it, as CSS does. GPUI caps each corner on its own, which would
/// leave a tight corner beside capped ones larger than Chrome draws it.
fn fit(radii: [f32; 4], size: Size<Pixels>) -> [f32; 4] {
    let (width, height) = (f32::from(size.width), f32::from(size.height));
    let [tl, tr, br, bl] = radii;
    let scale = [
        (width, tl + tr),
        (height, tr + br),
        (width, br + bl),
        (height, bl + tl),
    ]
    .into_iter()
    .filter(|(_, corners)| *corners > 0.0)
    .fold(1.0_f32, |scale, (side, corners)| scale.min(side / corners));
    radii.map(|radius| radius * scale)
}

impl RenderOnce for ChatMessageBubble {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        let context = current_scoped::<MessageContext>(cx);
        let (sender, density) = context.as_ref().map_or_else(Default::default, |message| {
            (message.sender, message.density)
        });
        if let Some(message) = &context
            && self.name.is_some()
        {
            message.named.set(true);
        }
        let ghost = self.variant == ChatMessageBubbleVariant::Ghost;
        let (block, inline) = match density {
            ChatDensity::Compact | ChatDensity::Balanced => (t.space.s3, t.space.s4),
            ChatDensity::Spacious => (t.space.s4, t.space.s5),
        };
        let full = if density == ChatDensity::Compact {
            t.radius.container
        } else {
            t.radius.chat
        };
        let radii = corners(sender, self.group, full, t.radius.inner);
        let mut style = self.style;
        let background = style
            .background
            .take()
            .or_else(|| (!ghost).then(|| t.color.neutral.hsla().into()));
        let bubble = div()
            .flex()
            .flex_col()
            .min_w_0()
            .px(px(inline))
            .when(!ghost, |this| this.py(px(block)))
            .map(|this| {
                if self.group.is_none() {
                    return this.rounded(px(full)).when_some(background, Styled::bg);
                }
                let Some(background) = background.and_then(|fill| fill.color()) else {
                    return this;
                };
                this.relative().child(
                    canvas(
                        |_, _, _| {},
                        move |bounds, (), window, _| {
                            let [tl, tr, br, bl] = fit(radii, bounds.size).map(px);
                            let corners = turned_corners(Corners {
                                top_left: tl,
                                top_right: tr,
                                bottom_right: br,
                                bottom_left: bl,
                            });
                            window.paint_quad(fill(bounds, background).corner_radii(corners));
                        },
                    )
                    .absolute()
                    .inset_0(),
                )
            })
            .font_stack(cx.theme().body_font())
            .type_style(&t.text.body)
            .text_color(t.color.text_primary.hsla())
            .children(self.children.into_iter().map(|mut child| {
                let text = plain_text(&mut child).filter(|_| window.is_a11y_active());
                let child = wrapped_content(child);
                match text {
                    Some(text) => read_as(div().child(child), &text, None, window, cx),
                    None => child,
                }
            }));
        let place = |this: crate::mirror::Div| match sender {
            ChatMessageSender::User => this.justify_end(),
            ChatMessageSender::Assistant => this.justify_start(),
            ChatMessageSender::System => this.justify_center(),
        };
        let bubble = match self.width {
            Some(width) => bubble.w(width).flex_none(),
            // Outside a message a bubble is a block, as wide as its cap.
            None if context.is_none() => bubble.flex_1(),
            None => bubble,
        }
        .map(|mut this| {
            this.style().refine(&style);
            this
        });
        let line = place(div().flex().w_full().min_w_0());
        let bubble = if self.width.is_some() {
            line.child(bubble)
        } else {
            // CSS `max-width: max(80%, 280px)`, and never wider than the
            // line: a basis of 280 pixels that may shrink, but not under
            // the share.
            line.child(
                place(div().flex())
                    .flex_basis(px(MAX_WIDTH_FLOOR))
                    .min_w(relative(MAX_WIDTH))
                    .child(bubble),
            )
        };
        // A name and metadata sit closer to the bubble than its message's
        // parts do to each other.
        let pull = px(-t.space.s1_5);
        let align = |this: crate::mirror::Div| match sender {
            ChatMessageSender::User => this.items_end(),
            ChatMessageSender::Assistant => this.items_start(),
            ChatMessageSender::System => this.items_center(),
        };
        align(div().flex().flex_col())
            .w_full()
            .min_w_0()
            .when(context.is_some(), |this| this.gap(px(density.part_gap(&t))))
            .when_some(self.name, |this, name| {
                this.child(
                    div()
                        .flex()
                        .items_center()
                        .max_w_full()
                        .h(px(t.space.s5))
                        .px(px(inline))
                        .mb(pull)
                        .child(read_content(name, window, cx)),
                )
            })
            .child(bubble)
            .when_some(self.metadata, |this, metadata| {
                this.child(
                    div()
                        .max_w_full()
                        .px(px(inline))
                        .mt(pull)
                        .child(read_content(metadata, window, cx)),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder_sets_each_option() {
        let bubble = ChatMessageBubble::new()
            .variant(ChatMessageBubbleVariant::Ghost)
            .name("Ada")
            .metadata("2:30 PM")
            .group(ChatBubbleGroup::Middle)
            .width(px(320.0))
            .child("Hello");
        assert_eq!(bubble.variant, ChatMessageBubbleVariant::Ghost);
        assert!(bubble.name.is_some());
        assert!(bubble.metadata.is_some());
        assert_eq!(bubble.group, Some(ChatBubbleGroup::Middle));
        assert_eq!(bubble.width, Some(px(320.0).into()));
        assert_eq!(bubble.children.len(), 1);
    }

    #[test]
    fn corners_that_do_not_fit_shrink_together() {
        let size = |width, height| gpui::size(px(width), px(height));
        let radii = [28.0, 28.0, 28.0, 6.0];
        assert_eq!(fit(radii, size(200.0, 56.0)), radii);
        let [tl, tr, br, bl] = fit(radii, size(200.0, 44.0));
        assert_eq!([tl, tr, br], [22.0; 3]);
        assert!((bl - 4.714).abs() < 1e-3);
        assert_eq!(fit([0.0; 4], size(200.0, 44.0)), [0.0; 4]);
    }

    #[test]
    fn a_run_of_bubbles_tightens_the_corners_between_them() {
        use ChatBubbleGroup::{First, Last, Middle};
        use ChatMessageSender::{Assistant, User};
        let corners = |sender, group| corners(sender, group, 12.0, 4.0);
        assert_eq!(corners(User, None), [12.0; 4]);
        assert_eq!(corners(User, Some(First)), [12.0, 12.0, 4.0, 12.0]);
        assert_eq!(corners(User, Some(Middle)), [12.0, 4.0, 4.0, 12.0]);
        assert_eq!(corners(User, Some(Last)), [12.0, 4.0, 12.0, 12.0]);
        assert_eq!(corners(Assistant, Some(First)), [12.0, 12.0, 12.0, 4.0]);
        assert_eq!(corners(Assistant, Some(Middle)), [4.0, 12.0, 12.0, 4.0]);
        assert_eq!(corners(Assistant, Some(Last)), [4.0, 12.0, 12.0, 12.0]);
    }
}
