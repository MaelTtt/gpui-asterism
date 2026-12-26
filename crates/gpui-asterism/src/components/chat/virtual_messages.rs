//! A column of messages of any height that builds only those in view.

use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
    ops::Range,
    panic::Location,
    rc::Rc,
};

use asterism_tokens::{Color, Tokens};
use gpui::{
    AnyElement, App, AvailableSpace, Bounds, Display, Element, ElementId, FlexDirection,
    GlobalElementId, InspectorElementId, IntoElement, LayoutId, ParentElement as _, Pixels, Style,
    Styled as _, Window, point, px, size,
};

use crate::{
    container::{Inherited, current_scoped, publish_scoped},
    fade::{current_backdrop, publish_backdrop},
    mirror::{Div, div},
    theme::ActiveTheme as _,
};

use super::{
    ChatDensity, ListContext,
    anchor::{Place, Places},
    layout::Conversation,
};

/// Messages built past each edge of the view: they are there for Tab to move
/// to, and a scroll that follows the pointer finds them ready.
const OVERSCAN: usize = 2;

/// Builds the message at an index.
pub(super) type BuildMessage = Box<dyn Fn(usize, &mut Window, &mut App) -> AnyElement>;

/// The messages `ids` names, `gap` apart. It takes the height of them all,
/// each as tall as when it was last built, so it scrolls in whatever scrolls
/// around it.
///
/// It builds the messages its clip shows, the last one, which may still be
/// written, and the one holding focus; a screen reader gets them all.
pub(super) struct VirtualMessages {
    id: ElementId,
    ids: Vec<ElementId>,
    gap: Pixels,
    density: ChatDensity,
    build: BuildMessage,
    inherited: Inherited,
    backdrop: Color,
    conversation: Option<Conversation>,
    /// Its own layout, once it knows its width.
    layout: Option<LayoutId>,
    /// Those built so far this frame, by index, from the first.
    built: Vec<(usize, AnyElement)>,
}

/// What a message's height follows from, besides what it says.
#[derive(Clone)]
struct Setting {
    width: Pixels,
    rem: Pixels,
    scale: f32,
    density: ChatDensity,
    tokens: Rc<Tokens>,
}

impl PartialEq for Setting {
    fn eq(&self, other: &Self) -> bool {
        self.width == other.width
            && self.rem == other.rem
            && self.scale == other.scale
            && self.density == other.density
            && Rc::ptr_eq(&self.tokens, &other.tokens)
    }
}

/// What the messages keep from one frame to the next.
#[derive(Default)]
struct Kept {
    setting: RefCell<Option<Setting>>,
    heights: RefCell<HashMap<ElementId, Pixels>>,
    /// The messages last in view.
    shown: Cell<(usize, usize)>,
    /// The message holding focus, or a control in it that does.
    focused: RefCell<Option<ElementId>>,
}

impl VirtualMessages {
    pub(super) fn new(
        id: impl Into<ElementId>,
        ids: Vec<ElementId>,
        gap: f32,
        density: ChatDensity,
        build: BuildMessage,
        cx: &App,
    ) -> Self {
        Self {
            id: id.into(),
            ids,
            gap: px(gap),
            density,
            build,
            inherited: Inherited::current(cx),
            backdrop: current_backdrop(cx),
            conversation: current_scoped::<Conversation>(cx),
            layout: None,
            built: Vec::new(),
        }
    }

    fn places(&self) -> Option<&Places> {
        self.conversation.as_ref()?.places.as_ref()
    }

    fn setting(&self, width: Pixels, window: &Window, cx: &App) -> Setting {
        Setting {
            width,
            rem: window.rem_size(),
            scale: window.scale_factor(),
            density: self.density,
            tokens: cx.tokens(),
        }
    }

    /// Message `index`, as wide as the column it is in.
    fn message(&self, index: usize, window: &mut Window, cx: &mut App) -> Div {
        let context = ListContext {
            density: self.density,
        };
        let mut message = publish_scoped(context, (self.build)(index, window, cx));
        if let Some(conversation) = &self.conversation {
            // It is laid out on its own, so its place is noted here.
            let conversation = Conversation {
                places: None,
                ..conversation.clone()
            };
            message = publish_scoped(conversation, message);
        }
        div()
            .flex()
            .flex_col()
            .child(publish_backdrop(self.backdrop, message, cx))
    }

    /// Message `index`, laid out `width` wide. Notes its height.
    fn lay_out(
        &self,
        index: usize,
        width: Pixels,
        kept: &Kept,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let room = size(AvailableSpace::Definite(width), AvailableSpace::MinContent);
        let (message, height) = self.inherited.within(cx, |cx| {
            // On its own an element is as wide as its content.
            let message = self.message(index, window, cx).w(width);
            let mut message = message.into_any_element();
            let height = message.layout_as_root(room, window, cx).height;
            (message, height)
        });
        kept.heights
            .borrow_mut()
            .insert(self.ids[index].clone(), height);
        message
    }

    /// Measures the messages not measured yet, or all of them where
    /// `setting` is not what they were measured in.
    fn measure(&self, setting: Setting, kept: &Kept, window: &mut Window, cx: &mut App) {
        let width = setting.width;
        if kept.setting.borrow().as_ref() != Some(&setting) {
            kept.heights.borrow_mut().clear();
            *kept.setting.borrow_mut() = Some(setting);
        }
        for index in 0..self.ids.len() {
            let is_known = kept.heights.borrow().contains_key(&self.ids[index]);
            if !is_known {
                self.lay_out(index, width, kept, window, cx);
            }
        }
        let mut heights = kept.heights.borrow_mut();
        if heights.len() > self.ids.len() {
            let ids: HashSet<_> = self.ids.iter().collect();
            heights.retain(|id, _| ids.contains(id));
        }
    }

    /// Where each message starts, from the first one's top, and where one
    /// more would.
    fn tops(&self, kept: &Kept) -> Vec<Pixels> {
        let heights = kept.heights.borrow();
        let mut top = Pixels::ZERO;
        let mut tops = Vec::with_capacity(self.ids.len() + 1);
        for id in &self.ids {
            tops.push(top);
            top += heights.get(id).copied().unwrap_or_default() + self.gap;
        }
        tops.push(top);
        tops
    }

    fn kept(id: Option<&GlobalElementId>, window: &mut Window) -> Rc<Kept> {
        window.with_optional_element_state(id, |kept: Option<Option<Rc<Kept>>>, _| {
            let kept = kept.flatten().unwrap_or_default();
            (kept.clone(), Some(kept))
        })
    }

    /// The messages to build where those in `shown` are in view.
    fn wanted(&self, shown: Range<usize>, kept: &Kept, window: &Window) -> Vec<usize> {
        let count = self.ids.len();
        if window.is_a11y_active() {
            return (0..count).collect();
        }
        let focused = kept.focused.borrow();
        let focused = focused
            .as_ref()
            .and_then(|focused| self.ids.iter().position(|id| id == focused));
        messages_built(shown, focused, count)
    }
}

/// The messages that show between `top` and `bottom`, where they start at
/// `tops`, and [`OVERSCAN`] more past each edge.
fn messages_shown(tops: &[Pixels], top: Pixels, bottom: Pixels) -> Range<usize> {
    let count = tops.len().saturating_sub(1);
    if bottom <= top {
        return 0..0;
    }
    let first = tops[..count].partition_point(|start| *start <= top);
    let end = tops[..count].partition_point(|start| *start < bottom);
    let first = first.saturating_sub(1 + OVERSCAN);
    first..(end + OVERSCAN).min(count).max(first)
}

/// `shown`, the focused message and the last one, in order.
fn messages_built(shown: Range<usize>, focused: Option<usize>, count: usize) -> Vec<usize> {
    let mut built: Vec<_> = shown
        .chain(focused)
        .chain(count.checked_sub(1))
        .filter(|index| *index < count)
        .collect();
    built.sort_unstable();
    built.dedup();
    built
}

impl Element for VirtualMessages {
    /// The messages where they lie in the column, while it has no width yet.
    type RequestLayoutState = Vec<LayoutId>;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Vec<LayoutId>) {
        let kept = Self::kept(id, window);
        let width = kept.setting.borrow().as_ref().map(|setting| setting.width);
        let mut style = Style {
            flex_shrink: 0.0,
            ..Style::default()
        };
        let Some(width) = width else {
            // It has no width to measure them at before it is placed: they
            // are all laid out where they go, once.
            let mut ids = Vec::with_capacity(self.ids.len());
            for index in 0..self.ids.len() {
                let message = self.message(index, window, cx).flex_none();
                let mut message = message.into_any_element();
                ids.push(message.request_layout(window, cx));
                self.built.push((index, message));
            }
            style.display = Display::Flex;
            style.flex_direction = FlexDirection::Column;
            style.gap.height = self.gap.into();
            return (window.request_layout(style, ids.iter().copied(), cx), ids);
        };
        self.measure(self.setting(width, window, cx), &kept, window, cx);
        // Those in view may have changed since the last frame, and most
        // likely still are in view.
        let (first, end) = kept.shown.get();
        self.built = self
            .wanted(first..end, &kept, window)
            .into_iter()
            .map(|index| (index, self.lay_out(index, width, &kept, window, cx)))
            .collect();
        let end = self.tops(&kept).last().copied().unwrap_or_default();
        style.size.height = (end - self.gap).max(Pixels::ZERO).into();
        let layout = window.request_layout(style, [], cx);
        self.layout = Some(layout);
        if let Some(places) = self.places()
            && let Some(held) = places.held()
            && let Some(index) = self.ids.iter().position(|id| *id == held)
        {
            places.found(Place {
                id: held,
                layout,
                below: self.tops(&kept)[index],
            });
        }
        (layout, Vec::new())
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        placed: &mut Vec<LayoutId>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let kept = Self::kept(id, window);
        let width = bounds.size.width;
        let setting = self.setting(width, window, cx);
        if !placed.is_empty() {
            let mut heights = kept.heights.borrow_mut();
            for (id, layout) in self.ids.iter().zip(placed.iter()) {
                let height = window.layout_bounds(*layout).size.height;
                heights.insert(id.clone(), height);
            }
            *kept.setting.borrow_mut() = Some(setting);
        } else if kept.setting.borrow().as_ref() != Some(&setting) {
            self.built.clear();
            self.measure(setting, &kept, window, cx);
            window.request_animation_frame();
        }
        let tops = self.tops(&kept);
        let clip = window.content_mask().bounds.intersect(&bounds);
        let shown = if clip.size.width > px(0.0) {
            messages_shown(
                &tops,
                clip.top() - bounds.top(),
                clip.bottom() - bounds.top(),
            )
        } else {
            0..0
        };
        kept.shown.set((shown.start, shown.end));
        let mut ready = std::mem::take(&mut self.built).into_iter().peekable();
        let mut focused = None;
        for index in self.wanted(shown, &kept, window) {
            while ready.next_if(|(built, _)| *built < index).is_some() {}
            let mut message = match ready.next_if(|(built, _)| *built == index) {
                Some((_, message)) => message,
                None => self.lay_out(index, width, &kept, window, cx),
            };
            if let Some(places) = self.places() {
                let height = kept.heights.borrow().get(&self.ids[index]).copied();
                let mut at = bounds;
                at.origin.y += tops[index];
                at.size.height = height.unwrap_or_default();
                if let Some(layout) = self.layout {
                    places.placed(at, window, || Place {
                        id: self.ids[index].clone(),
                        layout,
                        below: tops[index],
                    });
                }
            }
            let focus = if placed.is_empty() {
                let origin = bounds.origin + point(px(0.0), tops[index]);
                message.prepaint_at(origin, window, cx)
            } else {
                message.prepaint(window, cx)
            };
            if focus.is_some() {
                focused = Some(self.ids[index].clone());
            }
            self.built.push((index, message));
        }
        *kept.focused.borrow_mut() = focused;
        // One built only now has another height than it had.
        if self.tops(&kept) != tops {
            window.request_animation_frame();
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Vec<LayoutId>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        for (_, message) in &mut self.built {
            message.paint(window, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_messages_in_view_and_two_past_it_are_shown() {
        // Ten messages, 100 apart.
        let tops: Vec<_> = (0..=10).map(|k| px(k as f32 * 100.0)).collect();
        let shown = |top, bottom| messages_shown(&tops, px(top), px(bottom));
        assert_eq!(shown(0.0, 150.0), 0..4);
        assert_eq!(shown(450.0, 550.0), 2..8);
        assert_eq!(shown(900.0, 1000.0), 7..10);
        assert_eq!(shown(150.0, 150.0), 0..0);
        assert_eq!(messages_shown(&[px(0.0)], px(0.0), px(100.0)), 0..0);
    }

    #[test]
    fn the_focused_and_the_last_message_stay() {
        assert_eq!(messages_built(3..5, None, 10), [3, 4, 9]);
        assert_eq!(messages_built(3..5, Some(1), 10), [1, 3, 4, 9]);
        assert_eq!(messages_built(8..10, Some(9), 10), [8, 9]);
        // Messages since removed.
        assert_eq!(messages_built(3..5, Some(7), 4), [3]);
        assert!(messages_built(0..0, None, 0).is_empty());
    }
}
