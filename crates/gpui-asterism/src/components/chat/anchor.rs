//! Keeps the message being read where it is while what is above it changes,
//! as a browser's scroll anchoring does.

use std::{cell::RefCell, rc::Rc};

use gpui::{
    AnyElement, App, Bounds, Element, ElementId, Entity, GlobalElementId, InspectorElementId,
    LayoutId, Pixels, Window,
};

use super::follow::Follow;

/// Where a message is laid out.
#[derive(Clone)]
pub(super) struct Place {
    pub(super) id: ElementId,
    pub(super) layout: LayoutId,
    /// How far down it starts in `layout`.
    pub(super) below: Pixels,
}

impl Place {
    fn top(&self, window: &mut Window) -> Pixels {
        window.layout_bounds(self.layout).top() + self.below
    }
}

/// The messages a conversation draws in one frame.
#[derive(Clone)]
pub(super) struct Places(Rc<RefCell<Messages>>);

struct Messages {
    /// The message read before this frame.
    held: Option<ElementId>,
    found: Option<Place>,
    /// The first message in view.
    first: Option<Place>,
}

impl Places {
    pub(super) fn new(held: Option<ElementId>) -> Self {
        Self(Rc::new(RefCell::new(Messages {
            held,
            found: None,
            first: None,
        })))
    }

    /// The message whose place [`found`](Self::found) is to note.
    pub(super) fn held(&self) -> Option<ElementId> {
        self.0.borrow().held.clone()
    }

    /// Notes where the message that was read is laid out now.
    pub(super) fn found(&self, place: Place) {
        self.0.borrow_mut().found = Some(place);
    }

    /// Notes a message placed at `bounds`, in the order of the conversation.
    pub(super) fn placed(
        &self,
        bounds: Bounds<Pixels>,
        window: &Window,
        place: impl FnOnce() -> Place,
    ) {
        let mut messages = self.0.borrow_mut();
        if messages.first.is_none() && bounds.bottom() > window.content_mask().bounds.top() {
            messages.first = Some(place());
        }
    }
}

/// A message, noted in `places`. It adds no layout node.
pub(super) struct Placed {
    pub(super) id: ElementId,
    pub(super) places: Places,
    pub(super) child: AnyElement,
}

impl Element for Placed {
    type RequestLayoutState = LayoutId;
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
    ) -> (LayoutId, LayoutId) {
        let layout = self.child.request_layout(window, cx);
        if self.places.0.borrow().held.as_ref() == Some(&self.id) {
            self.places.found(Place {
                id: self.id.clone(),
                layout,
                below: Pixels::ZERO,
            });
        }
        (layout, layout)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut LayoutId,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.places.placed(bounds, window, || Place {
            id: self.id.clone(),
            layout: *layout,
            below: Pixels::ZERO,
        });
        self.child.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut LayoutId,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
}

/// The container that scrolls the messages. Before it places them it scrolls
/// by as much as the message being read moved, so no frame shows it
/// elsewhere.
pub(super) struct Anchored {
    pub(super) follow: Entity<Follow>,
    pub(super) places: Places,
    pub(super) child: AnyElement,
}

impl Element for Anchored {
    type RequestLayoutState = LayoutId;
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
    ) -> (LayoutId, LayoutId) {
        let layout = self.child.request_layout(window, cx);
        (layout, layout)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        layout: &mut LayoutId,
        window: &mut Window,
        cx: &mut App,
    ) {
        let top = window.layout_bounds(*layout).top();
        let found = self.places.0.borrow_mut().found.take();
        if let Some(place) = found {
            let start = place.top(window) - top;
            self.follow.update(cx, |follow, _| follow.keep(start));
        }
        self.child.prepaint(window, cx);
        let first = self.places.0.borrow_mut().first.take();
        let anchor = first.map(|place| {
            let start = place.top(window) - top;
            (place.id, start)
        });
        self.follow.update(cx, |follow, _| follow.anchor = anchor);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut LayoutId,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
}
