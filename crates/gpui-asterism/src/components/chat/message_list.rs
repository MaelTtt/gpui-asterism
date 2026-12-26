use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, Entity, InteractiveElement as _, IntoElement, ParentElement,
    Refineable as _, RenderOnce, Role, StatefulInteractiveElement as _, StyleRefinement, Styled,
    Task, Window, accesskit::Live, base::TestSupportExt as _, canvas, prelude::FluentBuilder as _,
    px,
};

use crate::{aria::Aria as _, mirror::div};

use super::{
    ChatDensity, ListContext,
    layout::Conversation,
    virtual_messages::{BuildMessage, VirtualMessages},
};
use crate::{
    components::{SpacingStep, Spinner, SpinnerSize, focus::ControlFocus},
    container::{current_scoped, publish_scoped},
    theme::ActiveTheme as _,
};

type LoadOlder = Rc<dyn Fn(&mut Window, &mut App) -> Task<()>>;

/// The messages of a conversation, as Astryx's `ChatMessageList`: a column
/// of [`ChatMessage`](crate::ChatMessage)s and
/// [`ChatSystemMessage`](crate::ChatSystemMessage)s spaced by its
/// [density](ChatDensity), which they take too.
///
/// A short conversation sits at the bottom of the room the list has, just
/// above a composer; [`align_top`](Self::align_top) starts it at the top.
/// The list does not scroll by itself: put it in a
/// [`ScrollableArea`](crate::ScrollableArea).
#[derive(IntoElement)]
pub struct ChatMessageList {
    id: ElementId,
    density: ChatDensity,
    gap: Option<SpacingStep>,
    align_top: bool,
    streaming: bool,
    empty_state: Option<AnyElement>,
    on_scroll_to_top: Option<LoadOlder>,
    children: Vec<AnyElement>,
    virtual_messages: Option<(Vec<ElementId>, BuildMessage)>,
    style: StyleRefinement,
}

impl ChatMessageList {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            density: ChatDensity::default(),
            gap: None,
            align_top: false,
            streaming: false,
            empty_state: None,
            on_scroll_to_top: None,
            children: Vec::new(),
            virtual_messages: None,
            style: StyleRefinement::default(),
        }
    }

    /// The messages of a long conversation, after any children: `message`
    /// builds the one at an index of `ids`, and is asked only for those in
    /// view, a few past them, the last one and the one holding focus. Each
    /// may have a height of its own.
    ///
    /// Give each message an id that stays its own when older ones are added
    /// before it, such as the one your data has. The list measures them all
    /// once, and again when its width or the theme changes. A message out of
    /// view keeps the height it had there.
    ///
    /// What a message keeps to itself is lost once it is well out of view: a
    /// [`Collapsible`](crate::Collapsible) goes back to how it starts, unless
    /// your view holds whether it is open, and text selected in it is no
    /// longer copied. A screen reader still gets every message.
    ///
    /// ```no_run
    /// # use gpui_asterism::*;
    /// # let messages: std::rc::Rc<Vec<(u64, SharedString)>> = Default::default();
    /// let ids: Vec<_> = messages.iter().map(|(id, _)| *id).collect();
    /// ChatMessageList::new("messages").virtual_messages(ids, move |index, _, _| {
    ///     let (id, text) = &messages[index];
    ///     ChatMessage::new(*id, ChatMessageSender::Assistant)
    ///         .child(Markdown::new("text", text.clone()))
    /// });
    /// ```
    #[must_use]
    pub fn virtual_messages<E: IntoElement>(
        mut self,
        ids: impl IntoIterator<Item = impl Into<ElementId>>,
        message: impl Fn(usize, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        let ids = ids.into_iter().map(Into::into).collect();
        let build: BuildMessage =
            Box::new(move |index, window, cx| message(index, window, cx).into_any_element());
        self.virtual_messages = Some((ids, build));
        self
    }

    /// The spacing of the list and of the messages in it.
    #[must_use]
    pub fn density(mut self, density: ChatDensity) -> Self {
        self.density = density;
        self
    }

    /// The gap between messages, over the density's.
    #[must_use]
    pub fn gap(mut self, gap: SpacingStep) -> Self {
        self.gap = Some(gap);
        self
    }

    /// Start a short conversation at the top instead of the bottom.
    #[must_use]
    pub fn align_top(mut self, align_top: bool) -> Self {
        self.align_top = align_top;
        self
    }

    /// A message is still being written: the list tells assistive technology
    /// that it is busy, so a screen reader may wait for the whole message.
    #[must_use]
    pub fn streaming(mut self, streaming: bool) -> Self {
        self.streaming = streaming;
        self
    }

    /// Shown in the middle of a list without messages.
    #[must_use]
    pub fn empty_state(mut self, empty_state: impl IntoElement) -> Self {
        self.empty_state = Some(empty_state.into_any_element());
        self
    }

    /// Called each time the top of the list comes into view, to load older
    /// messages. The list shows a spinner there until the task is done.
    /// `cx.processor` makes one from a method of your view.
    #[must_use]
    pub fn on_scroll_to_top(
        mut self,
        load: impl Fn((), &mut Window, &mut App) -> Task<()> + 'static,
    ) -> Self {
        self.on_scroll_to_top = Some(Rc::new(move |window, cx| load((), window, cx)));
        self
    }
}

impl ParentElement for ChatMessageList {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for ChatMessageList {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Whether the top of a list is in view, and the older messages on their
/// way since it came.
#[derive(Default)]
struct Top {
    in_view: bool,
    loading: Option<Task<()>>,
}

impl Top {
    /// Notes whether the top is in view, and loads when it just came.
    fn seen(state: &Entity<Self>, in_view: bool, load: LoadOlder, window: &Window, cx: &mut App) {
        let came = state.update(cx, |top, _| {
            let came = in_view && !top.in_view && top.loading.is_none();
            top.in_view = in_view;
            came
        });
        if !came {
            return;
        }
        let state = state.downgrade();
        window.defer(cx, move |window, cx| {
            let task = load(window, cx);
            let _ = state.update(cx, |top, cx| {
                top.loading = Some(cx.spawn(async move |top, cx| {
                    task.await;
                    let _ = top.update(cx, |top: &mut Self, cx| {
                        top.loading = None;
                        cx.notify();
                    });
                }));
                cx.notify();
            });
        });
    }
}

impl RenderOnce for ChatMessageList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        let focus = ControlFocus::new(&self.id, false, window, cx);
        if let Some(conversation) = current_scoped::<Conversation>(cx) {
            *conversation.focus.borrow_mut() = Some(focus.handle.clone());
        }
        let (gap, block, inline) = match self.density {
            ChatDensity::Compact => (t.space.s2, t.space.s2, t.space.s3),
            ChatDensity::Balanced => (t.space.s4, t.space.s4, t.space.s4),
            ChatDensity::Spacious => (t.space.s6, t.space.s6, t.space.s6),
        };
        let gap = self.gap.map_or(gap, |gap| gap.px(&t));
        let top = self.on_scroll_to_top.map(|load| {
            let state =
                window.use_keyed_state(ElementId::from((self.id.clone(), "top")), cx, |_, _| {
                    Top::default()
                });
            (load, state)
        });
        let loading = top
            .as_ref()
            .is_some_and(|(_, state)| state.read(cx).loading.is_some());
        let spinner = loading.then(|| {
            div()
                .flex()
                .justify_center()
                .py(px(t.space.s3))
                .child(Spinner::new((self.id.clone(), "loading")).size(SpinnerSize::Md))
        });
        let messages = self
            .virtual_messages
            .filter(|(ids, _)| !ids.is_empty())
            .map(|(ids, build)| {
                let id = ElementId::from((self.id.clone(), "virtual"));
                VirtualMessages::new(id, ids, gap, self.density, build, cx)
            });
        let empty = self.children.is_empty() && messages.is_none();
        let inner = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .gap(px(gap))
            .py(px(block))
            .px(px(inline))
            .when_some(top, |this, (load, state)| {
                this.child(
                    canvas(
                        move |bounds, window, cx| {
                            let view = window.content_mask().bounds;
                            let in_view =
                                bounds.top() >= view.top() && bounds.top() <= view.bottom();
                            Top::seen(&state, in_view, load, window, cx);
                        },
                        |_, (), _, _| {},
                    )
                    .flex_none()
                    .w_full()
                    .h_0(),
                )
            })
            .children(spinner)
            // Astryx's spacer is a row of its own, with the gap after it.
            .when(!self.align_top, |this| this.child(div().flex_1().min_h_0()))
            .children(self.children)
            .children(messages)
            .when_some(self.empty_state.filter(|_| empty), |this, empty_state| {
                this.child(
                    div()
                        .flex()
                        .flex_1()
                        .min_h_0()
                        .items_center()
                        .justify_center()
                        .child(empty_state),
                )
            });
        let (style, streaming) = (self.style, self.streaming);
        let list = div()
            .id(self.id)
            .test_support()
            .role(Role::Log)
            .aria(move |node| {
                node.set_live(Live::Polite);
                if streaming {
                    node.set_busy();
                }
            })
            .track_focus(&focus.handle.clone().tab_stop(true))
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            // GPUI's narrowest text is a whole unwrapped line.
            .min_w_0()
            .child(inner)
            // The area around the list clips it, so the ring is inside.
            .children(focus.inset_ring(&t, t.focus.outline_color, 0.0))
            .map(|mut this| {
                this.style().refine(&style);
                this
            });
        publish_scoped(
            ListContext {
                density: self.density,
            },
            list,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder_sets_each_option() {
        let list = ChatMessageList::new("log")
            .density(ChatDensity::Spacious)
            .gap(SpacingStep::S2)
            .align_top(true)
            .streaming(true)
            .empty_state("No messages")
            .on_scroll_to_top(|(), _, _| Task::ready(()))
            .child("Hello");
        assert_eq!(list.density, ChatDensity::Spacious);
        assert_eq!(list.gap, Some(SpacingStep::S2));
        assert!(list.align_top && list.streaming);
        assert!(list.empty_state.is_some());
        assert!(list.on_scroll_to_top.is_some());
        assert_eq!(list.children.len(), 1);
    }
}
