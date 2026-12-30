use std::{cell::RefCell, rc::Rc};

use gpui::{
    AnyElement, App, Bounds, ClickEvent, Display, Element, ElementId, FlexDirection, FocusHandle,
    GlobalElementId, InspectorElementId, InteractiveElement as _, IntoElement, KeyDownEvent,
    LayoutId, ParentElement, Pixels, Refineable as _, RenderOnce, ScrollEvent, ScrollHandle,
    SharedString, StatefulInteractiveElement as _, Style, StyleRefinement, Styled, Window,
    base::{
        ElementExt as _, TestSupportExt as _,
        motion::{self, Transition},
    },
    canvas, fill, linear_color_stop, linear_gradient, point,
    prelude::FluentBuilder as _,
    px, relative,
};

use asterism_tokens::Color;

use crate::mirror::div;

use super::{
    ChatDensity,
    anchor::{Anchored, Places},
    follow::{ChatScrollHandle, Follow},
};
use crate::{
    components::{
        Button, ButtonVariant, ScrollAxis,
        icon::{Glyph, current_color_icon},
        scroll_chain::ContainScroll as _,
        scrollable_area::{is_for_a_control, key_scroll},
    },
    container::publish_scoped,
    fade::current_backdrop,
    i18n::translate,
    theme::{ActiveTheme as _, ColorExt as _, shadows},
};

type Handler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Astryx's `messageAreaSpacious` and `dockInnerSpacious`.
const SPACIOUS_WIDTH: f32 = 800.0;
/// Astryx's `styles.emptyState`.
const EMPTY_HEIGHT: f32 = 200.0;
/// The width a labeled scroll button grows to at most (`styles.expanded`).
const LABELED_WIDTH: f32 = 200.0;
/// Astryx's `Icon` at `md`.
const ICON: f32 = 20.0;

/// What a conversation tells the layout around it.
#[derive(Clone)]
pub(super) struct Conversation {
    /// The last [`ChatMessage`](super::ChatMessage) drawn, which each one
    /// notes as it renders, in the order of the conversation.
    pub(super) last: Rc<RefCell<Option<ElementId>>>,
    /// Where the messages are; `None` in a list that notes its own.
    pub(super) places: Option<Places>,
    /// The focus of the list of messages.
    pub(super) focus: Rc<RefCell<Option<FocusHandle>>>,
}

/// A whole conversation, as Astryx's `ChatLayout`: its messages, which
/// scroll, over a composer that stays at the bottom.
///
/// By default it keeps to the newest message while content is added, until
/// the reader scrolls up; scrolling back to the bottom follows again. Away
/// from the bottom a button leads back there, and tells of messages that came
/// since. [`auto_follow`](Self::auto_follow) turns following off, and a
/// [`ChatScrollHandle`] takes it to the bottom from outside.
///
/// Giving the layout another id, such as `("chat", session_id)`, opens the
/// conversation that id names at its bottom.
///
/// It fills its parent, which needs a height.
///
/// ```no_run
/// # use gpui_asterism::*;
/// ChatLayout::new("chat", ChatComposer::new("composer")).child(
///     ChatMessageList::new("messages").child(
///         ChatMessage::new("hello", ChatMessageSender::Assistant)
///             .child(ChatMessageBubble::new().child("How can I help?")),
///     ),
/// );
/// ```
#[derive(IntoElement)]
pub struct ChatLayout {
    id: ElementId,
    composer: AnyElement,
    density: ChatDensity,
    auto_follow: bool,
    scroll_handle: Option<ChatScrollHandle>,
    empty_state: Option<AnyElement>,
    scroll_button: Option<Option<AnyElement>>,
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl ChatLayout {
    /// A conversation over `composer`, typically a
    /// [`ChatComposer`](super::ChatComposer).
    pub fn new(id: impl Into<ElementId>, composer: impl IntoElement) -> Self {
        Self {
            id: id.into(),
            composer: composer.into_any_element(),
            density: ChatDensity::default(),
            auto_follow: true,
            scroll_handle: None,
            empty_state: None,
            scroll_button: None,
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// The room around the composer. `Spacious` also keeps the conversation
    /// to a readable width.
    #[must_use]
    pub fn density(mut self, density: ChatDensity) -> Self {
        self.density = density;
        self
    }

    /// Whether added or grown content moves the conversation to its newest
    /// message (`true` by default). With `false` it still opens at the newest
    /// message, and the button and [`ChatScrollHandle`] still go there, but
    /// content does not move it.
    #[must_use]
    pub fn auto_follow(mut self, follow: bool) -> Self {
        self.auto_follow = follow;
        self
    }

    /// Lets `handle` take the conversation to its bottom, as when the user
    /// sends a message.
    #[must_use]
    pub fn scroll_handle(mut self, handle: &ChatScrollHandle) -> Self {
        self.scroll_handle = Some(handle.clone());
        self
    }

    /// Shown in the middle of a layout without children.
    #[must_use]
    pub fn empty_state(mut self, empty_state: impl IntoElement) -> Self {
        self.empty_state = Some(empty_state.into_any_element());
        self
    }

    /// In place of the button that leads back to the bottom; `None` shows
    /// none.
    #[must_use]
    pub fn scroll_button(mut self, button: Option<impl IntoElement>) -> Self {
        self.scroll_button = Some(button.map(IntoElement::into_any_element));
        self
    }
}

impl ParentElement for ChatLayout {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for ChatLayout {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for ChatLayout {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| Follow::new());
        if let Some(handle) = &self.scroll_handle {
            handle.attach(&state);
        }
        let auto_follow = self.auto_follow;
        let (scroll, glide, held) = state.update(cx, |follow, cx| {
            follow.set_auto_follow(auto_follow);
            follow.before_layout(cx);
            (follow.scroll.clone(), follow.glide.clone(), follow.held())
        });
        let follow = state.read(cx);
        let (offers_bottom, new_messages) = (follow.offers_bottom(), follow.new_messages());
        let spacious = self.density == ChatDensity::Spacious;
        let (dock_inline, dock_end) = match self.density {
            ChatDensity::Compact => (t.space.s2, t.space.s2),
            ChatDensity::Balanced => (t.space.s3, t.space.s3),
            ChatDensity::Spacious => (t.space.s4, t.space.s3),
        };

        let button = self.scroll_button.unwrap_or_else(|| {
            let state = state.clone();
            Some(
                ChatLayoutScrollButton::new((self.id.clone(), "bottom"))
                    .visible(offers_bottom)
                    .when(new_messages, |this| {
                        this.label(translate(cx, "@astryx.chatLayout.newMessages", &[]))
                    })
                    .on_click(move |_, window, cx| Follow::to_bottom(&state, window, cx))
                    .into_any_element(),
            )
        });
        let dock = div()
            .flex()
            .flex_col()
            .children(button)
            .child(
                div()
                    // The conversation still scrolls under the pointer.
                    .block_mouse_except_scroll()
                    .px(px(dock_inline))
                    .pb(px(dock_end))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .w_full()
                            .mx_auto()
                            .when(spacious, |this| this.max_w(px(SPACIOUS_WIDTH)))
                            .child(self.composer),
                    ),
            )
            .into_any_element();

        let places = Places::new(held);
        let conversation = Conversation {
            last: Rc::default(),
            places: Some(places.clone()),
            focus: Rc::default(),
        };
        let list = conversation.focus.clone();
        let empty = self.children.is_empty();
        let keys = scroll.clone();
        let messages = div()
            .id((self.id.clone(), "messages"))
            .flex()
            .flex_col()
            .flex_none()
            .flex_grow(1.0)
            .w_full()
            .mx_auto()
            .when(spacious, |this| {
                this.max_w(px(SPACIOUS_WIDTH)).px(px(t.space.s4))
            })
            .pb(px(t.space.s6))
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                let keystroke = &event.keystroke;
                let modifiers = keystroke.modifiers;
                if modifiers.control || modifiers.alt || modifiers.platform {
                    return;
                }
                let list = list.borrow();
                if let Some(list) = &*list
                    && is_for_a_control(event, list, window)
                {
                    return;
                }
                let page = keys.bounds().size;
                if let Some(offset) = key_scroll(
                    &keystroke.key,
                    modifiers.shift,
                    keys.offset(),
                    keys.max_offset(),
                    point(page.width, page.height),
                    ScrollAxis::Block,
                ) {
                    keys.set_offset(offset);
                    cx.stop_propagation();
                    window.refresh();
                }
            })
            .children(self.children)
            .when_some(self.empty_state.filter(|_| empty), |this, empty_state| {
                this.child(
                    div()
                        .flex()
                        .flex_1()
                        .items_center()
                        .justify_center()
                        .min_h(px(EMPTY_HEIGHT))
                        .child(empty_state),
                )
            });

        let (followed, held, follow) = (state.clone(), state.clone(), state);
        let drawn = conversation.last.clone();
        let style = self.style;
        let selection = (self.id.clone(), "selection");
        let area = div()
            .on_children_prepainted(move |_, window, cx| {
                let last = drawn.borrow().clone();
                if Follow::after_layout(&followed, last, window, cx) {
                    // `refresh` is ignored while the window draws.
                    window.request_animation_frame();
                }
            })
            .id(self.id)
            .test_support()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .size_full()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&scroll)
            .contain_scroll_with(&scroll, &glide)
            .child(wheel_up(move |cx| {
                let now = cx.background_executor().now();
                held.update(cx, |follow, _| follow.hold(now));
            }))
            .child(publish_scoped(conversation, messages))
            .child(Dock {
                child: dock,
                scroll: scroll.clone(),
                veil: Veil::new(self.density, current_backdrop(cx)),
            })
            .show_scrollbar(&scroll)
            .map(|mut this| {
                this.style().refine(&style);
                this
            })
            // Text selected in it leaves out the text beside it.
            .contain_text_selection(selection)
            .into_any_element();
        Anchored {
            follow,
            places,
            child: area,
        }
    }
}

/// Calls `held` when the wheel turns up over the container around it, before
/// that container scrolls.
fn wheel_up(held: impl Fn(&mut App) + 'static) -> impl IntoElement {
    canvas(
        |_, window, _| window.content_mask().bounds,
        move |_, view, window, _| {
            window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
                let up = event.delta.pixel_delta(window.line_height()).y > px(0.0);
                if phase.capture() && up && view.contains(&event.position) {
                    held(cx);
                }
            });
        },
    )
    .absolute()
    .size_0()
}

/// Hides the messages passing beside and under the composer. Astryx blurs
/// them there (`styles.blurLayer`); GPUI has no backdrop filter, so what is
/// behind the layout is painted over them, as strongly as Astryx's mask lets
/// the blur show.
#[derive(Clone, Copy)]
struct Veil {
    height: f32,
    /// How far down it fades in.
    ramp: f32,
    backdrop: Color,
}

impl Veil {
    fn new(density: ChatDensity, backdrop: Color) -> Self {
        let (height, ramp) = match density {
            ChatDensity::Compact => (80.0, 24.0),
            ChatDensity::Balanced => (100.0, 36.0),
            ChatDensity::Spacious => (120.0, 48.0),
        };
        Self {
            height,
            ramp,
            backdrop,
        }
    }

    /// Paints at the bottom of `dock`.
    fn paint(self, dock: Bounds<Pixels>, window: &mut Window) {
        let color = self.backdrop.hsla();
        let top = dock.bottom() - px(self.height);
        let knee = top + px(self.ramp);
        let band = |from: Pixels, to: Pixels| {
            Bounds::from_corners(point(dock.left(), from), point(dock.right(), to))
        };
        window.paint_quad(fill(
            band(top, knee),
            linear_gradient(
                180.0,
                linear_color_stop(color.opacity(0.0), 0.0),
                linear_color_stop(color, 1.0),
            ),
        ));
        window.paint_quad(fill(band(knee, dock.bottom()), color));
    }
}

/// The composer and what lies above it, after the messages in the scrolling
/// column and kept in view at its bottom (`position: sticky`).
struct Dock {
    child: AnyElement,
    scroll: ScrollHandle,
    veil: Veil,
}

impl Element for Dock {
    type RequestLayoutState = ();
    /// Where it is, while messages pass behind it.
    type PrepaintState = Option<Bounds<Pixels>>;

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
    ) -> (LayoutId, ()) {
        let child = self.child.request_layout(window, cx);
        let mut style = Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            flex_shrink: 0.0,
            ..Style::default()
        };
        style.size.width = relative(1.0).into();
        (window.request_layout(style, [child], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        // The container records its bounds before its content prepaints.
        let view = self.scroll.bounds();
        let up = (view.bottom() - bounds.bottom()).min(px(0.0));
        window.with_element_offset(point(px(0.0), up), |window| {
            self.child.prepaint(window, cx);
        });
        (up < px(0.0)).then(|| bounds + point(px(0.0), up))
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        passing: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(dock) = *passing {
            self.veil.paint(dock, window);
        }
        self.child.paint(window, cx);
    }
}

/// The button above a [`ChatLayout`]'s composer that leads back to the
/// bottom, as Astryx's `ChatLayoutScrollButton`. The layout has one of its
/// own; this one is for a layout that scrolls some other way.
///
/// ```
/// # use gpui_asterism::*;
/// ChatLayoutScrollButton::new("bottom")
///     .visible(true)
///     .label("New messages")
///     .on_click(|_, _, _| {});
/// ```
#[derive(IntoElement)]
pub struct ChatLayoutScrollButton {
    id: ElementId,
    visible: bool,
    label: Option<SharedString>,
    on_click: Option<Handler>,
    style: StyleRefinement,
}

impl ChatLayoutScrollButton {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            visible: false,
            label: None,
            on_click: None,
            style: StyleRefinement::default(),
        }
    }

    /// Hidden by default, keeping its room.
    #[must_use]
    pub fn visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    /// Text beside the arrow, such as "New messages".
    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    #[must_use]
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl Styled for ChatLayoutScrollButton {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for ChatLayoutScrollButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        let motion = t.motion;
        let transition = || {
            Transition::new(motion.duration.fast_max).ease(move |p| motion.ease.standard.ease(p))
        };
        let shown = motion::transition(
            ElementId::from((self.id.clone(), "shown")),
            if self.visible { 1.0 } else { 0.0 },
            transition(),
            window,
            cx,
        );
        let size = t.size.element_md;
        let width = motion::transition(
            ElementId::from((self.id.clone(), "width")),
            if self.label.is_some() {
                LABELED_WIDTH
            } else {
                size
            },
            transition(),
            window,
            cx,
        );
        let labeled = self.label.is_some();
        let label = self
            .label
            .unwrap_or_else(|| translate(cx, "@astryx.chatLayoutScrollButton.scrollToBottom", &[]));
        let icons = &cx.theme().astryx().icons;
        let icon = current_color_icon(Glyph::ChevronDown.of(icons), ICON, 0.0);
        let on_click = self.on_click.filter(|_| self.visible);
        let button = Button::new((self.id.clone(), "button"), label)
            .variant(ButtonVariant::Ghost)
            .icon(icon)
            .icon_only(!labeled)
            .radius(t.radius.full)
            .padding_inline([t.space.s2, t.space.s3])
            .outline_hidden()
            // A long label ends in an ellipsis at the pill's edge.
            .flex_shrink_1()
            .min_w_0()
            .when_some(on_click, |this, handler| {
                this.on_click(move |event, window, cx| handler(event, window, cx))
            });
        let pill = div()
            .flex()
            .overflow_hidden()
            .h(px(size))
            .max_w(px(width))
            .rounded(px(t.radius.full))
            .bg(t.color.background_popover.hsla())
            .shadow(shadows(t.shadow.med))
            .opacity(shown)
            .child(button);
        let style = self.style;
        div()
            .flex()
            .justify_center()
            .pb(px(t.space.s3))
            // Gone, it is out of the pointer's and Tab's reach.
            .map(|this| {
                if self.visible || shown > 0.0 {
                    this.child(pill)
                } else {
                    this.child(div().h(px(size)))
                }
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
        let scroll = ChatScrollHandle::new();
        let layout = ChatLayout::new("chat", "composer")
            .density(ChatDensity::Spacious)
            .auto_follow(false)
            .scroll_handle(&scroll)
            .empty_state("No messages")
            .scroll_button(None::<AnyElement>)
            .child("Hello");
        assert_eq!(layout.density, ChatDensity::Spacious);
        assert!(!layout.auto_follow);
        assert!(layout.scroll_handle.is_some());
        assert!(ChatLayout::new("chat", "composer").auto_follow);
        assert!(layout.empty_state.is_some());
        assert!(matches!(layout.scroll_button, Some(None)));
        assert_eq!(layout.children.len(), 1);

        let button = ChatLayoutScrollButton::new("bottom");
        assert!(!button.visible && button.label.is_none());
        let button = button
            .visible(true)
            .label("New messages")
            .on_click(|_, _, _| {});
        assert!(button.visible && button.on_click.is_some());
        assert_eq!(button.label.as_deref(), Some("New messages"));
    }
}
