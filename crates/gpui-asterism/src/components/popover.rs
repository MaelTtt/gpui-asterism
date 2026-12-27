use std::{any::Any, cell::Cell, rc::Rc};

use asterism_tokens::Component;
use gpui::{
    Anchor, AnyElement, App, Bounds, Element, ElementId, Empty, Entity, FocusHandle,
    Focusable as _, GlobalElementId, InspectorElementId, InteractiveElement as _, IntoElement,
    LayoutId, MouseButton, ParentElement as _, Pixels, Point, RenderOnce, SharedString, Size,
    Stateful, StatefulInteractiveElement as _, Styled as _, Window,
    accesskit::HasPopup,
    base::{FocusTrapElement as _, LayoutDirection, actions::Confirm},
    canvas, point,
    prelude::FluentBuilder as _,
    px, relative,
};

use crate::mirror::{Div, div, on_layer};

use super::{
    Button, ButtonVariant, IconButton, SpacingStep, drop_shadows,
    focus::{ControlFocus, is_focus_visible, on_inert},
    menu_hover::MenuHover,
    padding_box,
    scroll_chain::{ContainScroll as _, scroll_handle},
    tooltip::entrance,
};
use crate::{
    components::astryx_values,
    container::{AlignsEdges, publish_scoped},
    fade,
    i18n::translate,
    scope::{scope, scoped_tokens},
    styled::LayerText as _,
    theme::{ActiveTheme as _, ColorExt as _, shadows},
};

/// Which side of its trigger a [`Popover`] opens on. `Start` and `End` are
/// the inline sides, mirrored in right-to-left layouts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PopoverPlacement {
    Above,
    #[default]
    Below,
    Start,
    End,
}

/// Where a [`Popover`] lines up along its trigger's side.
///
/// Above or below the trigger, `Start` lines up the starting edges, `Center`
/// the centers and `End` the ending edges; beside it, `Start` lines up the
/// tops and `End` the bottoms.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PopoverAlignment {
    #[default]
    Start,
    Center,
    End,
}

astryx_values!(PopoverPlacement { Above => "above", Below => "below", Start => "start", End => "end" });
astryx_values!(PopoverAlignment { Start => "start", Center => "center", End => "end" });

/// The popup corner GPUI Kit places at the trigger: the corner of the
/// popover that touches the trigger's side, written left to right (the popup
/// mirrors it for right-to-left layouts). It places a layer until the layer
/// has been measured, after which [`place`] pins it.
pub(crate) fn anchor(placement: PopoverPlacement, alignment: PopoverAlignment) -> Anchor {
    use PopoverAlignment as A;
    use PopoverPlacement as P;
    match (placement, alignment) {
        (P::Below, A::Start) => Anchor::TopLeft,
        (P::Below, A::Center) => Anchor::TopCenter,
        (P::Below, A::End) => Anchor::TopRight,
        (P::Above, A::Start) => Anchor::BottomLeft,
        (P::Above, A::Center) => Anchor::BottomCenter,
        (P::Above, A::End) => Anchor::BottomRight,
        (P::End, _) => Anchor::LeftCenter,
        (P::Start, _) => Anchor::RightCenter,
    }
}

/// The direction of a layer's entrance step, toward its trigger on each
/// axis, mirrored in right-to-left layouts.
pub(crate) fn toward(placement: PopoverPlacement, cx: &App) -> (f32, f32) {
    let rtl = LayoutDirection::global(cx).is_rtl();
    match placement {
        PopoverPlacement::Below => (0.0, -1.0),
        PopoverPlacement::Above => (0.0, 1.0),
        PopoverPlacement::End if !rtl => (-1.0, 0.0),
        PopoverPlacement::Start if rtl => (-1.0, 0.0),
        PopoverPlacement::End | PopoverPlacement::Start => (1.0, 0.0),
    }
}

/// The trigger's bounds and the layer's size, as last painted: what places
/// an anchored layer in the next frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct LayerGeometry {
    pub(crate) trigger: Option<Bounds<Pixels>>,
    pub(crate) size: Option<Size<Pixels>>,
}

/// Where an anchored layer goes this frame.
#[derive(Clone)]
pub(crate) struct Placed {
    /// The bounds the layer is pinned to, once it has been measured: GPUI
    /// Kit clamps its popup into a boundary, so a boundary of the layer's
    /// own size places it exactly.
    pub(crate) boundary: Option<Bounds<Pixels>>,
    /// The side the layer lands on, after any flip.
    pub(crate) side: PopoverPlacement,
    pub(crate) geometry: Entity<LayerGeometry>,
}

impl Placed {
    /// The trigger's width from the last frame (zero before it is painted).
    pub(crate) fn trigger_width(&self, cx: &App) -> Pixels {
        self.geometry
            .read(cx)
            .trigger
            .map_or(px(0.0), |bounds| bounds.size.width)
    }

    /// Whether `point` is over the trigger, as last painted.
    pub(crate) fn over_trigger(&self, point: Point<Pixels>, cx: &App) -> bool {
        self.geometry
            .read(cx)
            .trigger
            .is_some_and(|bounds| bounds.contains(&point))
    }

    /// Notes the trigger's bounds: fill the trigger with it. A move while
    /// the layer is open asks for another frame, to follow it.
    pub(crate) fn measure_trigger(&self, open: bool) -> impl IntoElement + use<> {
        let geometry = self.geometry.clone();
        canvas(
            move |bounds, window, cx| {
                let moved = geometry.update(cx, |geometry, _| {
                    geometry.trigger.replace(bounds) != Some(bounds)
                });
                if moved && open {
                    window.request_animation_frame();
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }

    /// The layer's `surface` where it is placed, `step` away while it enters.
    pub(crate) fn exactly(&self, surface: impl IntoElement, step: (f32, f32)) -> ExactPlace {
        let step = point(px(step.0), px(step.1));
        ExactPlace {
            target: Rc::new(Cell::new(self.boundary.map(|bounds| bounds.origin + step))),
            surface: surface.into_any_element(),
        }
    }

    /// Notes the layer's size: fill the layer's surface with it.
    pub(crate) fn measure_layer(&self) -> impl IntoElement + use<> {
        let geometry = self.geometry.clone();
        canvas(
            move |bounds, window, cx| {
                let resized = geometry.update(cx, |geometry, _| {
                    geometry.size.replace(bounds.size) != Some(bounds.size)
                });
                if resized {
                    window.request_animation_frame();
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }
}

/// A layer's surface at the device pixel nearest `target`, once that is
/// known: GPUI Kit moves a layer to its place by whole pixels
/// (`Positioner::prepaint` in gpui-base), up to half a pixel off, where the
/// browser keeps the fraction.
pub(crate) struct ExactPlace {
    pub(crate) target: Rc<Cell<Option<Point<Pixels>>>>,
    pub(crate) surface: AnyElement,
}

impl Element for ExactPlace {
    type RequestLayoutState = ();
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
    ) -> (LayoutId, ()) {
        (on_layer(|| self.surface.request_layout(window, cx)), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let off = self.target.get().map_or_else(Point::default, |target| {
            window.pixel_snap_point(target) - bounds.origin
        });
        // Farther off, something other than rounding placed the layer.
        let rounded = off.x.abs() <= px(1.0) && off.y.abs() <= px(1.0);
        let off = if rounded { off } else { Point::default() };
        window.with_element_offset(off, |window| self.surface.prepaint(window, cx));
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
        self.surface.paint(window, cx);
    }
}

/// Places the layer keyed by `id` as Astryx's anchored layers
/// (`Layer/useLayer.tsx`), from the last frame's geometry: `gap` from the
/// trigger, `--spacing-4` from each window edge.
pub(crate) fn place(
    id: &ElementId,
    placement: PopoverPlacement,
    alignment: PopoverAlignment,
    gap: f32,
    window: &mut Window,
    cx: &mut App,
) -> Placed {
    let geometry = window.use_keyed_state((id.clone(), "layer-geometry"), cx, |_, _| {
        LayerGeometry::default()
    });
    let measured = *geometry.read(cx);
    let (boundary, side) = match (measured.trigger, measured.size) {
        (Some(trigger), Some(size)) => {
            let (bounds, side) = resolve(
                Layer {
                    trigger,
                    size,
                    viewport: window.viewport_size(),
                    gap: px(gap),
                    gutter: px(cx.tokens().space.s4),
                    rtl: LayoutDirection::global(cx).is_rtl(),
                },
                placement,
                alignment,
            );
            (Some(bounds), side)
        }
        _ => (None, placement),
    };
    Placed {
        boundary,
        side,
        geometry,
    }
}

/// What a layer is placed from.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Layer {
    pub(crate) trigger: Bounds<Pixels>,
    pub(crate) size: Size<Pixels>,
    pub(crate) viewport: Size<Pixels>,
    pub(crate) gap: Pixels,
    pub(crate) gutter: Pixels,
    pub(crate) rtl: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Top,
    Bottom,
    Left,
    Right,
}

/// A physical alignment: `Start` is the left or top edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Edge {
    Start,
    Center,
    End,
}

impl Side {
    fn opposite(self) -> Self {
        match self {
            Side::Top => Side::Bottom,
            Side::Bottom => Side::Top,
            Side::Left => Side::Right,
            Side::Right => Side::Left,
        }
    }

    fn vertical(self) -> bool {
        matches!(self, Side::Top | Side::Bottom)
    }
}

impl Edge {
    fn flipped(self) -> Self {
        match self {
            Edge::Start => Edge::End,
            Edge::Center => Edge::Center,
            Edge::End => Edge::Start,
        }
    }
}

/// The layer's position along one axis, and whether its margin box fits.
fn along(edge: Edge, start: f32, end: f32, size: f32, extent: f32, gutter: f32) -> (f32, bool) {
    match edge {
        // The aligned edge meets the trigger's, held off the window edge by
        // the gutter; the far edge keeps the gutter as its margin.
        Edge::Start => {
            let at = start.max(gutter);
            (at, at + size + gutter <= extent)
        }
        Edge::End => {
            let at = end.min(extent - gutter) - size;
            (at, at >= gutter)
        }
        // `anchor-center`: centered, shifted the least that keeps the gutters.
        Edge::Center => {
            let at = ((start + end - size) / 2.0)
                .min(extent - gutter - size)
                .max(gutter);
            (at, size <= extent - 2.0 * gutter)
        }
    }
}

/// The layer's bounds on `side`, aligned to `edge`, and whether they fit.
fn option(layer: &Layer, side: Side, edge: Edge) -> (Bounds<Pixels>, bool) {
    let f = f32::from;
    let (t, size, gap, gutter) = (layer.trigger, layer.size, f(layer.gap), f(layer.gutter));
    let (vw, vh) = (f(layer.viewport.width), f(layer.viewport.height));
    let (w, h) = (f(size.width), f(size.height));
    let (x, y, fits) = match side {
        Side::Top | Side::Bottom => {
            let (x, fits_x) = along(edge, f(t.left()), f(t.right()), w, vw, gutter);
            let (y, fits_y) = if side == Side::Bottom {
                let y = f(t.bottom()) + gap;
                (y, y + h + gutter <= vh)
            } else {
                let y = f(t.top()) - gap - h;
                (y, y >= gutter)
            };
            (x, y, fits_x && fits_y)
        }
        Side::Left | Side::Right => {
            let (y, fits_y) = along(edge, f(t.top()), f(t.bottom()), h, vh, gutter);
            let (x, fits_x) = if side == Side::Right {
                let x = f(t.right()) + gap;
                (x, x + w + gutter <= vw)
            } else {
                let x = f(t.left()) - gap - w;
                (x, x >= gutter)
            };
            (x, y, fits_x && fits_y)
        }
    };
    (Bounds::new(point(px(x), px(y)), size), fits)
}

/// Resolves a layer's bounds and the side it lands on, trying Astryx's
/// options in its order (`getPositionTryFallbacks`): as asked, flipped
/// across the block axis, the inline axis, both, then slid along its side
/// and the opposite one (centered on the trigger, kept off the edges).
/// When none fits, the layer stays as asked and shifts into the window.
pub(crate) fn resolve(
    layer: Layer,
    placement: PopoverPlacement,
    alignment: PopoverAlignment,
) -> (Bounds<Pixels>, PopoverPlacement) {
    let side = match placement {
        PopoverPlacement::Above => Side::Top,
        PopoverPlacement::Below => Side::Bottom,
        PopoverPlacement::Start if layer.rtl => Side::Right,
        PopoverPlacement::Start => Side::Left,
        PopoverPlacement::End if layer.rtl => Side::Left,
        PopoverPlacement::End => Side::Right,
    };
    let edge = match alignment {
        PopoverAlignment::Center => Edge::Center,
        // Inline alignment mirrors in right-to-left layouts; block does not.
        PopoverAlignment::Start if layer.rtl && side.vertical() => Edge::End,
        PopoverAlignment::Start => Edge::Start,
        PopoverAlignment::End if layer.rtl && side.vertical() => Edge::Start,
        PopoverAlignment::End => Edge::End,
    };
    let flip_block = |(side, edge): (Side, Edge)| {
        if side.vertical() {
            (side.opposite(), edge)
        } else {
            (side, edge.flipped())
        }
    };
    let flip_inline = |(side, edge): (Side, Edge)| {
        if side.vertical() {
            (side, edge.flipped())
        } else {
            (side.opposite(), edge)
        }
    };
    let asked = (side, edge);
    let options = [
        asked,
        flip_block(asked),
        flip_inline(asked),
        flip_inline(flip_block(asked)),
        (side, Edge::Center),
        (side.opposite(), Edge::Center),
    ];
    let landed = options
        .into_iter()
        .find_map(|(side, edge)| {
            let (bounds, fits) = option(&layer, side, edge);
            fits.then_some((bounds, side))
        })
        .unwrap_or_else(|| {
            let (mut bounds, _) = option(&layer, side, edge);
            let gutter = layer.gutter;
            let room = layer.viewport - layer.size;
            bounds.origin.x = bounds.origin.x.min(room.width - gutter).max(gutter);
            bounds.origin.y = bounds.origin.y.min(room.height - gutter).max(gutter);
            (bounds, side)
        });
    let placement = match landed.1 {
        Side::Top => PopoverPlacement::Above,
        Side::Bottom => PopoverPlacement::Below,
        Side::Left if layer.rtl => PopoverPlacement::End,
        Side::Left => PopoverPlacement::Start,
        Side::Right if layer.rtl => PopoverPlacement::Start,
        Side::Right => PopoverPlacement::End,
    };
    (landed.0, placement)
}
type OpenChange = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// The frames after opening that may move focus into the content: the
/// content renders from the frame after the trigger is measured.
pub(super) const FOCUS_IN_FRAMES: u8 = 2;

/// Astryx's visually hidden close button, which shows centered under a
/// layer's surface once `wrapper` holds focus. Clipped to nothing until then
/// rather than made invisible, which would take it out of the Tab order.
pub(super) fn focused_close_button(
    id: ElementId,
    label: SharedString,
    wrapper: &FocusHandle,
    on_close: impl Fn(&mut Window, &mut App) + 'static,
    window: &Window,
    cx: &App,
) -> Div {
    let shown = wrapper.contains_focused(window, cx);
    div()
        .track_focus(wrapper)
        .absolute()
        .left_0()
        .map(|this| {
            if shown {
                this.right_0().top(relative(1.0)).flex().justify_center()
            } else {
                this.top_0().size_0().overflow_hidden()
            }
        })
        .child(
            Button::new(id, label)
                .variant(ButtonVariant::Secondary)
                .on_click(move |_, window, cx| on_close(window, cx)),
        )
}

/// Moves focus from the popover's surface to the content's first tab stop
/// that is not disabled, as Astryx's popover does when it opens: never to
/// the close button that shows only while focused, and with no such stop in
/// the content the surface keeps focus. A control that took focus itself
/// keeps it.
pub(super) fn focus_first_tab_stop(
    surface: FocusHandle,
    close_wrapper: Option<FocusHandle>,
    tries: Rc<Cell<u8>>,
    window: &mut Window,
    cx: &mut App,
) {
    window.defer(cx, move |window, cx| {
        if !surface.is_focused(window) {
            return;
        }
        let mut first = None;
        loop {
            window.focus_next(cx);
            let stop = window.focused(cx);
            let entered = !surface.is_focused(window)
                && surface.contains_focused(window, cx)
                && !close_wrapper
                    .as_ref()
                    .is_some_and(|wrapper| wrapper.contains_focused(window, cx));
            // The Tab order wraps around to the first stop.
            if !entered || stop == first {
                window.focus(&surface, cx);
                return;
            }
            if !on_inert(window) {
                tries.set(FOCUS_IN_FRAMES);
                return;
            }
            first = first.or(stop);
        }
    });
}

/// A layer's `content` with `padding` around it, which scrolls once the two
/// are taller than `cap`. Only then is it clipped, which would cut the focus
/// rings of its controls.
pub(super) fn capped(
    id: ElementId,
    content: Option<AnyElement>,
    cap: Pixels,
    padding: Pixels,
    window: &mut Window,
    cx: &mut App,
) -> Stateful<Div> {
    // The content's own height from the last frame.
    let content_height = window
        .use_keyed_state(id.clone(), cx, |_, _| Rc::new(Cell::new(px(0.0))))
        .read(cx)
        .clone();
    let scrolls = content_height.get() > cap - padding * 2.0;
    let scroll = scroll_handle(&id, window, cx);
    div()
        .id("scroll")
        .flex()
        .flex_col()
        .min_h_0()
        .max_h(cap)
        .p(padding)
        .when(scrolls, |this| {
            this.overflow_y_scroll()
                .track_scroll(&scroll)
                .contain_scroll(&scroll)
        })
        .child(
            div()
                .relative()
                .flex()
                .flex_none()
                .flex_col()
                .children(content)
                .child(
                    canvas(
                        move |bounds, window, _| {
                            let height = bounds.size.height;
                            if content_height.replace(height) != height {
                                window.request_animation_frame();
                            }
                        },
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .size_full(),
                ),
        )
        .show_scrollbar(&scroll)
}

/// What opens a popup. A library button is told what it opens and whether
/// that is open, to announce it; any other element is drawn as it is.
pub(super) struct PopupTrigger {
    draw: Box<dyn FnOnce(HasPopup, bool) -> AnyElement>,
    refuses: bool,
    shrinks: bool,
}

impl PopupTrigger {
    pub(super) fn new<E: IntoElement + 'static>(trigger: E) -> Self {
        fn take<T: 'static>(trigger: &mut dyn Any) -> Option<T> {
            trigger.downcast_mut::<Option<T>>().and_then(Option::take)
        }
        let any: &dyn Any = &trigger;
        let refuses = any
            .downcast_ref::<Button>()
            .map(Button::refuses_press)
            .or_else(|| {
                any.downcast_ref::<IconButton>()
                    .map(IconButton::refuses_press)
            })
            .unwrap_or(false);
        let shrinks = any
            .downcast_ref::<Button>()
            .is_some_and(|button| !button.is_icon_only());
        let draw = Box::new(move |popup, open| {
            let mut trigger = Some(trigger);
            if let Some(button) = take::<Button>(&mut trigger) {
                return button.opens(popup, open).into_any_element();
            }
            if let Some(button) = take::<IconButton>(&mut trigger) {
                return button.opens(popup, open).into_any_element();
            }
            trigger.map_or_else(|| Empty.into_any_element(), IntoElement::into_any_element)
        });
        Self {
            draw,
            refuses,
            shrinks,
        }
    }

    /// Whether the trigger is a button that cuts its label in a tight row.
    pub(super) fn shrinks(&self) -> bool {
        self.shrinks
    }

    /// Whether the trigger is a button that takes no press now, so it opens
    /// nothing either.
    pub(super) fn refuses_press(&self) -> bool {
        self.refuses
    }

    pub(super) fn element(self, popup: HasPopup, open: bool) -> AnyElement {
        (self.draw)(popup, open)
    }
}

/// Keeps a press, Enter and Space on `trigger` from the popup around it.
pub(super) fn refuse_press(trigger: Div) -> Div {
    trigger
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .on_action(|_: &Confirm, _, _| {})
}

/// Content that opens over the page next to its trigger, as Astryx's
/// `Popover`: a raised surface (the popover background, the container
/// radius, the low shadow), at least as wide as the trigger unless given a
/// width.
///
/// Clicking the trigger, or Enter or Space on it, asks to toggle the
/// popover; Escape and a click outside ask to close it. With
/// [`open`](Self::open) the popover is controlled: it shows what `open`
/// says, and [`on_open_change`](Self::on_open_change) reports each request.
/// Opening moves focus into the content and closing gives it back
/// (`gpui-base`'s `Popover`). After the content, Tab reaches a close
/// button that shows below the surface only while it has focus, for
/// keyboard and screen reader users.
///
/// ```no_run
/// # use gpui_asterism::*;
/// Popover::new("filters", Button::new("filters-button", "Filters"))
///     .placement(PopoverPlacement::Below)
///     .content(Checkbox::new("unread", "Unread only").checked(true));
/// ```
#[derive(IntoElement)]
pub struct Popover {
    id: ElementId,
    trigger: PopupTrigger,
    content: Option<AnyElement>,
    placement: PopoverPlacement,
    alignment: PopoverAlignment,
    open: Option<bool>,
    on_open_change: Option<OpenChange>,
    width: Option<Pixels>,
    padding: Option<SpacingStep>,
    light_dismiss: bool,
    close_button: bool,
    close_button_label: Option<SharedString>,
    target: Component,
    fills: bool,
    max_height: Option<Pixels>,
    hover: Option<Entity<MenuHover>>,
}

impl Popover {
    pub fn new(id: impl Into<ElementId>, trigger: impl IntoElement + 'static) -> Self {
        Self {
            id: id.into(),
            trigger: PopupTrigger::new(trigger),
            content: None,
            placement: PopoverPlacement::default(),
            alignment: PopoverAlignment::default(),
            open: None,
            on_open_change: None,
            width: None,
            padding: None,
            light_dismiss: true,
            close_button: true,
            close_button_label: None,
            target: Component::Popover,
            fills: false,
            max_height: None,
            hover: None,
        }
    }

    /// Opens on hover too: `hover` keeps whether it is open. A popover the
    /// pointer opened takes no focus.
    pub(super) fn opens_on_hover(mut self, hover: Entity<MenuHover>) -> Self {
        self.hover = Some(hover);
        self
    }

    /// The theme target of the surface, in place of `astryx-popover`.
    pub(super) fn themed_as(mut self, target: Component) -> Self {
        self.target = target;
        self
    }

    /// Lays the trigger out in a column that takes the width it is given.
    pub(super) fn fills(mut self, fills: bool) -> Self {
        self.fills = fills;
        self
    }

    /// A cap on the surface's height, under the window's own.
    pub(super) fn max_height(mut self, height: Pixels) -> Self {
        self.max_height = Some(height);
        self
    }

    #[must_use]
    pub fn content(mut self, content: impl IntoElement) -> Self {
        self.content = Some(content.into_any_element());
        self
    }

    #[must_use]
    pub fn placement(mut self, placement: PopoverPlacement) -> Self {
        self.placement = placement;
        self
    }

    #[must_use]
    pub fn alignment(mut self, alignment: PopoverAlignment) -> Self {
        self.alignment = alignment;
        self
    }

    /// Shows the popover while `open`, whatever the user does; report
    /// their requests with [`on_open_change`](Self::on_open_change).
    #[must_use]
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    /// Called with the open state the user asks for, by reference so
    /// `cx.listener` fits.
    #[must_use]
    pub fn on_open_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }

    /// A fixed width, which may be narrower than the trigger. Without it the
    /// popover is at least as wide as the trigger. Either way it keeps the
    /// spacing scale's step 4 from each window edge.
    #[must_use]
    pub fn width(mut self, width: impl Into<Pixels>) -> Self {
        self.width = Some(width.into());
        self
    }

    /// Padding inside the surface. Defaults to the spacing scale's
    /// step 3.
    #[must_use]
    pub fn padding(mut self, padding: SpacingStep) -> Self {
        self.padding = Some(padding);
        self
    }

    /// Whether a click outside asks to close the popover (on by default).
    #[must_use]
    pub fn light_dismiss(mut self, light_dismiss: bool) -> Self {
        self.light_dismiss = light_dismiss;
        self
    }

    /// Whether Tab past the content reaches the close button that shows
    /// only while focused (on by default).
    #[must_use]
    pub fn has_close_button(mut self, close_button: bool) -> Self {
        self.close_button = close_button;
        self
    }

    /// The close button's label, already translated; Astryx's
    /// `@astryx.popover.close`, "Close popover", by default (see
    /// [`crate::i18n`]).
    #[must_use]
    pub fn close_button_label(mut self, label: impl Into<SharedString>) -> Self {
        self.close_button_label = Some(label.into());
        self
    }
}

impl RenderOnce for Popover {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let gap = cx.tokens().space.s1;
        let placed = place(&self.id, self.placement, self.alignment, gap, window, cx);
        let hover = self.hover;
        let keeps_focus = hover
            .as_ref()
            .and_then(|hover| hover.read(cx).keeps_focus(window, cx));
        let (open, on_open_change) = match &hover {
            Some(hover) => {
                hover.update(cx, |hover, _| hover.drawn_at(placed.boundary));
                let changed = hover.clone();
                let on_change: OpenChange = Rc::new(move |open, window, cx| {
                    changed.update(cx, |hover, cx| hover.changed(*open, window, cx));
                });
                (Some(hover.read(cx).is_open()), Some(on_change))
            }
            None => {
                let kept = window.use_keyed_state((self.id.clone(), "shows"), cx, |_, _| false);
                let open = self.open.unwrap_or(*kept.read(cx));
                let user = self.on_open_change;
                let on_change: OpenChange = Rc::new(move |open, window, cx| {
                    kept.update(cx, |kept, _| *kept = *open);
                    if let Some(user) = &user {
                        user(open, window, cx);
                    }
                    window.refresh();
                });
                (Some(open), Some(on_change))
            }
        };
        // `gpui-base` opens on the press, as a menu does; Astryx's popover
        // opens on the click, so letting go elsewhere opens nothing. Kept:
        // whether the popover was open as the press began, since that press
        // may have dismissed it already.
        let pressed = window
            .use_keyed_state((self.id.clone(), "pressed"), cx, |_, _| {
                Rc::new(Cell::new(false))
            })
            .read(cx)
            .clone();
        let click = on_open_change
            .clone()
            .filter(|_| hover.is_none() && !self.trigger.refuses_press());
        // The trigger's width from the last frame. The popup shows its
        // content from the frame after it measures the trigger, so the
        // width is known by then.
        let min_width = placed.trigger_width(cx);
        let trigger = self.trigger;
        let refuses = trigger.refuses_press();
        let content = self.content;
        let (width, padding) = (self.width, self.padding);
        let (target, fills, max_height) = (self.target, self.fills, self.max_height);
        let close_label = self.close_button.then(|| {
            self.close_button_label
                .unwrap_or_else(|| translate(cx, "@astryx.popover.close", &[]))
        });
        let close_id = ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "close".into());
        // Whether the popover was open in the last frame: the entrance plays
        // again on each open, so it resets while the popover is closed.
        let was_open = window
            .use_keyed_state((self.id.clone(), "open"), cx, |_, _| {
                Rc::new(Cell::new(false))
            })
            .read(cx)
            .clone();
        let entrance_id = self.id.clone();
        if !was_open.get() {
            entrance(entrance_id.clone(), false, gap, window, cx);
        }
        // How many frames since opening tried to move focus to the content's
        // first tab stop; reset while the popover is closed.
        let focus_tries = window
            .use_keyed_state((self.id.clone(), "focus-in"), cx, |_, _| {
                Rc::new(Cell::new(0u8))
            })
            .read(cx)
            .clone();
        let toward = toward(placed.side, cx);
        let content_height_id = ElementId::NamedChild(
            std::sync::Arc::new(self.id.clone()),
            "content-height".into(),
        );
        gpui::base::Popover::new(self.id)
            .anchor(anchor(self.placement, self.alignment))
            .offset(px(gap))
            .when_some(placed.boundary, gpui::base::Popover::boundary)
            .overlay_closable(self.light_dismiss)
            .when_some(open, gpui::base::Popover::open)
            .when_some(keeps_focus.clone(), |popover, handle| {
                popover.track_focus(&handle)
            })
            .when_some(on_open_change, |popover, handler| {
                popover.on_open_change(move |open, window, cx| handler(open, window, cx))
            })
            .trigger_with({
                let placed = placed.clone();
                let focus_tries = focus_tries.clone();
                let stays_out = keeps_focus.is_some();
                let hover = hover.clone();
                move |open, _, _| {
                    was_open.set(open);
                    if !open {
                        focus_tries.set(0);
                    } else if stays_out {
                        focus_tries.set(FOCUS_IN_FRAMES);
                    }
                    let trigger = div()
                        .relative()
                        .flex()
                        .when(fills, |this| this.flex_col().w_full())
                        .when(refuses, refuse_press)
                        .child(trigger.element(HasPopup::Dialog, open))
                        .child(placed.measure_trigger(open));
                    match (hover, click) {
                        (Some(hover), _) => trigger
                            .id("hover")
                            .on_hover(move |&over, window, cx| {
                                hover.update(cx, |hover, cx| {
                                    hover.trigger_hovered(over, window, cx);
                                });
                            })
                            .into_any_element(),
                        (None, Some(click)) => trigger
                            .id("click")
                            .on_mouse_down(MouseButton::Left, {
                                let pressed = pressed.clone();
                                move |_, _, cx| {
                                    pressed.set(open);
                                    cx.stop_propagation();
                                }
                            })
                            .on_click(move |event, window, cx| {
                                if event.is_keyboard() {
                                    return;
                                }
                                let was_open = pressed.take();
                                if open || !was_open {
                                    click(&!open, window, cx);
                                }
                            })
                            .into_any_element(),
                        (None, None) => trigger.into_any_element(),
                    }
                }
            })
            .content(move |state, window, cx| {
                // Keyed state is scoped to the element it is read in, so the
                // close wrapper's handle is read here, where it is tracked.
                let close_wrapper = close_label.is_some().then(|| {
                    window
                        .use_keyed_state(close_id.clone(), cx, |_, cx| cx.focus_handle())
                        .read(cx)
                        .clone()
                });
                if focus_tries.get() < FOCUS_IN_FRAMES {
                    focus_tries.set(focus_tries.get() + 1);
                    focus_first_tab_stop(
                        state.focus_handle(cx),
                        close_wrapper.clone(),
                        focus_tries.clone(),
                        window,
                        cx,
                    );
                }
                let close = close_label
                    .clone()
                    .zip(close_wrapper)
                    .map(|(label, wrapper)| {
                        let popover = cx.entity();
                        focused_close_button(
                            (close_id.clone(), "button").into(),
                            label,
                            &wrapper,
                            move |window, cx| {
                                popover.update(cx, |state, cx| state.dismiss(window, cx));
                                window.refresh();
                            },
                            window,
                            cx,
                        )
                    });
                let entering = entrance(entrance_id, true, gap, window, cx);
                let t = cx.tokens();
                let radius = t.radius.container;
                let trap = window
                    .use_keyed_state("trap-focus", cx, |_, cx| cx.focus_handle().tab_stop(false))
                    .read(cx)
                    .clone();
                let handle = state.focus_handle(cx);
                let focus = ControlFocus {
                    // What a hover opened leaves focus to another control.
                    visible: keeps_focus.is_none() && is_focus_visible(&handle, window),
                    handle,
                };
                // Astryx keeps a layer `--spacing-4` from the viewport edges.
                let viewport = window.viewport_size();
                let room = viewport.width - px(2.0 * t.space.s4);
                let padding = px(padding.unwrap_or(SpacingStep::S3).px(&t));
                let cap = viewport.height - px(2.0 * t.space.s4);
                let cap = max_height.map_or(cap, |height| height.min(cap));
                let content = content.map(|content| {
                    publish_scoped(
                        AlignsEdges(false),
                        fade::publish_backdrop(t.color.background_popover, content, cx),
                    )
                });
                // Astryx's surface scrolls with its padding, inside the shadow.
                let content = capped(content_height_id, content, cap, padding, window, cx);
                let (inset, outset): (Vec<_>, Vec<_>) = shadows(t.shadow.low)
                    .into_iter()
                    .partition(|shadow| shadow.inset);
                let surface = div()
                    .relative()
                    .left(px(toward.0 * entering.step))
                    .top(px(toward.1 * entering.step))
                    .when(entering.opacity < 1.0, |this| {
                        this.opacity(entering.opacity)
                    })
                    .flex()
                    .flex_col()
                    .rounded(px(radius))
                    .bg(t.color.background_popover.hsla())
                    .layer_text(&t, window, cx)
                    .max_w(room)
                    .max_h(cap)
                    .map(|this| match width {
                        Some(width) => this.w(width.min(room)),
                        None => this.min_w(min_width.min(room)),
                    })
                    .when(!outset.is_empty(), |this| {
                        this.child(drop_shadows(outset, [radius; 4], 0.0))
                    })
                    // Before the content, so the shadow paints under it.
                    .when(!inset.is_empty(), |this| {
                        this.child(padding_box(0.0, [radius; 4]).shadow(inset))
                    })
                    .child(content)
                    .child(placed.measure_layer())
                    .children(focus.ring(&t, t.focus.outline_color, radius, 0.0))
                    .children(close)
                    // Astryx keeps Tab inside an open popover.
                    .focus_trap("trap", &trap);
                let surface = match hover {
                    Some(hover) => surface
                        .id("hover")
                        .on_hover(move |&over, window, cx| {
                            hover.update(cx, |hover, cx| hover.menu_hovered(over, window, cx));
                        })
                        .into_any_element(),
                    None => surface.into_any_element(),
                };
                let step = (toward.0 * entering.step, toward.1 * entering.step);
                // Themes recolor text inside the surface (`astryx-popover`).
                scope(
                    scoped_tokens(&t, target, &[], cx),
                    placed.exactly(surface, step),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn popover_builder() {
        let popover = Popover::new("details", "Open")
            .content("Details")
            .placement(PopoverPlacement::Above)
            .alignment(PopoverAlignment::End)
            .open(true)
            .on_open_change(|_, _, _| {})
            .width(px(240.0))
            .padding(SpacingStep::S2)
            .light_dismiss(false)
            .has_close_button(false)
            .close_button_label("Close");
        assert!(popover.content.is_some());
        assert_eq!(popover.placement, PopoverPlacement::Above);
        assert_eq!(popover.alignment, PopoverAlignment::End);
        assert_eq!(popover.open, Some(true));
        assert!(popover.on_open_change.is_some());
        assert_eq!(popover.width, Some(px(240.0)));
        assert_eq!(popover.padding, Some(SpacingStep::S2));
        assert!(!popover.light_dismiss && !popover.close_button);
        assert_eq!(popover.close_button_label.as_deref(), Some("Close"));
    }

    #[test]
    fn placement_and_alignment_pick_the_popup_corner() {
        use PopoverAlignment as A;
        use PopoverPlacement as P;
        let cases = [
            (P::Below, A::Start, Anchor::TopLeft),
            (P::Below, A::Center, Anchor::TopCenter),
            (P::Below, A::End, Anchor::TopRight),
            (P::Above, A::Start, Anchor::BottomLeft),
            (P::Above, A::Center, Anchor::BottomCenter),
            (P::Above, A::End, Anchor::BottomRight),
            (P::End, A::Center, Anchor::LeftCenter),
            (P::End, A::Start, Anchor::LeftCenter),
            (P::Start, A::Center, Anchor::RightCenter),
            (P::Start, A::End, Anchor::RightCenter),
        ];
        for (placement, alignment, expected) in cases {
            assert_eq!(
                anchor(placement, alignment),
                expected,
                "{placement:?} {alignment:?}"
            );
        }
    }
    fn layer(trigger: (f32, f32, f32, f32), size: (f32, f32)) -> Layer {
        Layer {
            trigger: Bounds::new(
                point(px(trigger.0), px(trigger.1)),
                Size::new(px(trigger.2), px(trigger.3)),
            ),
            size: Size::new(px(size.0), px(size.1)),
            viewport: Size::new(px(1000.0), px(800.0)),
            gap: px(4.0),
            gutter: px(16.0),
            rtl: false,
        }
    }

    fn origin(bounds: Bounds<Pixels>) -> (f32, f32) {
        (f32::from(bounds.origin.x), f32::from(bounds.origin.y))
    }

    #[test]
    fn a_layer_lands_as_asked_where_it_fits() {
        use PopoverAlignment as A;
        use PopoverPlacement as P;
        // A 100x40 trigger at (200, 300), a 160x80 layer.
        let l = layer((200.0, 300.0, 100.0, 40.0), (160.0, 80.0));
        let cases = [
            (P::Below, A::Start, (200.0, 344.0)),
            (P::Below, A::Center, (170.0, 344.0)),
            (P::Below, A::End, (140.0, 344.0)),
            (P::Above, A::Start, (200.0, 216.0)),
            (P::End, A::Start, (304.0, 300.0)),
            (P::End, A::Center, (304.0, 280.0)),
            (P::End, A::End, (304.0, 260.0)),
            (P::Start, A::Start, (36.0, 300.0)),
        ];
        for (placement, alignment, expected) in cases {
            let (bounds, side) = resolve(l, placement, alignment);
            assert_eq!(origin(bounds), expected, "{placement:?} {alignment:?}");
            assert_eq!(side, placement, "{placement:?} {alignment:?}");
        }
    }

    #[test]
    fn a_layer_flips_where_it_does_not_fit() {
        use PopoverAlignment as A;
        use PopoverPlacement as P;
        // Near the bottom, below flips above.
        let (bounds, side) = resolve(
            layer((200.0, 700.0, 100.0, 40.0), (160.0, 80.0)),
            P::Below,
            A::Start,
        );
        assert_eq!((origin(bounds), side), ((200.0, 616.0), P::Above));
        // Near the right edge, start alignment flips to end.
        let (bounds, side) = resolve(
            layer((900.0, 300.0, 80.0, 40.0), (160.0, 80.0)),
            P::Below,
            A::Start,
        );
        assert_eq!((origin(bounds), side), ((820.0, 344.0), P::Below));
        // Near the right edge, end placement flips to start.
        let (bounds, side) = resolve(
            layer((880.0, 300.0, 80.0, 40.0), (160.0, 80.0)),
            P::End,
            A::Center,
        );
        assert_eq!((origin(bounds), side), ((716.0, 280.0), P::Start));
    }

    #[test]
    fn a_layer_too_wide_for_either_alignment_slides_off_the_edges() {
        // 700 wide: neither start (at 400) nor end (ending at 500) fits.
        let (bounds, side) = resolve(
            layer((400.0, 300.0, 100.0, 40.0), (700.0, 80.0)),
            PopoverPlacement::Below,
            PopoverAlignment::Start,
        );
        assert_eq!(
            (origin(bounds), side),
            ((100.0, 344.0), PopoverPlacement::Below)
        );
    }

    #[test]
    fn a_layer_fitting_nowhere_stays_as_asked_inside_the_gutters() {
        // 600 tall: fits neither above nor below a trigger at 400.
        let (bounds, side) = resolve(
            layer((200.0, 400.0, 100.0, 40.0), (160.0, 600.0)),
            PopoverPlacement::Below,
            PopoverAlignment::Start,
        );
        assert_eq!(
            (origin(bounds), side),
            ((200.0, 184.0), PopoverPlacement::Below)
        );
    }

    #[test]
    fn right_to_left_mirrors_the_inline_side_and_alignment() {
        let rtl = Layer {
            rtl: true,
            ..layer((200.0, 300.0, 100.0, 40.0), (160.0, 80.0))
        };
        let (bounds, _) = resolve(rtl, PopoverPlacement::Below, PopoverAlignment::Start);
        assert_eq!(origin(bounds), (140.0, 344.0));
        let (bounds, side) = resolve(rtl, PopoverPlacement::End, PopoverAlignment::Start);
        assert_eq!(
            (origin(bounds), side),
            ((36.0, 300.0), PopoverPlacement::End)
        );
    }
}
