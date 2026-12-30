//! How a conversation keeps to its newest message: Astryx's
//! `useChatStreamScroll` and `useChatNewMessages`.

use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};

use gpui::{
    App, Context, ElementId, Entity, Pixels, ScrollHandle, Task, WeakEntity, Window, point, px,
};

use crate::components::scroll_chain::ScrollGlide;

/// How close to the bottom a scroll must end to follow again
/// (`lockThreshold`), and how far from it the button shows
/// (`buttonThreshold`).
const LOCK_DISTANCE: f32 = 10.0;
const BUTTON_DISTANCE: f32 = 100.0;
/// The spring that follows new content.
const DAMPING: f32 = 0.7;
const STIFFNESS: f32 = 0.05;
const MASS: f32 = 1.25;
const TICK: f32 = 1.0 / 60.0;
/// How long after its last move a scroll has ended. GPUI has no `scrollend`.
const SCROLL_END: Duration = Duration::from_millis(150);
/// GPUI rounds how far a container scrolls to two decimals.
const STILL: f32 = 0.02;

/// Scrolls a [`ChatLayout`](super::ChatLayout) from outside: keep one and
/// give it to the layout with [`scroll_handle`](super::ChatLayout::scroll_handle).
///
/// It does nothing until the layout has drawn, and nothing once it is gone.
#[derive(Clone, Default)]
pub struct ChatScrollHandle(Rc<RefCell<Option<WeakEntity<Follow>>>>);

impl ChatScrollHandle {
    /// A handle no layout has drawn with yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Goes to the bottom of the conversation, as its scroll button does, and
    /// follows from there unless
    /// [`auto_follow`](super::ChatLayout::auto_follow) is off. A message
    /// added in the same update is included, so call it as one is sent.
    pub fn scroll_to_bottom(&self, window: &mut Window, cx: &mut App) {
        let state = self.0.borrow().as_ref().and_then(WeakEntity::upgrade);
        if let Some(state) = state {
            Follow::to_bottom(&state, window, cx);
        }
    }

    /// Points this handle at the conversation drawn now.
    pub(super) fn attach(&self, state: &Entity<Follow>) {
        *self.0.borrow_mut() = Some(state.downgrade());
    }
}

/// Where a conversation is scrolled to, and whether it follows what is added.
pub(super) struct Follow {
    pub(super) scroll: ScrollHandle,
    /// Whether it keeps to the bottom, until the reader scrolls up.
    locked: bool,
    /// Whether added content follows at all (Astryx's `enabled`).
    auto_follow: bool,
    /// Whether it was told to go to the bottom since the last layout. What
    /// that layout adds counts too: a message is often sent along with it.
    asked: bool,
    /// Whether it has shown the bottom of content that scrolls. Until then
    /// it goes there at once.
    filled: bool,
    scrolled_up: bool,
    new_messages: bool,
    last_message: Option<ElementId>,
    /// How far down it was scrolled when last seen or set, and how far it
    /// could: a position above the last one is the reader's doing.
    top: f32,
    max: f32,
    spring: Option<Spring>,
    /// The spring waits this long, for the wheel to move the conversation.
    held_until: Option<Instant>,
    scroll_end: Option<Task<()>>,
    /// The first message in view, and how far down the conversation it
    /// started.
    pub(super) anchor: Option<(ElementId, Pixels)>,
    pub(super) glide: ScrollGlide,
}

#[derive(Clone, Copy, Default)]
struct Spring {
    /// Kept apart from the offset, which is clamped at each layout.
    position: f32,
    velocity: f32,
    ticked: Option<Instant>,
}

impl Spring {
    /// Moves toward `target`. Returns whether it has yet to land.
    fn step(&mut self, target: f32, now: Instant) -> bool {
        let position = self.position.clamp(0.0, target);
        let away = target - position;
        if away.abs() < 0.5 && self.velocity.abs() < 0.1 {
            self.position = target;
            return false;
        }
        let ticks = self.ticked.map_or(1.0, |ticked| {
            now.saturating_duration_since(ticked).as_secs_f32() / TICK
        });
        self.ticked = Some(now);
        self.velocity = (DAMPING * self.velocity + STIFFNESS * away) / MASS;
        self.position = position + self.velocity * ticks;
        true
    }
}

impl Follow {
    pub(super) fn new() -> Self {
        Self {
            scroll: ScrollHandle::new(),
            locked: true,
            auto_follow: true,
            asked: false,
            filled: false,
            scrolled_up: false,
            new_messages: false,
            last_message: None,
            top: 0.0,
            max: 0.0,
            spring: None,
            held_until: None,
            scroll_end: None,
            anchor: None,
            glide: ScrollGlide::new(),
        }
    }

    pub(super) fn new_messages(&self) -> bool {
        self.new_messages
    }

    /// Whether content added now keeps it at the bottom: always while locked,
    /// or, without `auto_follow`, only on its way there.
    fn following(&self) -> bool {
        self.locked && (self.auto_follow || self.asked || self.spring.is_some())
    }

    /// Takes the layout's setting; turning following back on while at the
    /// bottom follows again, and while scrolled up keeps the reader's place.
    pub(super) fn set_auto_follow(&mut self, auto_follow: bool) {
        if self.auto_follow == auto_follow {
            return;
        }
        self.auto_follow = auto_follow;
        if auto_follow {
            self.locked = self.max - self.offset() <= LOCK_DISTANCE;
        }
    }

    /// Whether the button that goes back to the bottom shows.
    pub(super) fn offers_bottom(&self) -> bool {
        self.scrolled_up || self.new_messages
    }

    fn offset(&self) -> f32 {
        -f32::from(self.scroll.offset().y)
    }

    fn set_offset(&mut self, top: f32) {
        self.top = top.clamp(0.0, self.max);
        self.scroll
            .set_offset(point(self.scroll.offset().x, px(-self.top)));
    }

    /// The message to keep in place: the first one in view, for a reader up
    /// in the conversation. At the very top a browser keeps none.
    pub(super) fn held(&self) -> Option<ElementId> {
        let (id, _) = self.anchor.as_ref()?;
        (!self.following() && self.offset() > 0.0).then(|| id.clone())
    }

    /// Scrolls by as much as the message to keep in place moved: it now
    /// starts `start` down the conversation.
    pub(super) fn keep(&mut self, start: Pixels) {
        let Some((_, before)) = self.anchor.take() else {
            return;
        };
        let by = before - start;
        if by.abs() <= px(STILL) {
            return;
        }
        let from = self.scroll.offset();
        self.scroll.set_offset(point(from.x, from.y + by));
        self.top = self.offset();
        self.glide.shift(point(px(0.0), by));
    }

    /// Notes a scroll since the last look, and stops following when it went
    /// up: a container that shrank lands on its bottom instead.
    fn read(&mut self, cx: &mut Context<'_, Self>) {
        let top = self.offset();
        if (top - self.top).abs() <= STILL {
            return;
        }
        if top < self.top && self.max - top >= 1.0 && self.locked {
            self.locked = false;
            self.spring = None;
        }
        self.top = top;
        if self.locked {
            return;
        }
        self.scroll_end = Some(cx.spawn(async move |follow, cx| {
            cx.background_executor().timer(SCROLL_END).await;
            let _ = follow.update(cx, |follow: &mut Self, cx| {
                if follow.max - follow.offset() <= LOCK_DISTANCE {
                    follow.locked = true;
                    cx.notify();
                }
            });
        }));
    }

    /// Before each layout: a conversation that follows without a spring
    /// shows its bottom in the same frame.
    pub(super) fn before_layout(&mut self, cx: &mut Context<'_, Self>) {
        self.read(cx);
        if self.locked && (!self.filled || (self.following() && cx.reduce_motion())) {
            self.spring = None;
            self.scroll.scroll_to_bottom();
        }
    }

    /// After each layout, with the last message drawn. Returns whether the
    /// button changed.
    pub(super) fn after_layout(
        state: &Entity<Self>,
        last_message: Option<ElementId>,
        window: &Window,
        cx: &mut App,
    ) -> bool {
        let reduce_motion = cx.reduce_motion();
        let (changed, springs) = state.update(cx, |follow, cx| {
            let before = (follow.offers_bottom(), follow.new_messages);
            let was_filled = follow.filled;
            let max = f32::from(follow.scroll.max_offset().y);
            let grew = max > follow.max + STILL;
            follow.max = max;
            if follow.locked && (!follow.filled || (follow.following() && reduce_motion)) {
                follow.top = follow.offset();
                follow.filled |= max > 0.0;
            } else {
                follow.read(cx);
            }
            if last_message.is_some() && last_message != follow.last_message {
                follow.last_message = last_message;
                // Opening with following off is not news.
                follow.new_messages |= !follow.following() && (follow.auto_follow || was_filled);
            }
            follow.scrolled_up = follow.max - follow.top > BUTTON_DISTANCE && !follow.following();
            let springs = grew && follow.following() && follow.max - follow.top > STILL;
            follow.asked = false;
            let after = (follow.offers_bottom(), follow.new_messages);
            (before != after, springs)
        });
        if springs {
            Self::spring(state, window, cx);
        }
        changed
    }

    /// Goes back to the bottom, and follows from there.
    pub(super) fn to_bottom(state: &Entity<Self>, window: &Window, cx: &mut App) {
        let reduce_motion = cx.reduce_motion();
        state.update(cx, |follow, cx| {
            follow.locked = true;
            follow.filled = true;
            follow.scrolled_up = false;
            follow.new_messages = false;
            follow.held_until = None;
            follow.scroll_end = None;
            follow.top = follow.offset();
            follow.asked = true;
            cx.notify();
        });
        if !reduce_motion {
            Self::spring(state, window, cx);
        }
    }

    /// Lets a wheel turned up move the conversation before the spring does.
    pub(super) fn hold(&mut self, now: Instant) {
        if self.spring.is_some() {
            self.held_until = Some(now + SCROLL_END);
        }
    }

    fn spring(state: &Entity<Self>, window: &Window, cx: &mut App) {
        let started = state.update(cx, |follow, _| {
            let idle = follow.spring.is_none();
            if idle {
                follow.spring = Some(Spring {
                    position: follow.top,
                    ..Spring::default()
                });
            }
            idle
        });
        if started {
            Self::next_frame(state, window);
        }
    }

    fn next_frame(state: &Entity<Self>, window: &Window) {
        let state = state.downgrade();
        window.on_next_frame(move |window, cx| {
            let Some(state) = state.upgrade() else {
                return;
            };
            let now = cx.background_executor().now();
            let more = state.update(cx, |follow, cx| {
                follow.read(cx);
                let more = follow.tick(now);
                cx.notify();
                more
            });
            if more {
                Self::next_frame(&state, window);
            }
        });
    }

    /// Moves the spring on by a frame. Returns whether it goes on.
    fn tick(&mut self, now: Instant) -> bool {
        let Some(mut spring) = self.spring.filter(|_| self.locked && self.max > 0.0) else {
            self.spring = None;
            return false;
        };
        if self.held_until.is_some_and(|until| now < until) {
            return true;
        }
        self.held_until = None;
        let more = spring.step(self.max, now);
        self.set_offset(spring.position);
        self.spring = more.then_some(spring);
        more
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_spring_lands_on_a_target_that_moves() {
        let mut spring = Spring::default();
        let mut now = Instant::now();
        let mut target = 200.0;
        let mut frames = 0;
        while spring.step(target, now) {
            frames += 1;
            assert!(frames < 600, "it never lands");
            if frames == 10 {
                assert!(spring.position > 0.0 && spring.position < target);
                target = 300.0;
            }
            now += Duration::from_secs_f32(TICK);
        }
        assert!((spring.position - 300.0).abs() < f32::EPSILON);
    }
}
