//! Astryx's `Grid` and `GridSpan`: CSS grid layout on the spacing scale.

use std::{cell::Cell, rc::Rc};

use gpui::{
    AnyElement, App, DefiniteLength, ElementId, IntoElement, Length, ParentElement,
    Refineable as _, RenderOnce, StyleRefinement, Styled, Window, canvas, prelude::FluentBuilder,
    px,
};

use crate::mirror::{Div, div};

use super::{SpacingStep, astryx_values};
use crate::theme::ActiveTheme as _;

/// Where a [`Grid`] places its items within their cells, along one axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GridAlign {
    Start,
    Center,
    End,
    Stretch,
}

astryx_values!(GridAlign {
    Start => "start",
    Center => "center",
    End => "end",
    Stretch => "stretch",
});

/// Whether a responsive [`Grid`] keeps the tracks no item fills.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GridRepeat {
    /// Empty tracks stay, so every item keeps the same width (`auto-fill`).
    #[default]
    Fill,
    /// Empty tracks collapse, so the items stretch across the row
    /// (`auto-fit`).
    Fit,
}

astryx_values!(GridRepeat { Fill => "fill", Fit => "fit" });

/// A [`Grid`]'s columns, as Astryx's `columns` prop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GridColumns {
    /// Exactly this many equal tracks at every width; a child's minimum
    /// content may widen its track.
    Count(u16),
    /// As many tracks of at least `min_width` as fit, at most `max`, sharing
    /// the row; in a grid narrower than `min_width`, one track shrinks to
    /// the grid's width.
    Responsive {
        min_width: f32,
        max: Option<u16>,
        repeat: GridRepeat,
    },
}

impl GridColumns {
    /// Responsive columns, each at least `min_width` pixels wide.
    pub fn min_width(min_width: f32) -> Self {
        Self::Responsive {
            min_width,
            max: None,
            repeat: GridRepeat::Fill,
        }
    }

    /// Caps responsive columns at `max`; the columns present still fill
    /// the row. A count is left as it is.
    #[must_use]
    pub fn max(self, max: u16) -> Self {
        match self {
            Self::Responsive {
                min_width, repeat, ..
            } => Self::Responsive {
                min_width,
                max: (max > 0).then_some(max),
                repeat,
            },
            count => count,
        }
    }

    /// How responsive columns treat the tracks no item fills.
    #[must_use]
    pub fn repeat(self, repeat: GridRepeat) -> Self {
        match self {
            Self::Responsive { min_width, max, .. } => Self::Responsive {
                min_width,
                max,
                repeat,
            },
            count => count,
        }
    }

    /// How many tracks fit in `width` with `gap` between them: CSS's
    /// `repeat(auto-fill, minmax(min(100%, max(min_width, per_column)), 1fr))`,
    /// `per_column` being a `max`th of the row.
    fn tracks(self, width: f32, gap: f32) -> u16 {
        match self {
            Self::Count(n) => n.max(1),
            Self::Responsive { min_width, max, .. } => {
                let per_column = max.map_or(0.0, |max| {
                    (width - f32::from(max - 1) * gap) / f32::from(max)
                });
                let track = min_width.max(per_column).min(width);
                if track <= 0.0 {
                    return max.unwrap_or(1);
                }
                // Layout units are 1/64 px, so a row that fits exactly is not
                // lost to float error.
                let fit = ((width + gap + 1.0 / 64.0) / (track + gap)).floor();
                let fit = (fit as u16).max(1);
                max.map_or(fit, |max| fit.min(max))
            }
        }
    }
}

impl From<u16> for GridColumns {
    fn from(count: u16) -> Self {
        Self::Count(count)
    }
}

/// The columns a [`GridSpan`] takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GridSpanColumns {
    /// This many columns from where it is placed.
    Count(u16),
    /// Every explicit column: a row of its own.
    Full,
}

impl From<u16> for GridSpanColumns {
    fn from(count: u16) -> Self {
        Self::Count(count)
    }
}

/// An item of a [`Grid`] spanning more than one column or row, as Astryx's
/// `GridSpan`. Its content may shrink below its own width, and fills the
/// height of the rows it spans.
#[derive(Default)]
pub struct GridSpan {
    columns: Option<GridSpanColumns>,
    rows: Option<u16>,
    style: StyleRefinement,
    children: Vec<AnyElement>,
}

impl GridSpan {
    pub fn new() -> Self {
        Self::default()
    }

    /// The columns it spans, or [`GridSpanColumns::Full`] for all of them.
    #[must_use]
    pub fn columns(mut self, columns: impl Into<GridSpanColumns>) -> Self {
        self.columns = Some(columns.into());
        self
    }

    /// The rows it spans.
    #[must_use]
    pub fn rows(mut self, rows: u16) -> Self {
        self.rows = Some(rows);
        self
    }
}

impl FluentBuilder for GridSpan {}

impl Styled for GridSpan {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for GridSpan {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

enum GridItem {
    Child(AnyElement),
    Span(Box<GridSpan>),
}

impl GridItem {
    /// Its column span (`None` for every column) and its row span.
    fn extent(&self) -> (Option<u16>, u16) {
        match self {
            Self::Child(_) => (Some(1), 1),
            Self::Span(span) => (
                match span.columns {
                    None => Some(1),
                    Some(GridSpanColumns::Count(n)) => Some(n.max(1)),
                    Some(GridSpanColumns::Full) => None,
                },
                span.rows.unwrap_or(1).max(1),
            ),
        }
    }
}

/// Places items of the given extents as CSS's sparse auto-placement does in
/// `columns` columns, and returns the rows and the columns they take.
fn placed_extent(items: impl IntoIterator<Item = (Option<u16>, u16)>, columns: u16) -> (u16, u16) {
    let columns = usize::from(columns.max(1));
    let mut occupied: Vec<Vec<bool>> = Vec::new();
    let free = |occupied: &Vec<Vec<bool>>, row: usize, col: usize, w: usize, h: usize| {
        (row..row + h).all(|r| {
            occupied
                .get(r)
                .is_none_or(|cells| (col..col + w).all(|c| !cells[c]))
        })
    };
    let (mut row, mut col) = (0usize, 0usize);
    let (mut rows, mut used) = (0usize, 0usize);
    for (span, height) in items {
        let height = usize::from(height);
        let (width, start) = match span {
            None => (columns, Some(0)),
            Some(n) => (usize::from(n).min(columns), None),
        };
        match start {
            Some(start) => {
                if start < col {
                    row += 1;
                }
                col = start;
                while !free(&occupied, row, col, width, height) {
                    row += 1;
                }
            }
            None => loop {
                if col + width > columns {
                    row += 1;
                    col = 0;
                    continue;
                }
                if free(&occupied, row, col, width, height) {
                    break;
                }
                col += 1;
            },
        }
        if occupied.len() < row + height {
            occupied.resize(row + height, vec![false; columns]);
        }
        for cells in &mut occupied[row..row + height] {
            cells[col..col + width].fill(true);
        }
        rows = rows.max(row + height);
        used = used.max(col + width);
        if start.is_none() {
            col += width;
        }
    }
    (rows as u16, used as u16)
}

/// A CSS grid, as Astryx's `Grid`: its children in [`columns`](Self::columns)
/// a [`gap`](Self::gap) apart on the spacing scale, a number of equal
/// columns or as many of a minimum width as fit. [`span`](Self::span) adds
/// an item spanning columns or rows. Size it with GPUI's `Styled` methods
/// (`w`, `h`, `max_w`, `min_h`).
///
/// ```no_run
/// # use gpui_asterism::*;
/// // As many columns of at least 240 pixels as fit.
/// Grid::new("projects")
///     .columns(GridColumns::min_width(240.0))
///     .gap(SpacingStep::S4)
///     .child(Card::new().child(Text::new("Atlas")))
///     .child(Card::new().child(Text::new("Borealis")));
/// ```
#[derive(IntoElement)]
pub struct Grid {
    id: ElementId,
    columns: Option<GridColumns>,
    gap: Option<SpacingStep>,
    row_gap: Option<SpacingStep>,
    column_gap: Option<SpacingStep>,
    row_height: Option<f32>,
    align: Option<GridAlign>,
    justify: Option<GridAlign>,
    style: StyleRefinement,
    items: Vec<GridItem>,
}

impl Grid {
    /// A one-column grid; `id` keeps the width responsive columns are
    /// counted in across frames.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            columns: None,
            gap: None,
            row_gap: None,
            column_gap: None,
            row_height: None,
            align: None,
            justify: None,
            style: StyleRefinement::default(),
            items: Vec::new(),
        }
    }

    /// Its columns: a count (`3`) that never reflows, or responsive
    /// [`GridColumns::min_width`] columns.
    #[must_use]
    pub fn columns(mut self, columns: impl Into<GridColumns>) -> Self {
        self.columns = Some(columns.into());
        self
    }

    /// The space between its rows and columns.
    #[must_use]
    pub fn gap(mut self, gap: SpacingStep) -> Self {
        self.gap = Some(gap);
        self
    }

    /// The space between its rows, over [`gap`](Self::gap).
    #[must_use]
    pub fn row_gap(mut self, gap: SpacingStep) -> Self {
        self.row_gap = Some(gap);
        self
    }

    /// The space between its columns, over [`gap`](Self::gap).
    #[must_use]
    pub fn column_gap(mut self, gap: SpacingStep) -> Self {
        self.column_gap = Some(gap);
        self
    }

    /// The height of each row, in pixels; with [`GridSpan::rows`] it lays
    /// out a masonry.
    #[must_use]
    pub fn row_height(mut self, height: f32) -> Self {
        self.row_height = Some(height);
        self
    }

    /// Where items sit down their cells; unset, they fill them.
    #[must_use]
    pub fn align(mut self, align: GridAlign) -> Self {
        self.align = Some(align);
        self
    }

    /// Where items sit across their cells; unset, they fill them.
    #[must_use]
    pub fn justify(mut self, justify: GridAlign) -> Self {
        self.justify = Some(justify);
        self
    }

    /// Adds an item spanning columns or rows.
    #[must_use]
    pub fn span(mut self, span: GridSpan) -> Self {
        self.items.push(GridItem::Span(Box::new(span)));
        self
    }

    /// The width its style fixes in pixels, if any.
    fn fixed_width(&self) -> Option<f32> {
        match self.style.size.width {
            Some(Length::Definite(DefiniteLength::Absolute(length))) => {
                Some(f32::from(length.to_pixels(px(16.0))))
            }
            _ => None,
        }
    }
}

impl Styled for Grid {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for Grid {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.items.extend(elements.into_iter().map(GridItem::Child));
    }
}

/// `el` placed along the inline axis as `justify-items` places a grid item,
/// and along the block axis as `align`; a stretched grid cell holds it.
fn justified(el: AnyElement, justify: GridAlign, align: Option<GridAlign>) -> Div {
    div()
        .flex()
        .map(|this| match justify {
            GridAlign::Start => this.justify_start(),
            GridAlign::Center => this.justify_center(),
            GridAlign::End => this.justify_end(),
            GridAlign::Stretch => this,
        })
        .map(|this| match align {
            Some(GridAlign::Start) => this.items_start(),
            Some(GridAlign::Center) => this.items_center(),
            Some(GridAlign::End) => this.items_end(),
            Some(GridAlign::Stretch) | None => this.items_stretch(),
        })
        .child(el)
}

impl RenderOnce for Grid {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        let column_gap = self.column_gap.or(self.gap).map_or(0.0, |g| g.px(&t));
        let row_gap = self.row_gap.or(self.gap).map_or(0.0, |g| g.px(&t));
        let columns = self.columns.unwrap_or(GridColumns::Count(1));
        let responsive = matches!(columns, GridColumns::Responsive { .. });

        // Responsive columns are counted in the grid's width: the one its
        // style fixes, or the one it was laid out at last frame.
        let measured = responsive.then(|| {
            window
                .use_keyed_state(self.id.clone(), cx, |_, _| Rc::new(Cell::new(0.0f32)))
                .read(cx)
                .clone()
        });
        let width = self
            .fixed_width()
            .or_else(|| measured.as_ref().map(|m| m.get()).filter(|w| *w > 0.0));
        let extents: Vec<_> = self.items.iter().map(GridItem::extent).collect();
        let mut tracks = match (columns, width) {
            (GridColumns::Count(n), _) => n.max(1),
            (_, Some(width)) => columns.tracks(width, column_gap),
            (GridColumns::Responsive { max, .. }, None) => max.unwrap_or(1),
        };
        if let GridColumns::Responsive {
            repeat: GridRepeat::Fit,
            ..
        } = columns
        {
            let (_, used) = placed_extent(extents.iter().copied(), tracks);
            tracks = used.clamp(1, tracks);
        }
        let rows = self
            .row_height
            .map(|h| (h, placed_extent(extents.iter().copied(), tracks).0));

        let (align, justify) = (
            self.align,
            self.justify.filter(|j| *j != GridAlign::Stretch),
        );
        let items = self.items.into_iter().map(|item| match item {
            GridItem::Child(el) => match justify {
                Some(justify) => justified(el, justify, align).into_any_element(),
                None => el,
            },
            GridItem::Span(span) => {
                let placed = |cell: Div| {
                    cell.map(|this| match span.columns {
                        Some(GridSpanColumns::Count(n)) => this.col_span(n.max(1)),
                        Some(GridSpanColumns::Full) => this.col_span_full(),
                        None => this,
                    })
                    .when_some(span.rows, |this, n| this.row_span(n.max(1)))
                };
                let mut el = div()
                    .min_w_0()
                    .grid()
                    .grid_cols(1)
                    .h_full()
                    .children(span.children);
                el.style().refine(&span.style);
                match justify {
                    Some(justify) => {
                        placed(justified(el.into_any_element(), justify, align)).into_any_element()
                    }
                    None => placed(el).into_any_element(),
                }
            }
        });

        let mut grid = div()
            .relative()
            .grid()
            .map(|this| match columns {
                // `1fr` tracks: a child's minimum content may widen one.
                GridColumns::Count(_) => this.grid_cols_min_content(tracks),
                GridColumns::Responsive { .. } => this.grid_cols(tracks),
            })
            .gap_x(px(column_gap))
            .gap_y(px(row_gap))
            .when(justify.is_none(), |this| match align {
                Some(GridAlign::Start) => this.items_start(),
                Some(GridAlign::Center) => this.items_center(),
                Some(GridAlign::End) => this.items_end(),
                Some(GridAlign::Stretch) | None => this,
            })
            .children(items)
            .when_some(measured, |this, measured| {
                this.child(
                    canvas(
                        move |bounds, window, _| {
                            let width = f32::from(bounds.size.width);
                            if (measured.replace(width) - width).abs() > 0.01 {
                                // `refresh` is ignored while the window draws.
                                window.request_animation_frame();
                            }
                        },
                        |_, (), _, _| {},
                    )
                    .absolute()
                    .size_full(),
                )
            });
        match rows {
            // Fixed rows: as many as the items take, each `row_height`
            // tall, in a box of the grid's own size.
            Some((height, rows)) => {
                let total = f32::from(rows) * height + f32::from(rows.saturating_sub(1)) * row_gap;
                let mut outer = div().flex().flex_col().child(
                    grid.when(rows > 0, |this| this.grid_rows(rows))
                        .w_full()
                        .h(px(total))
                        .flex_shrink_0(),
                );
                outer.style().refine(&self.style);
                outer
            }
            None => {
                grid.style().refine(&self.style);
                grid
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn responsive_columns_count_as_css_auto_fill_does() {
        let cols = GridColumns::min_width(280.0);
        // Three 280px tracks and two 16px gaps fit in 880px.
        assert_eq!(cols.tracks(880.0, 16.0), 3);
        assert_eq!(cols.tracks(871.0, 16.0), 2);
        // Narrower than one track: one that shrinks to the grid.
        assert_eq!(cols.tracks(200.0, 16.0), 1);
        // A cap raises each track to a `max`th of the row.
        assert_eq!(cols.max(2).tracks(880.0, 16.0), 2);
        assert_eq!(GridColumns::min_width(100.0).max(4).tracks(880.0, 8.0), 4);
        assert_eq!(GridColumns::Count(5).tracks(10.0, 8.0), 5);
    }

    #[test]
    fn placement_follows_css_sparse_auto_placement() {
        // Two 1x1, a 2-wide that wraps, a full row.
        let items = [(Some(1), 1), (Some(1), 1), (Some(2), 1), (None, 1)];
        assert_eq!(placed_extent(items, 3), (3, 3));
        // A tall item beside short ones: they flow around it.
        let masonry = [(Some(1), 4), (Some(1), 2), (Some(1), 2), (Some(1), 2)];
        assert_eq!(placed_extent(masonry, 3), (4, 3));
        assert_eq!(placed_extent([(Some(1), 1); 2], 4), (1, 2));
        assert_eq!(placed_extent(std::iter::empty(), 4), (0, 0));
    }
}
