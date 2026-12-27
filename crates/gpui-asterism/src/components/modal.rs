//! What dialogs, drawers and sheets share: the press on their backdrop, the
//! Escape that reaches them from anywhere, and the focus they give back.

use std::{
    cell::{Cell, RefCell},
    rc::{Rc, Weak},
};

use gpui::{
    AnyElement, App, ElementId, FocusHandle, Global, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, StatefulInteractiveElement as _, Styled as _, Subscription,
    WeakFocusHandle, Window, WindowId,
    base::{GlobalState, POPUP_PRIORITY, active_focus_trap, layer_priority},
};

use crate::mirror::div;

type OpenChange = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// The paint priorities GPUI Kit gives each level of dialogs.
const LAYER_STRIDE: usize = 1000;

/// A modal's backdrop, which dismisses it when a press both begins and ends
/// on it. A press that closes a popup open above the modal is the popup's:
/// the next one dismisses the modal (Astryx's `useBackdropPress`).
#[derive(IntoElement)]
pub(super) struct Backdrop {
    painted: AnyElement,
    dismiss: Rc<dyn Fn(&mut Window, &mut App)>,
}

impl Backdrop {
    pub(super) fn new(
        painted: impl IntoElement,
        dismiss: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            painted: painted.into_any_element(),
            dismiss: Rc::new(dismiss),
        }
    }
}

impl RenderOnce for Backdrop {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let popup_was_open = window
            .use_keyed_state("popup-was-open", cx, |_, _| Rc::new(Cell::new(false)))
            .read(cx)
            .clone();
        let pressed = popup_was_open.clone();
        div()
            .id("backdrop")
            .absolute()
            .inset_0()
            // Before the popups hear of the press and close.
            .capture_any_mouse_down(move |_, _, cx| {
                pressed.set(GlobalState::is_in_deferred_context(cx));
            })
            .on_click(move |_, window, cx| {
                let closed_a_popup =
                    popup_was_open.take() && !GlobalState::is_in_deferred_context(cx);
                if !closed_a_popup {
                    (self.dismiss)(window, cx);
                }
            })
            .child(self.painted)
    }
}

/// What tells the layers one can cover from the others: a modal's, or a
/// panel's without a scrim.
type Among = (WindowId, bool);

thread_local! {
    /// The layers drawn, in the order they opened. Not a GPUI global: updating
    /// one notifies its observers, which a render must not do.
    static OPENED: RefCell<Vec<(Among, Weak<usize>)>> = const { RefCell::new(Vec::new()) };
}

/// The number of the layer `id`, its own from the first frame this is called
/// for it to the first one it is not, and how many opened before it.
fn opened(id: &ElementId, modal: bool, window: &mut Window, cx: &mut App) -> (usize, usize) {
    let among = (window.window_handle().window_id(), modal);
    let name = if modal { "modal-layer" } else { "panel-layer" };
    let number = window
        .use_keyed_state((id.clone(), name), cx, |_, _| {
            OPENED.with_borrow_mut(|layers| {
                layers.retain(|(_, layer)| layer.strong_count() > 0);
                let last = layers.last().and_then(|(_, layer)| layer.upgrade());
                let number = Rc::new(last.map_or(0, |last| *last + 1));
                layers.push((among, Rc::downgrade(&number)));
                number
            })
        })
        .read(cx)
        .clone();
    let before = OPENED.with_borrow(|layers| {
        let before = layers.iter().filter(|(other, layer)| {
            *other == among && layer.upgrade().is_some_and(|layer| *layer < *number)
        });
        before.count()
    });
    (*number, before)
}

/// The paint priority of a drawer or sheet without a scrim: over the page
/// and the ones opened before it, under the page's popovers.
pub(super) fn panel_priority(id: &ElementId, window: &mut Window, cx: &mut App) -> usize {
    let (_, before) = opened(id, false, window, cx);
    layer_priority((10 + before).min(POPUP_PRIORITY - 1))
}

/// Where a modal is among those of its window: the last one opened covers
/// the others wherever it is written, as in a browser's top layer.
#[derive(Clone, Copy)]
pub(super) struct ModalLayer {
    /// The modal's own while it stays open, for GPUI Kit's `stacked_layer`.
    pub(super) id: usize,
    pub(super) level: usize,
}

impl ModalLayer {
    /// The layer of the modal `id`, from the first frame this is called for
    /// it to the first one it is not.
    pub(super) fn of(id: &ElementId, window: &mut Window, cx: &mut App) -> Self {
        let (id, below) = opened(id, true, window, cx);
        Self {
            id,
            // An app's own GPUI Kit dialog around it isn't in the list.
            level: below.max(layer_priority(0) / LAYER_STRIDE),
        }
    }

    /// The paint priority of a modal sliding out, which GPUI Kit's dialog no
    /// longer draws.
    pub(super) fn priority(self) -> usize {
        (self.level + 1) * LAYER_STRIDE
    }
}

/// The panels that take Escape from anywhere in their window, in the order
/// they opened.
#[derive(Default)]
struct EscapeLayers(Vec<(WindowId, Weak<()>)>);

impl Global for EscapeLayers {}

impl EscapeLayers {
    fn open(window: WindowId, cx: &mut App) -> Rc<()> {
        let layer = Rc::new(());
        let layers = &mut cx.default_global::<Self>().0;
        layers.retain(|(_, layer)| layer.strong_count() > 0);
        layers.push((window, Rc::downgrade(&layer)));
        layer
    }

    fn is_topmost(layer: &Weak<()>, window: WindowId, cx: &App) -> bool {
        let mut open = cx.global::<Self>().0.iter().rev();
        open.find(|(id, layer)| *id == window && layer.strong_count() > 0)
            .is_some_and(|(_, topmost)| topmost.ptr_eq(layer))
    }
}

/// The Escape that closes a panel while focus is outside it.
#[derive(Default)]
pub(super) struct WindowEscape {
    /// The latest close handler and whether Escape may close.
    latest: Rc<RefCell<Option<(OpenChange, bool)>>>,
    /// Held while the panel is open.
    held: RefCell<Option<(Subscription, Rc<()>)>>,
}

impl WindowEscape {
    pub(super) fn update(&self, handler: Option<OpenChange>, allowed: bool) {
        *self.latest.borrow_mut() = handler.map(|handler| (handler, allowed));
    }

    /// Takes Escape, in this window, while focus is outside the panel (on
    /// the page, on a toast, or nowhere since the control that had it went)
    /// and no other modal holds it: the panel opened last is then the
    /// top-most layer the press closes. Focus inside the panel leaves Escape
    /// to its own key context, so a layer opened inside it closes first.
    pub(super) fn take(&self, focus: &FocusHandle, window: &Window, cx: &mut App) {
        if self.held.borrow().is_some() {
            return;
        }
        let latest = self.latest.clone();
        let focus = focus.clone();
        let window_id = window.window_handle().window_id();
        let open = EscapeLayers::open(window_id, cx);
        let layer = Rc::downgrade(&open);
        let subscription = cx.intercept_keystrokes(move |event, window, cx| {
            if window.window_handle().window_id() != window_id
                || event.keystroke.key != "escape"
                || event.keystroke.modifiers.modified()
                || focus.contains_focused(window, cx)
                || active_focus_trap(window, cx).is_some()
                || !EscapeLayers::is_topmost(&layer, window_id, cx)
            {
                return;
            }
            let Some((handler, allowed)) = latest.borrow().clone() else {
                return;
            };
            cx.stop_propagation();
            if allowed {
                handler(&false, window, cx);
            }
        });
        *self.held.borrow_mut() = Some((subscription, open));
    }

    pub(super) fn release(&self) {
        self.held.borrow_mut().take();
    }
}

/// Follows the focus of a modal, called on every render: whether focus is
/// its to give back, inside it or nowhere since the control that had it
/// went. A modal removed while open rather than closed first gives focus
/// back to `opener`, which is `None` while it is closed.
pub(super) fn track_focus(
    id: &ElementId,
    focus: &FocusHandle,
    opener: Option<FocusHandle>,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    let state = window
        .use_keyed_state((id.clone(), "return-focus"), cx, |window, cx| {
            cx.on_release_in(window, |state: &mut Rc<ReturnFocus>, window, cx| {
                let Some(opener) = state.opener.take() else {
                    return;
                };
                let held = state.held.take();
                window.defer(cx, move |window, cx| {
                    let focused = window.focused(cx);
                    if focused.is_none_or(|focused| held.is_some_and(|held| held == focused)) {
                        window.focus(&opener, cx);
                    }
                });
            })
            .detach();
            Rc::new(ReturnFocus::default())
        })
        .read(cx)
        .clone();
    *state.opener.borrow_mut() = opener;
    let Some(focused) = window.focused(cx) else {
        return true;
    };
    let mut held = state.held.borrow_mut();
    if focus.contains_focused(window, cx) {
        *held = Some(focused.downgrade());
    } else if held.as_ref().is_some_and(|held| *held != focused) {
        *held = None;
    }
    held.is_some()
}

#[derive(Default)]
struct ReturnFocus {
    opener: RefCell<Option<FocusHandle>>,
    /// What had focus inside the modal when it was last drawn. GPUI can go on
    /// calling it focused once it is gone, alone or with the modal. Every
    /// focus change draws.
    held: RefCell<Option<WeakFocusHandle>>,
}
