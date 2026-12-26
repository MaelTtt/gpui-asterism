//! Clicks on a surface that belong to a control inside it.

use std::{cell::Cell, rc::Rc};

use gpui::{App, ClickEvent, ElementId, InteractiveElement, MouseDownEvent, Window};

use super::selection::selected_text;

/// Keeps a disabled control's presses from the surface it is in, as a focusable
/// one does: GPUI Kit's disabled checkbox and radio take no focus.
pub(super) fn keep_presses<E: InteractiveElement>(control: E) -> E {
    control.on_any_mouse_down(|_, window, _| window.prevent_default())
}

/// Whether the press a click ends began on a control inside a clickable
/// surface (a card, a row), which keeps that click. GPUI's focusable elements
/// claim a press (`prevent_default`) before the surface's own listener sees
/// it, as Astryx's `hasInteractiveAncestor` finds the control the target sits
/// in.
#[derive(Clone)]
pub(super) struct NestedPress(Rc<Cell<bool>>);

impl NestedPress {
    pub(super) fn of(surface: &ElementId, window: &mut Window, cx: &mut App) -> Self {
        let claimed = window
            .use_keyed_state((surface.clone(), "nested-press"), cx, |_, _| {
                Rc::new(Cell::new(false))
            })
            .read(cx)
            .clone();
        Self(claimed)
    }

    /// The surface's listener for every press, whichever the button.
    pub(super) fn watch(&self) -> impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static {
        let claimed = self.0.clone();
        move |_, window, _| claimed.set(window.default_prevented())
    }

    /// Whether `event` is a control's rather than the surface's.
    pub(super) fn claimed(&self, event: &ClickEvent) -> bool {
        !event.is_keyboard() && self.0.get()
    }

    /// Whether `event` clicks the surface itself: neither a control in it nor
    /// the end of a press that selected its text.
    pub(super) fn is_on_surface(
        &self,
        event: &ClickEvent,
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        !self.claimed(event) && !selected_text(event, window, cx)
    }
}
