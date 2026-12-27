//! Animations that go on for as long as they are drawn. A browser moves
//! those by itself and leaves out the ones scrolled away; here each step
//! redraws the view, so one out of view asks for none.

use std::time::{Duration, Instant};

use gpui::{App, ElementId, Entity, Global, IntoElement, Styled as _, Task, Window, canvas};

use super::pointer_through::seen;

/// The least time between two [timed](Endless::next_at) redraws.
const TICK: Duration = Duration::from_nanos(1_000_000_000 / 60);

/// How many ticks a redraw may come late to before it goes ahead.
const RESTS: usize = 4;

/// How often a slow fade steps: more would not show, and each redraws a view.
pub(super) const FADE_STEP: Duration = Duration::from_nanos(1_000_000_000 / 30);

/// An animation kept from one frame to the next.
#[derive(Clone)]
pub(super) struct Endless(Entity<State>);

struct State {
    started: Instant,
    /// The next redraw, and when it is due.
    wake: Option<(Instant, Task<()>)>,
}

impl Endless {
    /// The animation `id`, which starts when it is first drawn.
    pub(super) fn new(id: impl Into<ElementId>, window: &mut Window, cx: &mut App) -> Self {
        Self(window.use_keyed_state(id.into(), cx, |_, cx| State {
            started: cx.background_executor().now(),
            wake: None,
        }))
    }

    /// How long ago it started.
    pub(super) fn elapsed(&self, cx: &App) -> Duration {
        let now = cx.background_executor().now();
        now.saturating_duration_since(self.0.read(cx).started)
    }

    /// Drops the redraw it waits for.
    pub(super) fn hold(&self, cx: &mut App) {
        if self.0.read(cx).wake.is_some() {
            self.0.update(cx, |state, _| state.wake = None);
        }
    }

    /// A child for what it animates, which asks for the next frame while
    /// that is in view.
    pub(super) fn next_frame() -> impl IntoElement {
        in_view(|window, _| window.request_animation_frame())
    }

    /// [`next_frame`](Self::next_frame) for one that next changes `after`
    /// this long since it started.
    pub(super) fn next_at(self, after: Duration) -> impl IntoElement {
        in_view(move |window, cx| {
            let due = self.0.read(cx).started + after;
            self.wake_at(on_shared_tick(due, cx), window, cx);
        })
    }

    /// Redraws its view with the first frame after `due`, unless it does so
    /// sooner.
    fn wake_at(&self, due: Instant, window: &mut Window, cx: &mut App) {
        if cx.has_global::<Held>() || matches!(&self.0.read(cx).wake, Some((at, _)) if *at <= due) {
            return;
        }
        self.0.update(cx, |state, cx| {
            let task = cx.spawn_in(window, async move |state, cx| {
                let executor = cx.background_executor().clone();
                let mut at = due;
                // Late, as where a frame takes longer to draw than a step
                // lasts, it waits for a tick to come. Redrawn at once, two
                // animations would take turns and leave the window no time
                // for anything else; waiting, they meet on a tick. A timer
                // that is always late must not hold it for good.
                for _ in 0..RESTS {
                    executor
                        .timer(at.saturating_duration_since(executor.now()))
                        .await;
                    let now = executor.now();
                    if now <= at + TICK / 2 {
                        break;
                    }
                    let Ok(next) = cx.update(|_, cx| on_shared_tick(now + TICK / 2, cx)) else {
                        return;
                    };
                    at = next;
                }
                cx.on_next_frame(move |_, cx| {
                    let _ = state.update(cx, |state, cx| {
                        state.wake = None;
                        cx.notify();
                    });
                });
            });
            state.wake = Some((due, task));
        });
    }
}

/// Runs `f` in each frame its parent shows in.
fn in_view(f: impl FnOnce(&mut Window, &mut App) + 'static) -> impl IntoElement {
    canvas(
        move |bounds, window, cx| {
            if seen(window).intersects(&bounds) {
                f(window, cx);
            }
        },
        |_, (), _, _| {},
    )
    .absolute()
    .inset_0()
}

/// Has the timed animations stay as they are until something else redraws
/// them, for a benchmark: a timer would run out in more of the frames it
/// counts on a slower machine.
#[doc(hidden)]
pub fn hold_timed_animations(cx: &mut App) {
    cx.set_global(Held);
}

/// Set by [`hold_timed_animations`].
struct Held;

impl Global for Held {}

/// Where the shared ticks are counted from.
struct Clock(Instant);

impl Global for Clock {}

/// `at`, or the first tick after it. Animations started at different times
/// step at different moments: sharing ticks, they redraw a view together,
/// [`TICK`] apart at most often, whatever the display's rate.
fn on_shared_tick(at: Instant, cx: &mut App) -> Instant {
    if !cx.has_global::<Clock>() {
        let now = cx.background_executor().now();
        cx.set_global(Clock(now));
    }
    let origin = cx.global::<Clock>().0;
    let ticks = at
        .saturating_duration_since(origin)
        .as_nanos()
        .div_ceil(TICK.as_nanos());
    origin + nanos(ticks * TICK.as_nanos())
}

pub(super) fn nanos(nanos: u128) -> Duration {
    Duration::from_nanos(u64::try_from(nanos).unwrap_or(u64::MAX))
}
