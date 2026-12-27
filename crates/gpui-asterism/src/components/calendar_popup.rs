//! What Astryx's date fields share: the calendar button in the field, the
//! surface that opens under it, and how focus moves between the two.

use std::{cell::Cell, rc::Rc};

use asterism_tokens::{Component, Tokens};
use gpui::{
    Action, AnyElement, App, Context, ElementId, Entity, FocusHandle, InteractiveElement as _,
    IntoElement, KeyBinding, KeyContext, ParentElement as _, Role, SharedString, Stateful,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window,
    base::{DeferredPopover, FocusTrapElement as _, GlobalState, Popup, actions::Cancel},
    prelude::FluentBuilder as _,
    px,
};

use crate::mirror::{self, Div, div};

use super::{
    PopoverAlignment, PopoverPlacement, drop_shadows,
    focus::ControlFocus,
    icon::Glyph,
    padding_box,
    popover::{
        FOCUS_IN_FRAMES, Placed, anchor, focus_first_tab_stop, focused_close_button, place, toward,
    },
    selector_field::{named, open_state_icon},
    tooltip::entrance,
};
use crate::{
    container::{AlignsEdges, publish_scoped},
    fade,
    i18n::translate,
    scope::{scope, scoped_tokens},
    styled::LayerText as _,
    theme::{ActiveTheme as _, ColorExt as _, shadows},
};

const CONTEXT: &str = "CalendarField";

/// Moves focus from the field's last control into its open calendar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Action)]
#[action(namespace = astryx_calendar_popup, no_json)]
struct EnterCalendar;

pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("escape", Cancel, Some(CONTEXT)),
        KeyBinding::new("tab", EnterCalendar, Some(CONTEXT)),
    ]);
}

/// What a field remembers about its calendar across frames.
struct PopupState {
    /// While the calendar is open, what tells the layers around it so.
    open: Option<DeferredPopover>,
    /// Holds the field's controls and its calendar.
    root: FocusHandle,
    toggle: FocusHandle,
    surface: FocusHandle,
    close: FocusHandle,
    /// How many frames tried to move focus from the surface into it.
    focus_tries: Rc<Cell<u8>>,
    _focus_out: Subscription,
}

impl PopupState {
    fn new(window: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        let root = cx.focus_handle();
        let focus_out = cx.on_focus_out(&root, window, |this, _, window, cx| {
            // A window that loses focus keeps its focused control, and an
            // open calendar.
            let moved_on = window
                .focused(cx)
                .is_some_and(|focused| !this.root.contains(&focused, window));
            if moved_on && this.open.take().is_some() {
                cx.notify();
            }
        });
        Self {
            open: None,
            root,
            toggle: cx.focus_handle(),
            surface: cx.focus_handle(),
            close: cx.focus_handle(),
            focus_tries: Rc::default(),
            _focus_out: focus_out,
        }
    }
}

/// A date field's calendar for one render.
#[derive(Clone)]
pub(super) struct CalendarPopup {
    state: Entity<PopupState>,
    /// The field's main control, which takes the focus a closing calendar
    /// would strand.
    home: FocusHandle,
    /// Whether the calendar stays closed.
    locked: bool,
}

/// Where the calendar goes this frame.
pub(super) struct PopupPlace {
    id: ElementId,
    pub(super) placed: Placed,
    /// How far it slides in.
    step: f32,
}

impl CalendarPopup {
    /// The calendar of the field `id`.
    pub(super) fn new(
        id: &ElementId,
        home: FocusHandle,
        locked: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        Self {
            state: window.use_keyed_state(named(id, "calendar-popup"), cx, PopupState::new),
            home,
            locked,
        }
    }

    pub(super) fn is_open(&self, cx: &App) -> bool {
        self.state.read(cx).open.is_some()
    }

    pub(super) fn open(&self, cx: &mut App) {
        if self.locked || self.is_open(cx) {
            return;
        }
        let layer = GlobalState::register_deferred_popover(cx);
        self.state.update(cx, |state, cx| {
            state.open = Some(layer);
            cx.notify();
        });
    }

    /// Puts focus on the open surface's first control.
    fn enter(&self, window: &mut Window, cx: &mut App) {
        let state = self.state.read(cx);
        state.focus_tries.set(0);
        let surface = state.surface.clone();
        window.focus(&surface, cx);
        window.refresh();
    }

    /// Closes the calendar. Focus that would be left on it, or on nothing,
    /// goes to the field's main control.
    pub(super) fn close(&self, window: &mut Window, cx: &mut App) {
        let (closed, root, surface) = self.state.update(cx, |state, cx| {
            cx.notify();
            (
                state.open.take().is_some(),
                state.root.clone(),
                state.surface.clone(),
            )
        });
        let detached = surface.contains_focused(window, cx)
            || root.is_focused(window)
            || window.focused(cx).is_none();
        if closed && detached {
            window.focus(&self.home, cx);
        }
    }

    /// Opens the calendar and moves focus into it, or closes it.
    pub(super) fn toggle(&self, window: &mut Window, cx: &mut App) {
        if self.locked {
            return;
        }
        if self.is_open(cx) {
            self.close(window, cx);
        } else {
            self.open(cx);
            self.enter(window, cx);
        }
    }

    /// Whether focus is on one of the field's controls, and not in its
    /// calendar.
    pub(super) fn field_focused(&self, window: &Window, cx: &App) -> bool {
        let state = self.state.read(cx);
        state.root.contains_focused(window, cx)
            && !state.root.is_focused(window)
            && !state.surface.contains_focused(window, cx)
    }

    /// The button with the calendar icon, which toggles the calendar.
    /// `target` is the icon's theme target.
    pub(super) fn toggle_button(
        &self,
        id: &ElementId,
        target: Component,
        tab_stop: bool,
        dimmed: bool,
        t: &Tokens,
        window: &Window,
        cx: &App,
    ) -> impl IntoElement + use<> {
        let open = self.is_open(cx);
        let (icon, color) = open_state_icon(target, Glyph::Calendar, open, 0.0, t, window, cx);
        let toggle = self.state.read(cx).toggle.clone();
        let focus = ControlFocus::with_handle(toggle, false, window);
        let ring = focus.ring(t, t.focus.outline_color, t.radius.element, 0.0);
        let label = if open {
            "@astryx.dateInput.toggleCalendarClose"
        } else {
            "@astryx.dateInput.openCalendar"
        };
        let popup = self.clone();
        mirror::Button::new(named(id, "toggle"))
            .track_focus(&focus.handle)
            .tab_stop(tab_stop)
            .accessibility_label(translate(cx, label, &[]))
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .text_color(color.hsla())
            .when(dimmed, |this| this.opacity(0.5))
            .when(!self.locked, |this| this.cursor_pointer())
            .on_click(move |_, window, cx| popup.toggle(window, cx))
            .child(icon)
            .children(ring)
    }

    /// Places the calendar flush against the field, sliding in by a step.
    pub(super) fn place(&self, id: &ElementId, window: &mut Window, cx: &mut App) -> PopupPlace {
        let id = named(id, "popover");
        let step = cx.tokens().space.s1;
        let placed = place(
            &id,
            PopoverPlacement::Below,
            PopoverAlignment::Start,
            0.0,
            window,
            cx,
        );
        PopupPlace { id, placed, step }
    }

    /// `frame`, the field's controls, with `content` in a surface named
    /// `label` under them while there is any.
    pub(super) fn anchored(
        &self,
        place: PopupPlace,
        frame: impl IntoElement,
        label: SharedString,
        content: Option<AnyElement>,
        window: &mut Window,
        cx: &mut App,
    ) -> Popup {
        let surface = match content {
            Some(content) => Some(self.surface(&place, label, content, window, cx)),
            None => {
                entrance(place.id.clone(), false, place.step, window, cx);
                None
            }
        };
        Popup::new(place.id, frame)
            .anchor(anchor(PopoverPlacement::Below, PopoverAlignment::Start))
            .offset(px(0.0))
            .w_full()
            .when_some(place.placed.boundary, Popup::boundary)
            .when_some(surface, Popup::content)
    }

    fn surface(
        &self,
        place: &PopupPlace,
        label: SharedString,
        content: AnyElement,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let PopupPlace { id, placed, step } = place;
        let state = self.state.read(cx);
        let (surface, close, tries) = (
            state.surface.clone(),
            state.close.clone(),
            state.focus_tries.clone(),
        );
        if surface.is_focused(window) && tries.get() < FOCUS_IN_FRAMES {
            tries.set(tries.get() + 1);
            focus_first_tab_stop(surface.clone(), Some(close.clone()), tries, window, cx);
        }
        let entering = entrance(id.clone(), true, *step, window, cx);
        let toward = toward(placed.side, cx);
        let t = cx.tokens();
        let radius = t.radius.container;
        let focus = ControlFocus::with_handle(surface.clone(), false, window);
        let (inset, outset): (Vec<_>, Vec<_>) = shadows(t.shadow.low)
            .into_iter()
            .partition(|shadow| shadow.inset);
        let close_button = {
            let popup = self.clone();
            focused_close_button(
                named(id, "close"),
                translate(cx, "@astryx.dateInput.closeCalendar", &[]),
                &close,
                move |window, cx| popup.close(window, cx),
                window,
                cx,
            )
        };
        let outside = self.clone();
        let geometry = placed.geometry.clone();
        let panel = div()
            .id(named(id, "calendar-layer"))
            .role(Role::Dialog)
            .aria_label(label)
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
            .max_w(window.viewport_size().width - px(2.0 * t.space.s4))
            // The field is not outside its calendar.
            .on_mouse_down_out(move |event, window, cx| {
                let on_field = geometry
                    .read(cx)
                    .trigger
                    .is_some_and(|field| field.contains(&event.position));
                if !on_field {
                    outside.close(window, cx);
                }
            })
            .when(!outset.is_empty(), |this| {
                this.child(drop_shadows(outset, [radius; 4], 0.0))
            })
            .when(!inset.is_empty(), |this| {
                this.child(padding_box(0.0, [radius; 4]).shadow(inset))
            })
            .child(publish_scoped(
                AlignsEdges(false),
                fade::publish_backdrop(t.color.background_popover, content, cx),
            ))
            .child(placed.measure_layer())
            .children(focus.ring(&t, t.focus.outline_color, radius, 0.0))
            .child(close_button)
            .focus_trap(named(id, "trap"), &surface);
        let step = (toward.0 * entering.step, toward.1 * entering.step);
        // Themes recolor text inside the surface (`astryx-popover`).
        scope(
            scoped_tokens(&t, Component::Popover, &[], cx),
            placed.exactly(panel, step),
        )
        .into_any_element()
    }

    /// The element of the field `id`, with `context` for keys of its own.
    /// Escape closes an open calendar, and Tab goes into it from the field's
    /// last control, which `last` says has focus.
    pub(super) fn field(
        &self,
        id: &ElementId,
        context: &'static str,
        last: impl Fn(&Window) -> bool + 'static,
        cx: &App,
    ) -> Stateful<Div> {
        let mut contexts = KeyContext::default();
        contexts.add(CONTEXT);
        contexts.add(context);
        let state = self.state.read(cx);
        let (toggle, surface) = (state.toggle.clone(), state.surface.clone());
        div()
            .id(id.clone())
            .key_context(contexts)
            .track_focus(&state.root)
            .when(state.open.is_some(), |this| {
                let (escaped, entering) = (self.clone(), self.clone());
                this.on_action(move |_: &Cancel, window, cx| escaped.close(window, cx))
                    // The calendar follows the field's last control in the
                    // Tab order, though it paints after the page.
                    .on_action(move |_: &EnterCalendar, window, cx| {
                        let on_last = !toggle.is_focused(window)
                            && !surface.contains_focused(window, cx)
                            && last(window);
                        if on_last {
                            entering.enter(window, cx);
                        } else {
                            cx.propagate();
                        }
                    })
            })
    }
}
