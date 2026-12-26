//! Opening a navigation menu on hover, as Astryx's `useMenuHover`: the
//! pointer opens it, and leaving closes what the pointer opened. A press or
//! a key still opens it for good.

use std::{
    cell::Cell,
    rc::Rc,
    time::{Duration, Instant},
};

use gpui::{
    App, Bounds, Context, ElementId, Entity, FocusHandle, Pixels, Point, Subscription, Task,
    WeakEntity, Window, WindowId,
};

use super::{
    dropdown_menu::{CLICK_GUARD, REOPEN_SUPPRESS, heading_for},
    popover::FOCUS_IN_FRAMES,
};

/// How long the pointer rests on the trigger before a menu beside it opens
/// (`showDelay`).
const SHOW_DELAY: Duration = Duration::from_millis(150);
/// How long the pointer may be away before the menu closes (`hideDelay`).
const HIDE_DELAY: Duration = Duration::from_millis(200);

type OpenChange = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// The menu open in a window. Opening another closes it, as the web's
/// `popover="auto"` does.
#[derive(Clone)]
struct OpenMenu(WindowId, WeakEntity<MenuHover>);

impl gpui::Global for OpenMenu {}

/// Whether a menu is open, and what the pointer has to do with it.
pub(super) struct MenuHover {
    open: bool,
    /// The pointer opened it, so it closes once the pointer leaves.
    by_hover: bool,
    opened_at: Option<Instant>,
    closed_at: Option<Instant>,
    over_area: bool,
    over_nested: Option<&'static str>,
    over_trigger: bool,
    over_menu: bool,
    show_delay: Duration,
    hide_delay: Duration,
    /// How long after a hover opened the menu a press keeps it open.
    click_guard: Duration,
    /// Opens or closes the menu once its delay has passed.
    timer: Option<Task<()>>,
    /// Takes Escape while the pointer holds the menu open: focus is
    /// elsewhere, so the menu hears of no key.
    escape: Option<Subscription>,
    /// Where the menu was last drawn.
    surface: Option<Bounds<Pixels>>,
    on_change: Option<OpenChange>,
    trigger: FocusHandle,
    menu: FocusHandle,
    /// Focused in place of the menu where a hover opens it and nothing had
    /// focus.
    nowhere: FocusHandle,
    /// The frames that have tried to move focus into the menu.
    focus_in: Rc<Cell<u8>>,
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
                over_area: false,
                over_nested: None,
                over_trigger: false,
                over_menu: false,
                show_delay: Duration::ZERO,
                hide_delay: HIDE_DELAY,
                click_guard: CLICK_GUARD,
                timer: None,
                escape: None,
                surface: None,
                on_change: None,
                trigger: cx.focus_handle(),
                menu: cx.focus_handle(),
                nowhere: cx.focus_handle(),
                focus_in: Rc::new(Cell::new(FOCUS_IN_FRAMES)),
            },
        )
    }

    /// How long the pointer waits before the menu opens and closes, and who
    /// hears of it.
    pub(super) fn configure(
        &mut self,
        show_delay: Duration,
        hide_delay: Duration,
        on_change: Option<OpenChange>,
    ) {
        self.show_delay = show_delay;
        self.hide_delay = hide_delay;
        self.on_change = on_change;
    }

    /// Waits before a hover opens the menu.
    pub(super) fn waits(&mut self) {
        self.show_delay = SHOW_DELAY;
    }

    /// For a menu that does not cover its trigger: it waits before a hover
    /// opens it, and a press on the trigger closes it however it opened.
    pub(super) fn opens_beside(&mut self) {
        self.waits();
        self.click_guard = Duration::ZERO;
    }

    /// Notes where the menu is drawn, for a pointer on its way there.
    pub(super) fn drawn_at(&mut self, surface: Option<Bounds<Pixels>>) {
        self.surface = surface;
    }

    pub(super) fn is_open(&self) -> bool {
        self.open
    }

    /// The focus of the control that opens the menu.
    pub(super) fn trigger_focus(&self) -> FocusHandle {
        self.trigger.clone()
    }

    /// The focus of the menu's own region.
    pub(super) fn menu_focus(&self) -> FocusHandle {
        self.menu.clone()
    }

    /// The frames that have tried to move focus into the menu, up to
    /// [`FOCUS_IN_FRAMES`]; all of them where focus stays out.
    pub(super) fn focus_in(&self) -> Rc<Cell<u8>> {
        self.focus_in.clone()
    }

    /// Where focus goes as the menu opens, if not into the menu: a hover
    /// leaves it where it is.
    pub(super) fn keeps_focus(&self, window: &Window, cx: &App) -> Option<FocusHandle> {
        self.by_hover
            .then(|| window.focused(cx).unwrap_or_else(|| self.nowhere.clone()))
    }

    /// The pointer reached or left the box the trigger fills but for the
    /// links and controls in it.
    pub(super) fn area_hovered(
        &mut self,
        over: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.over_area = over;
        self.part_hovered(window, cx);
    }

    /// The pointer reached or left `part`, a link or a control inside the
    /// trigger's box: there it is off the trigger.
    pub(super) fn nested_hovered(
        &mut self,
        part: &'static str,
        over: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if over {
            self.over_nested = Some(part);
        } else if self.over_nested == Some(part) {
            // It may have reached another before leaving this one.
            self.over_nested = None;
        }
        self.part_hovered(window, cx);
    }

    fn part_hovered(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let over = self.over_area && self.over_nested.is_none();
        if over != self.over_trigger {
            self.trigger_hovered(over, window, cx);
        }
    }

    /// The pointer reached or left the trigger.
    pub(super) fn trigger_hovered(
        &mut self,
        over: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.over_trigger = over;
        if !over {
            self.closed_at = None;
            if self.open {
                self.left(window, cx);
            } else {
                self.timer = None;
            }
            return;
        }
        let now = cx.background_executor().now();
        let just_closed = self
            .closed_at
            .is_some_and(|at| now.duration_since(at) < REOPEN_SUPPRESS);
        if just_closed {
            return;
        }
        self.timer = None;
        if self.open {
            return;
        }
        if self.show_delay.is_zero() {
            self.open_by_hover(window, cx);
        } else {
            self.after(self.show_delay, Self::open_by_hover, window, cx);
        }
    }

    fn after(
        &mut self,
        delay: Duration,
        run: impl FnOnce(&mut Self, &mut Window, &mut Context<'_, Self>) + 'static,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.timer = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(delay).await;
            _ = this.update_in(cx, run);
        }));
    }

    fn open_by_hover(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.by_hover = true;
        self.opened_at = Some(cx.background_executor().now());
        self.timer = None;
        self.focus_in.set(FOCUS_IN_FRAMES);
        self.take_escape(window, cx);
        self.opened(window, cx);
    }

    /// Opens the menu for good, with focus in it.
    fn open_pinned(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.pin();
        self.focus_in.set(0);
        self.opened(window, cx);
    }

    fn opened(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        cx.notify();
        if self.open {
            return;
        }
        self.open = true;
        let id = window.window_handle().window_id();
        let before = cx.try_global::<OpenMenu>().cloned();
        let this = cx.weak_entity();
        cx.set_global(OpenMenu(id, this));
        let other = before
            .filter(|OpenMenu(window, _)| *window == id)
            .and_then(|OpenMenu(_, menu)| menu.upgrade())
            .filter(|menu| *menu != cx.entity());
        if let Some(other) = other {
            other.update(cx, |other, cx| {
                if other.open {
                    other.close_to_trigger(window, cx);
                }
            });
        }
        self.report(window, cx);
    }

    fn report(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if let Some(on_change) = self.on_change.clone() {
            let open = self.open;
            window.defer(cx, move |window, cx| on_change(&open, window, cx));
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
                this.update(cx, |this, cx| this.close_to_trigger(window, cx));
                cx.stop_propagation();
            }
        }));
    }

    /// The pointer reached or left the menu.
    pub(super) fn menu_hovered(
        &mut self,
        over: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.over_menu = over;
        if over {
            self.timer = None;
        } else {
            self.left(window, cx);
        }
    }

    fn left(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        // The menu may hear of the pointer before the trigger loses it.
        if !self.by_hover || self.over_trigger || self.over_menu {
            return;
        }
        self.hide_from(window.mouse_position(), window, cx);
    }

    /// Closes the menu once the pointer has been away for the hide delay,
    /// unless it is still on its way there from `apex`, where it left. One
    /// that rests where it left closes the menu, where Astryx's stays open.
    fn hide_from(&mut self, apex: Point<Pixels>, window: &mut Window, cx: &mut Context<'_, Self>) {
        let hide = move |this: &mut Self, window: &mut Window, cx: &mut Context<'_, Self>| {
            let pointer = window.mouse_position();
            let on_its_way = pointer != apex
                && this
                    .surface
                    .is_some_and(|surface| heading_for(pointer, apex, surface));
            if on_its_way {
                this.hide_from(apex, window, cx);
            } else {
                this.close(window, cx);
            }
        };
        self.after(self.hide_delay, hide, window, cx);
    }

    /// The popover opened or closed by itself: a press, a key, or a press
    /// outside it.
    pub(super) fn changed(&mut self, open: bool, window: &mut Window, cx: &mut Context<'_, Self>) {
        if open {
            self.open_pinned(window, cx);
        } else if self.over_trigger {
            self.pressed(window, cx);
        } else {
            let pinned = !self.by_hover;
            self.close(window, cx);
            if pinned {
                // The popover gives focus back to what had it before the
                // menu opened: nothing, where a hover opened it.
                let (nowhere, trigger) = (self.nowhere.clone(), self.trigger.clone());
                window.defer(cx, move |window, cx| {
                    if nowhere.is_focused(window) {
                        window.focus(&trigger, cx);
                    }
                });
            }
        }
    }

    /// Enter or Space on the trigger, which always opens the menu for good:
    /// focus is still there only where a hover opened it.
    pub(super) fn key_pressed(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.open_pinned(window, cx);
    }

    /// A press on the trigger of the open menu, or on what stands for it in
    /// the menu.
    pub(super) fn pressed(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let now = cx.background_executor().now();
        let confirms = self
            .opened_at
            .is_some_and(|at| now.duration_since(at) < self.click_guard);
        if confirms {
            self.open_pinned(window, cx);
        } else {
            self.close(window, cx);
        }
    }

    fn pin(&mut self) {
        self.by_hover = false;
        self.opened_at = None;
        self.closed_at = None;
        self.timer = None;
        self.escape = None;
    }

    pub(super) fn close(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.pin();
        // It is drawn no more, so it hears of no pointer leaving.
        self.over_menu = false;
        self.closed_at = Some(cx.background_executor().now());
        cx.notify();
        if self.open {
            self.open = false;
            self.report(window, cx);
        }
    }

    /// Closes the menu, giving the focus it held to its trigger.
    pub(super) fn close_to_trigger(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.menu.contains_focused(window, cx) {
            window.focus(&self.trigger, cx);
        }
        self.close(window, cx);
    }
}
