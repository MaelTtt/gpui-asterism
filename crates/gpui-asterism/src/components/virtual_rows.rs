//! A column of rows of one height that builds only the rows in view, as
//! Astryx's private `virtualization` module does for its long lists.

use std::{cell::Cell, ops::Range, panic::Location, rc::Rc};

use gpui::{
    AnyElement, App, AvailableSpace, Bounds, Element, ElementId, GlobalElementId,
    InspectorElementId, IntoElement as _, LayoutId, ParentElement as _, Pixels, Size, Style,
    Styled as _, Window, point, prelude::FluentBuilder as _, px, size,
};

use crate::mirror::div;

use crate::container::Inherited;

/// Rows built past each edge of the view, from `calculateListWindow`: they
/// are there for Tab to move to.
const OVERSCAN: usize = 4;

/// Builds the row at an index.
type BuildRow = Box<dyn Fn(usize, &mut Window, &mut App) -> AnyElement>;

/// `count` rows, each as tall as the first (but for what its edges add or
/// take), `gap` apart. It takes the height of them all, so it scrolls in
/// whatever scrolls around it, and builds the rows its clip shows and the one
/// holding focus.
pub(super) struct VirtualRows {
    id: ElementId,
    count: usize,
    gap: f32,
    /// How much taller the first of several rows is than the others.
    first_extra: f32,
    /// How much less tall the last of several rows is than the others.
    last_trim: f32,
    build: BuildRow,
    inherited: Inherited,
    built: Vec<AnyElement>,
}

/// What the rows keep from one frame to the next.
#[derive(Default)]
struct Kept {
    /// The width the first row is measured at.
    width: Cell<Option<Pixels>>,
    /// The row holding focus, or a control in it that does.
    focused: Cell<Option<usize>>,
}

impl VirtualRows {
    pub(super) fn new(
        id: impl Into<ElementId>,
        count: usize,
        build: impl Fn(usize, &mut Window, &mut App) -> AnyElement + 'static,
        cx: &App,
    ) -> Self {
        Self {
            id: id.into(),
            count,
            gap: 0.0,
            first_extra: 0.0,
            last_trim: 0.0,
            build: Box::new(build),
            inherited: Inherited::current(cx),
            built: Vec::new(),
        }
    }

    pub(super) fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    pub(super) fn first_extra(mut self, extra: f32) -> Self {
        self.first_extra = extra;
        self
    }

    pub(super) fn last_trim(mut self, trim: f32) -> Self {
        self.last_trim = trim;
        self
    }

    /// Row `index`, laid out `width` wide.
    fn lay_out(
        &self,
        index: usize,
        width: AvailableSpace,
        window: &mut Window,
        cx: &mut App,
    ) -> (AnyElement, Size<Pixels>) {
        self.inherited.within(cx, |cx| {
            // An element laid out on its own is as wide as its content; in a
            // column it fills the width, less its margins.
            let mut row = div()
                .flex()
                .flex_col()
                .map(|this| match width {
                    AvailableSpace::Definite(width) => this.w(width),
                    AvailableSpace::MinContent | AvailableSpace::MaxContent => this,
                })
                .child((self.build)(index, window, cx))
                .into_any_element();
            let size = row.layout_as_root(size(width, AvailableSpace::MinContent), window, cx);
            (row, size)
        })
    }

    fn kept(id: Option<&GlobalElementId>, window: &mut Window) -> Rc<Kept> {
        window.with_optional_element_state(id, |kept: Option<Option<Rc<Kept>>>, _| {
            let kept = kept.flatten().unwrap_or_default();
            (kept.clone(), Some(kept))
        })
    }
}

/// The rows of `count`, `step` apart, that show between `top` and `bottom`,
/// both from the first row's top, and [`OVERSCAN`] more past each edge.
fn rows_shown(count: usize, step: f64, top: f64, bottom: f64) -> Range<usize> {
    if step <= 0.0 || bottom <= top {
        return 0..0;
    }
    let first = (top / step).floor().max(0.0) as usize;
    let end = (bottom / step).ceil().max(0.0) as usize;
    let end = end.saturating_add(OVERSCAN).min(count);
    first.saturating_sub(OVERSCAN).min(end)..end
}

/// `shown`, and the focused row where it falls outside.
fn rows_built(
    shown: Range<usize>,
    focused: Option<usize>,
    count: usize,
) -> impl Iterator<Item = usize> {
    let focused = focused.filter(|row| *row < count && !shown.contains(row));
    let before = focused.filter(|row| *row < shown.start);
    let after = focused.filter(|row| *row >= shown.start);
    before.into_iter().chain(shown).chain(after)
}

impl Element for VirtualRows {
    /// The size of the first row.
    type RequestLayoutState = Size<Pixels>;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Size<Pixels>) {
        let row = if self.count == 0 {
            Size::default()
        } else {
            let width = Self::kept(id, window)
                .width
                .get()
                .map_or(AvailableSpace::MaxContent, AvailableSpace::Definite);
            self.lay_out(0, width, window, cx).1
        };
        let after_first = self.count.saturating_sub(1);
        let trim = if after_first > 0 { self.last_trim } else { 0.0 };
        let step = row.height - px(self.first_extra) + px(self.gap);
        let height = (row.height + step * after_first - px(trim)).max(px(0.0));
        let style = Style {
            flex_shrink: 0.0,
            ..Style::default()
        };
        let layout = window.request_measured_layout(style, move |known, available, _, _| {
            let width = known.width.unwrap_or(match available.width {
                AvailableSpace::Definite(width) => width,
                AvailableSpace::MinContent | AvailableSpace::MaxContent => row.width,
            });
            size(width, height)
        });
        (layout, row)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        row: &mut Size<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) {
        if self.count == 0 {
            return;
        }
        let kept = Self::kept(id, window);
        let width = AvailableSpace::Definite(bounds.size.width);
        if kept.width.replace(Some(bounds.size.width)) != Some(bounds.size.width)
            && self.lay_out(0, width, window, cx).1.height != row.height
        {
            window.request_animation_frame();
        }

        let extra = f64::from(self.first_extra);
        let step = f64::from(f32::from(row.height) + self.gap) - extra;
        let clip = window.content_mask().bounds.intersect(&bounds);
        let from_top = |y: Pixels| f64::from(f32::from(y - bounds.top())) - extra;
        let shown = if clip.size.width > px(0.0) && clip.size.height > px(0.0) {
            rows_shown(
                self.count,
                step,
                from_top(clip.top()),
                from_top(clip.bottom()),
            )
        } else {
            0..0
        };
        let mut focused = None;
        self.built = rows_built(shown, kept.focused.get(), self.count)
            .map(|index| {
                let (mut element, _) = self.lay_out(index, width, window, cx);
                let before = if index == 0 { 0.0 } else { extra };
                let top = px((step * index as f64 + before) as f32);
                let origin = bounds.origin + point(px(0.0), top);
                if element.prepaint_at(origin, window, cx).is_some() {
                    focused = Some(index);
                }
                element
            })
            .collect();
        kept.focused.set(focused);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Size<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        for row in &mut self.built {
            row.paint(window, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rows_in_view_and_a_few_past_it_are_shown() {
        // 100 rows, 50 apart, in a view 200 tall.
        assert_eq!(rows_shown(100, 50.0, 0.0, 200.0), 0..8);
        assert_eq!(rows_shown(100, 50.0, 1000.0, 1200.0), 16..28);
        assert_eq!(rows_shown(100, 50.0, 1025.0, 1225.0), 16..29);
        assert_eq!(rows_shown(100, 50.0, 4800.0, 5000.0), 92..100);
        // Nothing in view, or no height to place rows by.
        assert_eq!(rows_shown(100, 50.0, 200.0, 200.0), 0..0);
        assert_eq!(rows_shown(100, 0.0, 0.0, 200.0), 0..0);
        assert_eq!(rows_shown(0, 50.0, 0.0, 200.0), 0..0);
    }

    #[test]
    fn the_focused_row_stays_in_its_place() {
        let built = |shown, focused| -> Vec<usize> { rows_built(shown, focused, 100).collect() };
        assert_eq!(built(10..13, None), [10, 11, 12]);
        assert_eq!(built(10..13, Some(11)), [10, 11, 12]);
        assert_eq!(built(10..13, Some(2)), [2, 10, 11, 12]);
        assert_eq!(built(10..13, Some(40)), [10, 11, 12, 40]);
        assert_eq!(built(0..0, Some(40)), [40]);
        assert_eq!(
            built(10..13, Some(100)),
            [10, 11, 12],
            "a row since removed"
        );
    }
}
