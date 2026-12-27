//! One Tab stop for a group whose items the arrow keys move between, as
//! Astryx's `useListFocus` gives it (`hasRovingTabIndex`).
//!
//! GPUI Kit's `Toolbar` moves focus with the arrow keys, but leaves each item
//! its own Tab stop, and the items are elements of the app's, whose stops the
//! group cannot take away. So the group answers Tab instead: from one of its
//! items Tab leaves it, and from outside Tab enters it at the item that last
//! had focus.

use std::any::type_name;

use gpui::{
    App, Axis, ElementId, FocusHandle, InteractiveElement as _, IntoElement, KeyBinding,
    KeyDownEvent, ParentElement as _, RenderOnce, SharedString, Styled as _, Subscription,
    WeakFocusHandle, Window, actions, base::active_focus_trap,
};

use super::keyboard_hint::KeyboardHint;
use crate::mirror;

actions!(asterism_one_stop, [LeaveForward, LeaveBackward]);

/// The key context of a group that is one Tab stop.
const CONTEXT: &str = "AsterismOneStop";

/// The key context of a control that uses the arrow keys itself. In a group
/// they never leave it, so there Tab moves on to the group's next item.
pub(crate) const OWN_ARROWS: &str = "AsterismOwnArrows";

/// The same, for the fields of GPUI Kit, whose arrow keys move the caret.
const FIELDS: [&str; 2] = ["Input", "TimeField"];

pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("tab", LeaveForward, Some(CONTEXT)),
        KeyBinding::new("shift-tab", LeaveBackward, Some(CONTEXT)),
    ]);
}

/// A group's focus, across frames.
struct OneStop {
    /// Whether focus was on one of its items in the last frame.
    inside: bool,
    /// The item that last had focus. Weak: a kept handle would keep GPUI
    /// from moving focus on once its control is gone.
    last: Option<WeakFocusHandle>,
    _entered: Subscription,
}

/// A group that is one Tab stop, and whose ends Home and End move to. A
/// component of its own, so that it renders right where `group` does.
#[derive(IntoElement)]
pub(crate) struct OneTabStop {
    id: ElementId,
    group: mirror::Toolbar,
    hint: Option<Axis>,
}

impl OneTabStop {
    /// `group`'s own id is `id`.
    pub(crate) fn new(id: ElementId, group: mirror::Toolbar) -> Self {
        Self {
            id,
            group,
            hint: None,
        }
    }

    /// Shows Astryx's keyboard hint, with the arrow keys along `axis`, when
    /// Tab first enters the group.
    pub(crate) fn hint(mut self, axis: Axis) -> Self {
        self.hint = Some(axis);
        self
    }
}

impl RenderOnce for OneTabStop {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (group, inside) = one_tab_stop(self.group, &self.id, window, cx);
        let Some(axis) = self.hint else { return group };
        let visible = inside && window.last_input_was_keyboard();
        let hint = KeyboardHint::new(&self.id, true, inside, visible, window, cx);
        group
            .relative()
            .capture_key_down(hint.on_key_down())
            .child(hint.measure_focused())
            .children(hint.element(axis, window, cx))
    }
}

/// The group, and whether focus is on one of its items.
fn one_tab_stop(
    group: mirror::Toolbar,
    id: &ElementId,
    window: &mut Window,
    cx: &mut App,
) -> (mirror::Toolbar, bool) {
    // The handle GPUI Kit's toolbar keeps under its own id, for the group's
    // items to be told from the rest of the window's. GPUI renders each
    // component under its type name, as `tabs::tab_focus` explains.
    let component = SharedString::new_static(type_name::<gpui::base::Toolbar>());
    let container = window
        .with_id(component, |window| {
            window.use_keyed_state(id.clone(), cx, |_, cx| cx.focus_handle().tab_stop(false))
        })
        .read(cx)
        .clone();
    let state = window.use_keyed_state(ElementId::from((id.clone(), "one-stop")), cx, |_, cx| {
        let container = container.clone();
        // Runs after Tab moved focus and before anything is drawn, so focus
        // never shows on the item it is taken from.
        let entered = cx.observe_keystrokes(move |this: &mut OneStop, event, window, cx| {
            if event.keystroke.key != "tab" || this.inside || !holds_focus(&container, window, cx) {
                return;
            }
            let last = this.last.as_ref().and_then(WeakFocusHandle::upgrade);
            let items = items(&container, window, cx);
            let item = last
                .filter(|last| items.contains(last))
                .or_else(|| items.first().cloned());
            if let Some(item) = item {
                item.focus(window, cx);
            }
        });
        OneStop {
            inside: false,
            last: None,
            _entered: entered,
        }
    });
    let inside = holds_focus(&container, window, cx);
    let layer_open = !inside && container.contains_focused(window, cx);
    let focused = window.focused(cx);
    state.update(cx, |state, _| {
        state.inside = inside;
        if inside {
            state.last = focused.map(|item| item.downgrade());
        }
    });
    let leave = |forward: bool| {
        let container = container.clone();
        move |window: &mut Window, cx: &mut App| {
            if !holds_focus(&container, window, cx) || has_own_arrows(window) {
                cx.propagate();
            } else {
                leave(&container, forward, window, cx);
            }
        }
    };
    let (next, previous) = (leave(true), leave(false));
    let group = group
        // An open layer's keys are its own.
        .disabled(layer_open)
        .key_context(CONTEXT)
        .on_action(move |_: &LeaveForward, window, cx| next(window, cx))
        .on_action(move |_: &LeaveBackward, window, cx| previous(window, cx))
        .on_key_down(move |event: &KeyDownEvent, window, cx| {
            let end = match event.keystroke.key.as_str() {
                "home" => false,
                "end" => true,
                _ => return,
            };
            if event.keystroke.modifiers.modified() || !holds_focus(&container, window, cx) {
                return;
            }
            let items = items(&container, window, cx);
            if let Some(item) = if end { items.last() } else { items.first() } {
                item.focus(window, cx);
                cx.stop_propagation();
            }
        });
    (group, inside)
}

/// Whether focus is on one of the group's items, rather than outside it or in
/// a layer an item opened, which keeps focus to itself.
fn holds_focus(container: &FocusHandle, window: &Window, cx: &App) -> bool {
    container.contains_focused(window, cx)
        && active_focus_trap(window, cx).is_none_or(|trap| !container.contains(&trap, window))
}

/// Whether the focused item uses the arrow keys itself.
fn has_own_arrows(window: &Window) -> bool {
    window
        .context_stack()
        .iter()
        .rev()
        .take_while(|context| !context.contains(CONTEXT))
        .any(|context| {
            context.contains(OWN_ARROWS) || FIELDS.iter().any(|field| context.contains(field))
        })
}

/// The window's Tab stops from the first to the last. GPUI only moves focus
/// from one to the next, so this walks them and puts focus back.
fn tab_order(window: &mut Window, cx: &mut App) -> Vec<FocusHandle> {
    let start = window.focused(cx);
    window.blur(cx);
    let mut stops = Vec::new();
    loop {
        window.focus_next(cx);
        match window.focused(cx) {
            Some(stop) if !stops.contains(&stop) => stops.push(stop),
            _ => break,
        }
    }
    match start {
        Some(start) => window.focus(&start, cx),
        None => window.blur(cx),
    }
    stops
}

fn items(container: &FocusHandle, window: &mut Window, cx: &mut App) -> Vec<FocusHandle> {
    let mut stops = tab_order(window, cx);
    stops.retain(|stop| container.contains(stop, window));
    stops
}

/// Moves focus to the first stop after the group, or before it, around the
/// window's ends and within a dialog that holds the group.
fn leave(container: &FocusHandle, forward: bool, window: &mut Window, cx: &mut App) {
    let trap = active_focus_trap(window, cx);
    let stops = tab_order(window, cx);
    let at = window
        .focused(cx)
        .and_then(|focused| stops.iter().position(|stop| *stop == focused));
    let Some(at) = at else {
        cx.propagate();
        return;
    };
    let count = stops.len();
    let outside = (1..count)
        .map(|step| {
            &stops[(if forward {
                at + step
            } else {
                at + count - step
            }) % count]
        })
        .find(|stop| {
            !container.contains(stop, window)
                && trap.as_ref().is_none_or(|trap| trap.contains(stop, window))
        });
    if let Some(stop) = outside {
        stop.focus(window, cx);
    }
}
