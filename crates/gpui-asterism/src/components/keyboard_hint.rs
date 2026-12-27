//! Astryx's keyboard hint (`hooks/useKeyboardHint.tsx`): "← → to navigate",
//! shown below the focused item when keyboard focus first enters a group
//! that moves focus with the arrow keys.

use std::{sync::Arc, time::Duration};

use asterism_tokens::Tokens;
use gpui::{
    AnyElement, App, Axis, ElementId, Entity, InteractiveElement as _, IntoElement, KeyDownEvent,
    ParentElement as _, Styled as _, Window, anchored,
    base::{
        POPUP_PRIORITY, layer_priority,
        motion::{self, Transition},
    },
    canvas, deferred, point,
    prelude::FluentBuilder as _,
    px,
};

use crate::mirror::{div, layered};

use super::{
    Kbd, PopoverAlignment, PopoverPlacement,
    focus::bounds_of,
    kbd::KEY_BORDER_BOTTOM,
    popover::{Placed, place},
    wrapped_text::wrapped_text,
};
use crate::{
    AsterismStyled as _,
    i18n::translate,
    styled::LayerText as _,
    theme::{ActiveTheme as _, ColorExt as _, shadows},
};

/// The hint's fade, hard-coded in Astryx's `hooks/anchoredHint.tsx`.
pub(crate) const FADE: Duration = Duration::from_millis(150);

/// Paints over the page or dialog it is in and that layer's popovers.
const HINT_PRIORITY: usize = POPUP_PRIORITY + 50;

#[derive(Default)]
struct HintState {
    /// Focus was on one of the group's items in the last frame.
    inside: bool,
    shown: bool,
    /// Dismissed once, it does not show again for this group.
    dismissed: bool,
}

/// One group's hint for one frame.
pub(crate) struct KeyboardHint {
    state: Entity<HintState>,
    placed: Placed,
    shown: bool,
    opacity: f32,
}

impl KeyboardHint {
    /// The hint of the group keyed by `id`. `inside` is whether focus is on
    /// one of its items, `visible` whether that focus came from the keyboard.
    /// It shows when keyboard focus enters the group, and goes for good when
    /// focus leaves it or an arrow key or Escape is pressed.
    pub(crate) fn new(
        id: &ElementId,
        enabled: bool,
        inside: bool,
        visible: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let id = ElementId::NamedChild(Arc::new(id.clone()), "keyboard-hint".into());
        let state = window.use_keyed_state(id.clone(), cx, |_, _| HintState::default());
        let shown = state.update(cx, |s, _| {
            if inside && !s.inside && visible && enabled && !s.dismissed {
                s.shown = true;
            }
            if !inside && s.shown {
                s.shown = false;
                s.dismissed = true;
            }
            s.inside = inside;
            s.shown &= enabled;
            s.shown
        });
        let opacity = motion::transition(
            (id.clone(), "fade"),
            f32::from(u8::from(shown)),
            Transition::new(FADE),
            window,
            cx,
        );
        // Astryx's anchored hint (`renderAnchoredHint`): a layer below the
        // focused item's start, `--spacing-2` from it.
        let gap = cx.tokens().space.s2;
        let placed = place(
            &id,
            PopoverPlacement::Below,
            PopoverAlignment::Start,
            gap,
            window,
            cx,
        );
        Self {
            state,
            placed,
            shown,
            opacity,
        }
    }

    /// Dismisses the hint on an arrow key or Escape: add it to the group with
    /// `capture_key_down`, which sees the key before the group moves focus.
    /// Escape then goes no further, as Astryx's layer dismissal takes it.
    pub(crate) fn on_key_down(&self) -> impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static {
        let state = self.state.clone();
        move |event, window, cx| {
            let key = event.keystroke.key.as_str();
            if !state.read(cx).shown || !matches!(key, "left" | "right" | "up" | "down" | "escape")
            {
                return;
            }
            state.update(cx, |s, _| {
                s.shown = false;
                s.dismissed = true;
            });
            window.refresh();
            if key == "escape" {
                cx.stop_propagation();
            }
        }
    }

    /// Notes where the focused item is, which the hint anchors to: fill the
    /// focused item (positioned `relative`) with it.
    pub(crate) fn measure(&self) -> impl IntoElement + use<> {
        self.placed.measure_trigger(self.shown)
    }

    /// The same for a group of items it did not build, from where the
    /// focused one says it is ([`ControlFocus::locator`]): add it to the
    /// group after them. A control that does not say gets no hint.
    ///
    /// [`ControlFocus::locator`]: super::focus::ControlFocus::locator
    pub(crate) fn measure_focused(&self) -> impl IntoElement + use<> {
        let (geometry, shown) = (self.placed.geometry.clone(), self.shown);
        canvas(
            move |_, window, cx| {
                if !shown {
                    return;
                }
                let bounds = window.focused(cx).and_then(|focused| bounds_of(&focused));
                let moved = geometry.update(cx, |geometry, _| {
                    let moved = geometry.trigger != bounds;
                    geometry.trigger = bounds;
                    moved
                });
                if moved {
                    window.request_animation_frame();
                }
            },
            |_, (), _, _| {},
        )
        .absolute()
        .size_0()
    }

    /// The hint layer while it shows or fades out, with the arrow keys along
    /// `axis`: add it to the group's positioned root, as it is placed from
    /// the item [`Self::measure`] notes.
    pub(crate) fn element(&self, axis: Axis, window: &Window, cx: &App) -> Option<AnyElement> {
        if !self.shown && self.opacity <= 0.0 {
            return None;
        }
        let t = cx.tokens();
        let keys = match axis {
            Axis::Horizontal => ["left", "right"],
            Axis::Vertical => ["up", "down"],
        };
        let label = translate(cx, "@astryx.keyboardHint.toNavigate", &[]);
        let below = keys_below(&t);
        anchored_hint(
            &self.placed,
            self.opacity,
            false,
            [
                div()
                    .flex()
                    .items_center()
                    .gap(px(t.space.s1))
                    .mt(px(below.max(0.0)))
                    .children(keys.map(Kbd::new))
                    .into_any_element(),
                div()
                    .ml(px(t.space.s1))
                    .mt(px((-below).max(0.0)))
                    .child(wrapped_text(label))
                    .into_any_element(),
            ],
            window,
            cx,
        )
    }
}

/// How far a hint's row of key caps sits below the top of its line, where
/// they share a baseline with its text; negative when the text sits lower.
/// Astryx's keys and label are inline, on one baseline. A key cap centers a
/// line of the same type in its height less its bottom border, so its
/// baseline sits that much off the label's: the higher of the two starts
/// the row.
pub(crate) fn keys_below(t: &Tokens) -> f32 {
    let line = t.text.supporting.line_height();
    let cap = t.space.s5.max(line);
    (line + KEY_BORDER_BOTTOM - cap) / 2.0
}

/// Astryx's anchored hint (`renderAnchoredHint`): a small surface holding
/// `content`, below the start of the element `placed` measures, at
/// `opacity`. An `interactive` hint, whose glyphs are buttons, takes the
/// pointer; a passive one lets it through. Add it to a positioned root.
pub(crate) fn anchored_hint(
    placed: &Placed,
    opacity: f32,
    interactive: bool,
    content: impl IntoIterator<Item = AnyElement>,
    window: &Window,
    cx: &App,
) -> Option<AnyElement> {
    let geometry = *placed.geometry.read(cx);
    let trigger = geometry.trigger?;
    let t = cx.tokens();
    // Until the hint has been measured, it sits as asked; it is then
    // nearly transparent, at the start of its fade.
    let origin = placed.boundary.map_or_else(
        || point(trigger.left(), trigger.bottom() + px(t.space.s2)),
        |bounds| bounds.origin,
    );
    let surface = div()
        .relative()
        .flex()
        .items_start()
        .py(px(t.space.s1))
        .px(px(t.space.s2))
        .rounded(px(t.radius.element))
        .bg(t.color.background_popover.hsla())
        .shadow(shadows(t.shadow.low))
        .layer_text(&t, window, cx)
        .type_style(&t.text.supporting)
        .text_color(t.color.text_secondary.hsla())
        .whitespace_nowrap()
        .when(opacity < 1.0, |this| this.opacity(opacity))
        .when(interactive, |this| this.occlude())
        .children(content)
        .child(placed.measure_layer());
    // GPUI rounds an anchored element's move from where it is laid out,
    // so it is laid out at the group's corner rather than wherever flex
    // would put it, which can be a fractional pixel.
    Some(
        div()
            .absolute()
            .top_0()
            .left_0()
            .child(
                deferred(anchored().position(origin).child(layered(surface)))
                    .with_priority(layer_priority(HINT_PRIORITY)),
            )
            .into_any_element(),
    )
}
