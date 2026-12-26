//! Astryx's `OverflowList`: a row of items that folds those that do not fit
//! into one last item.

use std::{cell::RefCell, ops::Range, rc::Rc};

use gpui::{
    AnyElement, App, AvailableSpace, Bounds, ContentMask, Element, ElementId, GlobalElementId,
    InspectorElementId, IntoElement, LayoutId, Overflow, ParentElement, Pixels, Refineable as _,
    RenderOnce, Size, Style, StyleRefinement, Styled, Window, point, px, relative, size,
};

use super::{SpacingStep, astryx_values, wrapped_text::read_content};
use crate::{mirror, theme::ActiveTheme as _};

/// The end an [`OverflowList`] folds its items from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum OverflowCollapse {
    Start,
    #[default]
    End,
}

astryx_values!(OverflowCollapse { Start => "start", End => "end" });

type Renderer = Rc<dyn Fn(&[usize], &mut Window, &mut App) -> AnyElement>;
type OverflowHandler = Rc<dyn Fn(&[usize], &mut Window, &mut App)>;
/// The folded items a list's handler last heard of.
type Reported = Rc<RefCell<Vec<usize>>>;

/// How many items show.
#[derive(Clone, Copy, Debug)]
struct Limits {
    min: usize,
    max: Option<usize>,
    rows: usize,
    from: OverflowCollapse,
}

impl Limits {
    /// The fewest and the most of `count` items to show. The fewest wins
    /// over a smaller most.
    fn bounds(self, count: usize) -> (usize, usize) {
        let floor = self.min.min(count);
        (floor, self.max.unwrap_or(count).min(count).max(floor))
    }

    fn shown(self, count: usize, visible: usize) -> Range<usize> {
        match self.from {
            OverflowCollapse::End => 0..visible,
            OverflowCollapse::Start => count - visible..count,
        }
    }
}

/// A row of items as Astryx's `OverflowList`: those that do not fit fold
/// into one item at the end, which [`overflow_renderer`] draws, a "+3"
/// button or a menu. It unfolds as room returns.
///
/// In a flex row, the list is as wide as its unfolded items when there is
/// room, gives up its width before its siblings do, and never gets narrower
/// than what always shows. A box around it in such a row counts its unfolded
/// width, as in CSS: give that box `min_w_0()` for the list to fold in it.
/// Its own style takes sizes, margins and flex factors.
///
/// ```no_run
/// # use gpui_asterism::*;
/// OverflowList::new("actions")
///     .child(Button::new("save", "Save"))
///     .child(Button::new("share", "Share"))
///     .child(Button::new("export", "Export"))
///     .overflow_renderer(|hidden, _, _| {
///         Button::new("more", format!("+{}", hidden.len())).variant(ButtonVariant::Ghost)
///     });
/// ```
///
/// [`overflow_renderer`]: Self::overflow_renderer
#[derive(IntoElement)]
pub struct OverflowList {
    id: ElementId,
    children: Vec<AnyElement>,
    gap: SpacingStep,
    limits: Limits,
    renderer: Option<Renderer>,
    on_change: Option<OverflowHandler>,
    style: StyleRefinement,
}

impl OverflowList {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            children: Vec::new(),
            gap: SpacingStep::S2,
            limits: Limits {
                min: 0,
                max: None,
                rows: 1,
                from: OverflowCollapse::End,
            },
            renderer: None,
            on_change: None,
            style: StyleRefinement::default(),
        }
    }

    /// The gap between items. Defaults to step 2.
    #[must_use]
    pub fn gap(mut self, gap: SpacingStep) -> Self {
        self.gap = gap;
        self
    }

    /// The items that always show, even if they do not fit.
    #[must_use]
    pub fn min_visible_items(mut self, count: usize) -> Self {
        self.limits.min = count;
        self
    }

    /// The most items to show, even if all fit.
    /// [`min_visible_items`](Self::min_visible_items) wins over it.
    #[must_use]
    pub fn max_visible_items(mut self, count: usize) -> Self {
        self.limits.max = Some(count);
        self
    }

    /// Wraps the items over up to `rows` lines, of one height, before
    /// folding the rest.
    #[must_use]
    pub fn max_rows(mut self, rows: usize) -> Self {
        self.limits.rows = rows.max(1);
        self
    }

    /// The end the items fold from. Defaults to the end.
    #[must_use]
    pub fn collapse_from(mut self, from: OverflowCollapse) -> Self {
        self.limits.from = from;
        self
    }

    /// Draws what stands for the folded items, given their places among the
    /// children, in order. It is also drawn for all the items out of sight,
    /// to know the room it may take.
    #[must_use]
    pub fn overflow_renderer<E: IntoElement>(
        mut self,
        render: impl Fn(&[usize], &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.renderer = Some(Rc::new(move |hidden, window, cx| {
            let content = render(hidden, window, cx);
            read_content(content, window, cx)
        }));
        self
    }

    /// Runs with the places of the folded items as they change, and with
    /// none once all fit again: for a menu elsewhere that holds them. A list
    /// whose items fit from the start does not call it.
    #[must_use]
    pub fn on_overflow_change(
        mut self,
        on_change: impl Fn(&[usize], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(on_change));
        self
    }
}

impl ParentElement for OverflowList {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for OverflowList {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for OverflowList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let gap = self.gap.px(&cx.tokens());
        let key = ElementId::from((self.id.clone(), "folded"));
        let reported = window.use_keyed_state(key, cx, |_, _| Reported::default());
        let reported = reported.read(cx).clone();
        let items = self.children.into_iter();
        let items = items.map(|item| read_content(item, window, cx)).collect();
        FoldingRow {
            id: self.id,
            items,
            gap: px(gap),
            limits: self.limits,
            renderer: self.renderer,
            on_change: self.on_change,
            reported,
            style: self.style,
        }
        .into_any_element()
    }
}

/// How far past the room its items may end, for a room just as wide as they
/// are to hold them once rounded.
const ROUNDING: Pixels = px(0.05);

/// The items' sizes, and how they fold in a given width.
#[derive(Clone, Debug)]
struct Fold {
    sizes: Vec<Size<Pixels>>,
    /// What stands for the folded items, were it to stand for all.
    indicator: Option<Size<Pixels>>,
    gap: Pixels,
    limits: Limits,
}

impl Fold {
    fn more(&self) -> Pixels {
        self.indicator.map_or(px(0.0), |size| size.width)
    }

    /// The width of `shown` items in a line, and of the indicator after
    /// them if some fold.
    fn span(&self, visible: usize) -> Pixels {
        let count = self.sizes.len();
        let shown = &self.sizes[self.limits.shown(count, visible)];
        let more = self.indicator.filter(|_| visible < count);
        let boxes = shown.iter().chain(more.as_ref());
        let (mut width, mut gap) = (px(0.0), px(0.0));
        for size in boxes {
            width += gap + size.width;
            gap = self.gap;
        }
        width
    }

    /// How many items show in `room`.
    fn visible(&self, room: Pixels) -> usize {
        let (floor, ceiling) = self.limits.bounds(self.sizes.len());
        let rows = self.limits.rows;
        let mut widths: Vec<_> = self.sizes.iter().map(|size| size.width).collect();
        if self.limits.from == OverflowCollapse::Start {
            widths.reverse();
        }
        let room = room + ROUNDING;
        let fitting = if rows > 1 {
            fit_rows(&widths, self.gap, room, self.more(), rows)
        } else {
            fit_line(&widths, self.gap, room, self.more())
        };
        fitting.clamp(floor, ceiling)
    }

    /// The boxes shown in `room`, each with where it goes in it, and the
    /// height they take. `boxes` are in order, the indicator among them.
    fn place(&self, boxes: &[Size<Pixels>], room: Pixels) -> (Vec<Bounds<Pixels>>, Pixels) {
        let several = self.limits.rows > 1;
        let tallest = |sizes: &[Size<Pixels>]| {
            let heights = sizes.iter().map(|size| size.height);
            heights.fold(px(0.0), Pixels::max)
        };
        let line = tallest(boxes);
        let (mut left, mut top) = (px(0.0), px(0.0));
        let mut placed = Vec::with_capacity(boxes.len());
        for size in boxes {
            if several && left > px(0.0) && left + size.width > room + ROUNDING {
                left = px(0.0);
                top += line + self.gap;
            }
            let down = if several {
                px(0.0)
            } else {
                (line - size.height) / 2.0
            };
            placed.push(Bounds::new(point(left, top + down), *size));
            left += size.width + self.gap;
        }
        // No taller than its lines, whose height is that of the items.
        let rows = u16::try_from(self.limits.rows).unwrap_or(u16::MAX);
        let most = tallest(&self.sizes) * f32::from(rows) + self.gap * f32::from(rows - 1);
        let height = top + line;
        (placed, if several { height.min(most) } else { height })
    }

    fn size(&self, room: Pixels) -> Size<Pixels> {
        let count = self.sizes.len();
        let visible = self.visible(room);
        let mut boxes = self.sizes[self.limits.shown(count, visible)].to_vec();
        if let Some(more) = self.indicator.filter(|_| visible < count) {
            match self.limits.from {
                OverflowCollapse::End => boxes.push(more),
                OverflowCollapse::Start => boxes.insert(0, more),
            }
        }
        let (_, height) = self.place(&boxes, room);
        size(self.unfolded().min(room), height)
    }

    /// The least width, with all folded but the items that always show.
    fn folded(&self) -> Pixels {
        self.span(self.limits.bounds(self.sizes.len()).0).ceil()
    }

    /// The width that shows all it may.
    fn unfolded(&self) -> Pixels {
        self.span(self.limits.bounds(self.sizes.len()).1)
    }
}

/// How many items of these `widths` fit in `room` on a line, keeping room for
/// an indicator of width `more` after them unless all fit
/// (`computeSingleLineFit` in Astryx's `computeOverflow.ts`).
pub(super) fn fit_line(widths: &[Pixels], gap: Pixels, room: Pixels, more: Pixels) -> usize {
    let mut end = px(0.0);
    let ends: Vec<Pixels> = widths
        .iter()
        .enumerate()
        .map(|(i, width)| {
            end += *width + if i > 0 { gap } else { px(0.0) };
            end
        })
        .collect();
    if end <= room {
        return widths.len();
    }
    ends.iter()
        .take_while(|end| **end + gap + more <= room)
        .count()
        .min(widths.len().saturating_sub(1))
}

/// How many items fit in `room` over up to `rows` lines, keeping room for the
/// indicator on the last unless all fit (`computeMultiRowFit`).
fn fit_rows(widths: &[Pixels], gap: Pixels, room: Pixels, more: Pixels, rows: usize) -> usize {
    let none = px(0.0);
    let pack = |more: Pixels| {
        let (mut placed, mut row, mut line) = (0, 1, none);
        while let Some(width) = widths.get(placed) {
            let first = line == none;
            let end = if first { *width } else { line + gap + *width };
            let last = row >= rows;
            let kept = if last && more > none {
                more + gap
            } else {
                none
            };
            // An item wider than the list has a line of its own.
            if end + kept <= room || (first && kept == none) {
                line = end;
                placed += 1;
            } else if first || last {
                break;
            } else {
                row += 1;
                line = none;
            }
        }
        placed
    };
    let all = pack(none);
    if all == widths.len() { all } else { pack(more) }
}

/// The list, which measures its items before it takes its place, so that it
/// never draws a frame with the wrong ones.
struct FoldingRow {
    id: ElementId,
    items: Vec<AnyElement>,
    gap: Pixels,
    limits: Limits,
    renderer: Option<Renderer>,
    on_change: Option<OverflowHandler>,
    reported: Reported,
    style: StyleRefinement,
}

impl FoldingRow {
    /// Tells of the folded items once the frame is drawn.
    fn report(&self, folded: &[usize], window: &mut Window, cx: &mut App) {
        let Some(on_change) = &self.on_change else {
            return;
        };
        if *self.reported.borrow() == folded {
            return;
        }
        *self.reported.borrow_mut() = folded.to_vec();
        let (on_change, folded) = (on_change.clone(), folded.to_vec());
        window.defer(cx, move |window, cx| on_change(&folded, window, cx));
    }
}

const NATURAL: Size<AvailableSpace> = Size {
    width: AvailableSpace::MaxContent,
    height: AvailableSpace::MaxContent,
};

impl Element for FoldingRow {
    type RequestLayoutState = Fold;
    /// The items shown, and what stands for the others.
    type PrepaintState = (Range<usize>, Option<AnyElement>);

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Fold) {
        let sizes: Vec<_> = self
            .items
            .iter_mut()
            .map(|item| item.layout_as_root(NATURAL, window, cx))
            .collect();
        let indicator = self
            .renderer
            .clone()
            .filter(|_| !sizes.is_empty())
            .map(|render| {
                let all: Vec<_> = (0..sizes.len()).collect();
                // Apart from the one shown, whose state it must not share.
                window.with_id("measure", |window| {
                    render(&all, window, cx).layout_as_root(NATURAL, window, cx)
                })
            });
        let fold = Fold {
            sizes,
            indicator,
            gap: self.gap,
            limits: self.limits,
        };
        let mut style = Style {
            overflow: point(Overflow::Hidden, Overflow::Hidden),
            min_size: size(px(0.0).into(), gpui::Length::Auto),
            ..Style::default()
        };
        if self.limits.rows == 1 {
            style.min_size.width = fold.folded().into();
            style.max_size.width = relative(1.0).into();
            // It folds before a sibling shrinks.
            style.flex_shrink = 1_000_000.0;
        }
        style.refine(&self.style);
        let measured = fold.clone();
        let layout = window.request_measured_layout(style, move |known, available, _, _| {
            let room = known.width.unwrap_or(match available.width {
                AvailableSpace::Definite(width) => width.max(measured.folded()),
                // As a width set on it counts in CSS.
                AvailableSpace::MinContent | AvailableSpace::MaxContent => measured.unfolded(),
            });
            let size = measured.size(room);
            Size {
                width: known.width.unwrap_or(size.width),
                height: known.height.unwrap_or(size.height),
            }
        });
        (layout, fold)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        fold: &mut Fold,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let count = self.items.len();
        let shown = self.limits.shown(count, fold.visible(bounds.size.width));
        let folded: Vec<_> = (0..count).filter(|place| !shown.contains(place)).collect();
        self.report(&folded, window, cx);
        let render = self.renderer.as_ref().filter(|_| !folded.is_empty());
        let mut more = render.map(|render| render(&folded, window, cx));
        let more_size = more
            .as_mut()
            .map(|more| more.layout_as_root(NATURAL, window, cx));

        let mut sizes = fold.sizes[shown.clone()].to_vec();
        let mut items: Vec<_> = self.items[shown.clone()].iter_mut().collect();
        if let Some((more, size)) = more.as_mut().zip(more_size) {
            let at = match self.limits.from {
                OverflowCollapse::Start => 0,
                OverflowCollapse::End => items.len(),
            };
            sizes.insert(at, size);
            items.insert(at, more);
        }
        let (places, height) = fold.place(&sizes, bounds.size.width);
        // In a list made taller, a line stays at the middle.
        let down = if self.limits.rows > 1 {
            px(0.0)
        } else {
            (bounds.size.height - height) / 2.0
        };
        let origin = bounds.origin + point(px(0.0), down);
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            for (item, place) in items.into_iter().zip(places) {
                let place = mirror::turned(Bounds::new(origin + place.origin, place.size), bounds);
                item.prepaint_at(place.origin, window, cx);
            }
        });
        (shown, more)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Fold,
        (shown, more): &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            let before = self.limits.from == OverflowCollapse::Start;
            if let Some(more) = more.as_mut().filter(|_| before) {
                more.paint(window, cx);
            }
            for item in &mut self.items[shown.clone()] {
                item.paint(window, cx);
            }
            if let Some(more) = more.as_mut().filter(|_| !before) {
                more.paint(window, cx);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn widths(widths: &[f32]) -> Vec<Pixels> {
        widths.iter().map(|width| px(*width)).collect()
    }

    /// Items 40 wide, 8 apart, and an indicator 30 wide.
    fn fold(count: usize, limits: Limits) -> Fold {
        Fold {
            sizes: vec![size(px(40.0), px(20.0)); count],
            indicator: Some(size(px(30.0), px(20.0))),
            gap: px(8.0),
            limits,
        }
    }

    const ANY: Limits = Limits {
        min: 0,
        max: None,
        rows: 1,
        from: OverflowCollapse::End,
    };

    #[test]
    fn overflow_list_builder() {
        let list = OverflowList::new("list")
            .child("One")
            .child("Two")
            .gap(SpacingStep::S1)
            .min_visible_items(1)
            .max_visible_items(3)
            .max_rows(0)
            .collapse_from(OverflowCollapse::Start)
            .overflow_renderer(|hidden, _, _| format!("+{}", hidden.len()))
            .on_overflow_change(|_, _, _| {});
        assert_eq!(list.children.len(), 2);
        assert_eq!(list.gap, SpacingStep::S1);
        assert_eq!((list.limits.min, list.limits.max), (1, Some(3)));
        assert_eq!(list.limits.rows, 1);
        assert_eq!(list.limits.from, OverflowCollapse::Start);
        assert!(list.renderer.is_some() && list.on_change.is_some());
    }

    #[test]
    fn a_line_keeps_room_for_the_indicator_only_if_some_fold() {
        let items = widths(&[40.0, 40.0, 10.0]);
        let fit = |room| fit_line(&items, px(8.0), px(room), px(30.0));
        // All fit, though the last with the indicator would not.
        assert_eq!(fit(106.0), 3);
        assert_eq!(fit(105.0), 1);
        assert_eq!(fit(78.0), 1);
        assert_eq!(fit(77.0), 0);
        assert_eq!(fit_line(&[], px(8.0), px(0.0), px(0.0)), 0);
    }

    #[test]
    fn rows_fill_before_items_fold_on_the_last() {
        let items = widths(&[40.0; 6]);
        let fit = |room, rows| fit_rows(&items, px(8.0), px(room), px(30.0), rows);
        // Three to a line.
        assert_eq!(fit(136.0, 2), 6);
        // Two to a line, and one beside the indicator.
        assert_eq!(fit(100.0, 2), 3);
        assert_eq!(fit(100.0, 3), 6);
        // Each is wider than the list: one to a line, then the indicator.
        assert_eq!(fit(20.0, 2), 1);
    }

    #[test]
    fn a_list_keeps_its_fewest_and_most_items() {
        let least = fold(5, Limits { min: 2, ..ANY });
        assert_eq!(least.visible(px(10.0)), 2);
        assert_eq!(least.folded(), px(40.0 + 8.0 + 40.0 + 8.0 + 30.0));
        let most = Limits {
            max: Some(3),
            ..ANY
        };
        assert_eq!(fold(5, most).visible(px(1000.0)), 3);
        // Its full width is that of three items and the indicator.
        assert_eq!(fold(5, most).unfolded(), px(3.0 * 48.0 + 30.0));
        let both = Limits { min: 4, ..most };
        assert_eq!(fold(5, both).visible(px(1000.0)), 4);
        assert_eq!(fold(3, most).unfolded(), px(136.0));
    }

    #[test]
    fn items_fold_from_the_end_asked_for() {
        assert_eq!(ANY.shown(5, 2), 0..2);
        let start = Limits {
            from: OverflowCollapse::Start,
            ..ANY
        };
        assert_eq!(start.shown(5, 2), 3..5);
    }
}
