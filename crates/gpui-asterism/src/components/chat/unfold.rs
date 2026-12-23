use gpui::{
    AnyElement, App, Bounds, ContentMask, Display, Element, ElementId, Entity, FlexDirection,
    GlobalElementId, InspectorElementId, IntoElement, LayoutId, Overflow, Pixels, Style, Window,
    base::motion::{self, Transition},
    point, px,
};

use crate::theme::ActiveTheme as _;

/// Shows the top `shown` share of its child, as Astryx's grid row growing
/// from `0fr` to `1fr`. A closed child still takes its width, as there, but
/// is out of reach of the pointer, Tab and assistive technology.
pub(super) struct Unfold {
    shown: f32,
    /// The child's height in the last frame.
    height: Entity<Pixels>,
    child: AnyElement,
}

impl Unfold {
    /// `child` unfolded when `open`, over Astryx's medium duration from one
    /// to the other.
    pub(super) fn new(
        id: &ElementId,
        open: bool,
        child: impl IntoElement,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let motion = cx.tokens().motion;
        let shown = motion::transition(
            ElementId::from((id.clone(), "unfold")),
            if open { 1.0 } else { 0.0 },
            Transition::new(motion.duration.medium).ease(move |p| motion.ease.standard.ease(p)),
            window,
            cx,
        );
        let height =
            window.use_keyed_state(ElementId::from((id.clone(), "height")), cx, |_, _| px(0.0));
        Self {
            shown,
            height,
            child: child.into_any_element(),
        }
    }

    fn closed(&self) -> bool {
        self.shown <= 0.0
    }
}

impl Element for Unfold {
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
        let child = self.child.request_layout(window, cx);
        let mut style = Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            flex_shrink: 0.0,
            overflow: point(Overflow::Hidden, Overflow::Hidden),
            ..Style::default()
        };
        if self.shown < 1.0 {
            style.size.height = (*self.height.read(cx) * self.shown.max(0.0)).into();
        }
        (window.request_layout(style, [child], cx), child)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        child: &mut LayoutId,
        window: &mut Window,
        cx: &mut App,
    ) {
        let height = window.layout_bounds(*child).size.height;
        self.height.update(cx, |kept, _| *kept = height);
        if !self.closed() {
            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                self.child.prepaint(window, cx);
            });
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut LayoutId,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        if !self.closed() {
            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                self.child.paint(window, cx);
            });
        }
    }
}
