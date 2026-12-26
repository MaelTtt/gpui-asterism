use gpui::{
    AnyElement, App, Bounds, ContentMask, Display, Element, ElementId, Entity, FlexDirection,
    GlobalElementId, InspectorElementId, IntoElement, LayoutId, Overflow, ParentElement as _,
    Pixels, Style, Styled as _, Window,
    base::motion::{self, Transition},
    div, point, px,
};

use crate::theme::ActiveTheme as _;

/// The timing of Astryx's `animatedLayout`: the theme's move curve over its
/// medium duration. Under reduced motion the change lands at once.
pub(super) fn layout_transition(cx: &App) -> Transition {
    let motion = cx.tokens().motion;
    Transition::new(motion.duration.medium).ease(move |p| motion.ease.r#move.ease(p))
}

/// Shows the top `shown` share of its child, as Astryx's grid row growing
/// from `0fr` to `1fr`. A closed child still takes its width, as there, but
/// is out of reach of the pointer, Tab and assistive technology.
pub(super) struct Unfold {
    shown: f32,
    /// Whether a fully shown child may draw past its box.
    spills: bool,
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
        let shown = Self::share(id, open, window, cx);
        Self::at(id, shown, child, window, cx)
    }

    /// The share of its child [`new`](Self::new) shows, for a caller that
    /// leaves out a closed child: at 0 while `open`, the child has yet to be
    /// measured and must be drawn.
    pub(super) fn share(id: &ElementId, open: bool, window: &mut Window, cx: &mut App) -> f32 {
        let motion = cx.tokens().motion;
        motion::transition(
            ElementId::from((id.clone(), "unfold")),
            if open { 1.0 } else { 0.0 },
            Transition::new(motion.duration.medium).ease(move |p| motion.ease.standard.ease(p)),
            window,
            cx,
        )
    }

    /// `child` with its `shown` share unfolded, timed by the caller.
    pub(super) fn at(
        id: &ElementId,
        shown: f32,
        child: impl IntoElement,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let height =
            window.use_keyed_state(ElementId::from((id.clone(), "height")), cx, |_, _| px(0.0));
        Self {
            shown,
            spills: false,
            height,
            child: child.into_any_element(),
        }
    }

    /// A child that fades in as it unfolds, as content revealed by Astryx's
    /// `animatedLayout`.
    pub(super) fn faded(
        id: &ElementId,
        shown: f32,
        child: impl IntoElement,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let child = div()
            .flex()
            .flex_col()
            .flex_none()
            .opacity(shown.clamp(0.0, 1.0))
            .child(child);
        Self::at(id, shown, child, window, cx)
    }

    /// Clips the child only while it folds or unfolds, so the focus rings
    /// around its controls show whole once it is open.
    pub(super) fn spills_open(mut self) -> Self {
        self.spills = true;
        self
    }

    fn closed(&self) -> bool {
        self.shown <= 0.0
    }

    fn mask(&self, bounds: Bounds<Pixels>) -> Option<ContentMask<Pixels>> {
        (!self.spills || self.shown < 1.0).then_some(ContentMask { bounds })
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
            window.with_content_mask(self.mask(bounds), |window| {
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
            window.with_content_mask(self.mask(bounds), |window| {
                self.child.paint(window, cx);
            });
        }
    }
}
