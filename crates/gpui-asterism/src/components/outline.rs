//! Astryx's `Outline`: a page's table of contents, its headings as links
//! indented by level, with a sliding bar beside the active one.

use std::rc::Rc;

use asterism_tokens::TypeStyle;
use gpui::{
    App, CursorStyle, ElementId, InteractiveElement as _, IntoElement, ParentElement as _, Pixels,
    Point, RenderOnce, Role, ScrollHandle, SharedString, Size, StatefulInteractiveElement as _,
    Styled as _, Window,
    base::motion::{self, Transition},
    prelude::FluentBuilder as _,
    px,
};

use crate::{
    aria::Aria as _,
    mirror::{self, div},
};
use gpui::accesskit::AriaCurrent;

use super::{
    MarkdownHeadings, astryx_values,
    focus::ControlFocus,
    markdown::headings::scrolled_to,
    smooth_scroll::{EDGE_TOLERANCE, SmoothScroll, scroll_position},
    truncate::truncated_line,
};
use crate::{
    AsterismStyled as _,
    i18n::translate,
    theme::{ActiveTheme as _, ColorExt as _},
};

/// The width of the track and the active bar, from `Outline.tsx`.
const TRACK_WIDTH: f32 = 2.0;

/// One heading in an [`Outline`]: its id, the text shown and its level.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutlineItem {
    id: SharedString,
    label: SharedString,
    level: u8,
    target: Option<usize>,
}

impl OutlineItem {
    /// A heading `id` shown as `label`, at heading `level` (1 to 6), which
    /// sets its indent.
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>, level: u8) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            level,
            target: None,
        }
    }

    /// The index, among the children of the [scroll
    /// container](Outline::scroll_handle), of the heading this item stands
    /// for: what the outline tracks and scrolls to.
    #[must_use]
    pub fn target(mut self, child_index: usize) -> Self {
        self.target = Some(child_index);
        self
    }

    /// The heading's id.
    #[must_use]
    pub fn id(&self) -> &SharedString {
        &self.id
    }

    /// Its heading's top in the window, with nothing scrolled.
    fn top(&self, handle: &ScrollHandle, headings: Option<&MarkdownHeadings>) -> Option<Pixels> {
        match headings {
            Some(headings) => headings.top(&self.id),
            None => Some(handle.bounds_for_item(self.target?)?.top()),
        }
    }
}

/// How much room an [`Outline`]'s links get.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum OutlineDensity {
    /// `--spacing-2` above and below each label.
    #[default]
    Default,
    /// `--spacing-1` above and below each label, for dense sidebars.
    Compact,
}

astryx_values!(OutlineDensity { Default => "default", Compact => "compact" });

/// An outline's id callback.
type IdHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

/// How a container is scrolled: its offset, how far it goes, which grows with
/// a document still being written, and the size of its viewport.
#[derive(Clone, Copy, PartialEq)]
struct Scroll {
    offset: Point<Pixels>,
    max: Point<Pixels>,
    size: Size<Pixels>,
}

impl Scroll {
    fn of(handle: &ScrollHandle) -> Self {
        Self {
            offset: handle.offset(),
            max: handle.max_offset(),
            size: handle.bounds().size,
        }
    }
}

/// What an uncontrolled outline keeps across frames.
struct OutlineState {
    /// The active item.
    active: Option<SharedString>,
    /// The scroll the active item was last resolved at: it is resolved again
    /// when it changes, as Astryx's listens for scroll and resize.
    seen: Option<Scroll>,
    /// Whether a frame was asked for to resolve once the scroll container
    /// has been laid out.
    waited: bool,
    /// The scroll to the heading of a link that was activated.
    travel: Option<Travel>,
}

/// A smooth scroll to a heading.
#[derive(Clone)]
struct Travel {
    id: SharedString,
    scroll: SmoothScroll,
    /// How far it last scrolled the container.
    shown: f32,
}

/// A page's table of contents, as Astryx's `Outline`: each heading a link
/// in the secondary text color, indented by its level and cut with an
/// ellipsis, beside a track whose bar slides to the active heading, shown in
/// the primary color and semibold.
///
/// Each link takes Tab focus; Enter, Space and a click activate it. With
/// [`active_id`](Self::active_id) the active heading is controlled.
/// Otherwise the outline keeps it, starting at the first: given the
/// [`scroll_handle`](Self::scroll_handle) of the container the headings
/// scroll in (each item naming its heading's [child
/// index](OutlineItem::target)), it follows the scroll and marks the last
/// heading whose top has reached the container's top (plus
/// [`offset`](Self::offset)), or the last item once the container is
/// scrolled to the end. Activating a link scrolls its heading there,
/// smoothly unless motion is reduced, and marks it once it is there.
///
/// ```no_run
/// # use gpui_asterism::*;
/// # let scroll = ScrollHandle::new();
/// Outline::new(
///     "contents",
///     [
///         OutlineItem::new("install", "Install", 2).target(0),
///         OutlineItem::new("linux", "On Linux", 3).target(1),
///     ],
/// )
/// // What the container of the headings tracks its scroll with.
/// .scroll_handle(&scroll);
/// ```
#[derive(IntoElement)]
pub struct Outline {
    id: ElementId,
    items: Vec<OutlineItem>,
    active_id: Option<SharedString>,
    on_active_id_change: Option<IdHandler>,
    label: Option<SharedString>,
    density: OutlineDensity,
    on_navigate_start: Option<IdHandler>,
    on_navigate_end: Option<IdHandler>,
    offset: f32,
    scroll_handle: Option<ScrollHandle>,
    headings: Option<MarkdownHeadings>,
    scroll_on_click: bool,
}

impl Outline {
    /// An outline of `items`, in document order.
    pub fn new(id: impl Into<ElementId>, items: impl IntoIterator<Item = OutlineItem>) -> Self {
        Self {
            id: id.into(),
            items: items.into_iter().collect(),
            active_id: None,
            on_active_id_change: None,
            label: None,
            density: OutlineDensity::Default,
            on_navigate_start: None,
            on_navigate_end: None,
            offset: 0.0,
            scroll_handle: None,
            headings: None,
            scroll_on_click: true,
        }
    }

    /// Marks the item with `id` active, whatever the scroll; an id no item
    /// has marks none.
    #[must_use]
    pub fn active_id(mut self, id: impl Into<SharedString>) -> Self {
        self.active_id = Some(id.into());
        self
    }

    /// Called with the id of the item that becomes active, from the scroll
    /// or a link, by reference so `cx.listener` fits.
    #[must_use]
    pub fn on_active_id_change(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_active_id_change = Some(Rc::new(handler));
        self
    }

    /// The navigation landmark's accessible name: "Table of contents" by
    /// default.
    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// How much room each link gets.
    #[must_use]
    pub fn density(mut self, density: OutlineDensity) -> Self {
        self.density = density;
        self
    }

    /// Called with an item's id when activating it starts a navigation,
    /// before the scroll.
    #[must_use]
    pub fn on_navigate_start(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_navigate_start = Some(Rc::new(handler));
        self
    }

    /// Called with an item's id once its navigation has landed, once for
    /// each [start](Self::on_navigate_start).
    #[must_use]
    pub fn on_navigate_end(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_navigate_end = Some(Rc::new(handler));
        self
    }

    /// The height of a header over the top of the scroll container: a
    /// heading becomes active, and lands, that far below the top.
    #[must_use]
    pub fn offset(mut self, offset: f32) -> Self {
        self.offset = offset;
        self
    }

    /// The container the headings scroll in, which the outline follows and
    /// scrolls.
    #[must_use]
    pub fn scroll_handle(mut self, handle: &ScrollHandle) -> Self {
        self.scroll_handle = Some(handle.clone());
        self
    }

    /// Follows and scrolls to the headings of a
    /// [`Markdown`](crate::Markdown), given the same `headings`, in place of
    /// a [`scroll_handle`](Self::scroll_handle) and
    /// [targets](OutlineItem::target). [`OutlineItem::from_markdown`] gives
    /// their items.
    #[must_use]
    pub fn headings(mut self, headings: &MarkdownHeadings) -> Self {
        self.scroll_handle = Some(headings.scroll_handle().clone());
        self.headings = Some(headings.clone());
        self
    }

    /// Whether activating a link scrolls to its heading (on by default).
    /// Off, the outline still marks it active and reports the navigation.
    #[must_use]
    pub fn scroll_on_click(mut self, scroll: bool) -> Self {
        self.scroll_on_click = scroll;
        self
    }

    /// Whether `active` is one of its items, which may have changed since.
    fn has(&self, active: Option<&SharedString>) -> bool {
        self.items.is_empty() || self.items.iter().any(|item| Some(&item.id) == active)
    }
}

/// The visual indent of a heading level, from `getIndentStyle`: h1 and h2
/// share the first, and h5 and h6 the fourth.
fn indent_step(level: u8) -> u8 {
    level.saturating_sub(1).clamp(1, 4)
}

/// The id Astryx's scroll spy marks active (`resolveActiveId`): the last
/// item whose heading has reached the activation line, the first when none
/// has, and the last at the end of the scroll.
fn resolve_active(
    items: &[OutlineItem],
    handle: &ScrollHandle,
    headings: Option<&MarkdownHeadings>,
    offset: f32,
) -> Option<SharedString> {
    let last = items.last()?;
    let scroll = handle.offset();
    if f32::from(-scroll.y) >= f32::from(handle.max_offset().y) - 2.0 {
        return Some(last.id.clone());
    }
    // 1px of tolerance absorbs sub-pixel rounding after a scroll lands.
    let line = f32::from(handle.bounds().top()) + offset + 1.0;
    let mut active = items.first()?.id.clone();
    for item in items {
        let Some(top) = item.top(handle, headings) else {
            continue;
        };
        if f32::from(top + scroll.y) <= line {
            active = item.id.clone();
        } else {
            break;
        }
    }
    Some(active)
}

impl RenderOnce for Outline {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id.clone();
        let controlled = self.active_id.is_some();
        let first = self.items.first().map(|item| item.id.clone());
        let state = window.use_keyed_state((id.clone(), "outline"), cx, move |_, _| OutlineState {
            active: first,
            seen: None,
            waited: false,
            travel: None,
        });
        let shared = Rc::new(Navigation {
            controlled,
            state: state.clone(),
            on_active_id_change: self.on_active_id_change.clone(),
            on_navigate_start: self.on_navigate_start.clone(),
            on_navigate_end: self.on_navigate_end.clone(),
            offset: self.offset,
            scroll_handle: self
                .scroll_on_click
                .then(|| self.scroll_handle.clone())
                .flatten(),
            headings: self.headings.clone(),
        });

        let travels = shared.advance(window, cx);
        if !controlled
            && !travels
            && let Some(handle) = &self.scroll_handle
        {
            let laid_out = handle.children_count() > 0;
            let now = Scroll::of(handle);
            let snapshot = state.read(cx);
            if !laid_out {
                if !snapshot.waited {
                    state.update(cx, |state, _| state.waited = true);
                    window.request_animation_frame();
                }
            } else if snapshot.seen != Some(now) || !self.has(snapshot.active.as_ref()) {
                let previous = snapshot.active.clone();
                let next = resolve_active(&self.items, handle, self.headings.as_ref(), self.offset);
                state.update(cx, |state, _| {
                    state.seen = Some(now);
                    if next.is_some() {
                        state.active.clone_from(&next);
                    }
                });
                if let (Some(next), Some(handler)) = (next, &self.on_active_id_change)
                    && Some(&next) != previous.as_ref()
                {
                    let handler = handler.clone();
                    window.defer(cx, move |window, cx| handler(&next, window, cx));
                }
            }
        }

        let active = if controlled {
            self.active_id.clone()
        } else {
            state.read(cx).active.clone()
        };

        let t = cx.tokens();
        let body = t.text.body;
        let pad_block = match self.density {
            OutlineDensity::Default => t.space.s2,
            OutlineDensity::Compact => t.space.s1,
        };
        let row_height = body.line_height() + 2.0 * pad_block;
        let gap = t.space.s0_5;
        let active_index = active
            .as_ref()
            .and_then(|active| self.items.iter().position(|item| &item.id == active));
        // Astryx anchors the bar to the active link (`anchor()`), falling
        // back to a zero top and height when none is active. Every link is
        // one line tall, so its place follows from its index.
        let (bar_top, bar_height) = active_index.map_or((0.0, 0.0), |ix| {
            (ix as f32 * (row_height + gap), row_height)
        });
        let ease = t.motion.ease.standard;
        let policy = Transition::new(t.motion.duration.fast_min).ease(move |p| ease.ease(p));
        let bar_top =
            motion::transition((id.clone(), "bar-top"), bar_top, policy.clone(), window, cx);
        let bar_height =
            motion::transition((id.clone(), "bar-height"), bar_height, policy, window, cx);

        let label = self
            .label
            .clone()
            .unwrap_or_else(|| translate(cx, "@astryx.outline.label", &[]));
        let text_secondary = t.color.text_secondary.hsla();
        let text_primary = t.color.text_primary.hsla();
        let hover_bg = t.color.overlay_hover.hsla();
        let pressed_bg = t.color.overlay_pressed.hsla();
        let radius = t.radius.element;
        let indents = [t.space.s3, t.space.s7, t.space.s11, t.space.s12];
        let pad_end = t.space.s2;

        let links = self.items.iter().enumerate().map(|(ix, item)| {
            let is_active = active_index == Some(ix);
            let link_id = ElementId::from((id.clone(), SharedString::from(format!("item-{ix}"))));
            let focus = ControlFocus::new(&link_id, false, window, cx);
            let style = TypeStyle {
                weight: if is_active {
                    t.font.weight.semibold
                } else {
                    t.font.weight.normal
                },
                ..body
            };
            let navigation = shared.clone();
            let target = item.clone();
            div().child(
                mirror::Button::new(link_id)
                    .track_focus(&focus.handle)
                    .role(Role::Link)
                    .accessibility_label(item.label.clone())
                    .when(is_active, |this| this.aria_current(AriaCurrent::Location))
                    .relative()
                    .flex()
                    .items_center()
                    .w_full()
                    .justify_start()
                    .rounded(px(radius))
                    .py(px(pad_block))
                    .pr(px(pad_end))
                    .pl(px(indents[usize::from(indent_step(item.level)) - 1]))
                    .type_style(&style)
                    .text_color(if is_active {
                        text_primary
                    } else {
                        text_secondary
                    })
                    .cursor(CursorStyle::PointingHand)
                    .hover(move |s| s.bg(hover_bg).text_color(text_primary))
                    .active(move |s| s.bg(pressed_bg))
                    .on_click(move |_, window, cx| navigation.go(&target, window, cx))
                    .child(
                        div()
                            .min_w_0()
                            .overflow_hidden()
                            .child(truncated_line(item.label.clone()).own_direction()),
                    )
                    .children(focus.ring(&t, t.focus.outline_color, radius, 0.0)),
            )
        });

        div()
            .id(id.clone())
            .role(Role::Navigation)
            .aria_label(label)
            .relative()
            .flex()
            .flex_row()
            .gap(px(gap))
            .w_full()
            .child(div().flex_none().w(px(TRACK_WIDTH)))
            .child(
                div()
                    .id((id.clone(), "list"))
                    .role(Role::List)
                    .flex()
                    .flex_col()
                    .gap(px(gap))
                    .flex_1()
                    .min_w_0()
                    .children(links),
            )
            // Astryx renders the track after the list, so it paints over a
            // focus ring that reaches it.
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left_0()
                    .w(px(TRACK_WIDTH))
                    .rounded(px(t.radius.full))
                    .bg(t.color.border.hsla()),
            )
            .when(bar_height > 0.0, |this| {
                this.child(
                    div()
                        .absolute()
                        .left_0()
                        .top(px(bar_top))
                        .w(px(TRACK_WIDTH))
                        .h(px(bar_height))
                        .rounded(px(t.radius.full))
                        .bg(t.color.icon_primary.hsla()),
                )
            })
    }
}

/// What activating a link needs, shared by every link of one render.
#[derive(Clone)]
struct Navigation {
    controlled: bool,
    state: gpui::Entity<OutlineState>,
    on_active_id_change: Option<IdHandler>,
    on_navigate_start: Option<IdHandler>,
    on_navigate_end: Option<IdHandler>,
    offset: f32,
    scroll_handle: Option<ScrollHandle>,
    headings: Option<MarkdownHeadings>,
}

impl Navigation {
    /// Astryx's `scrollTo`: reports the start and scrolls to the heading,
    /// smoothly unless motion is reduced. The outline that keeps its active
    /// item marks this one once it is there, not the ones on the way.
    fn go(&self, item: &OutlineItem, window: &mut Window, cx: &mut App) {
        let id = &item.id;
        // As in Astryx, an item without its heading in the container goes
        // nowhere.
        let place = self.scroll_handle.as_ref();
        let place = place.map(|handle| (handle, item.top(handle, self.headings.as_ref())));
        if matches!(place, Some((_, None))) {
            return;
        }
        let before = self.state.update(cx, |state, _| state.travel.take());
        if let (Some(before), Some(handler)) = (before, &self.on_navigate_end) {
            handler(&before.id, window, cx);
        }
        if let Some(handler) = &self.on_navigate_start {
            handler(id, window, cx);
        }
        if self.controlled
            && let Some(handler) = &self.on_active_id_change
        {
            handler(id, window, cx);
        }
        window.refresh();
        if let Some((handle, Some(top))) = place {
            let from = f32::from(-handle.offset().y);
            let to = scroll_position(scrolled_to(handle, top, self.offset), window.scale_factor());
            if !cx.reduce_motion() && (to - from).abs() > EDGE_TOLERANCE {
                let travel = Travel {
                    id: id.clone(),
                    scroll: SmoothScroll::new(from, to, cx.background_executor().now()),
                    shown: from,
                };
                self.state
                    .update(cx, |state, _| state.travel = Some(travel));
                return;
            }
            handle.set_offset(Point::new(handle.offset().x, px(-to)));
        }
        self.arrive(id, window, cx);
    }

    /// Moves the scroll to a heading on, if there is one. Returns whether it
    /// goes on after this frame.
    fn advance(&self, window: &mut Window, cx: &mut App) -> bool {
        let Some(mut travel) = self.state.read(cx).travel.clone() else {
            return false;
        };
        let offset = self.scroll_handle.as_ref().map(ScrollHandle::offset);
        // Anything else that moves the container ends it.
        if offset.is_none_or(|offset| (f32::from(offset.y) + travel.shown).abs() > 0.01) {
            self.state.update(cx, |state, _| state.travel = None);
            if let Some(handler) = self.on_navigate_end.clone() {
                window.defer(cx, move |window, cx| handler(&travel.id, window, cx));
            }
            return false;
        }
        let (at, arrived) = if cx.reduce_motion() {
            (travel.scroll.to(), true)
        } else {
            travel.scroll.at(cx.background_executor().now())
        };
        if let Some(handle) = &self.scroll_handle {
            handle.set_offset(Point::new(handle.offset().x, px(-at)));
        }
        if arrived {
            self.state.update(cx, |state, _| state.travel = None);
            self.mark(&travel.id, cx);
            let this = self.clone();
            window.defer(cx, move |window, cx| this.report(&travel.id, window, cx));
        } else {
            travel.shown = at;
            self.state
                .update(cx, |state, _| state.travel = Some(travel));
            window.request_animation_frame();
        }
        !arrived
    }

    fn arrive(&self, id: &SharedString, window: &mut Window, cx: &mut App) {
        self.mark(id, cx);
        self.report(id, window, cx);
    }

    /// Marks `id` active until the container scrolls again.
    fn mark(&self, id: &SharedString, cx: &mut App) {
        if self.controlled {
            return;
        }
        let seen = self.scroll_handle.as_ref().map(Scroll::of);
        self.state.update(cx, |state, _| {
            state.active = Some(id.clone());
            if seen.is_some() {
                state.seen = seen;
            }
        });
    }

    fn report(&self, id: &SharedString, window: &mut Window, cx: &mut App) {
        if !self.controlled
            && let Some(handler) = &self.on_active_id_change
        {
            handler(id, window, cx);
        }
        if let Some(handler) = &self.on_navigate_end {
            handler(id, window, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_share_four_indents() {
        let steps: Vec<u8> = (1..=6).map(indent_step).collect();
        assert_eq!(steps, vec![1, 1, 2, 3, 4, 4]);
        assert_eq!(indent_step(0), 1);
    }

    #[test]
    fn outline_builder() {
        let outline = Outline::new(
            "toc",
            [
                OutlineItem::new("intro", "Introduction", 2).target(0),
                OutlineItem::new("api", "API", 3),
            ],
        )
        .active_id("api")
        .on_active_id_change(|_, _, _| {})
        .label("On this page")
        .density(OutlineDensity::Compact)
        .on_navigate_start(|_, _, _| {})
        .on_navigate_end(|_, _, _| {})
        .offset(64.0)
        .scroll_handle(&ScrollHandle::new())
        .scroll_on_click(false);
        assert_eq!(outline.items.len(), 2);
        assert_eq!(outline.items[0].target, Some(0));
        assert_eq!(outline.items[1].id(), "api");
        assert_eq!(outline.active_id.as_deref(), Some("api"));
        assert!(outline.on_active_id_change.is_some());
        assert_eq!(outline.label.as_deref(), Some("On this page"));
        assert_eq!(outline.density, OutlineDensity::Compact);
        assert!(outline.on_navigate_start.is_some() && outline.on_navigate_end.is_some());
        assert_eq!(outline.offset, 64.0);
        assert!(outline.scroll_handle.is_some());
        assert!(!outline.scroll_on_click);
    }

    #[test]
    fn defaults_follow_astryx() {
        let outline = Outline::new("toc", [OutlineItem::new("a", "A", 1)]);
        assert_eq!(outline.density, OutlineDensity::Default);
        assert_eq!(outline.offset, 0.0);
        assert!(outline.scroll_on_click);
        assert!(outline.active_id.is_none() && outline.label.is_none());
    }
}
