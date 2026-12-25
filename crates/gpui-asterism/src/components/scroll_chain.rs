//! Wheel events that stop at the innermost container they scroll,
//! mouse-wheel steps that glide instead of jumping, and containers that
//! scroll to the control Tab reaches.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::{Duration, Instant},
};

use gpui::{
    App, DispatchPhase, ElementId, EntityId, InteractiveElement, MouseDownEvent, ParentElement,
    Pixels, Point, ScrollEvent, ScrollHandle, ScrollSource, Styled as _, Window, base::Scrollbar,
    canvas, point, px,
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

/// How a glide moves on from where it started.
#[derive(Clone, Copy)]
enum Motion {
    /// To where a mouse wheel's steps sent it.
    Step { to: Point<Pixels> },
    /// On from a touchpad's swipe, at first by this many pixels per second.
    Coast { velocity: Point<f32> },
}

impl Default for Motion {
    fn default() -> Self {
        Self::Step {
            to: Point::default(),
        }
    }
}

impl Motion {
    /// The offset `after` this long from `from`, and whether it goes on.
    fn at(self, from: Point<Pixels>, after: Duration) -> (Point<Pixels>, bool) {
        let after = after.as_secs_f32();
        match self {
            Self::Step { to } => {
                let progress = (after / GLIDE.as_secs_f32()).min(1.0);
                // Ease out (cubic): fast at the step, settling into place.
                let eased = 1.0 - (1.0 - progress).powi(3);
                (from + (to - from) * eased, progress < 1.0)
            }
            Self::Coast { velocity } => {
                let left = (-after / COAST_TIME).exp();
                let far = velocity.map(|v| px(v * COAST_TIME * (1.0 - left)));
                let speed = velocity.x.hypot(velocity.y) * left;
                (from + far, speed > COAST_TO)
            }
        }
    }
}

#[derive(Default)]
struct Glide {
    from: Point<Pixels>,
    motion: Motion,
    /// The touchpad's moves so far, and whether something waits for the
    /// fingers to lift.
    swipe: Swipe,
    watched: bool,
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

impl Glide {
    /// Starts `motion` from `from`, as of `started`; returns its generation.
    fn start(&mut self, from: Point<Pixels>, motion: Motion, started: Instant) -> u64 {
        self.from = from;
        self.motion = motion;
        self.started = Some(started);
        self.shown = from;
        self.generation += 1;
        self.generation
    }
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
        self.moved(handle, before, after, event, window, cx);
        match self.0.borrow().view {
            Some(view) => cx.notify(view),
            None => window.refresh(),
        }
        true
    }

    /// Turns a move of `handle` from `before` to `after` by `event` into a
    /// glide when it came from a mouse-wheel step, and lets a touchpad's
    /// coast once the fingers lift.
    fn moved(
        &self,
        handle: &ScrollHandle,
        before: Point<Pixels>,
        after: Point<Pixels>,
        event: &ScrollEvent,
        window: &mut Window,
        cx: &mut App,
    ) {
        let now = cx.background_executor().now();
        if event.delta.precise() || cx.reduce_motion() {
            let watch = {
                let mut glide = self.0.borrow_mut();
                glide.started = None;
                let swiped = COASTS && event.source == ScrollSource::Pointer && !cx.reduce_motion();
                if swiped {
                    glide.swipe.add(now, after - before);
                }
                swiped && !std::mem::replace(&mut glide.watched, true)
            };
            if watch {
                coast_when_lifted(self.clone(), handle.clone(), window, cx);
            }
            return;
        }
        let generation = {
            let mut glide = self.0.borrow_mut();
            // A step during a glide adds to where that one was going.
            let base = match glide.motion {
                Motion::Step { to } if glide.started.is_some() && glide.shown == before => to,
                _ => before,
            };
            let to = clamped(handle, base + (after - before));
            glide.start(before, Motion::Step { to }, now)
        };
        handle.set_offset(before);
        glide_frame(self.clone(), handle.clone(), generation, window);
    }

    /// Ends a coast where it is, as fingers coming down do.
    fn stop_coasting(&self) {
        let mut glide = self.0.borrow_mut();
        if matches!(glide.motion, Motion::Coast { .. }) {
            glide.started = None;
        }
    }
}

/// Whether a touchpad's scrolling needs its momentum from here. macOS and
/// Windows send it themselves; on Linux an app is to add it when the fingers
/// lift, which GPUI leaves out (it drops Wayland's `axis_stop`).
const COASTS: bool = cfg!(any(target_os = "linux", target_os = "freebsd"));

/// How long after its last event a swipe counts as lifted: a touchpad reports
/// every 7 to 16ms while fingers move on it. Taking a slow report for a lift
/// does little harm, as the next one ends the coast.
const LIFTED: Duration = Duration::from_millis(24);

/// How far back the speed at the lift looks.
const SWIPE_WINDOW: Duration = Duration::from_millis(50);

/// The least time a swipe's moves count as taking, in seconds: after a slow
/// frame several arrive at once.
const SWIPE_LEAST: f32 = 0.016;

/// The speeds, in pixels per second, a swipe has to end with to coast, a
/// coast ends at, and one starts with at most.
const COAST_FROM: f32 = 150.0;
const COAST_TO: f32 = 10.0;
const COAST_MOST: f32 = 8000.0;

/// How long a coast takes to slow to about a third of its speed.
const COAST_TIME: f32 = 0.325;

/// The last moves of a touchpad.
#[derive(Default)]
struct Swipe(Vec<(Instant, Point<Pixels>)>);

impl Swipe {
    fn add(&mut self, now: Instant, by: Point<Pixels>) {
        if self.lifted(now) {
            self.0.clear();
        }
        self.0
            .retain(|(at, _)| now.saturating_duration_since(*at) <= SWIPE_WINDOW);
        self.0.push((now, by));
    }

    fn lifted(&self, now: Instant) -> bool {
        self.0
            .last()
            .is_none_or(|(last, _)| now.saturating_duration_since(*last) >= LIFTED)
    }

    /// Its speed in pixels per second, if it is one to coast with. Fingers
    /// that rest before they lift slow down first.
    fn velocity(&self) -> Option<Point<f32>> {
        let [(first, _), moves @ ..] = self.0.as_slice() else {
            return None;
        };
        // Two events can be a click of a wheel that reports pixels.
        let (last, _) = moves.get(1..)?.last()?;
        let seconds = last
            .saturating_duration_since(*first)
            .as_secs_f32()
            .max(SWIPE_LEAST);
        let far = moves
            .iter()
            .fold(point(0.0, 0.0), |sum: Point<f32>, (_, by)| {
                sum + by.map(f32::from)
            });
        let velocity = far.map(|by| by / seconds);
        let speed = velocity.x.hypot(velocity.y);
        (speed >= COAST_FROM).then(|| velocity.map(|v| v * (COAST_MOST / speed).min(1.0)))
    }
}

/// Watches `handle`'s container until the fingers scrolling it lift, then
/// lets it coast if they were moving.
fn coast_when_lifted(glide: ScrollGlide, handle: ScrollHandle, window: &mut Window, cx: &mut App) {
    window
        .spawn(cx, async move |cx| {
            let mut wait = LIFTED;
            loop {
                cx.background_executor().timer(wait).await;
                let more = cx.update(|window, cx| {
                    let now = cx.background_executor().now();
                    let mut state = glide.0.borrow_mut();
                    let last = state.swipe.0.last().map(|(at, _)| *at)?;
                    if !state.swipe.lifted(now) {
                        return Some(LIFTED.saturating_sub(now.saturating_duration_since(last)));
                    }
                    state.watched = false;
                    let velocity = std::mem::take(&mut state.swipe).velocity();
                    if let Some(velocity) = velocity.filter(|_| !cx.reduce_motion()) {
                        let from = clamped(&handle, handle.offset());
                        // From the last move on, so the wait does not show.
                        let generation = state.start(from, Motion::Coast { velocity }, last);
                        drop(state);
                        handle.set_offset(from);
                        glide_frame(glide.clone(), handle.clone(), generation, window);
                    }
                    None
                });
                match more {
                    Ok(Some(more)) => wait = more,
                    _ => break,
                }
            }
        })
        .detach();
}

/// GPUI hands a wheel event to every scroll container under the pointer,
/// so a page scrolls along with a scrollable area or tab strip inside it.
/// A browser scrolls only the innermost container that can still move that
/// way, and passes the wheel on to the next one out once it reaches its end.
/// A browser also eases a mouse wheel's steps (GPUI's lines) over a few
/// frames, where GPUI jumps by three lines at once; a touchpad's pixels
/// follow the fingers as they are, and coast on when they lift. Moving focus by keyboard to a control the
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
            let pressed = glide.clone();
            window.on_mouse_event(move |_: &ScrollEvent, phase, _, _| {
                if phase == DispatchPhase::Capture {
                    noted.set(watched.offset());
                    glide.stop_coasting();
                }
            });
            window.on_mouse_event(move |_: &MouseDownEvent, phase, _, _| {
                if phase == DispatchPhase::Capture {
                    pressed.stop_coasting();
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
                glide.moved(&handle, before, after, event, window, cx);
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
                    let after = now.saturating_duration_since(started);
                    let (to, more) = state.motion.at(state.from, after);
                    let at = clamped(&handle, to);
                    // A coast ends where the content does.
                    let more = more && (at == to || at != state.shown);
                    state.shown = at;
                    if !more {
                        state.started = None;
                    }
                    Some((at, more, state.view))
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
