//! Astryx's Resizable (`Resizable/useResizable.ts`, `createResizable.ts`,
//! `resizeGesture.ts`, `separatorAttributes.ts`, `ResizeHandle.tsx`): a
//! pane whose size a [`ResizeHandle`] beside it changes by mouse and by
//! keyboard, and which can collapse.
//!
//! gpui-base's `resize_handle` sizes and places its own 9px band, so it
//! cannot take Astryx's grab zone (`--spacing-4` wide, never more than the
//! pane, with a pill that grabs too) or its keyboard. The handle here follows
//! `resizeGesture.ts` instead: a press starts the drag, with no slop.

use std::{cell::RefCell, collections::HashMap, rc::Rc, sync::Arc};

use gpui::{
    AccessibleAction, App, Axis, CursorStyle, DispatchPhase, ElementId, FocusHandle,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Orientation, ParentElement as _, Pixels, RenderOnce, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, WeakFocusHandle, Window, WindowId,
    accesskit::ActionData,
    base::{TestSupportExt as _, motion},
    canvas,
    prelude::FluentBuilder as _,
    px, relative,
};

use crate::mirror::{div, is_rtl};

use super::{
    astryx_values,
    focus::{ControlFocus, hover_group, is_focus_visible},
    unfold::layout_transition,
};
use crate::{
    aria::Aria,
    i18n::translate,
    theme::{ActiveTheme as _, ColorExt as _},
};

/// `DEFAULT_SIZE_FALLBACK`, `DEFAULT_MIN` and `DEFAULT_COLLAPSED_SIZE` in
/// `resizableModel.ts`.
const DEFAULT_SIZE: f32 = 250.0;
const DEFAULT_MIN: f32 = 50.0;
const DEFAULT_COLLAPSED_SIZE: f32 = 40.0;
/// `KEYBOARD_STEP` and `KEYBOARD_LARGE_STEP` in `resizeGesture.ts`.
const KEYBOARD_STEP: f32 = 10.0;
const KEYBOARD_LARGE_STEP: f32 = 50.0;
/// The divider line's thickness and the pill's (`ResizeHandle.tsx`).
const LINE: f32 = 1.0;
const PILL_THICKNESS: f32 = 3.0;
/// An overlay handle's thickness: `var(--resize-handle-hit-area, 16px)`,
/// a variable no theme sets.
const OVERLAY_THICKNESS: f32 = 16.0;

type ChangeHandler = Rc<dyn Fn(&ResizableState, &mut Window, &mut App)>;

/// Where a [`Resizable`] pane stands: the size it has while open, and
/// whether it is collapsed. Collapsing keeps the size, so the pane opens
/// again where it was.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ResizableState {
    /// The pane's size while open, in pixels, before the region's bounds
    /// and snap points apply.
    pub size: f32,
    /// Whether the pane is collapsed. Only a
    /// [`collapsible`](Resizable::collapsible) region collapses.
    pub collapsed: bool,
}

impl ResizableState {
    /// Open at `size` pixels: Astryx's `defaultSize`.
    pub fn new(size: f32) -> Self {
        Self {
            size,
            collapsed: false,
        }
    }

    /// Astryx's `defaultIsCollapsed`.
    #[must_use]
    pub fn collapsed(mut self, collapsed: bool) -> Self {
        self.collapsed = collapsed;
        self
    }
}

impl Default for ResizableState {
    /// Open at Astryx's default size, 250px.
    fn default() -> Self {
        Self::new(DEFAULT_SIZE)
    }
}

/// A resizable region, Astryx's `useResizable`: the pane's
/// [`ResizableState`], its bounds, and what is told of a change.
///
/// Give it to a [`ResizeHandle`] beside the pane, and to the pane: a
/// [`LayoutPanel`](super::LayoutPanel) through
/// [`resizable`](super::LayoutPanel::resizable), or any element sized by
/// [`size`](Self::size). It is controlled: keep the state, and store what
/// [`on_change`](Self::on_change) reports.
///
/// ```no_run
/// # use gpui_asterism::*;
/// # let sidebar = ResizableState::default();
/// let region = Resizable::new("sidebar", sidebar).min_size(160.0).collapsible(true);
/// div()
///     .flex()
///     .h_full()
///     .child(LayoutPanel::new().resizable(&region).child("Navigation"))
///     .child(ResizeHandle::new(&region).has_divider(true))
///     .child(LayoutContent::new().child("Content"));
/// ```
#[derive(Clone)]
pub struct Resizable {
    id: ElementId,
    state: ResizableState,
    min_size: f32,
    max_size: f32,
    collapsible: bool,
    collapsed_size: f32,
    snaps: Vec<f32>,
    on_change: Option<ChangeHandler>,
}

impl Resizable {
    /// `id` names the region: its handle and its pane find each other by it.
    pub fn new(id: impl Into<ElementId>, state: ResizableState) -> Self {
        Self {
            id: id.into(),
            state,
            min_size: DEFAULT_MIN,
            max_size: f32::INFINITY,
            collapsible: false,
            collapsed_size: DEFAULT_COLLAPSED_SIZE,
            snaps: Vec::new(),
            on_change: None,
        }
    }

    /// The smallest open size, 50px by default. When it is above the
    /// maximum, the maximum wins.
    #[must_use]
    pub fn min_size(mut self, min_size: f32) -> Self {
        self.min_size = min_size;
        self
    }

    /// The largest size; unbounded by default.
    #[must_use]
    pub fn max_size(mut self, max_size: f32) -> Self {
        self.max_size = max_size;
        self
    }

    /// Whether the pane can collapse: by dragging it under
    /// [`collapsed_size`](Self::collapsed_size), by a double click on the
    /// handle, or by Enter on it.
    #[must_use]
    pub fn collapsible(mut self, collapsible: bool) -> Self {
        self.collapsible = collapsible;
        self
    }

    /// A drag that lets go under this size collapses the pane, and a drag
    /// from collapsed opens it once past it; 40px by default.
    #[must_use]
    pub fn collapsed_size(mut self, collapsed_size: f32) -> Self {
        self.collapsed_size = collapsed_size;
        self
    }

    /// The only sizes the pane rests at, within its bounds: it takes the
    /// nearest, and the arrow keys move between them.
    #[must_use]
    pub fn snaps(mut self, snaps: impl IntoIterator<Item = f32>) -> Self {
        self.snaps = snaps.into_iter().collect();
        self
    }

    /// Called with the next state as the handle changes it: on each move of
    /// a drag, a key, or a collapse. By reference so `cx.listener` fits.
    #[must_use]
    pub fn on_change(
        mut self,
        handler: impl Fn(&ResizableState, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// The pane's size now, in pixels: 0 while collapsed, else its size
    /// within its bounds and on its snap points.
    pub fn size(&self) -> f32 {
        self.limits().shown(self.state)
    }

    /// Whether the pane is collapsed.
    pub fn is_collapsed(&self) -> bool {
        self.limits().is_collapsed(self.state)
    }

    fn limits(&self) -> Limits<'_> {
        Limits {
            min: self.min_size,
            max: self.max_size,
            snaps: &self.snaps,
            collapsed_size: self.collapsed_size,
            collapsible: self.collapsible,
        }
    }

    fn change(&self, next: ResizableState, window: &mut Window, cx: &mut App) {
        if let Some(on_change) = &self.on_change {
            on_change(&next, window, cx);
        }
    }
}

/// What a pane keeps of the [`Resizable`] it takes its width from.
pub(crate) struct PaneRegion {
    pub(crate) id: ElementId,
    pub(crate) collapsed: bool,
    open_size: f32,
}

/// A pane on its way to or from collapsed.
#[derive(Clone, Copy, Debug)]
pub(crate) struct PaneSlide {
    /// The width its content keeps meanwhile.
    pub(crate) width: Pixels,
    /// The share of it that shows.
    pub(crate) shown: f32,
}

impl PaneRegion {
    pub(crate) fn new(region: &Resizable) -> Self {
        Self {
            id: region.id.clone(),
            collapsed: region.is_collapsed(),
            open_size: region.limits().clamp(region.state.size),
        }
    }

    /// The slide of a pane that collapses or opens, `None` at rest.
    pub(crate) fn slide(&self, window: &mut Window, cx: &mut App) -> Option<PaneSlide> {
        let child = |name: &'static str| {
            ElementId::NamedChild(Arc::new(self.id.clone()), SharedString::from(name))
        };
        // A drag that collapses the pane gives back the size it started
        // from, while the pane closes from where the drag left it.
        let drawn = window.use_keyed_state(child("pane-width"), cx, |_, _| self.open_size);
        if !self.collapsed {
            drawn.update(cx, |drawn, _| *drawn = self.open_size);
        }
        let target = if self.collapsed { 0.0 } else { 1.0 };
        let timing = layout_transition(cx);
        let shown = motion::transition(child("pane-shown"), target, timing, window, cx);
        ((shown - target).abs() > f32::EPSILON).then(|| PaneSlide {
            width: px(*drawn.read(cx)),
            shown,
        })
    }
}

/// A region's bounds, which every step of a gesture reads.
#[derive(Clone, Copy)]
struct Limits<'a> {
    min: f32,
    max: f32,
    snaps: &'a [f32],
    collapsed_size: f32,
    collapsible: bool,
}

impl Limits<'_> {
    /// `clampSize`: within the bounds (the maximum wins over the minimum),
    /// then on the nearest snap point, the first of two as near.
    fn clamp(&self, size: f32) -> f32 {
        let bound = |size: f32| size.max(self.min).min(self.max);
        let clamped = bound(size);
        let mut snaps = self.snaps.iter().copied();
        let Some(first) = snaps.next() else {
            return clamped;
        };
        let nearest = snaps.fold(first, |nearest, snap| {
            if (clamped - snap).abs() < (clamped - nearest).abs() {
                snap
            } else {
                nearest
            }
        });
        bound(nearest)
    }

    fn is_collapsed(&self, state: ResizableState) -> bool {
        self.collapsible && state.collapsed
    }

    fn shown(&self, state: ResizableState) -> f32 {
        if self.is_collapsed(state) {
            0.0
        } else {
            self.clamp(state.size)
        }
    }

    /// A drag's start (`model.start`).
    fn start(&self, state: ResizableState) -> Gesture {
        let shown = self.shown(state);
        Gesture {
            from: shown,
            pointer: shown,
            before: (!self.is_collapsed(state)).then(|| self.clamp(state.size)),
        }
    }

    /// The pointer `delta` from where the gesture started (`model.move`): a
    /// collapsed pane opens once past the collapsed size, and an open one
    /// stops at its minimum, never collapsing before the release.
    fn moved(&self, state: ResizableState, gesture: &mut Gesture, delta: f32) -> ResizableState {
        let raw = gesture.from + delta;
        gesture.pointer = raw;
        if self.is_collapsed(state) && raw < self.collapsed_size {
            return state;
        }
        ResizableState {
            size: self.clamp(raw),
            collapsed: false,
        }
    }

    /// The release (`model.end` without a velocity): under the collapsed
    /// size an open pane collapses, keeping the size it had before.
    fn released(&self, state: ResizableState, gesture: &Gesture) -> ResizableState {
        if self.collapsible && !self.is_collapsed(state) && gesture.pointer < self.collapsed_size {
            ResizableState {
                size: gesture.before.unwrap_or(state.size),
                collapsed: true,
            }
        } else {
            state
        }
    }

    /// A whole gesture of `delta` at once, as a key makes one (`step`).
    fn step(&self, state: ResizableState, delta: f32) -> ResizableState {
        let mut gesture = self.start(state);
        let moved = self.moved(state, &mut gesture, delta);
        self.released(moved, &gesture)
    }

    /// Collapse an open pane, or open a collapsed one where it was.
    fn toggled(&self, state: ResizableState) -> ResizableState {
        ResizableState {
            collapsed: self.collapsible && !self.is_collapsed(state),
            ..state
        }
    }

    /// The snap point `count` points from `size`, growing or not
    /// (`adjacentSnapPoint`); `size` itself when none is that way.
    fn adjacent_snap(&self, size: f32, grows: bool, count: usize) -> f32 {
        let mut points: Vec<f32> = self
            .snaps
            .iter()
            .map(|p| p.max(self.min).min(self.max))
            .collect();
        points.sort_by(f32::total_cmp);
        points.dedup();
        let ahead: Vec<f32> = if grows {
            points.into_iter().filter(|p| *p > size).collect()
        } else {
            points.into_iter().rev().filter(|p| *p < size).collect()
        };
        ahead
            .get(count.min(ahead.len()).saturating_sub(1))
            .copied()
            .unwrap_or(size)
    }

    /// The state after `key` on the handle (`keyDown`), or `None` for a key
    /// the handle lets pass. Every arrow acts on either axis; Right and Down
    /// grow the pane unless the handle is reversed.
    fn key(
        &self,
        state: ResizableState,
        key: &str,
        shift: bool,
        reversed: bool,
    ) -> Option<ResizableState> {
        let step = if shift {
            KEYBOARD_LARGE_STEP
        } else {
            KEYBOARD_STEP
        };
        let sign = if reversed { -1.0 } else { 1.0 };
        let shown = self.shown(state);
        let direction = match key {
            "right" | "down" => 1.0,
            "left" | "up" => -1.0,
            _ if shift => return None,
            "home" => return Some(self.step(state, self.min - shown)),
            "end" if self.max.is_finite() => return Some(self.step(state, self.max - shown)),
            "end" => return Some(state),
            "enter" if self.collapsible => return Some(self.toggled(state)),
            "enter" => return Some(state),
            _ => return None,
        };
        let grows = direction * sign > 0.0;
        if self.is_collapsed(state) {
            // A collapsed pane answers only the growing arrow, and opens a
            // step above its minimum, or at the collapsed size if larger.
            return Some(if grows {
                self.step(state, (self.min + step).max(self.collapsed_size))
            } else {
                state
            });
        }
        if !self.snaps.is_empty() {
            let count = if shift { 2 } else { 1 };
            let target = self.adjacent_snap(shown, grows, count);
            return Some(self.step(state, target - shown));
        }
        Some(self.step(state, direction * step * sign))
    }
}

/// A drag in flight: the size it started from, the size the pointer asks
/// for, and the open size to come back to if it collapses the pane.
#[derive(Clone, Copy, Debug)]
struct Gesture {
    from: f32,
    pointer: f32,
    before: Option<f32>,
}

/// Where a [`ResizeHandle`] sits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ResizeHandlePosition {
    /// Between the pane and its neighbour, taking the divider's width.
    #[default]
    Inline,
    /// Inside the pane, along its end edge, taking no space: for a pane
    /// that clips what passes its edges. The pane must be `relative`.
    Overlay,
}

astryx_values!(ResizeHandlePosition { Inline => "inline", Overlay => "overlay" });

/// Which side of a [`ResizeHandle`]'s line its pill sits on. It moves only
/// the pill: the grab zone stays centered on the line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PillPlacement {
    /// The pane's side, or the other side while the pane is collapsed.
    #[default]
    Auto,
    /// Left of a horizontal handle's line, above a vertical one's.
    Start,
    End,
    /// Centered on the line.
    Center,
}

astryx_values!(PillPlacement {
    Start => "start",
    End => "end",
    Center => "center",
    Auto => "auto",
});

/// The handle that resizes a [`Resizable`] pane, Astryx's `ResizeHandle`: a
/// line (or nothing, without a divider) with a wider grab zone and a pill.
///
/// Dragging it resizes the pane; the arrow keys step it 10px (50px with
/// Shift), Home and End take it to its bounds, and Enter or a double click
/// collapses a collapsible pane or opens it again. Place it after the pane,
/// or before it with [`reversed`](Self::reversed) for a pane at the end.
#[derive(IntoElement)]
pub struct ResizeHandle {
    region: Resizable,
    direction: Axis,
    position: ResizeHandlePosition,
    reversed: bool,
    disabled: bool,
    has_divider: bool,
    always_visible: bool,
    pill_placement: PillPlacement,
    ring_inside: bool,
    label: Option<SharedString>,
}

impl ResizeHandle {
    pub fn new(region: &Resizable) -> Self {
        Self {
            region: region.clone(),
            direction: Axis::Horizontal,
            position: ResizeHandlePosition::default(),
            reversed: false,
            disabled: false,
            has_divider: false,
            always_visible: true,
            pill_placement: PillPlacement::default(),
            ring_inside: false,
            label: None,
        }
    }

    /// The axis it resizes along: `Horizontal` (the default) for a vertical
    /// line between side-by-side panes.
    #[must_use]
    pub fn direction(mut self, direction: Axis) -> Self {
        self.direction = direction;
        self
    }

    #[must_use]
    pub fn position(mut self, position: ResizeHandlePosition) -> Self {
        self.position = position;
        self
    }

    /// For a pane after the handle: dragging toward the end shrinks it.
    #[must_use]
    pub fn reversed(mut self, reversed: bool) -> Self {
        self.reversed = reversed;
        self
    }

    /// Not draggable and deaf to keys; it stays a tab stop.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Draw a 1px line, the handle itself; without it the handle takes no
    /// space. An overlay handle draws none.
    #[must_use]
    pub fn has_divider(mut self, has_divider: bool) -> Self {
        self.has_divider = has_divider;
        self
    }

    /// Show the pill at rest, as it does by default; `false` shows it only
    /// while the handle is hovered, focused or dragged.
    #[must_use]
    pub fn always_visible(mut self, always_visible: bool) -> Self {
        self.always_visible = always_visible;
        self
    }

    #[must_use]
    pub fn pill_placement(mut self, pill_placement: PillPlacement) -> Self {
        self.pill_placement = pill_placement;
        self
    }

    /// Its accessible name, "Resize handle" by default.
    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Draws the focus ring inside the handle, for a pane that clips it.
    pub(crate) fn ring_inside(mut self) -> Self {
        self.ring_inside = true;
        self
    }

    /// The pill's side: `resolveEffectiveSide`.
    fn side(&self) -> PillPlacement {
        match self.pill_placement {
            PillPlacement::Auto => {
                let pane_before = !self.reversed;
                if pane_before != self.region.is_collapsed() {
                    PillPlacement::Start
                } else {
                    PillPlacement::End
                }
            }
            side => side,
        }
    }
}

/// A handle's drag across frames.
#[derive(Default)]
struct HandleState {
    drag: Option<Drag>,
}

struct Drag {
    /// The pointer's position on the axis when it pressed.
    start: f32,
    gesture: Gesture,
    /// The state the drag last reported.
    state: ResizableState,
}

thread_local! {
    /// Each region's handle, by window and region id, for a collapsing
    /// panel to hand its focus to.
    static HANDLES: RefCell<HashMap<(WindowId, ElementId), WeakFocusHandle>> =
        RefCell::new(HashMap::new());
}

/// The focus of the handle of the region `id` in `window`, while it is
/// drawn.
pub(crate) fn handle_focus(id: &ElementId, window: &Window) -> Option<FocusHandle> {
    let key = (window.window_handle().window_id(), id.clone());
    HANDLES.with(|handles| {
        handles
            .borrow()
            .get(&key)
            .and_then(WeakFocusHandle::upgrade)
    })
}

fn register_handle(id: &ElementId, focus: &FocusHandle, window: &Window) {
    let key = (window.window_handle().window_id(), id.clone());
    HANDLES.with(|handles| {
        let mut handles = handles.borrow_mut();
        handles.retain(|_, handle| handle.upgrade().is_some());
        handles.insert(key, focus.downgrade());
    });
}

impl RenderOnce for ResizeHandle {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        let root = Arc::new(self.region.id.clone());
        let focus = window
            .use_keyed_state(
                ElementId::NamedChild(root.clone(), "resize-focus".into()),
                cx,
                |_, cx| cx.focus_handle(),
            )
            .read(cx)
            .clone();
        register_handle(&self.region.id, &focus, window);
        let state = window.use_keyed_state(
            ElementId::NamedChild(root.clone(), "resize-drag".into()),
            cx,
            |_, _| HandleState::default(),
        );
        // A drag goes on from the state the region renders with.
        let region_state = self.region.state;
        state.update(cx, |s, _| {
            if let Some(drag) = &mut s.drag {
                drag.state = region_state;
            }
        });

        let horizontal = self.direction == Axis::Horizontal;
        let overlay = self.position == ResizeHandlePosition::Overlay;
        let disabled = self.disabled;
        let limits = self.region.limits();
        let collapsed = self.region.is_collapsed();
        let size = self.region.size();
        let dragging = state.read(cx).drag.is_some();
        let focused = focus.is_focused(window);
        let rtl = is_rtl();
        // Dragging or pressing an arrow toward the pane's end grows it, which
        // is leftward when it lies right to left.
        let reversed = self.reversed != (horizontal && rtl);
        // Astryx moves the pill off the line by a physical translate, so its
        // side stays the same right to left.
        let side = match self.side() {
            PillPlacement::Start if horizontal && rtl => PillPlacement::End,
            PillPlacement::End if horizontal && rtl => PillPlacement::Start,
            side => side,
        };
        let (s1, s4, s8) = (t.space.s1, t.space.s4, t.space.s8);
        let border = t.color.border.hsla();
        let emphasized = t.color.border_emphasized.hsla();

        // The grab zone reaches at most half into the pane an inline handle
        // resizes; an overlay handle takes at most half of it. A collapsed
        // or empty pane keeps the whole zone.
        let pane = (!collapsed && size > 0.0).then_some(size);
        let thickness = if overlay {
            pane.map_or(OVERLAY_THICKNESS, |pane| OVERLAY_THICKNESS.min(pane / 2.0))
        } else if self.has_divider {
            LINE
        } else {
            0.0
        };
        let zone = if overlay {
            s4.min(thickness)
        } else {
            pane.map_or(s4, |pane| s4.min(pane))
        };
        // Centered on the handle along the axis.
        let zone_offset = (thickness - zone) / 2.0;
        // The pill along the axis, from the handle's start: beside the line
        // by its own thickness and `--spacing-1`, or centered on it.
        let pill_offset = match side {
            PillPlacement::Start => -(PILL_THICKNESS + s1),
            PillPlacement::End => PILL_THICKNESS + s1,
            _ => thickness / 2.0 - PILL_THICKNESS / 2.0,
        };
        // A pill shown on hover reaches toward the line, so the pointer
        // keeps it on its way there (`pillBridge*`).
        let bridge = if !self.always_visible && side != PillPlacement::Center {
            s1 + 1.0
        } else {
            0.0
        };
        let (bridge_before, bridge_after) = match side {
            PillPlacement::Start => (0.0, bridge),
            PillPlacement::End => (bridge, 0.0),
            _ => (0.0, 0.0),
        };
        let shown = self.always_visible || focused || dragging;
        let cursor = if horizontal {
            CursorStyle::ResizeColumn
        } else {
            CursorStyle::ResizeRow
        };
        let group = hover_group("resize-handle", &self.region.id);

        let press = {
            let state = state.clone();
            let region = self.region.clone();
            move |event: &MouseDownEvent, window: &mut Window, cx: &mut App| {
                // The press neither moves focus nor reaches the panes.
                cx.stop_propagation();
                window.prevent_default();
                if event.click_count == 2 {
                    if region.collapsible {
                        let next = region.limits().toggled(region.state);
                        region.change(next, window, cx);
                    }
                    return;
                }
                let at = if horizontal {
                    event.position.x
                } else {
                    event.position.y
                };
                state.update(cx, |s, cx| {
                    if s.drag.is_none() {
                        s.drag = Some(Drag {
                            start: f32::from(at),
                            gesture: region.limits().start(region.state),
                            state: region.state,
                        });
                        cx.notify();
                    }
                });
            }
        };

        // The pill, in a box that reaches across the bridge.
        let pill_length = s8;
        let pill = div()
            .id(ElementId::NamedChild(root.clone(), "resize-pill".into()))
            .absolute()
            .map(|this| {
                let along = pill_offset - zone_offset - bridge_before;
                let span = PILL_THICKNESS + bridge_before + bridge_after;
                if horizontal {
                    this.left(px(along))
                        .w(px(span))
                        .h(px(pill_length))
                        .top(relative(0.5))
                        .mt(px(-pill_length / 2.0))
                } else if side == PillPlacement::Center {
                    this.top(px(along))
                        .h(px(span))
                        .w(px(pill_length))
                        .left(relative(0.5))
                        .ml(px(-pill_length / 2.0))
                } else {
                    // Astryx's offset pill has no inline inset, so it starts
                    // where a flex container centering it would put it, and
                    // its translate takes half its length off that again,
                    // to the left in either direction.
                    this.top(px(along))
                        .h(px(span))
                        .w(px(pill_length))
                        .left(relative(0.5))
                        .ml(px(if rtl { 0.0 } else { -pill_length }))
                }
            })
            .opacity(if shown { 1.0 } else { 0.0 })
            .when(!disabled, |this| {
                this.cursor(cursor)
                    .hover(|s| s.opacity(1.0))
                    .group_hover(group.clone(), |s| s.opacity(1.0))
                    .on_mouse_down(MouseButton::Left, press.clone())
            })
            .child(
                div()
                    .absolute()
                    .map(|this| {
                        if horizontal {
                            this.left(px(bridge_before))
                                .w(px(PILL_THICKNESS))
                                .top_0()
                                .bottom_0()
                        } else {
                            this.top(px(bridge_before))
                                .h(px(PILL_THICKNESS))
                                .left_0()
                                .right_0()
                        }
                    })
                    .rounded(px(t.radius.full))
                    .bg(if dragging { emphasized } else { border }),
            );

        let zone_box = div()
            .id(ElementId::NamedChild(root.clone(), "resize-zone".into()))
            .group(group)
            .absolute()
            .map(|this| {
                if horizontal {
                    this.top_0().bottom_0().left(px(zone_offset)).w(px(zone))
                } else {
                    this.left_0().right_0().top(px(zone_offset)).h(px(zone))
                }
            })
            .when(!disabled, |this| {
                this.cursor(cursor).on_mouse_down(MouseButton::Left, press)
            })
            .child(pill);

        // While a drag is in flight the window follows the pointer, and
        // shows the resize cursor wherever it goes.
        let follow = dragging.then(|| {
            let state = state.clone();
            let region = self.region.clone();
            canvas(
                |_, _, _| {},
                move |_, (), window, _| {
                    window.set_window_cursor_style(cursor);
                    let moved = (state.clone(), region.clone());
                    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                        if phase != DispatchPhase::Capture {
                            return;
                        }
                        let (state, region) = &moved;
                        let limits = region.limits();
                        let next = state.update(cx, |s, cx| {
                            let drag = s.drag.as_mut()?;
                            if event.pressed_button != Some(MouseButton::Left) {
                                // Let go outside the window: the drag ends
                                // where it got to.
                                s.drag = None;
                                cx.notify();
                                return None;
                            }
                            let at = if horizontal {
                                event.position.x
                            } else {
                                event.position.y
                            };
                            let sign = if reversed { -1.0 } else { 1.0 };
                            let delta = (f32::from(at) - drag.start) * sign;
                            let next = limits.moved(drag.state, &mut drag.gesture, delta);
                            (next != drag.state).then(|| {
                                drag.state = next;
                                next
                            })
                        });
                        if let Some(next) = next {
                            region.change(next, window, cx);
                        }
                    });
                    window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                        if phase != DispatchPhase::Capture || event.button != MouseButton::Left {
                            return;
                        }
                        let next = state.update(cx, |s, cx| {
                            let drag = s.drag.take()?;
                            cx.notify();
                            let next = region.limits().released(drag.state, &drag.gesture);
                            (next != drag.state).then_some(next)
                        });
                        if let Some(next) = next {
                            region.change(next, window, cx);
                        }
                    });
                },
            )
            .absolute()
            .size_0()
        });

        // A collapsed separator announces its minimum, never below it, and
        // says it is collapsed. Without a maximum it announces the window's
        // extent along its axis, never below where it is.
        let extent = window.viewport_size();
        let extent = f32::from(if horizontal {
            extent.width
        } else {
            extent.height
        });
        let floor = if collapsed { limits.min } else { size };
        let max = if limits.max.is_finite() {
            limits.max
        } else {
            extent.max(floor).max(limits.min)
        };
        let now = size.max(limits.min).min(max);
        let label = self
            .label
            .clone()
            .unwrap_or_else(|| translate(cx, "@astryx.resizable.handle.label", &[]));
        let shows_focus = ControlFocus {
            handle: focus.clone(),
            visible: is_focus_visible(&focus, window),
        };
        let ring = if self.ring_inside {
            shows_focus.inset_ring(&t, t.focus.outline_color, 0.0)
        } else {
            shows_focus.ring(&t, t.focus.outline_color, 0.0, 0.0)
        };
        let keys = (self.region.clone(), reversed);
        let arrow = |key: &'static str| {
            let region = self.region.clone();
            move |_: Option<&ActionData>, window: &mut Window, cx: &mut App| {
                let next = region.limits().key(region.state, key, false, false);
                if let Some(next) = next.filter(|next| *next != region.state) {
                    region.change(next, window, cx);
                }
            }
        };
        let (more, less) = (arrow("right"), arrow("left"));

        div()
            .id(ElementId::NamedChild(root, "resize-handle".into()))
            .test_support()
            .track_focus(&focus.tab_stop(true))
            .role(Role::Splitter)
            .aria_label(label)
            .when(disabled, Aria::aria_disabled)
            .aria_orientation(if horizontal {
                Orientation::Vertical
            } else {
                Orientation::Horizontal
            })
            .aria_numeric_value(f64::from(now))
            .aria_min_numeric_value(f64::from(limits.min))
            .aria_max_numeric_value(f64::from(max))
            .when(collapsed, |this| {
                this.aria_value(translate(cx, "@astryx.resizable.collapsed", &[]))
            })
            .flex_none()
            .map(|this| match (overlay, horizontal) {
                (false, true) => this.relative().w(px(thickness)).h_full(),
                (false, false) => this.relative().h(px(thickness)).w_full(),
                (true, true) => this
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .right_0()
                    .w(px(OVERLAY_THICKNESS))
                    .when(pane.is_some(), |this| this.max_w(relative(0.5))),
                (true, false) => this
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .h(px(OVERLAY_THICKNESS))
                    .when(pane.is_some(), |this| this.max_h(relative(0.5))),
            })
            .when(!overlay && self.has_divider, |this| {
                this.bg(if dragging { emphasized } else { border })
            })
            .when(!disabled, |this| {
                this.on_key_down(move |event: &KeyDownEvent, window, cx| {
                    let modifiers = &event.keystroke.modifiers;
                    if modifiers.control || modifiers.alt || modifiers.platform {
                        return;
                    }
                    let (region, reversed) = &keys;
                    let Some(next) = region.limits().key(
                        region.state,
                        &event.keystroke.key,
                        modifiers.shift,
                        *reversed,
                    ) else {
                        return;
                    };
                    cx.stop_propagation();
                    if next != region.state {
                        region.change(next, window, cx);
                    }
                })
                .on_a11y_action(AccessibleAction::Increment, more)
                .on_a11y_action(AccessibleAction::Decrement, less)
            })
            // The pill, a positioned descendant, paints over the outline.
            .children(ring)
            .child(zone_box)
            .children(follow)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn limits(snaps: &[f32]) -> Limits<'_> {
        Limits {
            min: 100.0,
            max: 400.0,
            snaps,
            collapsed_size: 40.0,
            collapsible: true,
        }
    }

    #[test]
    fn resizable_builder() {
        let region = Resizable::new("r", ResizableState::new(500.0).collapsed(true))
            .min_size(80.0)
            .max_size(300.0)
            .collapsed_size(20.0)
            .snaps([120.0, 240.0])
            .on_change(|_, _, _| {});
        // Not collapsible: the flag does nothing, and the size keeps to the
        // bounds and the snap points.
        assert!(!region.is_collapsed());
        assert_eq!(region.size(), 240.0);
        let region = region.collapsible(true);
        assert!(region.is_collapsed());
        assert_eq!(region.size(), 0.0);
        assert_eq!(ResizableState::default().size, 250.0);

        let handle = ResizeHandle::new(&region)
            .direction(Axis::Vertical)
            .position(ResizeHandlePosition::Overlay)
            .reversed(true)
            .disabled(true)
            .has_divider(true)
            .always_visible(false)
            .pill_placement(PillPlacement::Center)
            .label("Sidebar");
        assert_eq!(handle.direction, Axis::Vertical);
        assert_eq!(handle.position, ResizeHandlePosition::Overlay);
        assert!(handle.reversed && handle.disabled && handle.has_divider);
        assert!(!handle.always_visible);
        assert_eq!(handle.side(), PillPlacement::Center);
        assert_eq!(handle.label.as_deref(), Some("Sidebar"));
    }

    #[test]
    fn the_pill_sits_on_the_pane_side_until_it_collapses() {
        let open = Resizable::new("r", ResizableState::new(200.0)).collapsible(true);
        let closed =
            Resizable::new("r", ResizableState::new(200.0).collapsed(true)).collapsible(true);
        assert_eq!(ResizeHandle::new(&open).side(), PillPlacement::Start);
        assert_eq!(ResizeHandle::new(&closed).side(), PillPlacement::End);
        assert_eq!(
            ResizeHandle::new(&open).reversed(true).side(),
            PillPlacement::End
        );
        assert_eq!(
            ResizeHandle::new(&closed).reversed(true).side(),
            PillPlacement::Start
        );
    }

    #[test]
    fn sizes_clamp_then_snap() {
        let l = limits(&[]);
        assert_eq!(
            (l.clamp(50.0), l.clamp(250.0), l.clamp(900.0)),
            (100.0, 250.0, 400.0)
        );
        let inverted = Limits { min: 500.0, ..l };
        assert_eq!(inverted.clamp(450.0), 400.0);
        let snaps = [150.0, 250.0, 350.0];
        let l = limits(&snaps);
        assert_eq!(
            (l.clamp(190.0), l.clamp(200.0), l.clamp(900.0)),
            (150.0, 150.0, 350.0)
        );
    }

    #[test]
    fn a_drag_collapses_only_on_release() {
        let l = limits(&[]);
        let open = ResizableState::new(200.0);
        let mut g = l.start(open);
        let moved = l.moved(open, &mut g, -180.0);
        assert_eq!(moved, ResizableState::new(100.0));
        assert_eq!(
            l.released(moved, &g),
            ResizableState::new(200.0).collapsed(true)
        );
        // A release past the collapsed size keeps the minimum.
        let mut g = l.start(open);
        let moved = l.moved(open, &mut g, -150.0);
        assert_eq!(l.released(moved, &g), ResizableState::new(100.0));
    }

    #[test]
    fn a_drag_opens_a_collapsed_pane_past_the_collapsed_size() {
        let l = limits(&[]);
        let closed = ResizableState::new(300.0).collapsed(true);
        let mut g = l.start(closed);
        assert_eq!(l.moved(closed, &mut g, 30.0), closed);
        assert_eq!(l.moved(closed, &mut g, 45.0), ResizableState::new(100.0));
        assert_eq!(l.moved(closed, &mut g, 180.0), ResizableState::new(180.0));
    }

    #[test]
    fn keys_step_and_toggle() {
        let l = limits(&[]);
        let open = ResizableState::new(200.0);
        assert_eq!(
            l.key(open, "right", false, false),
            Some(ResizableState::new(210.0))
        );
        assert_eq!(
            l.key(open, "up", true, false),
            Some(ResizableState::new(150.0))
        );
        assert_eq!(
            l.key(open, "right", false, true),
            Some(ResizableState::new(190.0))
        );
        assert_eq!(
            l.key(open, "home", false, false),
            Some(ResizableState::new(100.0))
        );
        assert_eq!(
            l.key(open, "end", false, false),
            Some(ResizableState::new(400.0))
        );
        assert_eq!(
            l.key(open, "enter", false, false),
            Some(open.collapsed(true))
        );
        assert_eq!(l.key(open, "home", true, false), None);
        assert_eq!(l.key(open, "a", false, false), None);
        // Shift from Astryx's default minimum lands under the collapsed size.
        let at_min = ResizableState::new(100.0);
        assert_eq!(l.key(at_min, "left", true, false), Some(at_min));
        let low = Limits { min: 50.0, ..l };
        let at_min = ResizableState::new(50.0);
        assert_eq!(
            low.key(at_min, "left", true, false),
            Some(at_min.collapsed(true))
        );
        // Collapsed: only the growing arrow opens it, a step past the minimum.
        let closed = open.collapsed(true);
        assert_eq!(l.key(closed, "left", false, false), Some(closed));
        assert_eq!(
            l.key(closed, "right", false, false),
            Some(ResizableState::new(110.0))
        );
        assert_eq!(l.key(closed, "enter", false, false), Some(open));
    }

    #[test]
    fn arrows_move_between_snap_points() {
        let snaps = [150.0, 250.0, 350.0];
        let l = limits(&snaps);
        let at = ResizableState::new(250.0);
        assert_eq!(
            l.key(at, "right", false, false),
            Some(ResizableState::new(350.0))
        );
        assert_eq!(
            l.key(at, "left", false, false),
            Some(ResizableState::new(150.0))
        );
        assert_eq!(
            l.key(ResizableState::new(150.0), "right", true, false),
            Some(ResizableState::new(350.0))
        );
        assert_eq!(
            l.key(ResizableState::new(350.0), "right", false, false),
            Some(ResizableState::new(350.0))
        );
    }
}
