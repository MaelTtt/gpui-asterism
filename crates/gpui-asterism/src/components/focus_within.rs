//! Knowing whether focus is inside some content, to move it on when the
//! content goes away (`utils/focusReturn.ts`).

use gpui::{
    AnyElement, App, Bounds, Element, ElementId, FocusHandle, GlobalElementId, InspectorElementId,
    IntoElement, LayoutId, Pixels, Window,
};

/// Wraps `child` so that `handle` contains the focus inside it. Unlike an
/// element that tracks the handle, it takes no focus from a click.
pub(super) fn focus_within(handle: &FocusHandle, child: impl IntoElement) -> FocusWithin {
    FocusWithin {
        handle: handle.clone(),
        child: child.into_any_element(),
    }
}

/// See [`focus_within`]. It adds no layout node.
pub(super) struct FocusWithin {
    handle: FocusHandle,
    child: AnyElement,
}

impl Element for FocusWithin {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        window.set_focus_handle(&self.handle, cx);
        self.child.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
}
