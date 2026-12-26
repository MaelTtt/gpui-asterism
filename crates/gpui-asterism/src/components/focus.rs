//! Astryx's keyboard focus outline.
//!
//! GPUI box shadows paint a filled shape, which shows through transparent
//! controls, and a border changes layout. So the outline is its own element:
//! absolutely positioned around the control, outside layout, drawn only while
//! the control has keyboard-visible focus, like CSS `:focus-visible`.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use asterism_tokens::{Color, Tokens};
use gpui::{
    App, Bounds, Context, ElementId, FocusHandle, InteractiveElement as _, IntoElement, KeyBinding,
    Keystroke, MouseButton, NoAction, ParentElement as _, Pixels, SharedString, Styled as _,
    Subscription, WeakFocusHandle, Window, canvas, prelude::FluentBuilder as _, px,
};

use crate::mirror::{Div, div};

use crate::theme::ColorExt as _;

/// A focusable control's focus for one render: the handle it keeps across
/// frames, keyed by its id, and whether it shows its outline.
pub(crate) struct ControlFocus {
    /// Passed to `gpui-base` through `track_focus`, so the control can read
    /// its own state.
    pub(crate) handle: FocusHandle,
    /// Keyboard-visible focus on an enabled control.
    pub(crate) visible: bool,
}

impl ControlFocus {
    pub(crate) fn new(id: &ElementId, disabled: bool, window: &mut Window, cx: &mut App) -> Self {
        let handle = window
            .use_keyed_state(id.clone(), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        Self::with_handle(handle, disabled, window)
    }

    /// Focus kept in a handle the control's owner made, so the owner can
    /// focus it.
    pub(crate) fn with_handle(handle: FocusHandle, disabled: bool, window: &Window) -> Self {
        let visible = !disabled && is_focus_visible(&handle, window);
        Self { handle, visible }
    }

    /// The [`focus_ring`] while the outline shows: add it with `children` as
    /// the box's last child.
    pub(crate) fn ring(&self, t: &Tokens, color: Color, radius: f32, border: f32) -> Option<Div> {
        self.visible.then(|| focus_ring(t, color, radius, border))
    }

    /// The outline at `offset` from the box instead of the theme's
    /// `--focus-outline-offset`, as CSS `outline-offset` sets it; a negative
    /// offset draws it inside the box.
    pub(crate) fn ring_at(
        &self,
        t: &Tokens,
        color: Color,
        radius: f32,
        offset: f32,
    ) -> Option<Div> {
        self.visible
            .then(|| outline(t, color, [radius; 4], [0.0; 4], offset))
    }

    /// The outline of a box whose corners (top-left, top-right,
    /// bottom-right, bottom-left) and border widths (top, right, bottom,
    /// left) differ, such as a button inside a `ButtonGroup`.
    pub(crate) fn ring_edges(
        &self,
        t: &Tokens,
        color: Color,
        corners: [f32; 4],
        borders: [f32; 4],
    ) -> Option<Div> {
        self.visible
            .then(|| focus_ring_edges(t, color, corners, borders))
    }

    /// While the control has focus, a box that notes where the control is,
    /// so a dialog it opens can enter from its side (`bounds_of`). Add it
    /// with `children`.
    pub(crate) fn locator(&self, window: &Window) -> Option<impl IntoElement + use<>> {
        self.handle.is_focused(window).then(|| {
            // Weak: a kept handle outlives its control, and GPUI moves focus
            // on from a handle that is still alive.
            let handle = self.handle.downgrade();
            canvas(
                move |bounds, _, _| {
                    FOCUSED_BOUNDS.with(|noted| *noted.borrow_mut() = Some((handle, bounds)));
                },
                |_, (), _, _| {},
            )
            .absolute()
            .inset_0()
        })
    }

    /// An outline drawn just inside the box instead, as CSS
    /// `outline-offset: calc(-1 * --focus-outline-width)` draws it, for a
    /// box with corner `radius` that sits flush against others (a menu row).
    pub(crate) fn inset_ring(&self, t: &Tokens, color: Color, radius: f32) -> Option<Div> {
        self.visible.then(|| {
            div()
                .absolute()
                .inset_0()
                .when(radius > 0.0, |this| this.rounded(px(radius)))
                .border(px(t.focus.outline_width))
                .border_color(color.hsla())
        })
    }
}

thread_local! {
    /// The focused control and where it was last drawn. Not a GPUI global:
    /// updating one notifies its observers, which a paint must not do.
    static FOCUSED_BOUNDS: RefCell<Option<(WeakFocusHandle, Bounds<Pixels>)>> =
        const { RefCell::new(None) };
}

/// Where the control `handle` focuses was last drawn, while it had focus.
pub(crate) fn bounds_of(handle: &FocusHandle) -> Option<Bounds<Pixels>> {
    FOCUSED_BOUNDS.with(|noted| {
        noted
            .borrow()
            .as_ref()
            .filter(|(focused, _)| focused.upgrade().as_ref() == Some(handle))
            .map(|(_, bounds)| *bounds)
    })
}

/// The hover group a control's parts style themselves by, unique to the
/// control: `kind` names the component, such as `"switch"`.
pub(crate) fn hover_group(kind: &str, id: &ElementId) -> SharedString {
    format!("astryx-{kind}-{id}").into()
}

/// A control's focus or blur callback.
pub(crate) type FocusChangeHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// The focus and blur callbacks of a control, across frames: the current
/// render's, which the focus subscriptions reach.
struct FocusCallbacks {
    on_focus: Option<FocusChangeHandler>,
    on_blur: Option<FocusChangeHandler>,
    _subscriptions: [Subscription; 2],
}

impl FocusCallbacks {
    fn new(handle: &FocusHandle, window: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        let focus_in = cx.on_focus_in(handle, window, |this, window, cx| {
            if let Some(handler) = this.on_focus.clone() {
                handler(window, cx);
            }
        });
        let focus_out = cx.on_focus_out(handle, window, |this, _, window, cx| {
            if let Some(handler) = this.on_blur.clone() {
                handler(window, cx);
            }
        });
        Self {
            on_focus: None,
            on_blur: None,
            _subscriptions: [focus_in, focus_out],
        }
    }
}

/// Calls `on_focus` and `on_blur` as the control `id`, focused through
/// `handle`, takes and loses focus (Astryx's `onFocus` and `onBlur`).
pub(crate) fn watch_focus(
    id: &ElementId,
    handle: &FocusHandle,
    on_focus: Option<FocusChangeHandler>,
    on_blur: Option<FocusChangeHandler>,
    window: &mut Window,
    cx: &mut App,
) {
    if on_focus.is_none() && on_blur.is_none() {
        return;
    }
    let handle = handle.clone();
    let callbacks = window.use_keyed_state(
        ElementId::from((id.clone(), "focus-callbacks")),
        cx,
        move |window, cx| FocusCallbacks::new(&handle, window, cx),
    );
    callbacks.update(cx, |callbacks, _| {
        callbacks.on_focus = on_focus;
        callbacks.on_blur = on_blur;
    });
}

/// The key context of a control that looks disabled and takes no press but
/// keeps its tab stop, as Astryx's `aria-disabled` ones do. GPUI has no way
/// to ask a focused element whether it is disabled.
pub(crate) const INERT: &str = "Inert";

/// Whether the focused control is [`INERT`].
pub(crate) fn on_inert(window: &Window) -> bool {
    in_context(INERT, window)
}

/// The key context of a control inside another's trigger that answers Enter
/// and Space itself.
pub(crate) const OWN_KEYS: &str = "OwnKeys";

/// Whether the focused control has [`OWN_KEYS`]: the one around it leaves it
/// its keys.
pub(crate) fn on_own_keys(window: &Window) -> bool {
    in_context(OWN_KEYS, window)
}

fn in_context(context: &str, window: &Window) -> bool {
    window
        .context_stack()
        .iter()
        .any(|entered| entered.contains(context))
}

/// `control`, a button inside a field or a trigger, whose presses and keys
/// do not reach the control around it.
pub(crate) fn stands_alone(control: impl IntoElement) -> Div {
    div()
        .flex()
        .key_context(OWN_KEYS)
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(control)
}

/// Whether GPUI would apply `focus_visible` styles to the control.
pub(crate) fn is_focus_visible(handle: &FocusHandle, window: &Window) -> bool {
    handle.is_focused(window) && window.last_input_was_keyboard()
}

thread_local! {
    /// Whether the last key pressed was Tab or Shift+Tab.
    static TABBED: Cell<bool> = const { Cell::new(false) };
}

pub(super) fn init(cx: &mut App) {
    // They reach the control, not the menu or list around it.
    cx.bind_keys([
        KeyBinding::new("enter", NoAction, Some(OWN_KEYS)),
        KeyBinding::new("space", NoAction, Some(OWN_KEYS)),
    ]);
    cx.observe_keystrokes(|event, _, _| {
        let Keystroke { key, modifiers, .. } = &event.keystroke;
        let other = modifiers.control || modifiers.alt || modifiers.platform;
        TABBED.set(key == "tab" && !other);
    })
    .detach();
}

/// Whether a control that has just taken focus took it from a Tab press.
pub(super) fn tabbed(window: &Window) -> bool {
    window.last_input_was_keyboard() && TABBED.get()
}

/// An outline `focus.outline_offset` outside a box with corner `radius` and a
/// border of `border` pixels. Add it as the last child of the box.
fn focus_ring(t: &Tokens, color: Color, radius: f32, border: f32) -> Div {
    focus_ring_edges(t, color, [radius; 4], [border; 4])
}

/// The outline around a box with its own radius per corner (top-left,
/// top-right, bottom-right, bottom-left) and border width per side (top,
/// right, bottom, left). As in CSS, a square corner keeps a square outline.
fn focus_ring_edges(t: &Tokens, color: Color, corners: [f32; 4], borders: [f32; 4]) -> Div {
    outline(t, color, corners, borders, t.focus.outline_offset)
}

/// The outline `offset` from the border edge. As in CSS, a square corner
/// keeps a square outline, and a rounded one follows the outline's edge.
pub(crate) fn outline(
    t: &Tokens,
    color: Color,
    corners: [f32; 4],
    borders: [f32; 4],
    offset: f32,
) -> Div {
    let ring = offset + t.focus.outline_width;
    let [top, right, bottom, left] = borders.map(|border| px(-(border + ring)));
    let [tl, tr, br, bl] = corners.map(|radius| {
        px(if radius > 0.0 {
            (radius + ring).max(0.0)
        } else {
            0.0
        })
    });
    div()
        .absolute()
        .top(top)
        .left(left)
        .right(right)
        .bottom(bottom)
        .rounded_tl(tl)
        .rounded_tr(tr)
        .rounded_br(br)
        .rounded_bl(bl)
        .border(px(t.focus.outline_width))
        .border_color(color.hsla())
}
