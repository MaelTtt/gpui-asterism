//! Opening a navigation menu on hover, as Astryx's `useMenuHover`: the
//! pointer opens it, and leaving closes what the pointer opened. A press or
//! a key still opens it for good.

use std::time::{Duration, Instant};

use gpui::{App, Context, ElementId, Entity, FocusHandle, Subscription, Task, Window};

/// How long after a hover opened the menu a press confirms it rather than
/// closing it (`DEFAULT_CLICK_GUARD_MS`).
const CLICK_GUARD: Duration = Duration::from_millis(500);
/// How long after a close the pointer reaching the trigger does not open the
/// menu again: one that covered its trigger puts it back under a pointer
/// that never moved (`REOPEN_SUPPRESS_MS`).
const REOPEN_SUPPRESS: Duration = Duration::from_millis(300);
/// How long the pointer may be away before the menu closes (`hideDelay`).
const HIDE_DELAY: Duration = Duration::from_millis(200);

/// Whether a menu is open, and what the pointer has to do with it.
pub(super) struct MenuHover {
    open: bool,
    /// The pointer opened it, so it closes once the pointer leaves.
    by_hover: bool,
    opened_at: Option<Instant>,
    closed_at: Option<Instant>,
    over_trigger: bool,
    over_menu: bool,
    hide: Option<Task<()>>,
    /// Takes Escape while the pointer holds the menu open: focus is
    /// elsewhere, so the menu hears of no key.
    escape: Option<Subscription>,
    /// Focused in place of the menu where a hover opens it and nothing had
    /// focus.
    nowhere: FocusHandle,
}

impl MenuHover {
    /// The state of the menu `id`, across frames.
    pub(super) fn of(id: &ElementId, window: &mut Window, cx: &mut App) -> Entity<Self> {
        window.use_keyed_state(
            ElementId::Name(format!("{id}-menu-hover").into()),
            cx,
            |_, cx| Self {
                open: false,
                by_hover: false,
                opened_at: None,
                closed_at: None,
                over_trigger: false,
                over_menu: false,
                hide: None,
                escape: None,
                nowhere: cx.focus_handle(),
            },
        )
    }

    pub(super) fn is_open(&self) -> bool {
        self.open
    }

    /// Where focus goes as the menu opens, if not into the menu: a hover
    /// leaves it where it is.
    pub(super) fn keeps_focus(&self, window: &Window, cx: &App) -> Option<FocusHandle> {
        self.by_hover
            .then(|| window.focused(cx).unwrap_or_else(|| self.nowhere.clone()))
    }

    /// The pointer reached or left the trigger.
    pub(super) fn trigger_hovered(
        &mut self,
        over: bool,
        window: &Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.over_trigger = over;
        if !over {
            self.closed_at = None;
            self.left(cx);
            return;
        }
        let now = cx.background_executor().now();
        let just_closed = self
            .closed_at
            .is_some_and(|at| now.duration_since(at) < REOPEN_SUPPRESS);
        if just_closed {
            return;
        }
        self.hide = None;
        if !self.open {
            self.open = true;
            self.by_hover = true;
            self.opened_at = Some(now);
            self.take_escape(window, cx);
            cx.notify();
        }
    }

    fn take_escape(&mut self, window: &Window, cx: &mut Context<'_, Self>) {
        let this = cx.weak_entity();
        let window_id = window.window_handle().window_id();
        self.escape = Some(cx.intercept_keystrokes(move |event, window, cx| {
            if window.window_handle().window_id() != window_id
                || event.keystroke.key != "escape"
                || event.keystroke.modifiers.modified()
            {
                return;
            }
            if let Some(this) = this.upgrade() {
                this.update(cx, |this, cx| this.close(cx));
                cx.stop_propagation();
            }
        }));
    }

    /// The pointer reached or left the menu.
    pub(super) fn menu_hovered(&mut self, over: bool, cx: &mut Context<'_, Self>) {
        self.over_menu = over;
        if over {
            self.hide = None;
        } else {
            self.left(cx);
        }
    }

    fn left(&mut self, cx: &mut Context<'_, Self>) {
        // The menu may hear of the pointer before the trigger loses it.
        if !self.by_hover || self.over_trigger || self.over_menu {
            return;
        }
        self.hide = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(HIDE_DELAY).await;
            _ = this.update(cx, |this, cx| this.close(cx));
        }));
    }

    /// The popover opened or closed by itself: a press, a key, or a press
    /// outside it.
    pub(super) fn changed(&mut self, open: bool, cx: &mut Context<'_, Self>) {
        if open {
            self.open = true;
            self.pin();
            cx.notify();
        } else if self.over_trigger {
            self.pressed(cx);
        } else {
            self.close(cx);
        }
    }

    /// Enter or Space on the trigger, which always opens the menu for good:
    /// focus is still there only where a hover opened it.
    pub(super) fn key_pressed(&mut self, cx: &mut Context<'_, Self>) {
        self.open = true;
        self.pin();
        cx.notify();
    }

    /// A press on the trigger of the open menu, or on what stands for it in
    /// the menu.
    pub(super) fn pressed(&mut self, cx: &mut Context<'_, Self>) {
        let now = cx.background_executor().now();
        let confirms = self
            .opened_at
            .is_some_and(|at| now.duration_since(at) < CLICK_GUARD);
        if confirms {
            self.pin();
            cx.notify();
        } else {
            self.close(cx);
        }
    }

    fn pin(&mut self) {
        self.by_hover = false;
        self.opened_at = None;
        self.closed_at = None;
        self.hide = None;
        self.escape = None;
    }

    pub(super) fn close(&mut self, cx: &mut Context<'_, Self>) {
        self.pin();
        self.open = false;
        // It is drawn no more, so it hears of no pointer leaving.
        self.over_menu = false;
        self.closed_at = Some(cx.background_executor().now());
        cx.notify();
    }
}
