//! CSS `pointer-events: none`: the pointer reaches neither an element nor
//! what is in it, but what is behind.

use gpui::{
    AnyElement, App, Bounds, ContentMask, Element, ElementId, GlobalElementId, InspectorElementId,
    IntoElement, LayoutId, Pixels, Window, px,
};

/// Lets the pointer through `child` while `through` holds. Unlike a cover, it
/// leaves what the child is in its hover, a tooltip's say.
pub(super) fn pointer_through(through: bool, child: impl IntoElement) -> AnyElement {
    let child = child.into_any_element();
    if through {
        PointerThrough { child }.into_any_element()
    } else {
        child
    }
}

/// The part of the window that shows at an element being prepainted. Its
/// width is the window's where the pointer goes through.
pub(super) fn seen(window: &Window) -> Bounds<Pixels> {
    let mut seen = window.content_mask().bounds;
    if seen.size.width == px(0.0) {
        seen.origin.x = px(0.0);
        seen.size.width = window.viewport_size().width;
    }
    seen
}

/// See [`pointer_through`]. It adds no layout node.
struct PointerThrough {
    child: AnyElement,
}

impl Element for PointerThrough {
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
        // GPUI cuts an element's hit box by the mask it is prepainted in, and
        // its paint by the one it is painted in. The mask keeps its height,
        // from which long content works out the lines it shows.
        let mut bounds = window.content_mask().bounds;
        bounds.size.width = px(0.0);
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            self.child.prepaint(window, cx);
        });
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
