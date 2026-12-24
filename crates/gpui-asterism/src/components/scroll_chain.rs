//! Wheel events that stop at the innermost container they scroll,
//! mouse-wheel steps that glide instead of jumping, and containers that
//! scroll to the control Tab reaches.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::{Duration, Instant},
};

use gpui::{
    App, DispatchPhase, ElementId, EntityId, InteractiveElement, ParentElement, Pixels, Point,
    ScrollEvent, ScrollHandle, Styled as _, Window, base::Scrollbar, canvas, point, px,
};

use super::scroll_bar::{PhysicalScroll, ScrollBar, scrolled_axes};
use crate::mirror::turns;

/// How long a mouse-wheel step glides, about as long as a browser takes.
const GLIDE: Duration = Duration::from_millis(150);

/// A scroll container's glide toward where the mouse wheel sent it.
///
/// [`ContainScroll::contain_scroll`] keeps one for its container. Share one
/// with [`ContainScroll::contain_scroll_with`] when something else takes
/// the wheel for that container, such as a cover over live content, and
/// hand it the wheel with [`ScrollGlide::scroll`].
#[derive(Clone, Default)]
pub struct ScrollGlide(Rc<RefCell<Glide>>);

impl std::fmt::Debug for ScrollGlide {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ScrollGlide").finish_non_exhaustive()
    }
}

#[derive(Default)]
struct Glide {
    from: Point<Pixels>,
    to: Point<Pixels>,
    started: Option<Instant>,
    /// The offset the glide last set: anything else moving the container
    /// (a key, a touchpad, `set_offset`) ends the glide.
    shown: Point<Pixels>,
    /// Counts glides, so a step that starts a new one ends the frames of
    /// the one before.
    generation: u64,
    /// The view the container is drawn in, redrawn on each frame.
    view: Option<EntityId>,
    /// Whether the container's horizontal offset counts from its right edge.
    rtl: bool,
}

/// `after`, where GPUI's wheel takes an offset `before`, in a container whose
/// horizontal offset counts from its right edge if `rtl`: a sideways wheel
/// still moves the content the way it points.
fn turned(
    before: Point<Pixels>,
    after: Point<Pixels>,
    event: &ScrollEvent,
    rtl: bool,
) -> Point<Pixels> {
    // An upright wheel over a container that only scrolls sideways goes on
    // through its content in both directions.
    let sideways = event.delta.pixel_delta(px(1.0)).x != px(0.0);
    if rtl && sideways {
        point(before.x * 2.0 - after.x, after.y)
    } else {
        after
    }
}

/// The offset `at` as far as `handle`'s container scrolls: GPUI clamps it
/// only at the next layout.
fn clamped(handle: &ScrollHandle, at: Point<Pixels>) -> Point<Pixels> {
    let max = handle.max_offset();
    point(at.x.clamp(-max.x, px(0.0)), at.y.clamp(-max.y, px(0.0)))
}

impl ScrollGlide {
    /// A new glide, for one container.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Scrolls `handle`'s container by a wheel `event` as a contained
    /// container does: a mouse-wheel step glides, a touchpad moves it at
    /// once. Returns whether the container moves.
    pub fn scroll(
        &self,
        handle: &ScrollHandle,
        event: &ScrollEvent,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        let before = handle.offset();
        let after = before + event.delta.pixel_delta(window.line_height());
        let after = turned(before, after, event, self.0.borrow().rtl);
        if clamped(handle, before) == clamped(handle, after) {
            return false;
        }
        handle.set_offset(clamped(handle, after));
        self.moved(handle, before, after, event.delta.precise(), window, cx);
        match self.0.borrow().view {
            Some(view) => cx.notify(view),
            None => window.refresh(),
        }
        true
    }

    /// Turns a move of `handle` from `before` to `after` into a glide when
    /// it came from a mouse-wheel step.
    fn moved(
        &self,
        handle: &ScrollHandle,
        before: Point<Pixels>,
        after: Point<Pixels>,
        precise: bool,
        window: &mut Window,
        cx: &mut App,
    ) {
        if precise || cx.reduce_motion() {
            self.0.borrow_mut().started = None;
            return;
        }
        let now = cx.background_executor().now();
        let generation = {
            let mut glide = self.0.borrow_mut();
            // A step during a glide adds to where that one was going.
            let base = if glide.started.is_some() && glide.shown == before {
                glide.to
            } else {
                before
            };
            let to = clamped(handle, base + (after - before));
            *glide = Glide {
                from: before,
                to,
                started: Some(now),
                shown: before,
                generation: glide.generation + 1,
                view: glide.view,
                rtl: glide.rtl,
            };
            glide.generation
        };
        handle.set_offset(before);
        glide_frame(self.clone(), handle.clone(), generation, window);
    }
}

/// GPUI hands a wheel event to every scroll container under the pointer,
/// so a page scrolls along with a scrollable area or tab strip inside it.
/// A browser scrolls only the innermost container that can still move that
/// way, and passes the wheel on to the next one out once it reaches its end.
/// A browser also eases a mouse wheel's steps (GPUI's lines) over a few
/// frames, where GPUI jumps by three lines at once; a touchpad's pixels
/// follow the fingers as they are. Moving focus by keyboard to a control the
/// container has scrolled out of view scrolls back to it.
pub trait ContainScroll: InteractiveElement + ParentElement + Sized {
    /// Scrolls like a browser: stops a wheel event that moved this
    /// container, which tracks `handle`, from reaching the containers around
    /// it, glides over a mouse wheel's steps (at once under reduced
    /// motion), and keeps the control the keyboard focuses in view. Call it
    /// after `overflow_x_scroll` and the like, which say how it scrolls.
    fn contain_scroll(self, handle: &ScrollHandle) -> Self {
        contain(self, handle, None)
    }

    /// [`contain_scroll`](Self::contain_scroll), gliding with `glide`,
    /// which something else taking the wheel for this container shares.
    fn contain_scroll_with(self, handle: &ScrollHandle, glide: &ScrollGlide) -> Self {
        contain(self, handle, Some(glide.clone()))
    }

    /// Draws a scrollbar over this container, which tracks `handle`, along
    /// each axis its content overflows. It shows while the container
    /// scrolls, and stays when macOS or Windows is set to always show
    /// scrollbars; GPUI Kit's base theme (`scrollbar`) changes that and its
    /// look. Call it last: children added after it paint over it.
    fn show_scrollbar(mut self, handle: &ScrollHandle) -> Self {
        match scrolled_axes(&mut self) {
            Some(axis) => self.child(ScrollBar::new(handle, axis, turns::<Self>())),
            None => self,
        }
    }
}

impl<E: InteractiveElement + ParentElement> ContainScroll for E {}

fn contain<E: InteractiveElement + ParentElement>(
    mut element: E,
    handle: &ScrollHandle,
    glide: Option<ScrollGlide>,
) -> E {
    let rtl = turns::<E>();
    let before = Rc::new(Cell::new(handle.offset()));
    let glide = Rc::new(RefCell::new(glide));
    let (watched, noted, found) = (handle.clone(), before.clone(), glide.clone());
    // GPUI's own listener moves the offset before this element's
    // `on_scroll` runs, so the offset is noted in the capture phase.
    let watcher = canvas(
        |_, _, _| {},
        move |_, (), window, cx| {
            let glide = found
                .borrow_mut()
                .get_or_insert_with(|| {
                    window
                        .use_keyed_state("wheel-glide", cx, |_, _| ScrollGlide::new())
                        .read(cx)
                        .clone()
                })
                .clone();
            {
                let mut glide = glide.0.borrow_mut();
                glide.view = Some(window.current_view());
                glide.rtl = rtl;
            }
            window.on_mouse_event(move |_: &ScrollEvent, phase, _, _| {
                if phase == DispatchPhase::Capture {
                    noted.set(watched.offset());
                }
            });
        },
    )
    .absolute()
    .size_0();
    let element = match scrolled_axes(&mut element) {
        Some(axis) => {
            let handle = handle.clone();
            Scrollbar::bind_scroll_parent(element, Rc::new(PhysicalScroll { handle, rtl }), axis)
        }
        None => element,
    };
    let handle = handle.clone();
    element
        .child(watcher)
        .on_scroll(move |event: &ScrollEvent, window, cx| {
            let (before, moved) = (before.get(), handle.offset());
            let after = turned(before, moved, event, rtl);
            if after != moved {
                handle.set_offset(clamped(&handle, after));
            }
            if clamped(&handle, before) == clamped(&handle, after) {
                return;
            }
            cx.stop_propagation();
            let glide = glide.borrow().clone();
            if let Some(glide) = glide {
                glide.moved(&handle, before, after, event.delta.precise(), window, cx);
            }
        })
}

/// Moves a glide on by a frame, until it lands or another one replaces it.
fn glide_frame(glide: ScrollGlide, handle: ScrollHandle, generation: u64, window: &mut Window) {
    window.on_next_frame(move |window, cx| {
        let now = cx.background_executor().now();
        let next = {
            let mut state = glide.0.borrow_mut();
            match state.started {
                Some(_) if state.generation != generation => None,
                Some(_) if handle.offset() != state.shown => {
                    state.started = None;
                    None
                }
                Some(started) => {
                    let progress = (now.saturating_duration_since(started).as_secs_f32()
                        / GLIDE.as_secs_f32())
                    .min(1.0);
                    // Ease out (cubic): fast at the step, settling into place.
                    let eased = 1.0 - (1.0 - progress).powi(3);
                    let at = state.from + (state.to - state.from) * eased;
                    state.shown = at;
                    if progress >= 1.0 {
                        state.started = None;
                    }
                    Some((at, progress < 1.0, state.view))
                }
                None => None,
            }
        };
        let Some((at, more, view)) = next else {
            return;
        };
        handle.set_offset(at);
        match view {
            Some(view) => cx.notify(view),
            None => window.refresh(),
        }
        if more {
            glide_frame(glide, handle, generation, window);
        }
    });
}

/// The scroll handle a container with `id` keeps across frames.
pub(crate) fn scroll_handle(id: &ElementId, window: &mut Window, cx: &mut App) -> ScrollHandle {
    let key = ElementId::NamedChild(std::sync::Arc::new(id.clone()), "contained-scroll".into());
    window
        .use_keyed_state(key, cx, |_, _| ScrollHandle::new())
        .read(cx)
        .clone()
}
