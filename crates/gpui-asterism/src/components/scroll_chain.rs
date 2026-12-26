//! Wheel events that stop at the innermost container they scroll,
//! mouse-wheel steps that glide instead of jumping, and containers that
//! scroll to the control Tab reaches.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::{Duration, Instant},
};

use gpui::{
    App, DispatchPhase, ElementId, Entity, EntityId, Global, GlobalElementId, InteractiveElement,
    MouseDownEvent, ParentElement, Pixels, Point, ScrollEvent, ScrollHandle, ScrollSource,
    Styled as _, WeakEntity, Window, WindowId,
    base::{Scrollbar, ScrollbarAxis},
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
    /// With the fingers on a touchpad, and on once they lift.
    Swipe,
}

impl Default for Motion {
    fn default() -> Self {
        Self::Step {
            to: Point::default(),
        }
    }
}

/// The offset a mouse wheel's step from `from` to `to` has reached `after`
/// this long, and whether it goes on.
fn step_at(from: Point<Pixels>, to: Point<Pixels>, after: Duration) -> (Point<Pixels>, bool) {
    let progress = (after.as_secs_f32() / GLIDE.as_secs_f32()).min(1.0);
    // Ease out (cubic): fast at the step, settling into place.
    let eased = 1.0 - (1.0 - progress).powi(3);
    (from + (to - from) * eased, progress < 1.0)
}

#[derive(Default)]
struct Glide {
    from: Point<Pixels>,
    motion: Motion,
    swipe: Swipe,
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
    /// container does: a mouse-wheel step glides, and it follows a
    /// touchpad's fingers. Returns whether the container moves.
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

    /// Carries a glide along with content that moved `by`, as its handle
    /// did.
    pub(crate) fn shift(&self, by: Point<Pixels>) {
        let mut glide = self.0.borrow_mut();
        glide.from += by;
        glide.shown += by;
        if let Motion::Step { to } = &mut glide.motion {
            *to += by;
        }
        for (_, to) in &mut glide.swipe.0 {
            *to += by;
        }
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
        let swiped = COASTS && event.source == ScrollSource::Pointer && !cx.reduce_motion();
        if event.delta.precise() && swiped {
            let (at, starts) = {
                let mut glide = self.0.borrow_mut();
                let swiping = matches!(glide.motion, Motion::Swipe) && glide.shown == before;
                if !swiping {
                    glide.swipe.0.clear();
                    glide.started = None;
                }
                let from = glide.swipe.base(now, before);
                let to = clamped(handle, from + (after - before));
                glide.swipe.add(now, to);
                if glide.swipe.0.len() < 2 {
                    // The first move shows at once.
                    glide.started = None;
                    glide.motion = Motion::Swipe;
                    glide.shown = to;
                    (to, None)
                } else if glide.started.is_some() {
                    (before, None)
                } else {
                    (before, Some(glide.start(before, Motion::Swipe, now)))
                }
            };
            handle.set_offset(at);
            if let Some(generation) = starts {
                glide_frame(self.clone(), handle.clone(), generation, window);
            }
            return;
        }
        if event.delta.precise() || cx.reduce_motion() {
            self.0.borrow_mut().started = None;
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

    /// Ends a coast where it is, as scrolling anywhere does. The container
    /// scrolled goes on from there.
    fn stop_coasting(&self, now: Instant) {
        let mut glide = self.0.borrow_mut();
        if matches!(glide.motion, Motion::Swipe) && glide.swipe.lifted(now) {
            glide.started = None;
        }
    }

    /// Ends a swipe where it is, as a press does.
    fn stop_swipe(&self) {
        let mut glide = self.0.borrow_mut();
        if matches!(glide.motion, Motion::Swipe) {
            glide.swipe.0.clear();
            glide.started = None;
        }
    }
}

/// Whether a touchpad's scrolling needs its momentum from here. macOS and
/// Windows send it themselves; on Linux an app is to add it when the fingers
/// lift, which GPUI leaves out (it drops Wayland's `axis_stop`).
const COASTS: bool = cfg!(any(target_os = "linux", target_os = "freebsd"));

/// How long after its last event a swipe counts as lifted: a touchpad reports
/// every 7 to 16ms while fingers move on it. Until then a move goes on from
/// where the one before it went, after that from where the coast is.
const LIFTED: Duration = Duration::from_millis(24);

/// How far behind the fingers the content is drawn: a touchpad's reports and
/// the display's frames do not come at the same pace, so a frame falls
/// between two reports (Chromium's `kResampleLatency`).
const BEHIND: Duration = Duration::from_millis(5);

/// Reports closer than this came together, after a slow frame
/// (Chromium's `kResampleMinDelta`).
const TOGETHER: Duration = Duration::from_millis(2);

/// How long a swipe's reports are kept, and how far back its speed looks:
/// longer, and fingers that slow down would speed up as they lift.
const KEPT: Duration = Duration::from_millis(50);
const SPEED_WINDOW: Duration = Duration::from_millis(30);

/// The least speed that coasts, in pixels per second.
const COAST_FROM: f32 = 50.0;

/// A touchpad's last reports: when each came, and the offset it scrolls to.
#[derive(Default)]
struct Swipe(Vec<(Instant, Point<Pixels>)>);

impl Swipe {
    fn add(&mut self, now: Instant, to: Point<Pixels>) {
        match self.0.last_mut() {
            Some((at, last)) if now.saturating_duration_since(*at) < TOGETHER => *last = to,
            _ => self.0.push((now, to)),
        }
        self.0
            .retain(|(at, _)| now.saturating_duration_since(*at) <= KEPT);
    }

    fn lifted(&self, now: Instant) -> bool {
        self.0
            .last()
            .is_none_or(|(at, _)| now.saturating_duration_since(*at) >= LIFTED)
    }

    /// The offset a new report moves on from, with the content `shown`:
    /// where the last one went, or where the content coasted past it.
    fn base(&self, now: Instant, shown: Point<Pixels>) -> Point<Pixels> {
        let Some((_, last)) = self.0.last().copied() else {
            return shown;
        };
        if !self.lifted(now) {
            return last;
        }
        let heading = self
            .velocity()
            .unwrap_or_else(|| self.heading(self.0.len() - 1));
        onward(shown, last, heading)
    }

    /// Where the content is `now`, which way it moves, and whether it goes
    /// on without another report. Between two reports it is on the line
    /// through them; past the last one it coasts, so that nothing shows
    /// where the fingers lift.
    fn at(&self, now: Instant) -> Option<(Point<Pixels>, Point<f32>, bool)> {
        let (last_at, last) = *self.0.last()?;
        let time = now.checked_sub(BEHIND)?;
        if time >= last_at {
            let Some(velocity) = self.velocity() else {
                return Some((last, self.heading(self.0.len() - 1), false));
            };
            let (far, more) = coast(velocity, time.saturating_duration_since(last_at));
            return Some((last + far.map(px), velocity, more));
        }
        let next = self.0.iter().position(|(at, _)| *at > time)?;
        let (next_at, to) = self.0[next];
        let Some(&(from_at, from)) = next.checked_sub(1).and_then(|ix| self.0.get(ix)) else {
            return Some((to, point(0.0, 0.0), true));
        };
        let part = time.saturating_duration_since(from_at).as_secs_f32()
            / next_at.saturating_duration_since(from_at).as_secs_f32();
        Some((from + (to - from) * part, self.heading(next), true))
    }

    /// The way the report `ix` moved the content.
    fn heading(&self, ix: usize) -> Point<f32> {
        match ix.checked_sub(1) {
            Some(before) => (self.0[ix].1 - self.0[before].1).map(f32::from),
            None => point(0.0, 0.0),
        }
    }

    /// Its speed at the last report in pixels per second, if it is one to
    /// coast with: the slope of the line closest to the last reports.
    fn velocity(&self) -> Option<Point<f32>> {
        let (last_at, last) = *self.0.last()?;
        let recent = self
            .0
            .iter()
            .rev()
            .map(|(at, to)| (last_at.saturating_duration_since(*at), *to))
            .enumerate()
            // A slow touchpad has fewer than three reports in the window.
            .filter(|(ix, (ago, _))| *ix < 3 || *ago <= SPEED_WINDOW)
            .map(|(_, (ago, to))| (-ago.as_secs_f32(), (to - last).map(f32::from)));
        let (mut n, mut t, mut tt) = (0.0, 0.0, 0.0);
        let (mut to, mut tto) = (point(0.0, 0.0), point(0.0, 0.0));
        for (at, by) in recent {
            n += 1.0;
            t += at;
            tt += at * at;
            to += by;
            tto += by * at;
        }
        // Two reports can be a click of a wheel that reports pixels.
        if n < 3.0 {
            return None;
        }
        let velocity = (tto * n - to * t).map(|v: f32| v / (n * tt - t * t));
        // Fingers that just turned back do not throw the content the old way.
        let heading = self.heading(self.0.len() - 1);
        let onward = velocity.x * heading.x + velocity.y * heading.y > 0.0;
        (onward && velocity.x.hypot(velocity.y) >= COAST_FROM).then_some(velocity)
    }
}

/// How far a coast that starts with `velocity` has come `after` this long,
/// and whether it goes on: Chromium's touchpad fling
/// (`ui/events/gestures/fling_curve.cc`), whose speed falls off by a third
/// about every tenth of a second, and by a constant drag that ends it.
fn coast(velocity: Point<f32>, after: Duration) -> (Point<f32>, bool) {
    const ALPHA: f32 = 5707.62;
    const BETA: f32 = 172.0;
    const GAMMA: f32 = 3.7;
    let place = |t: f32| ALPHA * (1.0 - (-GAMMA * t).exp()) - BETA * t;
    let time_at = |speed: f32| -((speed + BETA) / (ALPHA * GAMMA)).ln() / GAMMA;

    let fastest = velocity.x.abs().max(velocity.y.abs());
    if fastest <= 0.0 {
        return (point(0.0, 0.0), false);
    }
    let from = time_at(fastest.min(ALPHA * GAMMA - BETA));
    let end = time_at(0.0);
    let now = from + after.as_secs_f32();
    let far = place(now.min(end)) - place(from);
    (velocity.map(|v| v / fastest * far), now < end)
}

/// `at`, or `shown` where that would take the content back against the way
/// it is `heading`: a report can fall short of where the content already is.
fn onward(shown: Point<Pixels>, at: Point<Pixels>, heading: Point<f32>) -> Point<Pixels> {
    let axis = |shown: Pixels, at: Pixels, heading: f32| {
        if f32::from(at - shown) * heading < 0.0 {
            shown
        } else {
            at
        }
    };
    point(
        axis(shown.x, at.x, heading.x),
        axis(shown.y, at.y, heading.y),
    )
}

/// GPUI hands a wheel event to every scroll container under the pointer,
/// so a page scrolls along with a scrollable area or tab strip inside it.
/// A browser scrolls only the innermost container that can still move that
/// way, and passes the wheel on to the next one out once it reaches its end.
/// A browser also eases a mouse wheel's steps (GPUI's lines) over a few
/// frames, where GPUI jumps by three lines at once; the content follows
/// fingers on a touchpad evenly, and coasts on when they lift. Moving focus
/// by keyboard to a control the container has scrolled out of view scrolls
/// back to it.
pub trait ContainScroll: InteractiveElement + ParentElement + Sized {
    /// Scrolls like a browser: stops a wheel event that moved this
    /// container, which tracks `handle`, from reaching the containers around
    /// it, leaves them a wheel along an axis it does not scroll, glides over a mouse wheel's steps (at once under reduced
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
            Scroller::note(&watched, window, cx);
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
            window.on_mouse_event(move |_: &ScrollEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture {
                    noted.set(watched.offset());
                    glide.stop_coasting(cx.background_executor().now());
                }
            });
            window.on_mouse_event(move |_: &MouseDownEvent, phase, _, _| {
                if phase == DispatchPhase::Capture {
                    pressed.stop_swipe();
                }
            });
        },
    )
    .absolute()
    .size_0();
    let element = match scrolled_axes(&mut element) {
        Some(axis) => {
            // GPUI otherwise turns an upright wheel sideways where only that
            // axis scrolls, and the page around it stands still.
            if axis != ScrollbarAxis::Both {
                element.interactivity().base_style.restrict_scroll_to_axis = Some(true);
            }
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
                    let (to, more) = match state.motion {
                        Motion::Step { to } => {
                            step_at(state.from, to, now.saturating_duration_since(started))
                        }
                        Motion::Swipe => match state.swipe.at(now) {
                            Some((to, heading, more)) => (onward(state.shown, to, heading), more),
                            None => (state.shown, false),
                        },
                    };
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

/// A contained scroll container being drawn, for what is deep inside it to
/// find ([`scroller_around`]).
pub(crate) struct Scroller {
    pub(crate) handle: ScrollHandle,
    /// The view it is drawn in: notify it after moving `handle`.
    pub(crate) view: EntityId,
    window: WindowId,
    path: Vec<ElementId>,
}

/// The scroll containers of every window, and some that are gone.
#[derive(Default)]
struct Scrollers(Vec<WeakEntity<Scroller>>);

impl Global for Scrollers {}

impl Scroller {
    /// Notes the container being painted, which tracks `handle`.
    fn note(handle: &ScrollHandle, window: &mut Window, cx: &mut App) {
        const KEY: &str = "scroller";
        let view = window.current_view();
        let scroller = window.use_keyed_state(KEY, cx, |window, cx| {
            let this = cx.weak_entity();
            let known = &mut cx.default_global::<Scrollers>().0;
            known.retain(|scroller| scroller.upgrade().is_some());
            known.push(this);
            Self {
                handle: handle.clone(),
                view,
                window: window.window_handle().window_id(),
                // `use_keyed_state` runs this under the state's own id.
                path: window.with_global_id(KEY.into(), |path, _| path[..path.len() - 2].to_vec()),
            }
        });
        scroller.update(cx, |scroller, _| {
            scroller.handle.clone_from(handle);
            scroller.view = view;
        });
    }
}

/// The innermost contained container around the element at `path` whose
/// content overflows its height.
pub(crate) fn scroller_around(
    path: &GlobalElementId,
    window: &Window,
    cx: &App,
) -> Option<Entity<Scroller>> {
    let window = window.window_handle().window_id();
    cx.try_global::<Scrollers>()?
        .0
        .iter()
        .filter_map(WeakEntity::upgrade)
        .filter(|scroller| {
            let scroller = scroller.read(cx);
            scroller.window == window
                && path.starts_with(&scroller.path)
                && scroller.handle.max_offset().y > px(0.0)
        })
        .max_by_key(|scroller| scroller.read(cx).path.len())
}

/// The scroll handle a container with `id` keeps across frames.
pub(crate) fn scroll_handle(id: &ElementId, window: &mut Window, cx: &mut App) -> ScrollHandle {
    let key = ElementId::NamedChild(std::sync::Arc::new(id.clone()), "contained-scroll".into());
    window
        .use_keyed_state(key, cx, |_, _| ScrollHandle::new())
        .read(cx)
        .clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reports of fingers moving at `speed`, each this many milliseconds
    /// after the one before it.
    fn swiped(start: Instant, speed: f32, gaps: &[u64]) -> (Swipe, Instant) {
        let (mut swipe, mut at) = (Swipe::default(), start);
        for gap in gaps {
            at += Duration::from_millis(*gap);
            let far = speed * at.duration_since(start).as_secs_f32();
            swipe.add(at, point(px(0.0), px(far)));
        }
        (swipe, at)
    }

    /// How far the content moves on each frame of a 120 Hz display while the
    /// reports come, and on each one after them.
    fn steps(speed: f32, gaps: &[u64], after: usize) -> (Vec<f32>, Vec<f32>) {
        let start = Instant::now();
        let mut reports = vec![];
        let (mut swipe, mut at) = (Swipe::default(), start);
        for gap in gaps {
            at += Duration::from_millis(*gap);
            reports.push(at);
        }
        let last = at;
        let (mut during, mut later) = (vec![], vec![]);
        let (mut shown, mut frame) = (None::<f32>, start);
        while later.len() < after {
            frame += Duration::from_secs_f32(1.0 / 120.0);
            for at in reports.extract_if(.., |at| *at <= frame) {
                let far = speed * at.duration_since(start).as_secs_f32();
                swipe.add(at, point(px(0.0), px(far)));
            }
            let Some((to, _, _)) = swipe.at(frame) else {
                continue;
            };
            let to = f32::from(to.y);
            if let Some(shown) = shown.replace(to) {
                let steps = if frame <= last {
                    &mut during
                } else {
                    &mut later
                };
                steps.push(to - shown);
            }
        }
        (during, later)
    }

    const UNEVEN: [u64; 24] = [
        7, 11, 8, 16, 7, 9, 13, 7, 8, 15, 10, 7, 12, 8, 7, 14, 9, 7, 11, 16, 8, 7, 10, 9,
    ];

    #[test]
    fn uneven_reports_move_the_content_by_even_steps() {
        let (during, _) = steps(1000.0, &UNEVEN, 1);
        let even = 1000.0 / 120.0;
        for step in &during[4..] {
            assert!((step - even).abs() < 0.1 * even, "{step} is not {even}");
        }
    }

    #[test]
    fn nothing_stops_or_jumps_where_the_fingers_lift() {
        let (_, later) = steps(1000.0, &UNEVEN, 60);
        assert!((later[0] - 1000.0 / 120.0).abs() < 1.0, "{}", later[0]);
        for pair in later.windows(2) {
            assert!(pair[1] > 0.0 && pair[1] < pair[0] + 0.01, "{pair:?}");
        }
    }

    #[test]
    fn a_touchpad_that_reports_slowly_coasts_too() {
        let (swipe, _) = swiped(Instant::now(), 600.0, &[16; 6]);
        let speed = swipe.velocity().expect("it coasts").y;
        assert!((speed - 600.0).abs() < 1.0, "{speed}");
    }

    #[test]
    fn fingers_that_turn_back_do_not_throw_the_content_on() {
        let (mut swipe, at) = swiped(Instant::now(), 1000.0, &[8; 6]);
        let back = swipe.0.last().expect("it moved").1 - point(px(0.0), px(2.0));
        swipe.add(at + Duration::from_millis(8), back);
        assert!(swipe.velocity().is_none());
    }

    #[test]
    fn a_report_after_a_slow_frame_goes_on_from_the_one_before() {
        let (swipe, at) = swiped(Instant::now(), 1000.0, &[8; 6]);
        let last = swipe.0.last().expect("it moved").1;
        let late = at + Duration::from_millis(40);
        let behind = last - point(px(0.0), px(6.0));
        assert_eq!(swipe.base(late, behind), last);
        let coasted = last + point(px(0.0), px(30.0));
        assert_eq!(swipe.base(late, coasted), coasted);
    }

    #[test]
    fn a_coast_slows_to_a_stop_the_same_both_ways() {
        let long = Duration::from_secs(10);
        let (down, more) = coast(point(0.0, 1000.0), long);
        assert!(!more);
        let (up, _) = coast(point(0.0, -1000.0), long);
        assert_eq!(down.y, -up.y);
        let (faster, _) = coast(point(0.0, 3000.0), long);
        assert!(faster.y > down.y && down.y > 0.0);
        assert_eq!(coast(point(0.0, 1000.0), Duration::ZERO).0.y, 0.0);
    }
}
