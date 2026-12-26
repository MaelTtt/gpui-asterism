//! `useTablePagination`: Pagination controls above, below or on both sides
//! of a table, and [`paginate`] for slicing the rows of one page.

use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, IntoElement, ParentElement as _, SharedString, Styled as _, Window,
    prelude::FluentBuilder as _, px,
};

use crate::mirror::div;

use crate::components::{Pagination, PaginationSize, PaginationVariant, astryx_values};
use crate::{
    i18n::{MessageArg, translate},
    theme::ActiveTheme as _,
};

/// What a table's pagination shows between its previous and next buttons:
/// [`Pagination`]'s variants but the page box.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TablePaginationVariant {
    #[default]
    Pages,
    Count,
    Compact,
    Dots,
    None,
}

astryx_values!(TablePaginationVariant { Pages => "pages", Count => "count", Compact => "compact", Dots => "dots", None => "none" });

impl From<TablePaginationVariant> for PaginationVariant {
    fn from(variant: TablePaginationVariant) -> Self {
        match variant {
            TablePaginationVariant::Pages => Self::Pages,
            TablePaginationVariant::Count => Self::Count,
            TablePaginationVariant::Compact => Self::Compact,
            TablePaginationVariant::Dots => Self::Dots,
            TablePaginationVariant::None => Self::None,
        }
    }
}

/// Where a table draws its pagination.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TablePaginationPosition {
    #[default]
    Below,
    Above,
    /// Above and below, each named apart for screen readers.
    Both,
    /// Not drawn: the caller places a [`Pagination`] itself.
    None,
}

astryx_values!(TablePaginationPosition { Below => "below", Above => "above", Both => "both", None => "none" });

/// How a table's pagination aligns across the table's width.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TablePaginationAlign {
    Start,
    #[default]
    Center,
    End,
}

astryx_values!(TablePaginationAlign { Start => "start", Center => "center", End => "end" });

type PageHandler = Rc<dyn Fn(&usize, &mut Window, &mut App)>;

/// A table's pagination (`useTablePagination`), for
/// [`Table::pagination`](super::Table::pagination). The caller owns the
/// page and gives the table only that page's rows ([`paginate`] slices
/// them).
///
/// ```no_run
/// # use gpui_asterism::*;
/// let people = ["Ada", "Alan", "Grace", "Edsger", "Barbara"];
/// let page = 2;
/// Table::new("people")
///     .columns([TableColumn::new("name", "Name")])
///     .rows(paginate(&people, page, 2).iter().map(|name| TableRow::new(*name).cell(*name)))
///     .pagination(
///         TablePagination::new(page)
///             .total_items(people.len())
///             .page_size(2)
///             .on_change(|page, _, _| println!("page {page}")),
///     );
/// ```
#[derive(Clone)]
pub struct TablePagination {
    page: usize,
    on_change: Option<PageHandler>,
    total_items: Option<usize>,
    total_pages: Option<usize>,
    has_more: bool,
    page_size: usize,
    page_size_options: Vec<usize>,
    on_page_size_change: Option<PageHandler>,
    variant: TablePaginationVariant,
    size: PaginationSize,
    position: TablePaginationPosition,
    align: TablePaginationAlign,
    label: Option<SharedString>,
}

impl TablePagination {
    /// Pagination on `page`, counted from 1.
    #[must_use]
    pub fn new(page: usize) -> Self {
        Self {
            page,
            on_change: None,
            total_items: None,
            total_pages: None,
            has_more: false,
            page_size: 10,
            page_size_options: Vec::new(),
            on_page_size_change: None,
            variant: TablePaginationVariant::default(),
            size: PaginationSize::default(),
            position: TablePaginationPosition::default(),
            align: TablePaginationAlign::default(),
            label: None,
        }
    }

    /// Called with the page asked for (`onPageChange`).
    #[must_use]
    pub fn on_change(mut self, handler: impl Fn(&usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// The number of rows across every page.
    #[must_use]
    pub fn total_items(mut self, total: usize) -> Self {
        self.total_items = Some(total);
        self
    }

    /// The number of pages, when the row count is unknown.
    #[must_use]
    pub fn total_pages(mut self, total: usize) -> Self {
        self.total_pages = Some(total);
        self
    }

    /// Whether a page follows this one, for cursor pagination.
    #[must_use]
    pub fn has_more(mut self, has_more: bool) -> Self {
        self.has_more = has_more;
        self
    }

    /// Rows per page; 10 by default, and at least 1.
    #[must_use]
    pub fn page_size(mut self, size: usize) -> Self {
        self.page_size = size.max(1);
        self
    }

    /// The page sizes to choose from, shown in a selector together with
    /// [`on_page_size_change`](Self::on_page_size_change).
    #[must_use]
    pub fn page_size_options(mut self, options: impl IntoIterator<Item = usize>) -> Self {
        self.page_size_options = options.into_iter().collect();
        self
    }

    /// Called with the page size chosen; the page then goes back to 1.
    #[must_use]
    pub fn on_page_size_change(
        mut self,
        handler: impl Fn(&usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_page_size_change = Some(Rc::new(handler));
        self
    }

    #[must_use]
    pub fn variant(mut self, variant: TablePaginationVariant) -> Self {
        self.variant = variant;
        self
    }

    #[must_use]
    pub fn size(mut self, size: PaginationSize) -> Self {
        self.size = size;
        self
    }

    /// Where the controls go; below the table by default.
    #[must_use]
    pub fn position(mut self, position: TablePaginationPosition) -> Self {
        self.position = position;
        self
    }

    /// How the controls align; centered by default.
    #[must_use]
    pub fn align(mut self, align: TablePaginationAlign) -> Self {
        self.align = align;
        self
    }

    /// The navigation landmark's name; Astryx's localized "Table
    /// pagination" by default. With [`Both`](TablePaginationPosition::Both),
    /// it gets "(top)" and "(bottom)" after it.
    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Whether controls go above and below the table: none at all for
    /// [`None`](TablePaginationPosition::None) or a known single page with
    /// nothing more to load.
    pub(crate) fn sides(&self) -> (bool, bool) {
        // The hook's own count: `totalPages` wins over `totalItems` here.
        let total = self
            .total_pages
            .or_else(|| self.total_items.map(|n| n.div_ceil(self.page_size)));
        if total == Some(1) && !self.has_more {
            return (false, false);
        }
        match self.position {
            TablePaginationPosition::Below => (false, true),
            TablePaginationPosition::Above => (true, false),
            TablePaginationPosition::Both => (true, true),
            TablePaginationPosition::None => (false, false),
        }
    }

    /// The controls on one side, in the row that aligns them
    /// (`useTablePagination.tsx: makeWrapper`).
    pub(crate) fn render(&self, table_id: &ElementId, above: bool, cx: &App) -> AnyElement {
        let t = cx.tokens();
        let label = self
            .label
            .clone()
            .unwrap_or_else(|| translate(cx, "@astryx.table.pagination.label", &[]));
        let label = if self.position == TablePaginationPosition::Both {
            let key = if above {
                "@astryx.table.pagination.labelAbove"
            } else {
                "@astryx.table.pagination.labelBelow"
            };
            translate(cx, key, &[("label", MessageArg::from(label))])
        } else {
            label
        };
        let id = ElementId::NamedChild(
            std::sync::Arc::new(table_id.clone()),
            if above {
                "pagination-above"
            } else {
                "pagination-below"
            }
            .into(),
        );
        let mut pagination = Pagination::new(id, self.page)
            .page_size(self.page_size)
            .page_size_options(self.page_size_options.iter().copied())
            .has_more(self.has_more)
            .variant(self.variant.into())
            .size(self.size)
            .label(label);
        let total = self
            .total_pages
            .or_else(|| self.total_items.map(|n| n.div_ceil(self.page_size)));
        if let Some(items) = self.total_items {
            pagination = pagination.total_items(items);
        }
        if let Some(total) = total {
            pagination = pagination.total_pages(total);
        }
        if let Some(handler) = self.on_change.clone() {
            pagination = pagination.on_change(move |page, window, cx| handler(page, window, cx));
        }
        if let Some(handler) = self.on_page_size_change.clone() {
            pagination =
                pagination.on_page_size_change(move |size, window, cx| handler(size, window, cx));
        }
        div()
            .flex()
            .map(|this| match self.align {
                TablePaginationAlign::Start => this.justify_start(),
                TablePaginationAlign::Center => this.justify_center(),
                TablePaginationAlign::End => this.justify_end(),
            })
            .when(above, |this| this.mb(px(t.space.s2)))
            .when(!above, |this| this.mt(px(t.space.s2)))
            .child(pagination)
            .into_any_element()
    }
}

/// The rows of `page` (counted from 1) at `page_size` rows a page, as
/// Astryx's `paginateData`: page 0 reads as 1 and a page size of 0 as 1.
#[must_use]
pub fn paginate<T>(items: &[T], page: usize, page_size: usize) -> &[T] {
    let size = page_size.max(1);
    let start = (page.max(1) - 1).saturating_mul(size).min(items.len());
    let end = start.saturating_add(size).min(items.len());
    &items[start..end]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paginate_slices_one_page() {
        let rows: Vec<usize> = (1..=25).collect();
        assert_eq!(paginate(&rows, 1, 10), (1..=10).collect::<Vec<_>>());
        assert_eq!(paginate(&rows, 3, 10), [21, 22, 23, 24, 25]);
        assert!(paginate(&rows, 4, 10).is_empty());
        assert_eq!(paginate(&rows, 0, 10), paginate(&rows, 1, 10));
        assert_eq!(paginate(&rows, 2, 0), [2]);
    }

    #[test]
    fn sides_follow_position_and_hide_a_single_page() {
        let base = TablePagination::new(1).total_items(30);
        assert_eq!(base.sides(), (false, true));
        assert_eq!(
            base.clone().position(TablePaginationPosition::Both).sides(),
            (true, true)
        );
        assert_eq!(
            base.clone()
                .position(TablePaginationPosition::Above)
                .sides(),
            (true, false)
        );
        assert_eq!(
            base.position(TablePaginationPosition::None).sides(),
            (false, false)
        );
        assert_eq!(
            TablePagination::new(1).total_items(10).sides(),
            (false, false)
        );
        assert_eq!(
            TablePagination::new(1)
                .total_items(10)
                .has_more(true)
                .sides(),
            (false, true)
        );
        // Unknown totals still draw.
        assert_eq!(TablePagination::new(1).sides(), (false, true));
    }
}
