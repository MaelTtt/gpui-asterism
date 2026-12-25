//! Astryx's `Carousel`: a row that scrolls sideways, with faded edges and
//! buttons that scroll it.

use std::{cell::RefCell, rc::Rc, sync::Arc, time::Duration};

use asterism_tokens::{Color, Component};
use gpui::{
    AnyElement, App, ElementId, Entity, FocusHandle, InteractiveElement as _, IntoElement,
    KeyDownEvent, ParentElement, Refineable as _, RenderOnce, Role, ScrollDelta, ScrollEvent,
    ScrollHandle, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, Task,
    WeakEntity, Window,
    base::{
        TestSupportExt as _,
        motion::{self, Transition},
    },
    canvas, fill, linear_color_stop, linear_gradient, point,
    prelude::FluentBuilder as _,
    px, size,
};

use super::{
    AstryxValue as _, ButtonVariant, ElementSize, IconButton, ScrollAxis, SpacingStep,
    drop_shadows,
    focus::ControlFocus,
    icon::{Glyph, current_color_icon},
    padding_box,
    scroll_chain::{ContainScroll as _, ScrollGlide},
    scrollable_area::key_scroll,
    smooth_scroll::{EDGE_TOLERANCE, SmoothScroll, scroll_position},
};
use crate::{
    aria::Aria as _,
    fade::{self, current_backdrop},
    i18n::translate,
    mirror::{self, div},
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _, shadows},
};

/// How long the row rests before it snaps: about when a browser reports that
/// a scroll has ended.
const REST: Duration = Duration::from_millis(150);
/// Room under the items for an indicator that hangs below one
/// (`styles.scroller`).
const BLEED: f32 = 1.0;
/// Where the edge fade has let 30% of an item through (`styles.fadeStart`).
const FADE_KNEE: (f32, f32) = (2.0, 0.3);

/// What a carousel keeps across frames.
struct State {
    handle: ScrollHandle,
    wheel: ScrollGlide,
    /// The scroll area's focus, then its buttons'.
    focus: FocusHandle,
    buttons: [FocusHandle; 2],
    glide: Option<SmoothScroll>,
    /// Where the glide last put the row: anything else moving it ends the
    /// glide.
    shown: f32,
    /// Whether the row goes on past its start and its end, once measured.
    past: Option<[bool; 2]>,
    /// The row's rest off a snap point, and where it rests.
    settle: Option<(f32, Task<()>)>,
    loops: bool,
    /// The padding that snap points keep, if items snap.
    snap: Option<f32>,
    items: usize,
}

impl State {
    fn scrolled(&self) -> f32 {
        -f32::from(self.handle.offset().x)
    }

    fn furthest(&self) -> f32 {
        f32::from(self.handle.max_offset().x)
    }

    fn width(&self) -> f32 {
        f32::from(self.handle.bounds().size.width)
    }

    fn overflows(&self) -> bool {
        self.past.is_some_and(|[start, end]| start || end)
    }

    /// Whether the row can scroll toward its start and its end.
    fn reach(&self) -> [bool; 2] {
        if self.loops && self.overflows() {
            [true; 2]
        } else {
            self.past.unwrap_or_default()
        }
    }

    /// Where item `index` starts and how wide it is, along the row.
    fn item(&self, index: usize) -> Option<(f32, f32)> {
        let item = self.handle.bounds_for_item(index)?;
        let start = item.left() - self.handle.bounds().left();
        Some((start.into(), item.size.width.into()))
    }

    /// Where the row can rest: with an item at the start of its content box,
    /// or at its end.
    fn stops(&self, padding: f32) -> Vec<f32> {
        let furthest = self.furthest();
        (0..self.items)
            .filter_map(|index| self.item(index))
            .map(|(start, _)| (start - padding).clamp(0.0, furthest))
            .collect()
    }

    /// Where a press toward `direction` (-1 to the start, 1 to the end)
    /// scrolls to: about a row's width on, and at least an item's
    /// (`scrollBy` and `pagingStep` in `Carousel.tsx`).
    fn page(&self, direction: f32) -> f32 {
        let furthest = self.furthest();
        // A press while the row scrolls goes on from where that ends.
        let at = self.glide.map_or(self.scrolled(), |glide| glide.to());
        if self.loops {
            if direction > 0.0 && at >= furthest - EDGE_TOLERANCE {
                return 0.0;
            }
            if direction < 0.0 && at <= EDGE_TOLERANCE {
                return furthest;
            }
        }
        let item = self.item(0).map_or(0.0, |(_, width)| width);
        let to = at + direction * (self.width() - item * 0.5).max(item);
        let Some(padding) = self.snap else {
            return to;
        };
        let stops = self.stops(padding);
        let Some(near) = nearest(&stops, to) else {
            return to;
        };
        if (near - at) * direction > 0.5 {
            near
        } else {
            next_stop(&stops, at, direction).unwrap_or(near)
        }
    }

    /// Scrolls to `to`: smoothly, or at once under reduced motion.
    fn scroll_to(&mut self, to: f32, window: &Window, cx: &App) {
        let to = scroll_position(to, window.scale_factor()).clamp(0.0, self.furthest());
        let from = self.scrolled();
        self.settle = None;
        if cx.reduce_motion() {
            self.glide = None;
            self.place(to);
        } else {
            self.glide = Some(SmoothScroll::new(from, to, cx.background_executor().now()));
            self.shown = from;
        }
    }

    fn place(&mut self, to: f32) {
        self.handle
            .set_offset(point(px(-to), self.handle.offset().y));
        self.shown = to;
        self.past = Some(self.edges());
    }

    /// Whether the row goes on past its start and its end where it is now.
    fn edges(&self) -> [bool; 2] {
        let scrolled = self.scrolled();
        [
            scrolled > EDGE_TOLERANCE,
            scrolled < self.furthest() - EDGE_TOLERANCE,
        ]
    }

    /// Moves a glide on. Returns whether it goes on after this frame.
    fn advance(&mut self, cx: &App) -> bool {
        let Some(glide) = self.glide else {
            return false;
        };
        if (self.scrolled() - self.shown).abs() > 0.01 {
            self.glide = None;
            return false;
        }
        let (at, arrived) = if cx.reduce_motion() {
            (glide.to(), true)
        } else {
            glide.at(cx.background_executor().now())
        };
        self.place(at);
        if arrived {
            self.glide = None;
        }
        !arrived
    }
}

/// The stop nearest `to`.
fn nearest(stops: &[f32], to: f32) -> Option<f32> {
    stops
        .iter()
        .copied()
        .min_by(|a, b| (a - to).abs().total_cmp(&(b - to).abs()))
}

/// The first stop past `at` toward `direction`.
fn next_stop(stops: &[f32], at: f32, direction: f32) -> Option<f32> {
    let past = stops
        .iter()
        .copied()
        .filter(|stop| (stop - at) * direction > 0.5);
    nearest(&past.collect::<Vec<_>>(), at)
}

/// Scrolls a [`Carousel`] from outside it (Astryx's `CarouselHandle`). Keep
/// one and pass it with [`Carousel::handle`]. It does nothing before the
/// carousel is first drawn.
#[derive(Clone, Default)]
pub struct CarouselHandle(Rc<RefCell<Option<WeakEntity<State>>>>);

impl std::fmt::Debug for CarouselHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CarouselHandle").finish_non_exhaustive()
    }
}

impl CarouselHandle {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    fn state(&self) -> Option<Entity<State>> {
        self.0.borrow().as_ref().and_then(WeakEntity::upgrade)
    }

    /// Scrolls on by about the carousel's width, as its end button does.
    pub fn scroll_next(&self, window: &mut Window, cx: &mut App) {
        if let Some(state) = self.state() {
            page(&state, 1.0, window, cx);
        }
    }

    /// Scrolls back by about the carousel's width, as its start button does.
    pub fn scroll_prev(&self, window: &mut Window, cx: &mut App) {
        if let Some(state) = self.state() {
            page(&state, -1.0, window, cx);
        }
    }

    /// Scrolls the item at `index` to the start edge, or the last one if
    /// there are fewer.
    pub fn scroll_to(&self, index: usize, window: &mut Window, cx: &mut App) {
        let Some(state) = self.state() else {
            return;
        };
        state.update(cx, |state, cx| {
            let index = index.min(state.items.saturating_sub(1));
            if let Some((start, _)) = state.item(index) {
                state.scroll_to(start - state.snap.unwrap_or(0.0), window, cx);
            }
        });
        window.refresh();
    }

    /// Whether there is more past the end edge. A carousel that loops and
    /// overflows always has.
    #[must_use]
    pub fn can_scroll_next(&self, cx: &App) -> bool {
        self.state().is_some_and(|state| state.read(cx).reach()[1])
    }

    /// Whether there is more past the start edge. A carousel that loops and
    /// overflows always has.
    #[must_use]
    pub fn can_scroll_prev(&self, cx: &App) -> bool {
        self.state().is_some_and(|state| state.read(cx).reach()[0])
    }
}

fn page(state: &Entity<State>, direction: f32, window: &mut Window, cx: &mut App) {
    state.update(cx, |state, cx| {
        if state.overflows() {
            state.scroll_to(state.page(direction), window, cx);
        }
    });
    window.refresh();
}

/// A row of items that scrolls sideways when they do not fit, as Astryx's
/// `Carousel`: its edges fade where there is more, and a button at each
/// scrolls to it.
///
/// A sideways wheel or Shift and an upright one scroll it. While it
/// overflows it is a tab stop that the arrow keys, Home and End scroll.
/// Screen readers hear a carousel named by [`label`](Self::label), and each
/// item as "Slide 1 of 5".
///
/// ```no_run
/// # use gpui_asterism::*;
/// Carousel::new("photos")
///     .label("Voyage photos")
///     .gap(SpacingStep::S3)
///     .has_snap(true)
///     .children(["Harbor", "Open sea", "Lighthouse"].map(|name| {
///         Card::new().w(px(200.0)).child(Text::new(name))
///     }));
/// ```
#[derive(IntoElement)]
pub struct Carousel {
    id: ElementId,
    label: Option<SharedString>,
    gap: SpacingStep,
    padding: Option<SpacingStep>,
    has_buttons: bool,
    has_edge_fade: bool,
    has_loop: bool,
    has_snap: bool,
    handle: Option<CarouselHandle>,
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl Carousel {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: None,
            gap: SpacingStep::S1,
            padding: None,
            has_buttons: true,
            has_edge_fade: true,
            has_loop: false,
            has_snap: false,
            handle: None,
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// Its accessible name, such as "Featured products"; "Carousel" by
    /// default.
    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// The space between items, [`SpacingStep::S1`] by default.
    #[must_use]
    pub fn gap(mut self, gap: SpacingStep) -> Self {
        self.gap = gap;
        self
    }

    /// Room before the first item and after the last, which scrolls with
    /// them.
    #[must_use]
    pub fn padding(mut self, padding: SpacingStep) -> Self {
        self.padding = Some(padding);
        self
    }

    /// Whether buttons at the edges scroll the row; they do by default.
    #[must_use]
    pub fn has_buttons(mut self, has_buttons: bool) -> Self {
        self.has_buttons = has_buttons;
        self
    }

    /// Whether an edge with more past it fades; it does by default. The fade
    /// is in the color behind the carousel.
    #[must_use]
    pub fn has_edge_fade(mut self, has_edge_fade: bool) -> Self {
        self.has_edge_fade = has_edge_fade;
        self
    }

    /// Goes on from the end to the start, and from the start to the end.
    #[must_use]
    pub fn has_loop(mut self, has_loop: bool) -> Self {
        self.has_loop = has_loop;
        self
    }

    /// Rests with an item at the start edge.
    #[must_use]
    pub fn has_snap(mut self, has_snap: bool) -> Self {
        self.has_snap = has_snap;
        self
    }

    /// Lets `handle` scroll it.
    #[must_use]
    pub fn handle(mut self, handle: &CarouselHandle) -> Self {
        self.handle = Some(handle.clone());
        self
    }
}

impl ParentElement for Carousel {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for Carousel {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Carousel {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let base = cx.tokens();
        let scoped = scoped_tokens(&base, Component::Carousel, &[], cx);
        let t = scoped.clone().unwrap_or(base);
        let mut props = vec![("gap", self.gap.astryx_name())];
        props.extend(self.padding.map(|step| ("padding", step.astryx_name())));
        props.extend(self.has_snap.then_some(("snap", "snap")));
        props.extend(self.has_edge_fade.then_some(("edgeFade", "edge-fade")));
        let row_scoped = scoped_tokens(&t, Component::CarouselScroller, &props, cx);
        let row_t = row_scoped.clone().unwrap_or_else(|| t.clone());
        let named =
            |name: &'static str| ElementId::NamedChild(Arc::new(self.id.clone()), name.into());
        let label = self
            .label
            .unwrap_or_else(|| translate(cx, "@astryx.carousel.label", &[]));
        let count = self.children.len();
        let padding = self.padding.map_or(0.0, |step| step.px(&row_t));
        let state = window.use_keyed_state(named("state"), cx, |_, cx| State {
            handle: ScrollHandle::new(),
            wheel: ScrollGlide::new(),
            focus: cx.focus_handle(),
            buttons: [cx.focus_handle(), cx.focus_handle()],
            glide: None,
            shown: 0.0,
            past: None,
            settle: None,
            loops: false,
            snap: None,
            items: 0,
        });
        if let Some(handle) = &self.handle {
            *handle.0.borrow_mut() = Some(state.downgrade());
        }
        let gliding = state.update(cx, |state, cx| {
            state.loops = self.has_loop;
            state.snap = self.has_snap.then_some(padding);
            state.items = count;
            state.advance(cx)
        });
        if gliding {
            window.request_animation_frame();
        }
        let (handle, wheel, buttons, past, reach, overflows) = {
            let state = state.read(cx);
            (
                state.handle.clone(),
                state.wheel.clone(),
                state.buttons.clone(),
                state.past,
                state.reach(),
                state.overflows(),
            )
        };
        let focus = ControlFocus::with_handle(state.read(cx).focus.clone(), false, window);
        for (button, reach) in buttons.iter().zip(reach) {
            // A button at an edge takes no focus: the row takes it over.
            if !reach && button.is_focused(window) {
                focus.handle.focus(window, cx);
            }
        }

        let slides = self.children.into_iter().enumerate().map(|(index, item)| {
            let name = translate(
                cx,
                "@astryx.carousel.slideLabel",
                &[("current", (index + 1).into()), ("total", count.into())],
            );
            div()
                .id(("slide", index))
                .test_support()
                .role(Role::Group)
                .aria_label(name)
                .aria(|node| node.set_role_description("slide"))
                .flex()
                .flex_none()
                .child(item)
        });
        let (keys, turned) = (state.clone(), handle.clone());
        let row = div()
            .id(named("row"))
            .test_support()
            .role(Role::Group)
            .aria_label(label.clone())
            .track_focus(&focus.handle.clone().tab_stop(overflows))
            .flex()
            .items_center()
            .min_w_0()
            .gap(px(self.gap.px(&row_t)))
            .px(px(padding))
            .pb(px(BLEED))
            .mb(px(-BLEED))
            .overflow_x_scroll()
            // An upright wheel is the page's, unless Shift turns it.
            .restrict_scroll_to_axis()
            .track_scroll(&handle)
            .children(slides)
            .contain_scroll_with(&handle, &wheel)
            .on_scroll(move |event: &ScrollEvent, window, cx| {
                if !event.modifiers.shift {
                    return;
                }
                let delta = match event.delta {
                    ScrollDelta::Pixels(delta) if delta.x == px(0.0) => {
                        ScrollDelta::Pixels(point(delta.y, px(0.0)))
                    }
                    ScrollDelta::Lines(delta) if delta.x == 0.0 => {
                        ScrollDelta::Lines(point(delta.y, 0.0))
                    }
                    _ => return,
                };
                let sideways = ScrollEvent {
                    delta,
                    ..event.clone()
                };
                if wheel.scroll(&turned, &sideways, window, cx) {
                    cx.stop_propagation();
                }
            })
            .on_key_down(key_down(keys, mirror::is_rtl()));

        let backdrop = current_backdrop(cx);
        let edge = row_t.space.s1;
        let fades = [Side::Start, Side::End]
            .into_iter()
            .zip(reach)
            .filter(|(_, reach)| self.has_edge_fade && *reach)
            .map(|(side, _)| edge_fade(side, edge, backdrop));
        let inset = t.focus.outline_offset + t.focus.outline_width;
        let pills: Vec<AnyElement> = [Side::Start, Side::End]
            .into_iter()
            .zip(buttons)
            .zip(reach)
            // The first measure shows them at once.
            .filter(|_| self.has_buttons && past.is_some())
            .filter_map(|((side, focus), reach)| {
                let (name, key, glyph, direction) = match side {
                    Side::Start => (
                        "previous",
                        "@astryx.carousel.scrollLeft",
                        Glyph::ChevronLeft,
                        -1.0,
                    ),
                    Side::End => (
                        "next",
                        "@astryx.carousel.scrollRight",
                        Glyph::ChevronRight,
                        1.0,
                    ),
                };
                let (duration, ease) = (t.motion.duration.fast, t.motion.ease.standard);
                let shown = motion::transition(
                    named(match side {
                        Side::Start => "previous-shown",
                        Side::End => "next-shown",
                    }),
                    if reach { 1.0_f32 } else { 0.0 },
                    Transition::new(duration).ease(move |p| ease.ease(p)),
                    window,
                    cx,
                );
                if shown <= 0.0 {
                    return None;
                }
                let state = state.clone();
                let corners = [t.radius.full; 4];
                let (inner, outset): (Vec<_>, Vec<_>) = shadows(t.shadow.med)
                    .into_iter()
                    .partition(|shadow| shadow.inset);
                let button = IconButton::new(
                    named(name),
                    translate(cx, key, &[]),
                    current_color_icon(
                        glyph.directional().of(cx.theme().astryx().icons),
                        // Icon size `xsm`.
                        0.75 * f32::from(window.rem_size()),
                        0.0,
                    ),
                )
                .size(ElementSize::Sm)
                .variant(ButtonVariant::Ghost)
                .radius(t.radius.full)
                .focus_handle(focus)
                .disabled(!reach)
                .on_click(move |_, window, cx| page(&state, direction, window, cx));
                let pill = div()
                    .relative()
                    .flex()
                    .rounded(px(t.radius.full))
                    .bg(t.color.background_popover.hsla())
                    .when(shown < 1.0, |this| this.opacity(shown))
                    .when(reach, gpui::InteractiveElement::occlude)
                    .when(!outset.is_empty(), |this| {
                        this.child(drop_shadows(outset, corners, 0.0))
                    })
                    .when(!inner.is_empty(), |this| {
                        this.child(padding_box(0.0, corners).shadow(inner))
                    })
                    .child(fade::publish_backdrop(
                        t.color.background_popover,
                        button,
                        cx,
                    ));
                Some(
                    div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .flex()
                        .items_center()
                        .map(|this| match side {
                            Side::Start => this.left(px(inset)),
                            Side::End => this.right(px(inset)),
                        })
                        .child(pill)
                        .into_any_element(),
                )
            })
            .collect();

        let style = self.style;
        let carousel = div()
            .id(self.id)
            .role(Role::Region)
            .aria_label(label)
            .aria(|node| node.set_role_description("carousel"))
            .relative()
            .flex()
            .items_center()
            .min_w_0()
            .max_w_full()
            .child(scope(row_scoped, row))
            .child(measure(state))
            .children(fades)
            .children(focus.inset_ring(&t, t.focus.outline_color, 0.0))
            .children(pills)
            .map(|mut this| {
                this.style().refine(&style);
                this
            });
        scope(scoped, carousel)
    }
}

/// Scrolls by the keys that scroll a focused row in a browser. Where items
/// snap, an arrow goes to the next one.
fn key_down(
    state: Entity<State>,
    rtl: bool,
) -> impl Fn(&KeyDownEvent, &mut Window, &mut App) + 'static {
    move |event, window, cx| {
        let modifiers = event.keystroke.modifiers;
        if modifiers.control || modifiers.alt || modifiers.platform {
            return;
        }
        // The offset counts from the side the content starts at.
        let key = match event.keystroke.key.as_str() {
            "left" if rtl => "right",
            "right" if rtl => "left",
            key => key,
        };
        let moved = state.update(cx, |state, cx| {
            let at = state.glide.map_or(state.scrolled(), |glide| glide.to());
            let bounds = state.handle.bounds().size;
            let Some(to) = key_scroll(
                key,
                modifiers.shift,
                point(px(-at), px(0.0)),
                point(state.handle.max_offset().x, px(0.0)),
                point(bounds.width, bounds.height),
                ScrollAxis::Inline,
            ) else {
                return false;
            };
            let to = -f32::from(to.x);
            let direction = match key {
                "left" => Some(-1.0),
                "right" => Some(1.0),
                _ => None,
            };
            let stop = state
                .snap
                .zip(direction)
                .and_then(|(padding, direction)| next_stop(&state.stops(padding), at, direction));
            state.scroll_to(stop.unwrap_or(to), window, cx);
            true
        });
        if moved {
            cx.stop_propagation();
            window.refresh();
        }
    }
}

/// Notes, once the row is laid out, whether it goes on past its edges, and
/// has it snap once it rests.
fn measure(state: Entity<State>) -> impl IntoElement {
    canvas(
        move |_, window, cx| {
            let (scrolled, past) = {
                let state = state.read(cx);
                (state.scrolled(), Some(state.edges()))
            };
            let rest = {
                let state = state.read(cx);
                state
                    .snap
                    .filter(|_| state.glide.is_none())
                    .filter(|&padding| {
                        nearest(&state.stops(padding), scrolled)
                            .is_some_and(|stop| (stop - scrolled).abs() > 0.5)
                    })
            };
            let waits = state
                .read(cx)
                .settle
                .as_ref()
                .is_some_and(|(at, _)| (at - scrolled).abs() < 0.01);
            let settle = match rest {
                Some(_) if waits => None,
                Some(padding) => Some(Some((scrolled, settle(&state, padding, window, cx)))),
                None => Some(None),
            };
            state.update(cx, |state, _| {
                if let Some(settle) = settle {
                    state.settle = settle;
                }
                if state.past != past {
                    state.past = past;
                    window.request_animation_frame();
                }
            });
        },
        |_, (), _, _| {},
    )
    .absolute()
    .size_0()
}

/// Scrolls the row to its nearest snap point after a [`REST`].
fn settle(state: &Entity<State>, padding: f32, window: &mut Window, cx: &mut App) -> Task<()> {
    let state = state.downgrade();
    window.spawn(cx, async move |cx| {
        cx.background_executor().timer(REST).await;
        cx.update(|window, cx| {
            let _ = state.update(cx, |state, cx| {
                if let Some(stop) = nearest(&state.stops(padding), state.scrolled()) {
                    // This task is the one it lets go of, which ends here.
                    state.scroll_to(stop, window, cx);
                }
            });
            window.refresh();
        })
        .ok();
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Start,
    End,
}

/// The fade of the row's edge at `side`, `width` wide. Astryx masks the row;
/// GPUI has no masks, so what is behind the carousel is painted over it.
fn edge_fade(side: Side, width: f32, backdrop: Color) -> AnyElement {
    let (knee, through) = FADE_KNEE;
    let starts_left = (side == Side::Start) != mirror::is_rtl();
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let color = backdrop.hsla();
            let mut band = |from: f32, to: f32, start: f32, end: f32| {
                let (left, angle) = if starts_left {
                    (bounds.left() + px(from), 90.0)
                } else {
                    (bounds.right() - px(to), 270.0)
                };
                window.paint_quad(fill(
                    gpui::Bounds::new(
                        point(left, bounds.top()),
                        size(px(to - from), bounds.size.height),
                    ),
                    linear_gradient(
                        angle,
                        linear_color_stop(color.opacity(start), 0.0),
                        linear_color_stop(color.opacity(end), 1.0),
                    ),
                ));
            };
            band(0.0, knee, 1.0, 1.0 - through);
            band(knee, width, 1.0 - through, 0.0);
        },
    )
    .absolute()
    .top_0()
    .bottom_0()
    .w(px(width))
    .map(|this| match side {
        Side::Start => this.left_0(),
        Side::End => this.right_0(),
    })
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn carousel_builder() {
        let handle = CarouselHandle::new();
        let carousel = Carousel::new("photos")
            .label("Photos")
            .gap(SpacingStep::S3)
            .padding(SpacingStep::S4)
            .has_buttons(false)
            .has_edge_fade(false)
            .has_loop(true)
            .has_snap(true)
            .handle(&handle)
            .child("Harbor");
        assert_eq!(carousel.label.as_deref(), Some("Photos"));
        assert_eq!(carousel.gap, SpacingStep::S3);
        assert_eq!(carousel.padding, Some(SpacingStep::S4));
        assert!(!carousel.has_buttons && !carousel.has_edge_fade);
        assert!(carousel.has_loop && carousel.has_snap && carousel.handle.is_some());
        assert_eq!(carousel.children.len(), 1);
    }

    #[test]
    fn stops_are_found_either_way() {
        let stops = [0.0, 100.0, 200.0, 260.0];
        assert_eq!(nearest(&stops, 140.0), Some(100.0));
        assert_eq!(next_stop(&stops, 100.0, 1.0), Some(200.0));
        assert_eq!(next_stop(&stops, 130.0, -1.0), Some(100.0));
        assert_eq!(next_stop(&stops, 260.0, 1.0), None);
        assert_eq!(nearest(&[], 0.0), None);
    }
}
