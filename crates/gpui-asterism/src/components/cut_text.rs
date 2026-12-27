//! The tooltip with the full text of a text cut short (Astryx's
//! `hasTruncateTooltip`). A text has no id of its own to keep a tooltip's
//! state by, and a page can cut hundreds, so the app keeps one record of the
//! cut text under the pointer.

use std::time::Duration;

use gpui::{
    AnyElement, App, AvailableSpace, Bounds, DispatchPhase, Global, Hitbox, HitboxBehavior,
    InteractiveElement as _, IntoElement as _, MouseDownEvent, MouseMoveEvent, ParentElement as _,
    Pixels, SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Task,
    WeakEntity, Window, WindowId, px, size,
};

use crate::mirror::div;

use super::{
    PopoverAlignment, PopoverPlacement,
    tooltip::{HOVER_BRIDGE_DELAY, HOVER_DELAY, Layer, MAX_WIDTH, entrance, tooltip_surface},
    wrapped_text::wrapped_text,
};
use crate::theme::ActiveTheme as _;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// The pointer has not rested long enough.
    Waiting,
    Shown,
    /// Pressed, or closed with Escape: it stays hidden until the pointer
    /// leaves the text.
    Dismissed,
}

/// The cut text under the pointer.
struct Hovered {
    window: WindowId,
    text: SharedString,
    bounds: Bounds<Pixels>,
    stage: Stage,
    on_surface: bool,
    /// What is due: showing it, or hiding it.
    timer: Option<Task<()>>,
    /// Takes Escape while the tooltip shows.
    escape: Option<Subscription>,
    /// What [`still_drawn`] tells the text by.
    drawn: Option<WeakEntity<()>>,
}

#[derive(Default)]
struct Current(Option<Hovered>);

impl Global for Current {}

impl Hovered {
    fn is(&self, text: &SharedString, bounds: Bounds<Pixels>, window: &Window) -> bool {
        self.bounds == bounds
            && self.text == *text
            && self.window == window.window_handle().window_id()
    }
}

fn current(cx: &mut App) -> &mut Option<Hovered> {
    &mut cx.default_global::<Current>().0
}

/// Whether the hovered text, drawn now, was in every frame since the pointer
/// came: it can have gone, with no pointer move to say so, and come back.
fn still_drawn(window: &mut Window, cx: &mut App) -> bool {
    // Kept while the text is in the window, and dropped with it.
    let drawn = window.use_keyed_state("full-text-drawn", cx, |_, _| ());
    match current(cx) {
        Some(Hovered {
            drawn: Some(first), ..
        }) => *first == drawn,
        Some(hovered) => {
            hovered.drawn = Some(drawn.downgrade());
            true
        }
        None => false,
    }
}

/// Runs `then` with the text hovered now after `delay`, unless the pointer
/// goes elsewhere first.
fn after(
    delay: Duration,
    window: &mut Window,
    cx: &mut App,
    then: impl FnOnce(&mut Window, &mut App) + 'static,
) {
    let timer = window.spawn(cx, async move |cx| {
        cx.background_executor().timer(delay).await;
        _ = cx.update(then);
    });
    if let Some(hovered) = current(cx) {
        hovered.timer = Some(timer);
    }
}

fn enter(text: SharedString, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
    let shown = current(cx).replace(Hovered {
        window: window.window_handle().window_id(),
        text,
        bounds,
        stage: Stage::Waiting,
        on_surface: false,
        timer: None,
        escape: None,
        drawn: None,
    });
    if shown.is_some_and(|shown| shown.stage == Stage::Shown) {
        window.refresh();
    }
    after(HOVER_DELAY, window, cx, |window, cx| {
        let escape = take_escape(window, cx);
        if let Some(hovered) = current(cx) {
            hovered.stage = Stage::Shown;
            hovered.timer = None;
            hovered.escape = Some(escape);
            window.refresh();
        }
    });
}

fn leave(window: &mut Window, cx: &mut App) {
    let Some(hovered) = current(cx) else { return };
    if hovered.stage != Stage::Shown {
        *current(cx) = None;
    } else if !hovered.on_surface && hovered.timer.is_none() {
        after(HOVER_BRIDGE_DELAY, window, cx, |window, cx| {
            let hovered = current(cx);
            if let Some(on_surface) = hovered.as_mut().filter(|hovered| hovered.on_surface) {
                on_surface.timer = None;
            } else {
                *hovered = None;
                window.refresh();
            }
        });
    }
}

fn dismiss(window: &mut Window, cx: &mut App) {
    if let Some(hovered) = current(cx) {
        hovered.timer = None;
        hovered.escape = None;
        hovered.on_surface = false;
        if std::mem::replace(&mut hovered.stage, Stage::Dismissed) == Stage::Shown {
            window.refresh();
        }
    }
}

/// Escape closes the tooltip alone, as [`Tooltip`](super::Tooltip)'s does.
fn take_escape(window: &Window, cx: &mut App) -> Subscription {
    let id = window.window_handle().window_id();
    cx.intercept_keystrokes(move |event, window, cx| {
        if window.window_handle().window_id() == id
            && event.keystroke.key == "escape"
            && !event.keystroke.modifiers.modified()
        {
            dismiss(window, cx);
            cx.stop_propagation();
        }
    })
}

/// Whether a text shows all of itself in a tooltip where it is cut.
#[derive(Default)]
pub(super) struct FullText {
    side: Option<PopoverPlacement>,
    /// Built with the text's layout, while the theme around it is known, and
    /// drawn once its place is.
    tooltip: Option<AnyElement>,
}

impl FullText {
    pub(super) fn on(side: Option<PopoverPlacement>) -> Self {
        Self {
            side,
            tooltip: None,
        }
    }

    pub(super) fn request_layout(
        &mut self,
        text: &SharedString,
        window: &mut Window,
        cx: &mut App,
    ) {
        if self.side.is_some() {
            self.tooltip = tooltip_of(text, window, cx);
        }
    }

    /// What `text` needs to answer the pointer, where it `is_cut`.
    pub(super) fn prepaint(
        &mut self,
        text: &SharedString,
        is_cut: impl FnOnce(&mut Window) -> bool,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<CutText> {
        let side = self.side.filter(|_| is_cut(window))?;
        let tooltip = self.tooltip.take();
        Some(CutText::prepaint(
            text.clone(),
            side,
            tooltip,
            bounds,
            window,
            cx,
        ))
    }
}

/// The tooltip of `text`, where it is a text hovered now: another with the
/// same words can be elsewhere on the page.
fn tooltip_of(text: &SharedString, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let id = window.window_handle().window_id();
    let hovered = cx.try_global::<Current>()?.0.as_ref()?;
    if hovered.stage != Stage::Shown || hovered.text != *text || hovered.window != id {
        return None;
    }
    let content = wrapped_text(text.clone());
    let surface = div()
        .id("full-text")
        .on_hover(|hovered, window, cx| {
            if let Some(current) = current(cx) {
                current.on_surface = *hovered;
                if !hovered {
                    leave(window, cx);
                }
            }
        })
        // In the page's style, not in that of the text it is on.
        .text_left()
        .whitespace_normal();
    let content = Some(content.into_any_element());
    Some(tooltip_surface(
        surface,
        "full-text-tooltip",
        content,
        // The cut text itself is read out in full.
        None,
        px(MAX_WIDTH),
        window,
        cx,
    ))
}

/// A text cut short, once it is placed.
pub(crate) struct CutText {
    text: SharedString,
    hitbox: Hitbox,
}

impl CutText {
    fn prepaint(
        text: SharedString,
        placement: PopoverPlacement,
        tooltip: Option<AnyElement>,
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
        let is_hovered = current(cx)
            .as_ref()
            .is_some_and(|hovered| hovered.is(&text, bounds, window));
        if is_hovered && !still_drawn(window, cx) {
            *current(cx) = None;
        } else if is_hovered && let Some(surface) = tooltip {
            let gap = cx.tokens().space.s1;
            let entering = entrance("full-text-entrance".into(), true, gap, window, cx);
            let surface = div().opacity(entering.opacity).child(surface);
            let mut layer = Layer {
                trigger: bounds,
                placement,
                alignment: PopoverAlignment::Center,
                step: entering.step,
            }
            .tooltip(surface, cx)
            .into_any_element();
            let room = size(AvailableSpace::MaxContent, AvailableSpace::MaxContent);
            layer.layout_as_root(room, window, cx);
            layer.prepaint_at(bounds.origin, window, cx);
        }
        Self { text, hitbox }
    }

    pub(super) fn paint(&self, window: &mut Window) {
        let (text, hitbox) = (self.text.clone(), self.hitbox.clone());
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
            if phase != DispatchPhase::Capture {
                return;
            }
            let over = event.pressed_button.is_none() && hitbox.is_hovered(window);
            let hovered = current(cx).as_mut();
            let hovered = hovered.filter(|hovered| hovered.is(&text, hitbox.bounds, window));
            match (over, hovered) {
                (true, None) => enter(text.clone(), hitbox.bounds, window, cx),
                (true, Some(hovered)) if hovered.stage == Stage::Shown => hovered.timer = None,
                (false, Some(_)) => leave(window, cx),
                _ => {}
            }
        });
        let (text, hitbox) = (self.text.clone(), self.hitbox.clone());
        window.on_mouse_event(move |_: &MouseDownEvent, phase, window, cx| {
            let is_hovered = |hovered: &Hovered| hovered.is(&text, hitbox.bounds, window);
            if phase == DispatchPhase::Capture && current(cx).as_ref().is_some_and(is_hovered) {
                dismiss(window, cx);
            }
        });
    }
}
