//! The list of options under or over a text that keeps its focus: a
//! composer's suggestions, a [`Typeahead`](crate::Typeahead)'s results.

use std::rc::Rc;

use asterism_tokens::{Component, Tokens};
use gpui::{
    AnyElement, App, AvailableSpace, Bounds, ElementId, InteractiveElement as _, IntoElement,
    MouseButton, MouseDownEvent, ParentElement as _, Pixels, Point, Role, ScrollHandle,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window,
    base::{POPUP_PRIORITY, layer_priority},
    canvas, deferred, point,
    prelude::FluentBuilder as _,
    px,
};

use crate::mirror::div;

use super::{
    drop_shadows, padding_box,
    popover::{Placed, toward},
    scroll_chain::ContainScroll as _,
    tooltip::entrance,
};
use crate::{
    AsterismStyled as _, fade,
    scope::{scope, scoped_tokens},
    styled::LayerText as _,
    theme::{ColorExt as _, shadows},
};

pub(super) type PressOut = Rc<dyn Fn(&MouseDownEvent, &mut Window, &mut App)>;

/// What one frame of the layer is drawn from.
pub(super) struct OptionLayer {
    pub(super) id: ElementId,
    /// The list's accessible name.
    pub(super) label: SharedString,
    pub(super) placed: Placed,
    /// How far the layer is from what it belongs to.
    pub(super) gap: f32,
    /// Where it waits, unseen, until it has been measured.
    pub(super) waits_at: Point<Pixels>,
    pub(super) min_width: Pixels,
    /// How wide it is; as its rows without.
    pub(super) width: Option<Pixels>,
    pub(super) max_height: Pixels,
    pub(super) scroll: ScrollHandle,
    pub(super) rows: Vec<AnyElement>,
    pub(super) on_press_out: PressOut,
}

impl OptionLayer {
    /// The layer over the page, its content reading `t`.
    pub(super) fn render(self, t: &Rc<Tokens>, window: &mut Window, cx: &mut App) -> AnyElement {
        let scoped = scoped_tokens(t, Component::Popover, &[], cx).unwrap_or_else(|| t.clone());
        let entering = entrance(self.id.clone(), true, self.gap, window, cx);
        let toward = toward(self.placed.side, cx);
        // It cannot be placed before its size is known, a frame later.
        let opacity = if self.placed.boundary.is_some() {
            entering.opacity
        } else {
            0.0
        };
        let origin = self
            .placed
            .boundary
            .map_or(self.waits_at, |bounds| bounds.origin);
        let radius = t.radius.container;
        // Astryx keeps a layer `--spacing-4` from the window's edges.
        let room = window.viewport_size() - gpui::size(px(2.0 * t.space.s4), px(2.0 * t.space.s4));
        let list = div()
            .id((self.id.clone(), "options"))
            .role(Role::ListBox)
            .aria_label(self.label)
            .flex()
            .flex_col()
            .p(px(t.space.s1))
            .min_w(self.min_width.min(room.width))
            .when_some(self.width, |this, width| this.w(width.min(room.width)))
            .max_h(self.max_height.min(room.height))
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .contain_scroll(&self.scroll)
            .children(self.rows)
            .show_scrollbar(&self.scroll);
        let (inset, outset): (Vec<_>, Vec<_>) = shadows(t.shadow.low)
            .into_iter()
            .partition(|shadow| shadow.inset);
        let press_out = self.on_press_out;
        let surface = div()
            .id((self.id.clone(), "surface"))
            .occlude()
            .relative()
            .left(px(toward.0 * entering.step))
            .top(px(toward.1 * entering.step))
            .when(opacity < 1.0, |this| this.opacity(opacity))
            .flex()
            .flex_col()
            .rounded(px(radius))
            .bg(t.color.background_popover.hsla())
            .layer_text(t, window, cx)
            .max_w(room.width)
            // A press leaves the focus in the text.
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
            })
            .on_mouse_down_out(move |event, window, cx| press_out(event, window, cx))
            .when(!outset.is_empty(), |this| {
                this.child(drop_shadows(outset, [radius; 4], 0.0))
            })
            .when(!inset.is_empty(), |this| {
                this.child(padding_box(0.0, [radius; 4]).shadow(inset))
            })
            .child(fade::publish_backdrop(t.color.background_popover, list, cx))
            .child(self.placed.measure_layer());
        // `anchored` and GPUI Kit's `Positioner` round to whole pixels, which
        // shows beside a line of text; `place` has kept it in the window.
        let mut surface = scope(Some(scoped), surface);
        let layer = canvas(
            move |_, window, cx| {
                let space = gpui::size(AvailableSpace::MaxContent, AvailableSpace::MaxContent);
                surface.prepaint_as_root(origin, space, window, cx);
                surface
            },
            |_, mut surface, window, cx| surface.paint(window, cx),
        )
        .absolute();
        deferred(layer)
            .with_priority(layer_priority(POPUP_PRIORITY))
            .into_any_element()
    }
}

/// `rows`, options that belong to the group `heading`, under it.
pub(super) fn option_group(
    id: &ElementId,
    heading: SharedString,
    rows: Vec<AnyElement>,
    t: &Tokens,
) -> AnyElement {
    div()
        .id((id.clone(), format!("group-{heading}")))
        .role(Role::Group)
        .aria_label(heading.clone())
        .flex()
        .flex_col()
        .child(
            div()
                .px(px(t.space.s2))
                .pt(px(t.space.s2))
                .pb(px(t.space.s1))
                .type_style(&t.text.supporting)
                .text_color(t.color.text_secondary.hsla())
                .child(heading),
        )
        .children(rows)
        .into_any_element()
}

/// Fill a highlighted row with it to scroll just enough to show the row.
pub(super) fn reveals(scroll: &ScrollHandle) -> impl IntoElement + use<> {
    let scroll = scroll.clone();
    canvas(
        move |row, window, _| reveal(&scroll, row, window),
        |_, (), _, _| {},
    )
    .absolute()
    .size_full()
}

/// Scrolls just enough to show the row drawn at `row`.
fn reveal(scroll: &ScrollHandle, row: Bounds<Pixels>, window: &Window) {
    let view = scroll.bounds();
    let by = if row.top() < view.top() {
        view.top() - row.top()
    } else if row.bottom() > view.bottom() {
        view.bottom() - row.bottom()
    } else {
        return;
    };
    let offset = scroll.offset();
    scroll.set_offset(point(offset.x, offset.y + by));
    // `refresh` is ignored while the window draws.
    window.request_animation_frame();
}
