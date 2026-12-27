//! The list of preset times under a `DateTimeInput`'s time (the time-option
//! popover in Astryx's `DateTimeInput.tsx`). Focus stays in the text: the
//! field's keys move the highlight.

use std::rc::Rc;

use asterism_tokens::{Component, Property};
use gpui::{
    AnyElement, App, Bounds, ElementId, Entity, FontWeight, InteractiveElement as _, IntoElement,
    MouseButton, ParentElement as _, Pixels, Role, ScrollHandle, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window,
    base::{DeferredPopover, GlobalState},
    canvas, point,
    prelude::FluentBuilder as _,
    px,
};

use crate::mirror::div;
use jiff::civil::Time;

use super::{
    ElementSize, PopoverAlignment, PopoverPlacement, ThemedBox, drop_shadows, padding_box,
    popover::{Placed, place, toward},
    scroll_chain::ContainScroll as _,
    selector_field::named,
    themed_padding_block, themed_padding_inline,
    tooltip::entrance,
    wrapped_text::wrapped_text,
};
use crate::{
    AsterismStyled as _, fade,
    scope::{scope, scoped_tokens},
    styled::LayerText as _,
    theme::{ActiveTheme as _, ColorExt as _, shadows},
};

/// The list's greatest height (`timeListbox` in Astryx's
/// `DateTimeInput.tsx`).
const MAX_HEIGHT: f32 = 300.0;

const DAY_MINUTES: u32 = 24 * 60;

/// The times every `interval` minutes from midnight that `allows` takes.
pub(super) fn times(interval: u32, allows: impl Fn(Time) -> bool) -> Vec<Time> {
    let part = |n: u32| i8::try_from(n).unwrap_or_default();
    (0..DAY_MINUTES)
        .step_by(interval.max(1) as usize)
        .map(|minutes| Time::constant(part(minutes / 60), part(minutes % 60), 0, 0))
        .filter(|time| allows(*time))
        .collect()
}

/// The place of the last of `times` that is not after `time`, or of the
/// first.
fn closest(times: &[Time], time: Option<Time>) -> usize {
    let after = |time| times.partition_point(|option| *option <= time);
    time.map_or(0, after).saturating_sub(1)
}

/// Where a key moves the highlight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Move {
    Next,
    Previous,
    First,
    Last,
}

impl Move {
    /// The highlight after `at`, of `count` options. It does not wrap.
    fn from(self, at: usize, count: usize) -> usize {
        let last = count.saturating_sub(1);
        match self {
            Self::Next => (at + 1).min(last),
            Self::Previous => at.saturating_sub(1),
            Self::First => 0,
            Self::Last => last,
        }
    }
}

/// What a list remembers across frames.
struct ListState {
    /// While the list is open, what tells the layers around it so.
    open: Option<DeferredPopover>,
    highlighted: usize,
    /// Whether the highlight is the one the typed text gave it, and not one
    /// a key moved it to.
    follows_text: bool,
    /// Whether to scroll to the highlighted option once it is placed.
    reveal: bool,
    /// The option a key highlighted, for assistive technology to hear.
    told: Option<Time>,
    scroll: ScrollHandle,
}

/// The preset times for one render.
#[derive(Clone)]
pub(super) struct TimeOptions {
    state: Entity<ListState>,
    /// None for a field without a list, or one that takes no time now.
    times: Rc<[Time]>,
    selected: Option<Time>,
}

impl TimeOptions {
    /// The list of the field `id`, which `times` being empty closes.
    pub(super) fn new(
        id: &ElementId,
        times: Vec<Time>,
        selected: Option<Time>,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let state = window.use_keyed_state(named(id, "time-options"), cx, |_, _| ListState {
            open: None,
            highlighted: 0,
            follows_text: true,
            reveal: false,
            told: None,
            scroll: ScrollHandle::new(),
        });
        if times.is_empty() && state.read(cx).open.is_some() {
            state.update(cx, |state, _| state.open = None);
        }
        Self {
            state,
            times: times.into(),
            selected,
        }
    }

    pub(super) fn is_open(&self, cx: &App) -> bool {
        self.state.read(cx).open.is_some()
    }

    /// Opens the list on the selected option, or on the last one before the
    /// time in the field.
    pub(super) fn open(&self, cx: &mut App) {
        if self.times.is_empty() || self.is_open(cx) {
            return;
        }
        let layer = GlobalState::register_deferred_popover(cx);
        let highlighted = closest(&self.times, self.selected);
        self.state.update(cx, |state, cx| {
            state.open = Some(layer);
            state.scroll.set_offset(point(px(0.0), px(0.0)));
            state.highlighted = highlighted;
            state.follows_text = true;
            state.reveal = true;
            state.told = self.times.get(highlighted).copied();
            cx.notify();
        });
    }

    pub(super) fn close(&self, cx: &mut App) {
        if self.is_open(cx) {
            self.state.update(cx, |state, cx| {
                state.open = None;
                state.told = None;
                cx.notify();
            });
        }
    }

    /// Highlights the option for a `time` typed while the list is open.
    pub(super) fn follow(&self, time: Time, cx: &mut App) {
        if !self.is_open(cx) {
            return;
        }
        let highlighted = closest(&self.times, Some(time));
        self.state.update(cx, |state, cx| {
            state.highlighted = highlighted;
            state.follows_text = true;
            state.reveal = true;
            cx.notify();
        });
    }

    pub(super) fn go(&self, to: Move, cx: &mut App) {
        let highlighted = to.from(self.highlighted(cx), self.times.len());
        self.state.update(cx, |state, cx| {
            state.highlighted = highlighted;
            state.follows_text = false;
            state.reveal = true;
            state.told = self.times.get(highlighted).copied();
            cx.notify();
        });
    }

    /// The highlighted option's place. Bounds that change while the list is
    /// open can leave it fewer options.
    fn highlighted(&self, cx: &App) -> usize {
        let last = self.times.len().saturating_sub(1);
        self.state.read(cx).highlighted.min(last)
    }

    /// The highlighted time.
    pub(super) fn active(&self, cx: &App) -> Option<Time> {
        self.times.get(self.highlighted(cx)).copied()
    }

    /// Whether the text typed gave the list its highlight.
    pub(super) fn follows_text(&self, cx: &App) -> bool {
        self.state.read(cx).follows_text
    }

    /// The option a key highlighted, while the list is open.
    pub(super) fn told(&self, cx: &App) -> Option<Time> {
        self.state.read(cx).told.filter(|_| self.is_open(cx))
    }

    /// Scrolls the list just enough to show the highlighted option, drawn at
    /// `row`, when a key or the text put the highlight there.
    fn reveal(&self, row: Bounds<Pixels>, window: &Window, cx: &mut App) {
        let scroll = self.state.update(cx, |state, _| {
            std::mem::take(&mut state.reveal).then(|| state.scroll.clone())
        });
        let Some(scroll) = scroll else {
            return;
        };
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

    /// Places the list flush against the field `id`'s time.
    pub(super) fn place(&self, id: &ElementId, window: &mut Window, cx: &mut App) -> Placed {
        place(
            id,
            PopoverPlacement::Below,
            PopoverAlignment::Start,
            0.0,
            window,
            cx,
        )
    }

    /// The open list, named `label`, in the layer `id`. `write` writes an
    /// option's time and `pick` takes the one pressed.
    pub(super) fn surface(
        &self,
        id: &ElementId,
        placed: &Placed,
        label: SharedString,
        size: ElementSize,
        write: impl Fn(Time) -> SharedString,
        pick: &Rc<dyn Fn(Time, &mut Window, &mut App)>,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        let base = cx.tokens();
        let open = self.is_open(cx);
        let entering = entrance(id.clone(), open, base.space.s1, window, cx);
        if !open {
            return None;
        }
        let toward = toward(placed.side, cx);
        let viewport = window.viewport_size();
        let edges = px(2.0 * base.space.s4);
        let room = viewport.width - edges;

        // Themes recolor text inside the surface (`astryx-popover`).
        let popover = scoped_tokens(&base, Component::Popover, &[], cx);
        let t = popover.clone().unwrap_or(base);
        let radius = t.radius.container;
        let (inset, outset): (Vec<_>, Vec<_>) = shadows(t.shadow.low)
            .into_iter()
            .partition(|shadow| shadow.inset);

        let highlighted = self.highlighted(cx);
        let rows = self
            .times
            .iter()
            .enumerate()
            .map(|(ix, time)| {
                let row = Row {
                    time: *time,
                    label: write(*time),
                    highlighted: ix == highlighted,
                    selected: self.selected == Some(*time),
                    size,
                };
                self.row(row, ix, pick, window, cx)
            })
            .collect::<Vec<_>>();
        let scroll = self.state.read(cx).scroll.clone();
        let themed = t.component(Component::DateTimeInputTimeListbox, &[]);
        let list_box = ThemedBox::new(&themed, 0.0, t.color.text_primary, window);
        let [pad_start, pad_end] = themed_padding_inline(&themed).unwrap_or([t.space.s1; 2]);
        let [pad_top, pad_bottom] = themed_padding_block(&themed).unwrap_or([t.space.s1; 2]);
        let listbox = div()
            .id(named(id, "options"))
            .role(Role::ListBox)
            .aria_label(label)
            .map(|this| list_box.apply(this))
            .when_some(
                themed.color(Property::BackgroundColor, t.color.text_primary),
                |this, fill| this.bg(fill.hsla()),
            )
            .flex()
            .flex_col()
            .min_h_0()
            .pt(px(pad_top))
            .pb(px(pad_bottom))
            .pl(px(pad_start))
            .pr(px(pad_end))
            .max_h(px(MAX_HEIGHT).min(viewport.height - edges))
            .overflow_y_scroll()
            .track_scroll(&scroll)
            .contain_scroll(&scroll)
            .children(rows)
            .show_scrollbar(&scroll);

        let (outside, geometry) = (self.clone(), placed.geometry.clone());
        let surface = div()
            .id(named(id, "surface"))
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
            // As wide as its times: the web's `minWidth: anchor-size(width)` is
            // on a box that is not positioned, where CSS gives it no width.
            .max_w(room)
            // A press in the list leaves focus in the text, which would
            // otherwise commit before the option does.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            // The field is not outside its list.
            .on_mouse_down_out(move |event, _, cx| {
                let on_field = geometry
                    .read(cx)
                    .trigger
                    .is_some_and(|field| field.contains(&event.position));
                if !on_field {
                    outside.close(cx);
                }
            })
            .when(!outset.is_empty(), |this| {
                this.child(drop_shadows(outset, [radius; 4], 0.0))
            })
            .when(!inset.is_empty(), |this| {
                this.child(padding_box(0.0, [radius; 4]).shadow(inset))
            })
            .child(fade::publish_backdrop(
                t.color.background_popover,
                listbox,
                cx,
            ))
            .child(placed.measure_layer());
        let step = (toward.0 * entering.step, toward.1 * entering.step);
        Some(scope(popover, placed.exactly(surface, step)).into_any_element())
    }

    fn row(
        &self,
        row: Row,
        ix: usize,
        pick: &Rc<dyn Fn(Time, &mut Window, &mut App)>,
        window: &Window,
        cx: &App,
    ) -> AnyElement {
        let t = cx.tokens();
        let themed = t.component(Component::DateTimeInputTimeOption, &[]);
        let ink = t.color.text_primary;
        let ink = themed.color(Property::Color, ink).unwrap_or(ink);
        // A theme's fill outranks the highlight's, as its layer does.
        let fill = themed
            .color(Property::BackgroundColor, ink)
            .or_else(|| row.highlighted.then_some(t.color.overlay_hover));
        let pad_block = match row.size {
            ElementSize::Sm => t.space.s1,
            ElementSize::Md => t.space.s1_5,
            ElementSize::Lg => t.space.s2,
        };
        let [pad_top, pad_bottom] = themed_padding_block(&themed).unwrap_or([pad_block; 2]);
        let [pad_start, pad_end] = themed_padding_inline(&themed).unwrap_or([t.space.s2; 2]);
        let weight = if row.selected {
            t.font.weight.medium
        } else {
            t.font.weight.normal
        };
        let frame = ThemedBox::new(&themed, t.radius.element, ink, window);
        let (hovered, revealed) = (self.clone(), self.clone());
        let (pick, time) = (pick.clone(), row.time);
        div()
            .id(("time-option", ix))
            .role(Role::ListBoxOption)
            .aria_selected(row.selected)
            .aria_label(row.label.clone())
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .w_full()
            .pt(px(pad_top))
            .pb(px(pad_bottom))
            .pl(px(pad_start))
            .pr(px(pad_end))
            .map(|this| frame.apply(this))
            .font_stack(cx.theme().body_font())
            .type_style(&t.text.body)
            .font_weight(FontWeight(weight))
            .text_color(ink.hsla())
            .when_some(fill, |this, fill| this.bg(fill.hsla()))
            .cursor_pointer()
            // Only as the pointer moves: an option that scrolls under a
            // resting pointer does not take the highlight.
            .on_mouse_move(move |_, _, cx| {
                if hovered.highlighted(cx) != ix {
                    hovered.state.update(cx, |state, cx| {
                        state.highlighted = ix;
                        cx.notify();
                    });
                }
            })
            .on_click(move |_, window, cx| pick(time, window, cx))
            .child(wrapped_text(row.label).own_direction())
            .when(row.highlighted, |this| {
                this.child(
                    canvas(
                        move |bounds, window, cx| revealed.reveal(bounds, window, cx),
                        |_, (), _, _| {},
                    )
                    .absolute()
                    .inset_0(),
                )
            })
            .into_any_element()
    }
}

/// An option to draw.
struct Row {
    time: Time,
    label: SharedString,
    highlighted: bool,
    selected: bool,
    size: ElementSize,
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn at(hour: i8, minute: i8) -> Time {
        Time::constant(hour, minute, 0, 0)
    }

    #[test]
    fn times_run_from_midnight_within_the_bounds() {
        let day = times(15, |_| true);
        assert_eq!(day.len(), 96);
        assert_eq!((day[0], day[95]), (at(0, 0), at(23, 45)));
        let bounded = times(60, |time| time >= at(9, 30) && time <= at(12, 0));
        assert_eq!(bounded, [at(10, 0), at(11, 0), at(12, 0)]);
        assert!(times(60, |time| time > at(23, 0)).is_empty());
        assert_eq!(times(0, |_| true).len(), 24 * 60);
    }

    #[test]
    fn the_closest_option_is_the_last_one_not_after_the_time() {
        let options = [at(9, 0), at(10, 0), at(11, 0)];
        for (time, ix) in [
            (None, 0),
            (Some(at(8, 0)), 0),
            (Some(at(9, 0)), 0),
            (Some(at(10, 59)), 1),
            (Some(at(23, 0)), 2),
        ] {
            assert_eq!(closest(&options, time), ix, "{time:?}");
        }
    }

    #[test]
    fn the_highlight_stops_at_the_ends() {
        assert_eq!(Move::Next.from(1, 3), 2);
        assert_eq!(Move::Next.from(2, 3), 2);
        assert_eq!(Move::Previous.from(0, 3), 0);
        assert_eq!(Move::First.from(2, 3), 0);
        assert_eq!(Move::Last.from(0, 3), 2);
    }
}
