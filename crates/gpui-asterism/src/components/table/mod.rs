//! Astryx's Table.

mod body;
mod cells;
mod columns;
mod filter;
mod load_more;
mod options;
mod pagination;
mod resize;
mod rows;
mod selection_toolbar;
mod sticky;
mod tree;

pub(super) use columns::measure_text_width;
pub use columns::{ColumnWidth, TableColumn, TableColumnOption, TableColumnSettings};
pub use filter::{TableFilter, TableFilterValue, TableFilterVariant};
pub use load_more::TableLoadTrigger;
pub use options::{
    TableColumnAlign, TableDensity, TableDividers, TableSortDirection, TableSortEntry,
    TableTextOverflow, TableTreeIndent, TableVerticalAlign,
};
pub use pagination::{
    TablePagination, TablePaginationAlign, TablePaginationPosition, TablePaginationVariant,
    paginate,
};
pub use rows::{
    TableBody, TableCell, TableFooter, TableHeader, TableHeaderCell, TableRow, TableRowStatus,
};
pub use selection_toolbar::TableSelectionToolbar;

use std::{cell::RefCell, rc::Rc};

use asterism_tokens::{Component, Tokens, TypeStyle};
use gpui::{
    AnyElement, App, ElementId, InteractiveElement as _, IntoElement, ParentElement as _,
    Refineable as _, RenderOnce, ScrollHandle, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Window, base as base_table, prelude::FluentBuilder as _, px,
};

use crate::{
    components::{
        AstryxValue as _, Checkbox, ControlSize, EmptyState, VisuallyHidden, focus::hover_group,
        scroll_chain::ContainScroll as _, snap_border_width,
    },
    container, i18n, mirror,
    mirror::div,
    theme::{ActiveTheme as _, ColorExt as _},
};

use body::{ActiveColumns, BodyRows, TablePaintCtx, UnderRows, paint_under_rows, render_row};
use cells::{HeaderSlots, render_header_cell, render_utility_cell};
use columns::{TrackWidth, measure_auto_columns, plan_column_space};
use filter::{FilterColumn, FilterHandler, inline_slot, popover_trigger};
use load_more::{LoadMoreHandler, Loading, load_more_surface};
use options::SortHandler;
use resize::{
    ColumnResizeState, ResizeColumn, ResizePlan, render_resize_handle, render_resize_overlay,
};
use rows::{CellContent, GroupHeader};
use sticky::{Sticky, StickyShadows};
use tree::{TreeState, expandable_tree_keys, flatten_tree, render_tree_toggle};

/// Fixed pixel width for the synthetic selection checkbox column (`useTableSelection.tsx`).
const SELECTION_COLUMN_WIDTH: f32 = 36.0;

/// Fixed pixel width for the synthetic expansion chevron column (`useTableRowExpansion.tsx`).
const EXPANSION_COLUMN_WIDTH: f32 = 40.0;

/// Fixed pixel width for the synthetic row-status column (`useTableRowStatus.tsx`).
const STATUS_COLUMN_WIDTH: f32 = 28.0;

enum EmptyStateMode {
    Default,
    Custom(AnyElement),
    Hidden,
}

type RowToggleHandler = Rc<dyn Fn(&(SharedString, bool), &mut Window, &mut App)>;

type SelectAllHandler = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

type GroupToggleHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

type GroupHeaderRenderer = Rc<dyn Fn(&SharedString, usize, bool) -> AnyElement>;

type TreeExpandAllHandler = Rc<dyn Fn(&[SharedString], &mut Window, &mut App)>;

type BuildRow = Box<dyn Fn(usize, &mut Window, &mut App) -> TableRow>;

type ColumnResizeHandler = Rc<dyn Fn(&[(SharedString, f32)], &mut Window, &mut App)>;

/// Astryx data table: supports both data-driven (`columns` + `rows`) and
/// children (`header` / `body` / `footer`) modes, with sorting, row selection,
/// expandable detail panels, row status indicators, density, dividers, zebra
/// striping, hover highlighting, and container bleed inside a [`Card`](super::Card).
#[derive(IntoElement)]
pub struct Table {
    id: ElementId,
    columns: Vec<TableColumn>,
    rows: Vec<TableRow>,
    virtual_rows: Option<(usize, BuildRow)>,
    has_data_rows: bool,
    status_column: bool,
    header: Option<TableHeader>,
    body: Option<TableBody>,
    footer: Option<TableFooter>,
    density: TableDensity,
    dividers: TableDividers,
    striped: bool,
    hover: bool,
    vertical_align: TableVerticalAlign,
    text_overflow: TableTextOverflow,
    empty_state: EmptyStateMode,
    row_index_start: Option<usize>,
    row_count: Option<usize>,
    accessibility_label: Option<SharedString>,
    // Sorting
    sort: Vec<TableSortEntry>,
    on_sort_change: Option<SortHandler>,
    allow_unsorted: bool,
    multi_sort: bool,
    // Selection
    selectable: bool,
    selection_highlight: bool,
    all_selected: Option<bool>,
    some_selected: Option<bool>,
    on_select_row: Option<RowToggleHandler>,
    on_select_all: Option<SelectAllHandler>,
    // Row expansion
    expandable: bool,
    on_toggle_expand: Option<RowToggleHandler>,
    // Column settings
    active_columns: Option<Vec<SharedString>>,
    animated_layout: bool,
    // Grouped rows
    collapsed_groups: Vec<SharedString>,
    group_order: Vec<SharedString>,
    on_toggle_group: Option<GroupToggleHandler>,
    group_header: Option<GroupHeaderRenderer>,
    // Tree data
    expanded_tree_rows: Vec<SharedString>,
    on_toggle_tree_row: Option<RowToggleHandler>,
    tree_indent: TableTreeIndent,
    tree_column: Option<SharedString>,
    on_expand_all_tree_rows: Option<TreeExpandAllHandler>,
    tree_row_click: bool,
    expand_row_click: bool,
    tree: Option<TreeState>,
    // Loading
    on_load_more: Option<LoadMoreHandler>,
    has_more: bool,
    loading_more: bool,
    // Column resize
    column_widths: Vec<(SharedString, f32)>,
    on_column_resize_end: Option<ColumnResizeHandler>,
    resize_min_width: Option<f32>,
    resize_max_width: Option<f32>,
    // Sticky columns
    sticky_start: Vec<SharedString>,
    sticky_end: Vec<SharedString>,
    // Pagination
    pagination: Option<TablePagination>,
    // Filtering
    filters: Vec<(SharedString, TableFilterValue)>,
    on_filter_change: Option<FilterHandler>,
    filter_variant: TableFilterVariant,
    // Style
    style: StyleRefinement,
}

impl Table {
    /// Creates an empty table with Astryx defaults (`Balanced` density,
    /// `Rows` dividers, `Middle` vertical alignment, `Wrap` text overflow).
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            columns: Vec::new(),
            rows: Vec::new(),
            virtual_rows: None,
            has_data_rows: false,
            status_column: false,
            header: None,
            body: None,
            footer: None,
            density: TableDensity::default(),
            dividers: TableDividers::default(),
            striped: false,
            hover: false,
            vertical_align: TableVerticalAlign::default(),
            text_overflow: TableTextOverflow::default(),
            empty_state: EmptyStateMode::Default,
            row_index_start: None,
            row_count: None,
            accessibility_label: None,
            sort: Vec::new(),
            on_sort_change: None,
            allow_unsorted: true,
            multi_sort: false,
            selectable: false,
            selection_highlight: true,
            all_selected: None,
            some_selected: None,
            on_select_row: None,
            on_select_all: None,
            expandable: false,
            on_toggle_expand: None,
            active_columns: None,
            animated_layout: false,
            collapsed_groups: Vec::new(),
            group_order: Vec::new(),
            on_toggle_group: None,
            group_header: None,
            expanded_tree_rows: Vec::new(),
            on_toggle_tree_row: None,
            tree_indent: TableTreeIndent::default(),
            tree_column: None,
            on_expand_all_tree_rows: None,
            tree_row_click: false,
            expand_row_click: false,
            tree: None,
            on_load_more: None,
            has_more: false,
            loading_more: false,
            column_widths: Vec::new(),
            on_column_resize_end: None,
            resize_min_width: None,
            resize_max_width: None,
            sticky_start: Vec::new(),
            sticky_end: Vec::new(),
            pagination: None,
            filters: Vec::new(),
            on_filter_change: None,
            filter_variant: TableFilterVariant::default(),
            style: StyleRefinement::default(),
        }
    }

    /// Sets the column definitions for data-driven mode.
    #[must_use]
    pub fn columns(mut self, columns: impl IntoIterator<Item = TableColumn>) -> Self {
        self.columns = columns.into_iter().collect();
        self
    }

    /// Appends one column definition.
    #[must_use]
    pub fn column(mut self, column: TableColumn) -> Self {
        self.columns.push(column);
        self
    }

    /// Sets the body rows for data-driven mode.
    #[must_use]
    pub fn rows(mut self, rows: impl IntoIterator<Item = TableRow>) -> Self {
        self.rows = rows.into_iter().collect();
        self.has_data_rows = true;
        self
    }

    /// Appends one body row in data-driven mode.
    #[must_use]
    pub fn row(mut self, row: TableRow) -> Self {
        self.rows.push(row);
        self.has_data_rows = true;
        self
    }

    /// `count` body rows for a long table, in place of [`row`](Self::row)
    /// and [`rows`](Self::rows): `row` builds the row at an index, and is
    /// asked only for the rows in view, a few past them, the one holding
    /// focus and the first (`useTableRowsVirtualization`). The table is as
    /// tall as all its rows, so place it in a container that scrolls; its
    /// header scrolls with them.
    ///
    /// Every row takes the height of the first, so cell text stays on one
    /// line, whatever [`text_overflow`](Self::text_overflow) says, and cells
    /// holding elements should all be as tall. A table that has not seen
    /// every row also needs to be told whether they are
    /// [`all_selected`](Self::all_selected) and whether it has a
    /// [`status_column`](Self::status_column).
    ///
    /// A table whose rows expand, nest or are grouped still builds every
    /// row. It counts as one when it is [`expandable`](Self::expandable),
    /// takes an [`on_toggle_group`](Self::on_toggle_group) or
    /// [`on_toggle_tree_row`](Self::on_toggle_tree_row) handler, or has a
    /// first row with a detail, a group or sub-rows.
    ///
    /// ```no_run
    /// # use gpui_asterism::*;
    /// # let handle = ScrollHandle::new();
    /// div()
    ///     .id("orders")
    ///     .size_full()
    ///     .overflow_y_scroll()
    ///     .track_scroll(&handle)
    ///     .contain_scroll(&handle)
    ///     .child(
    ///         Table::new("table")
    ///             .columns([TableColumn::new("order", "Order")])
    ///             .virtual_rows(10_000, |index, _, _| {
    ///                 TableRow::new(index.to_string()).cell(format!("Order {index}"))
    ///             }),
    ///     );
    /// ```
    #[must_use]
    pub fn virtual_rows(
        mut self,
        count: usize,
        row: impl Fn(usize, &mut Window, &mut App) -> TableRow + 'static,
    ) -> Self {
        self.virtual_rows = Some((count, Box::new(row)));
        self.has_data_rows = true;
        self
    }

    /// Keeps the leading status column when no row is known to have a
    /// [`status`](TableRow::status): one with
    /// [`virtual_rows`](Self::virtual_rows), or whose statuses come and go.
    /// Otherwise it shows when a row has one.
    #[must_use]
    pub fn status_column(mut self, status_column: bool) -> Self {
        self.status_column = status_column;
        self
    }

    /// Sets the `<thead>` section for children mode.
    #[must_use]
    pub fn header(mut self, header: TableHeader) -> Self {
        self.header = Some(header);
        self
    }

    /// Sets the `<tbody>` section for children mode.
    #[must_use]
    pub fn body(mut self, body: TableBody) -> Self {
        self.body = Some(body);
        self
    }

    /// Sets the `<tfoot>` section for children mode.
    #[must_use]
    pub fn footer(mut self, footer: TableFooter) -> Self {
        self.footer = Some(footer);
        self
    }

    #[must_use]
    pub fn density(mut self, density: TableDensity) -> Self {
        self.density = density;
        self
    }

    #[must_use]
    pub fn dividers(mut self, dividers: TableDividers) -> Self {
        self.dividers = dividers;
        self
    }

    /// Stripes every even-numbered body and footer row with `background_muted`.
    #[must_use]
    pub fn striped(mut self, striped: bool) -> Self {
        self.striped = striped;
        self
    }

    /// Highlights body and footer rows on pointer hover.
    #[must_use]
    pub fn hover(mut self, hover: bool) -> Self {
        self.hover = hover;
        self
    }

    #[must_use]
    pub fn vertical_align(mut self, align: TableVerticalAlign) -> Self {
        self.vertical_align = align;
        self
    }

    #[must_use]
    pub fn text_overflow(mut self, overflow: TableTextOverflow) -> Self {
        self.text_overflow = overflow;
        self
    }

    /// Custom element rendered when data-driven `rows` is empty.
    #[must_use]
    pub fn empty_state(mut self, content: impl IntoElement) -> Self {
        self.empty_state = EmptyStateMode::Custom(content.into_any_element());
        self
    }

    /// Hides the default compact "No data" empty state (Astryx `emptyState={false}`).
    #[must_use]
    pub fn no_empty_state(mut self) -> Self {
        self.empty_state = EmptyStateMode::Hidden;
        self
    }

    /// 1-based ARIA row index for the first rendered body row.
    #[must_use]
    pub fn row_index_start(mut self, start: usize) -> Self {
        self.row_index_start = Some(start.max(1));
        self
    }

    /// Total body row count across pages/windows for assistive technology.
    #[must_use]
    pub fn row_count(mut self, count: usize) -> Self {
        self.row_count = Some(count);
        self
    }

    /// Accessible name for the table (defaults to Astryx's `@astryx.table.label`).
    #[must_use]
    pub fn accessibility_label(mut self, label: impl Into<SharedString>) -> Self {
        self.accessibility_label = Some(label.into());
        self
    }

    /// Current controlled sort state.
    #[must_use]
    pub fn sort(mut self, entries: impl IntoIterator<Item = TableSortEntry>) -> Self {
        self.sort = entries.into_iter().collect();
        self
    }

    /// Called when the user clicks or activates a sortable column header.
    #[must_use]
    pub fn on_sort_change(
        mut self,
        handler: impl Fn(&[TableSortEntry], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_sort_change = Some(Rc::new(handler));
        self
    }

    /// Whether clicking a descending column returns to unsorted (default `true`).
    #[must_use]
    pub fn allow_unsorted(mut self, allow: bool) -> Self {
        self.allow_unsorted = allow;
        self
    }

    /// Enables Shift+click secondary sorting with priority rank badges.
    #[must_use]
    pub fn multi_sort(mut self, enabled: bool) -> Self {
        self.multi_sort = enabled;
        self
    }

    /// Enables the leading row-selection checkbox column.
    #[must_use]
    pub fn selectable(mut self, selectable: bool) -> Self {
        self.selectable = selectable;
        self
    }

    /// Paints selected rows with `accent_muted` (default `true`).
    #[must_use]
    pub fn selection_highlight(mut self, highlight: bool) -> Self {
        self.selection_highlight = highlight;
        self
    }

    /// Whether every selectable row is selected (`getIsAllSelected`), which
    /// the select-all checkbox shows. Without it the table looks at its
    /// rows, which it cannot with [`virtual_rows`](Self::virtual_rows).
    #[must_use]
    pub fn all_selected(mut self, all_selected: bool) -> Self {
        self.all_selected = Some(all_selected);
        self
    }

    /// Whether some rows are selected but not all (`getIsIndeterminate`),
    /// like [`all_selected`](Self::all_selected).
    #[must_use]
    pub fn some_selected(mut self, some_selected: bool) -> Self {
        self.some_selected = Some(some_selected);
        self
    }

    /// Called when an individual row checkbox is toggled with `&(row_key, next_selected)`.
    #[must_use]
    pub fn on_select_row(
        mut self,
        handler: impl Fn(&(SharedString, bool), &mut Window, &mut App) + 'static,
    ) -> Self {
        self.selectable = true;
        self.on_select_row = Some(Rc::new(handler));
        self
    }

    /// Called when the select-all header checkbox is toggled with `&next_all_selected`.
    #[must_use]
    pub fn on_select_all(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.selectable = true;
        self.on_select_all = Some(Rc::new(handler));
        self
    }

    /// Enables the leading row-expansion chevron column.
    #[must_use]
    pub fn expandable(mut self, expandable: bool) -> Self {
        self.expandable = expandable;
        self
    }

    /// Unfolds and folds the rows' detail panels, moving what comes after
    /// them along, instead of showing and hiding them at once. Give a
    /// collapsed row its [`detail`](TableRow::detail) too: it folds away.
    #[must_use]
    pub fn animated_layout(mut self, animated: bool) -> Self {
        self.animated_layout = animated;
        self
    }

    /// Whether a click anywhere on an expandable row toggles its detail
    /// panel, besides its chevron (`hasRowClickExpansion`). A click on a
    /// control in the row, or one that selects text, does not.
    #[must_use]
    pub fn expand_row_click(mut self, enabled: bool) -> Self {
        self.expand_row_click = enabled;
        self
    }

    /// Called with `&(row_key, next_expanded)` when a row's expand chevron
    /// is activated, or the row is clicked with
    /// [`expand_row_click`](Self::expand_row_click).
    #[must_use]
    pub fn on_toggle_expand(
        mut self,
        handler: impl Fn(&(SharedString, bool), &mut Window, &mut App) + 'static,
    ) -> Self {
        self.expandable = true;
        self.on_toggle_expand = Some(Rc::new(handler));
        self
    }
    /// The columns shown, by key, in display order
    /// (`useTableColumnSettings`); the others are hidden. A data row's
    /// cells follow their columns. See [`TableColumnSettings`].
    #[must_use]
    pub fn active_columns(
        mut self,
        keys: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        self.active_columns = Some(keys.into_iter().map(Into::into).collect());
        self
    }

    /// The groups whose rows are hidden under their heading, when rows have
    /// a [`group`](TableRow::group) (`useTableGroupedRows`).
    #[must_use]
    pub fn collapsed_groups(
        mut self,
        groups: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        self.collapsed_groups = groups.into_iter().map(Into::into).collect();
        self
    }

    /// Groups shown first, in this order; the rest follow in the order their
    /// first row comes (Astryx's `groupOrder`).
    #[must_use]
    pub fn group_order(
        mut self,
        groups: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        self.group_order = groups.into_iter().map(Into::into).collect();
        self
    }

    /// Called with a group's key when its heading is clicked or its chevron
    /// activated (Astryx's `onToggleGroup`).
    #[must_use]
    pub fn on_toggle_group(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_toggle_group = Some(Rc::new(handler));
        self
    }

    /// What a group's heading shows beside its chevron, from the group's
    /// key, its row count and whether it is collapsed (Astryx's
    /// `renderGroupHeader`). The key and the count in parentheses without it.
    #[must_use]
    pub fn group_header<E: IntoElement>(
        mut self,
        render: impl Fn(&SharedString, usize, bool) -> E + 'static,
    ) -> Self {
        self.group_header = Some(Rc::new(move |key, count, collapsed| {
            render(key, count, collapsed).into_any_element()
        }));
        self
    }

    /// The tree rows shown open, by key, when rows have
    /// [`sub_rows`](TableRow::sub_rows) (`useTableTreeState`'s
    /// `expandedIds`).
    #[must_use]
    pub fn expanded_tree_rows(
        mut self,
        keys: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        self.expanded_tree_rows = keys.into_iter().map(Into::into).collect();
        self
    }

    /// Called with `&(row_key, next_expanded)` when a tree row's expander
    /// is activated, or the row is clicked with
    /// [`tree_row_click`](Self::tree_row_click).
    #[must_use]
    pub fn on_toggle_tree_row(
        mut self,
        handler: impl Fn(&(SharedString, bool), &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_toggle_tree_row = Some(Rc::new(handler));
        self
    }

    /// The indent each tree level steps by (`Md` by default).
    #[must_use]
    pub fn tree_indent(mut self, indent: TableTreeIndent) -> Self {
        self.tree_indent = indent;
        self
    }

    /// The column that carries the tree's indent and expanders, by key
    /// (`treeColumnKey`); the first column when unset or hidden.
    #[must_use]
    pub fn tree_column(mut self, key: impl Into<SharedString>) -> Self {
        self.tree_column = Some(key.into());
        self
    }

    /// Called with the next open tree rows from the tree column header's
    /// expand-all toggle: every expandable row, or none while all are open
    /// (`hasExpandAllControl`). Setting it shows the toggle.
    #[must_use]
    pub fn on_expand_all_tree_rows(
        mut self,
        handler: impl Fn(&[SharedString], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_expand_all_tree_rows = Some(Rc::new(handler));
        self
    }

    /// Whether a click anywhere on an expandable tree row toggles it, besides
    /// its expander (`hasRowClickExpansion`).
    #[must_use]
    pub fn tree_row_click(mut self, enabled: bool) -> Self {
        self.tree_row_click = enabled;
        self
    }

    /// Asks for the next batch of rows while [`has_more`](Self::has_more) is
    /// set (`useTableInfiniteScroll`): when the end of the rows comes into
    /// view, and from the "Load more" button under them. The caller appends
    /// the batch to its rows. The end in view asks once for a number of
    /// rows, so a batch that fails waits for the button. A table loads only
    /// flat rows: not with tree rows, grouped rows, row expansion or children
    /// mode.
    #[must_use]
    pub fn on_load_more(
        mut self,
        handler: impl Fn(&TableLoadTrigger, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_load_more = Some(Rc::new(handler));
        self
    }

    /// Whether another batch can be loaded (`hasMore`).
    #[must_use]
    pub fn has_more(mut self, has_more: bool) -> Self {
        self.has_more = has_more;
        self
    }

    /// Whether a batch is loading (`isLoading`): the button shows a spinner
    /// and does not activate, and an empty table hides its default "No data".
    #[must_use]
    pub fn loading_more(mut self, loading: bool) -> Self {
        self.loading_more = loading;
        self
    }

    /// Pixel widths by column key that override the columns' own widths
    /// (`useTableColumnResize`'s `columnWidths`).
    #[must_use]
    pub fn column_widths(
        mut self,
        widths: impl IntoIterator<Item = (impl Into<SharedString>, f32)>,
    ) -> Self {
        self.column_widths = widths.into_iter().map(|(k, w)| (k.into(), w)).collect();
        self
    }

    /// Called when a column resize ends, on release or on each key, with
    /// the width of every resizable column but the last, which fills the
    /// rest of the table, less the non-resizable columns' width; merge them
    /// into [`column_widths`](Self::column_widths).
    /// Setting it puts a resize handle on each resizable column's trailing
    /// edge, but the last proportional one's (`onColumnResizeEnd`).
    #[must_use]
    pub fn on_column_resize_end(
        mut self,
        handler: impl Fn(&[(SharedString, f32)], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_column_resize_end = Some(Rc::new(handler));
        self
    }

    /// The narrowest a resize takes any column (`minWidth`), instead of each
    /// column's own minimum.
    #[must_use]
    pub fn resize_min_width(mut self, width: f32) -> Self {
        self.resize_min_width = Some(width);
        self
    }

    /// The widest a resize takes any column (`maxWidth`); unbounded by default.
    #[must_use]
    pub fn resize_max_width(mut self, width: f32) -> Self {
        self.resize_max_width = Some(width);
        self
    }

    /// Pins the run of columns from the first through the last of these
    /// keys, and the selection, expansion and status columns before them,
    /// to the start edge while the table scrolls sideways
    /// (`useTableStickyColumns`' `startKeys`).
    #[must_use]
    pub fn sticky_start_columns(
        mut self,
        keys: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        self.sticky_start = keys.into_iter().map(Into::into).collect();
        self
    }

    /// Pins the run of columns from the first of these keys through the
    /// last column to the end edge while the table scrolls sideways
    /// (`useTableStickyColumns`' `endKeys`). A column in both runs pins to
    /// the start.
    #[must_use]
    pub fn sticky_end_columns(
        mut self,
        keys: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        self.sticky_end = keys.into_iter().map(Into::into).collect();
        self
    }

    /// Pagination controls around the table (`useTablePagination`). Give
    /// the table only the current page's rows.
    #[must_use]
    pub fn pagination(mut self, pagination: TablePagination) -> Self {
        self.pagination = Some(pagination);
        self
    }

    /// Each filtered column's current value by column key (`filters`); a
    /// column missing here is unfiltered. Filter the rows you pass to
    /// match: the table only shows the controls.
    #[must_use]
    pub fn filters<K: Into<SharedString>>(
        mut self,
        filters: impl IntoIterator<Item = (K, TableFilterValue)>,
    ) -> Self {
        self.filters = filters
            .into_iter()
            .map(|(key, value)| (key.into(), value))
            .collect();
        self
    }

    /// Called with a column's key and its next filter value, `None` once
    /// cleared (`onFilterChange`), by reference so `cx.listener` fits.
    #[must_use]
    pub fn on_filter_change(
        mut self,
        handler: impl Fn(&(SharedString, Option<TableFilterValue>), &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_filter_change = Some(Rc::new(handler));
        self
    }

    /// Where filtered columns show their controls (`variant`): behind a
    /// funnel in a popover (the default), or inline under the labels.
    #[must_use]
    pub fn filter_variant(mut self, variant: TableFilterVariant) -> Self {
        self.filter_variant = variant;
        self
    }
}

impl Table {
    /// How many leading and trailing tracks pin, `utility_tracks` being
    /// the selection, expansion and status tracks before the columns
    /// (`useTableStickyColumns.tsx: countPinnedRuns`): the start run reaches
    /// from the first track through the last start key, the end run from
    /// the first end key through the last track, and a track in both pins
    /// to the start.
    fn pinned_runs(&self, utility_tracks: usize) -> (usize, usize) {
        let total = utility_tracks + self.columns.len();
        let start = self
            .columns
            .iter()
            .rposition(|c| self.sticky_start.contains(&c.key))
            .map_or(0, |i| utility_tracks + i + 1);
        let end = self
            .columns
            .iter()
            .position(|c| self.sticky_end.contains(&c.key))
            .map_or(0, |i| total - (utility_tracks + i).max(start));
        (start, end)
    }
}

impl Styled for Table {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Reads theme rules for table targets so theme overrides apply and the
/// theme-read audit records every table target.
fn read_table_theme_targets(t: &Tokens, density: TableDensity, striped: bool) {
    let _ = t.component(Component::Table, &[]);
    let _ = t.component(Component::TableScrollWrapper, &[]);
    let _ = t.component(Component::TableHeader, &[]);
    let _ = t.component(Component::TableBody, &[]);
    let _ = t.component(Component::TableFooter, &[]);
    let density_name = density.astryx_name();
    let _ = t.component(Component::TableCell, &[("density", density_name)]);
    let _ = t.component(Component::TableHeaderCell, &[("density", density_name)]);
    if striped {
        let _ = t.component(Component::TableRow, &[("striped", "striped")]);
    } else {
        let _ = t.component(Component::TableRow, &[]);
    }
}

/// The compact default empty state (`<EmptyState title="No data" isCompact />`).
fn render_default_empty_state(cx: &App) -> AnyElement {
    EmptyState::new(i18n::translate(cx, "@astryx.table.noData", &[]))
        .compact(true)
        .w_full()
        .into_any_element()
}

impl Table {
    /// Applies the tree, the column settings and the grouping to a
    /// data-driven table's columns and rows. Returns the column settings, for
    /// rows built later.
    fn arrange(&mut self) -> Option<ActiveColumns> {
        if self
            .rows
            .iter()
            .any(|r| r.has_sub_rows.is_some() || !r.sub_rows.is_empty())
        {
            let mut expandable = Vec::new();
            expandable_tree_keys(&self.rows, &mut expandable);
            let rows = std::mem::take(&mut self.rows);
            if expandable.is_empty() {
                // Flat data renders as it would without the tree.
                self.rows = rows;
            } else {
                flatten_tree(rows, 0, &self.expanded_tree_rows, &mut self.rows);
                let all_expanded = expandable
                    .iter()
                    .all(|key| self.expanded_tree_rows.contains(key));
                self.tree = Some(TreeState {
                    expandable,
                    all_expanded,
                });
            }
        }
        let active = self.active_columns.take().map(|active| {
            let active = ActiveColumns {
                count: self.columns.len(),
                picks: active
                    .iter()
                    .filter_map(|key| self.columns.iter().position(|c| &c.key == key))
                    .collect(),
            };
            active.pick(&mut self.columns);
            for row in &mut self.rows {
                active.arrange(row);
            }
            active
        });
        if self.rows.iter().any(|r| r.group.is_some()) {
            let mut groups: Vec<(SharedString, Vec<TableRow>)> = Vec::new();
            for row in std::mem::take(&mut self.rows) {
                let key = row.group.clone().unwrap_or_default();
                match groups.iter_mut().find(|(k, _)| *k == key) {
                    Some((_, rows)) => rows.push(row),
                    None => groups.push((key, vec![row])),
                }
            }
            let mut ordered = Vec::with_capacity(groups.len());
            for key in &self.group_order {
                if let Some(i) = groups.iter().position(|(k, _)| k == key) {
                    ordered.push(groups.remove(i));
                }
            }
            ordered.extend(groups);
            for (key, rows) in ordered {
                let collapsed = self.collapsed_groups.contains(&key);
                let mut header = TableRow::new(format!("__group_{key}"))
                    .selectable(false)
                    .expandable(false);
                header.group_header = Some(GroupHeader {
                    key,
                    count: rows.len(),
                    collapsed,
                });
                self.rows.push(header);
                if !collapsed {
                    self.rows.extend(rows);
                }
            }
        }
        active
    }
}

impl RenderOnce for Table {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        read_table_theme_targets(&t, self.density, self.striped);
        let children_mode = self.columns.is_empty()
            && (self.header.is_some() || self.body.is_some() || self.footer.is_some());
        let mut virtual_rows = None;
        if let Some((count, build)) = self.virtual_rows.take().filter(|_| !children_mode) {
            let same_height = count > 0
                && !self.expandable
                && self.on_toggle_group.is_none()
                && self.on_toggle_tree_row.is_none()
                && build(0, window, cx).is_flat();
            if same_height {
                self.rows.clear();
                self.text_overflow = TableTextOverflow::Truncate;
                virtual_rows = Some((count, build));
            } else {
                self.rows = (0..count).map(|i| build(i, window, cx)).collect();
            }
        }
        // Astryx admits loading only for flat rows (`rowModel: 'flat'`).
        let flat = !children_mode && !self.expandable && self.rows.iter().all(TableRow::is_flat);
        let load_more = self.on_load_more.take().filter(|_| flat && self.has_more);
        // The default "No data" would be wrong while the first rows load.
        let loading_rows = load_more.is_some() && self.loading_more;
        let (loading, focused_region) = Loading::track(&self.id, load_more.is_some(), window, cx);
        // Inline filters need room: a filtered column without a width takes
        // `proportional(1)` and its readability floor (`transformColumns`).
        if self.filter_variant != TableFilterVariant::Popover {
            for col in &mut self.columns {
                if col.filter.is_some() && col.width.is_none() {
                    col.width = Some(ColumnWidth::proportional(1.0));
                }
            }
        }
        let active_columns =
            if self.header.is_none() && self.body.is_none() && self.footer.is_none() {
                self.arrange()
            } else {
                None
            };
        let row_count = virtual_rows
            .as_ref()
            .map_or(self.rows.len(), |(count, _)| *count);

        let (pagination_above, pagination_below) = self
            .pagination
            .as_ref()
            .map_or((false, false), TablePagination::sides);
        // Controls beside the scroll area take its place as the container's
        // first or last child, so it neither bleeds nor rounds on that edge.
        let container_ctx = container::current(cx).map(|mut c| {
            if pagination_above {
                c.first = false;
                c.corners[0] = 0.0;
                c.corners[1] = 0.0;
            }
            if pagination_below {
                c.last = false;
                c.corners[2] = 0.0;
                c.corners[3] = 0.0;
            }
            c
        });
        let pad_block = self.density.padding_block(&t);
        let pad_inline = self.density.padding_inline(&t);
        // Inside a bordered Card (`overflow: clip`), CSS clips a bleeding table
        // at the Card's inner padding box (inside its border, with radius
        // reduced by `border_width`). Keeping the bleed inside the Card border
        // prevents row fills from painting over the border while preserving the
        // exact outer text inset (`border_width + edge_inline == container.padding`).
        let [inner_tl, inner_tr, inner_br, inner_bl] = container_ctx.map_or([0.0; 4], |c| {
            c.corners.map(|r| (r - c.border_width).max(0.0))
        });
        let clip_top = container_ctx.map_or(0.0, |c| if c.first { c.border_width } else { 0.0 });
        let clip_bottom = container_ctx.map_or(0.0, |c| if c.last { c.border_width } else { 0.0 });
        let clip_left = container_ctx.map_or(0.0, |c| c.border_width);
        let (edge_inline_start, edge_inline_end) = match container_ctx {
            Some(c) => (
                (c.padding[3].max(t.space.s2) - c.border_width).max(0.0),
                (c.padding[1].max(t.space.s2) - c.border_width).max(0.0),
            ),
            None => (pad_inline, pad_inline),
        };
        let border_width = snap_border_width(t.size.border_width, window.scale_factor());

        let header_type = TypeStyle {
            size: t.text.label.size,
            weight: t.font.weight.semibold,
            leading: t.text.label.leading,
        };
        let body_type = t.text.body;

        let has_selection_col = !children_mode && self.selectable;
        let has_expansion_col =
            !children_mode && (self.expandable || self.rows.iter().any(|r| r.detail.is_some()));
        let has_status_col =
            !children_mode && (self.status_column || self.rows.iter().any(|r| r.status.is_some()));
        let utility_tracks = usize::from(has_selection_col)
            + usize::from(has_expansion_col)
            + usize::from(has_status_col);

        // Column resize (`useTableColumnResize`). The last resizable column,
        // when proportional, flexes: it has no handle and keeps its width.
        let resizable: Vec<usize> = if children_mode {
            Vec::new()
        } else {
            (0..self.columns.len())
                .filter(|&i| self.columns[i].resizable)
                .collect()
        };
        let last_proportional = resizable.last().copied().filter(|&i| {
            matches!(
                self.columns[i].effective_width(),
                ColumnWidth::Proportional { .. }
            )
        });
        let resize_plan = self
            .on_column_resize_end
            .clone()
            .filter(|_| !resizable.is_empty())
            .map(|on_end| {
                let state = window.use_keyed_state(
                    (self.id.clone(), SharedString::from("column-resize")),
                    cx,
                    |_, _| ColumnResizeState::default(),
                );
                let layout = state.read(cx).layout.clone();
                let columns = resizable
                    .iter()
                    .map(|&i| {
                        let column = &self.columns[i];
                        let width = column.effective_width();
                        let own_min = match width {
                            ColumnWidth::Proportional { min_width, .. } => min_width,
                            ColumnWidth::Pixel(w) => w,
                        };
                        ResizeColumn {
                            key: column.key.clone(),
                            min: self.resize_min_width.unwrap_or(own_min),
                            proportional: matches!(width, ColumnWidth::Proportional { .. }),
                        }
                    })
                    .collect();
                Rc::new(ResizePlan {
                    table_id: self.id.clone(),
                    columns,
                    max: self.resize_max_width.unwrap_or(f32::INFINITY),
                    requested: self.column_widths.clone(),
                    layout,
                    state,
                    on_end,
                })
            });
        let resize_header_hover = resize_plan.as_ref().map(|plan| {
            let state = plan.state.clone();
            move |hovered: &bool, _: &mut Window, cx: &mut App| {
                state.update(cx, |s, cx| {
                    if s.header_hovered != *hovered {
                        s.header_hovered = *hovered;
                        cx.notify();
                    }
                });
            }
        });
        // While a drag is in flight every resizable column takes the width
        // it reached; otherwise a resizable column takes the width asked for.
        let live: Vec<(SharedString, f32)> = resize_plan
            .as_ref()
            .and_then(|plan| {
                let drag = plan.state.read(cx).drag.as_ref()?;
                Some(
                    drag.gesture
                        .snapshots
                        .iter()
                        .map(|s| s.key.clone())
                        .zip(drag.widths.iter().copied())
                        .collect(),
                )
            })
            .unwrap_or_default();
        let set_widths: Vec<Option<f32>> = if children_mode {
            Vec::new()
        } else {
            self.columns
                .iter()
                .enumerate()
                .map(|(i, column)| {
                    let find = |widths: &[(SharedString, f32)]| {
                        widths
                            .iter()
                            .find(|(key, _)| key == &column.key)
                            .map(|&(_, w)| w)
                    };
                    find(&live).or_else(|| {
                        (column.resizable && last_proportional != Some(i))
                            .then(|| find(&self.column_widths))
                            .flatten()
                    })
                })
                .collect()
        };

        // Compute track widths & table minimum width.
        let (tracks, col_aligns, table_min_width) = if children_mode {
            let mut section_slices: Vec<&[TableRow]> = Vec::new();
            if let Some(h) = &self.header {
                section_slices.push(&h.rows);
            }
            if let Some(b) = &self.body {
                section_slices.push(&b.rows);
            }
            if let Some(f) = &self.footer {
                section_slices.push(&f.rows);
            }
            let (tracks, auto_min) = measure_auto_columns(
                &section_slices,
                pad_inline,
                edge_inline_start,
                edge_inline_end,
                border_width,
                self.dividers.has_columns(),
                &header_type,
                &body_type,
                window,
                cx,
            );
            let aligns = vec![TableColumnAlign::Start; tracks.len()];
            (tracks, aligns, auto_min)
        } else {
            let mut widths: Vec<ColumnWidth> = Vec::new();
            let mut aligns: Vec<TableColumnAlign> = Vec::new();
            if has_selection_col {
                widths.push(ColumnWidth::pixel(
                    (SELECTION_COLUMN_WIDTH - clip_left).max(0.0),
                ));
                aligns.push(TableColumnAlign::Center);
            }
            if has_expansion_col {
                let trim = if widths.is_empty() { clip_left } else { 0.0 };
                widths.push(ColumnWidth::pixel((EXPANSION_COLUMN_WIDTH - trim).max(0.0)));
                aligns.push(TableColumnAlign::Center);
            }
            if has_status_col {
                let trim = if widths.is_empty() { clip_left } else { 0.0 };
                widths.push(ColumnWidth::pixel(
                    (STATUS_COLUMN_WIDTH.max(pad_inline * 2.0) - trim).max(0.0),
                ));
                aligns.push(TableColumnAlign::Center);
            }
            for col in &self.columns {
                widths.push(col.effective_width());
                aligns.push(col.align);
            }
            let plan = plan_column_space(&widths);
            let any_set = set_widths.iter().any(Option::is_some);
            let total_proportion: f32 = widths
                .iter()
                .map(|w| match w {
                    ColumnWidth::Proportional { value, .. } => value.max(0.0),
                    ColumnWidth::Pixel(_) => 0.0,
                })
                .sum();
            let tracks: Vec<TrackWidth> = widths
                .into_iter()
                .enumerate()
                .map(|(i, w)| {
                    let set = i
                        .checked_sub(utility_tracks)
                        .and_then(|c| set_widths.get(c).copied().flatten());
                    match (set, w) {
                        (Some(px_val), _) => TrackWidth::Fixed(px_val.max(0.0)),
                        (None, ColumnWidth::Pixel(px_val)) if any_set => {
                            TrackWidth::Fixed(px_val.max(0.0))
                        }
                        (None, ColumnWidth::Pixel(px_val)) => TrackWidth::Pixel(px_val.max(0.0)),
                        (None, ColumnWidth::Proportional { value, .. }) if any_set => {
                            TrackWidth::Share(if total_proportion > 0.0 {
                                value.max(0.0) / total_proportion
                            } else {
                                0.0
                            })
                        }
                        (None, ColumnWidth::Proportional { value, .. }) => TrackWidth::Flex {
                            weight: value.max(0.0),
                        },
                    }
                })
                .collect();
            // Set widths that overflow the table widen it.
            let fixed: f32 = tracks
                .iter()
                .map(|t| match *t {
                    TrackWidth::Fixed(w) => w,
                    _ => 0.0,
                })
                .sum();
            (tracks, aligns, plan.table_min_width.max(fixed))
        };

        let total_cols = tracks.len();
        let scroll_handle = window
            .use_keyed_state(
                (self.id.clone(), SharedString::from("scroll")),
                cx,
                |_, _| ScrollHandle::new(),
            )
            .read(cx)
            .clone();
        let sticky = (!children_mode)
            .then(|| self.pinned_runs(utility_tracks))
            .filter(|&(start, end)| start + end > 0)
            .map(|(start, end)| {
                let shadows = window
                    .use_keyed_state(
                        (self.id.clone(), SharedString::from("sticky-shadows")),
                        cx,
                        |_, _| Rc::new(RefCell::new(StickyShadows::default())),
                    )
                    .read(cx)
                    .clone();
                Sticky::new(
                    start,
                    end,
                    scroll_handle.clone(),
                    t.color.background_card.hsla(),
                    t.color.border.hsla(),
                    t.color.shadow.hsla(),
                )
                .with_shadows(shadows)
            });
        let tree_col = self.tree.as_ref().map(|_| {
            let utility = usize::from(has_selection_col)
                + usize::from(has_expansion_col)
                + usize::from(has_status_col);
            let column = self
                .tree_column
                .as_ref()
                .and_then(|key| self.columns.iter().position(|c| &c.key == key))
                .unwrap_or(0);
            utility + column
        });
        let ctx = Rc::new(TablePaintCtx {
            table_id: self.id.clone(),
            dividers: self.dividers,
            striped: self.striped,
            hover: self.hover,
            vertical_align: self.vertical_align,
            text_overflow: self.text_overflow,
            auto_layout: children_mode,
            animated_layout: self.animated_layout,
            border_width,
            border_color: t.color.border,
            header_type,
            body_type,
            text_primary: t.color.text_primary,
            text_secondary: t.color.text_secondary,
            stripe_bg: t.color.background_muted,
            hover_bg: t.color.overlay_hover,
            selected_bg: t.color.accent_muted,
            selection_highlight: self.selection_highlight,
            pad_block,
            pad_inline,
            edge_inline_start,
            edge_inline_end,
            clip_top,
            clip_bottom,
            tracks,
            col_aligns,
            on_toggle_group: self.on_toggle_group.clone(),
            group_header: self.group_header.clone(),
            compact: self.density == TableDensity::Compact,
            tree_col,
            tree_indent_step: self.tree_indent.step(&t),
            on_toggle_tree_row: self.on_toggle_tree_row.clone(),
            tree_row_click: self.tree_row_click,
            expand_row_click: self.expand_row_click,
            sticky,
            under_rows: UnderRows::default(),
        });

        let a11y_label = self
            .accessibility_label
            .unwrap_or_else(|| i18n::translate(cx, "@astryx.table.label", &[]));

        let mut table_sections: Vec<AnyElement> = Vec::new();
        let mut has_resize_overlay = false;
        let mut total_aria_rows = 0_usize;

        if children_mode {
            let mut next_aria_row = self.row_index_start.unwrap_or(1);
            let mut prev_had_border = false;
            let has_body_rows = self.body.as_ref().is_some_and(|b| !b.rows.is_empty());
            let has_footer_rows = self.footer.as_ref().is_some_and(|f| !f.rows.is_empty());
            let has_header_rows = self.header.as_ref().is_some_and(|h| !h.rows.is_empty());
            if let Some(header) = self.header {
                let h_style = header.style;
                let mut rows_out = Vec::new();
                let count = header.rows.len();
                for (i, mut row) in header.rows.into_iter().enumerate() {
                    row.is_header_row = true;
                    let below = i + 1 < count || has_body_rows || has_footer_rows;
                    let row_corners = [
                        if i == 0 { inner_tl } else { 0.0 },
                        if i == 0 { inner_tr } else { 0.0 },
                        if !below { inner_br } else { 0.0 },
                        if !below { inner_bl } else { 0.0 },
                    ];
                    rows_out.extend(render_row(
                        row,
                        i,
                        next_aria_row,
                        prev_had_border,
                        i == 0,
                        !below,
                        i + 1 == count,
                        below,
                        row_corners,
                        false,
                        false,
                        false,
                        None,
                        None,
                        &ctx,
                        &t,
                        window,
                        cx,
                    ));
                    prev_had_border = true;
                    next_aria_row += 1;
                }
                let header_id: ElementId = (self.id.clone(), SharedString::from("thead")).into();
                table_sections.push(
                    base_table::TableHeader::new(header_id)
                        .flex()
                        .flex_col()
                        .w_full()
                        .children(rows_out)
                        .map(|mut this| {
                            this.style().refine(&h_style);
                            this
                        })
                        .into_any_element(),
                );
            }
            if let Some(body) = self.body {
                let b_style = body.style;
                let mut rows_out = Vec::new();
                let count = body.rows.len();
                for (i, row) in body.rows.into_iter().enumerate() {
                    let is_last = i + 1 == count;
                    let below = !is_last || has_footer_rows;
                    let row_will_have_border = row.is_header_row
                        || (ctx.dividers.has_rows()
                            && (!is_last || (row.expanded && row.detail.is_some())));
                    let is_top = !has_header_rows && i == 0;
                    let is_bottom = is_last && !has_footer_rows;
                    let row_corners = [
                        if is_top { inner_tl } else { 0.0 },
                        if is_top { inner_tr } else { 0.0 },
                        if is_bottom { inner_br } else { 0.0 },
                        if is_bottom { inner_bl } else { 0.0 },
                    ];
                    rows_out.extend(render_row(
                        row,
                        i,
                        next_aria_row,
                        prev_had_border,
                        is_top,
                        is_bottom,
                        is_last,
                        below,
                        row_corners,
                        false,
                        false,
                        false,
                        None,
                        None,
                        &ctx,
                        &t,
                        window,
                        cx,
                    ));
                    prev_had_border = row_will_have_border;
                    next_aria_row += 1;
                }
                let body_id: ElementId = (self.id.clone(), SharedString::from("tbody")).into();
                table_sections.push(
                    base_table::TableBody::new(body_id)
                        .flex()
                        .flex_col()
                        .w_full()
                        .children(rows_out)
                        .map(|mut this| {
                            this.style().refine(&b_style);
                            this
                        })
                        .into_any_element(),
                );
            }
            if let Some(footer) = self.footer {
                let f_style = footer.style;
                let mut rows_out = Vec::new();
                let count = footer.rows.len();
                for (i, row) in footer.rows.into_iter().enumerate() {
                    let is_last = i + 1 == count;
                    let row_will_have_border = row.is_header_row
                        || (ctx.dividers.has_rows()
                            && (!is_last || (row.expanded && row.detail.is_some())));
                    let is_top = !has_header_rows && !has_body_rows && i == 0;
                    let row_corners = [
                        if is_top { inner_tl } else { 0.0 },
                        if is_top { inner_tr } else { 0.0 },
                        if is_last { inner_br } else { 0.0 },
                        if is_last { inner_bl } else { 0.0 },
                    ];
                    rows_out.extend(render_row(
                        row,
                        i,
                        next_aria_row,
                        prev_had_border,
                        is_top,
                        is_last,
                        is_last,
                        !is_last,
                        row_corners,
                        false,
                        false,
                        false,
                        None,
                        None,
                        &ctx,
                        &t,
                        window,
                        cx,
                    ));
                    prev_had_border = row_will_have_border;
                    next_aria_row += 1;
                }
                let footer_id: ElementId = (self.id.clone(), SharedString::from("tfoot")).into();
                table_sections.push(
                    base_table::TableBody::new(footer_id)
                        .flex()
                        .flex_col()
                        .w_full()
                        .children(rows_out)
                        .map(|mut this| {
                            this.style().refine(&f_style);
                            this
                        })
                        .into_any_element(),
                );
            }
            total_aria_rows = next_aria_row.saturating_sub(1);
        } else {
            // Data-driven mode
            if self.rows.iter().any(|row| row.group_header.is_some()) {
                let fills = ctx.under_rows.clone();
                table_sections.push(paint_under_rows(fills).into_any_element());
            }
            let has_header = !self.columns.is_empty();
            let has_empty_row = row_count == 0
                && self.has_data_rows
                && match self.empty_state {
                    EmptyStateMode::Hidden => false,
                    EmptyStateMode::Default => !loading_rows,
                    EmptyStateMode::Custom(_) => true,
                };
            let header_has_below = row_count > 0 || has_empty_row;
            let mut resize_tracks: Vec<(usize, SharedString, bool)> = Vec::new();
            if has_header {
                let header_row_id: ElementId =
                    (self.id.clone(), SharedString::from("header-row")).into();
                let mut header_cells: Vec<AnyElement> = Vec::with_capacity(total_cols);
                let mut col_cursor = 0;

                if has_selection_col {
                    // Rows whose checkbox is disabled keep their state
                    // whatever the header's does.
                    let selectable_rows: Vec<&TableRow> = self
                        .rows
                        .iter()
                        .filter(|r| r.selectable && !r.selection_disabled)
                        .collect();
                    let selected_count = selectable_rows.iter().filter(|r| r.selected).count();
                    let all_selected = self.all_selected.unwrap_or(
                        !selectable_rows.is_empty() && selected_count == selectable_rows.len(),
                    );
                    let indeterminate =
                        !all_selected && self.some_selected.unwrap_or(selected_count > 0);
                    let cb_id: ElementId =
                        (self.id.clone(), SharedString::from("select-all")).into();
                    let label = i18n::translate(cx, "@astryx.table.selection.selectAllRows", &[]);
                    let mut cb = Checkbox::new(cb_id, label)
                        .size(ControlSize::Sm)
                        .label_hidden(true)
                        .checked(all_selected)
                        .indeterminate(indeterminate);
                    if let Some(handler) = self.on_select_all.clone() {
                        cb = cb.on_change(move |_, window, cx| handler(&!all_selected, window, cx));
                    }
                    let cell_id: ElementId =
                        (header_row_id.clone(), SharedString::from("sel-h")).into();
                    let sel_shift = if col_cursor == 0 && ctx.edge_inline_start > ctx.pad_inline {
                        (ctx.edge_inline_start - ctx.pad_inline) * 0.5
                    } else {
                        0.0
                    };
                    header_cells.push(render_utility_cell(
                        cell_id,
                        col_cursor,
                        total_cols,
                        true,
                        true,
                        true,
                        !header_has_below,
                        sel_shift,
                        Some(cb.into_any_element()),
                        &ctx,
                    ));
                    col_cursor += 1;
                }

                if has_expansion_col {
                    let cell_id: ElementId =
                        (header_row_id.clone(), SharedString::from("exp-h")).into();
                    let name = i18n::translate(cx, "@astryx.tableRowExpansion.columnHeader", &[]);
                    header_cells.push(render_utility_cell(
                        cell_id,
                        col_cursor,
                        total_cols,
                        true,
                        true,
                        true,
                        !header_has_below,
                        0.0,
                        Some(VisuallyHidden::new(name).into_any_element()),
                        &ctx,
                    ));
                    col_cursor += 1;
                }

                if has_status_col {
                    let cell_id: ElementId =
                        (header_row_id.clone(), SharedString::from("status-h")).into();
                    let name = i18n::translate(cx, "@astryx.table.rowStatus.columnHeader", &[]);
                    header_cells.push(render_utility_cell(
                        cell_id,
                        col_cursor,
                        total_cols,
                        true,
                        true,
                        true,
                        !header_has_below,
                        0.0,
                        Some(VisuallyHidden::new(name).into_any_element()),
                        &ctx,
                    ));
                    col_cursor += 1;
                }

                let is_multi_active = self.multi_sort && self.sort.len() > 1;
                let filtering = self.columns.iter().any(|c| c.filter.is_some());
                let filter_variant = self.filter_variant;
                for (i, col) in self.columns.into_iter().enumerate() {
                    let resize_handle = resize_plan
                        .as_ref()
                        .filter(|_| col.resizable && last_proportional != Some(i))
                        .map(|plan| {
                            let label = col.header_text.clone().unwrap_or_else(|| col.key.clone());
                            render_resize_handle(plan, col.key.clone(), label, window, cx)
                        });
                    if col.resizable {
                        resize_tracks.push((col_cursor, col.key.clone(), resize_handle.is_some()));
                    }
                    let sort_info = col.resolved_sort_key().map(|sort_key| {
                        let active = self
                            .sort
                            .iter()
                            .enumerate()
                            .find(|(_, e)| e.sort_key == sort_key)
                            .map(|(idx, e)| (e.direction, is_multi_active.then_some(idx + 1)));
                        (sort_key, active)
                    });
                    let cell_id: ElementId =
                        (header_row_id.clone(), SharedString::from(format!("h-{i}"))).into();
                    let mut slots = HeaderSlots {
                        name: col.header_text.clone().or_else(|| Some(col.key.clone())),
                        ..HeaderSlots::default()
                    };
                    if filtering {
                        let filter_column = col.filter.as_ref().map(|filter| FilterColumn {
                            id: cell_id.clone(),
                            key: col.key.clone(),
                            header: col.header_text.clone().unwrap_or_else(|| col.key.clone()),
                            filter,
                            value: self
                                .filters
                                .iter()
                                .find(|(key, _)| *key == col.key)
                                .map(|(_, value)| value.clone()),
                            on_change: self.on_filter_change.clone(),
                        });
                        match filter_variant {
                            TableFilterVariant::Popover => {
                                if let Some(column) = filter_column {
                                    let group = hover_group("table-th", &cell_id);
                                    slots.after = Some(popover_trigger(
                                        column,
                                        group.clone(),
                                        &t,
                                        window,
                                        cx,
                                    ));
                                    slots.group = Some(group);
                                }
                            }
                            TableFilterVariant::Inline | TableFilterVariant::InlineCompact => {
                                slots.below = Some(inline_slot(
                                    filter_column,
                                    filter_variant == TableFilterVariant::InlineCompact,
                                    &t,
                                    cx,
                                ));
                            }
                        }
                    }
                    let content = if let Some(el) = col.header_element {
                        CellContent::Element(el)
                    } else {
                        CellContent::Text(col.header_text.unwrap_or(col.key))
                    };
                    let lead = match (&self.tree, &self.on_expand_all_tree_rows) {
                        (Some(tree), Some(handler)) if ctx.tree_col == Some(col_cursor) => {
                            let all = tree.all_expanded;
                            let next = if all {
                                Vec::new()
                            } else {
                                tree.expandable.clone()
                            };
                            let handler = handler.clone();
                            let label = if all {
                                i18n::translate(cx, "@astryx.tableTree.collapseAllRows", &[])
                            } else {
                                i18n::translate(cx, "@astryx.tableTree.expandAllRows", &[])
                            };
                            Some(render_tree_toggle(
                                (cell_id.clone(), SharedString::from("expand-all")).into(),
                                all,
                                label,
                                move |window, cx| handler(&next, window, cx),
                                ctx.compact,
                                &t,
                                window,
                                cx,
                            ))
                        }
                        _ => None,
                    };
                    header_cells.push(render_header_cell(
                        cell_id,
                        col_cursor,
                        1,
                        total_cols,
                        content,
                        col.align,
                        lead,
                        sort_info,
                        self.on_sort_change.as_ref(),
                        &self.sort,
                        self.allow_unsorted,
                        self.multi_sort,
                        false,
                        header_has_below,
                        None,
                        resize_handle,
                        slots,
                        &ctx,
                        &t,
                        window,
                        cx,
                    ));
                    col_cursor += 1;
                }

                let header_id: ElementId = (self.id.clone(), SharedString::from("thead")).into();
                table_sections.push(
                    base_table::TableHeader::new(header_id)
                        .flex()
                        .flex_col()
                        .w_full()
                        .child(
                            mirror::TableRow::new(header_row_id, 1)
                                .when_some(resize_header_hover, |this, on_hover| {
                                    this.on_hover(on_hover)
                                })
                                .flex()
                                .flex_row()
                                .w_full()
                                .map(|this| {
                                    if ctx.sticky.is_none() {
                                        return this.children(header_cells);
                                    }
                                    let corners = [inner_tl, inner_tr, 0.0, 0.0];
                                    this.child(ctx.row_cells(
                                        header_cells,
                                        None,
                                        None,
                                        true,
                                        corners,
                                    ))
                                }),
                        )
                        .into_any_element(),
                );
            }

            let body_id: ElementId = (self.id.clone(), SharedString::from("tbody")).into();
            if row_count > 0 {
                let body_rows = BodyRows {
                    count: row_count,
                    has_header,
                    first_aria: self
                        .row_index_start
                        .unwrap_or(if has_header { 2 } else { 1 }),
                    corners: [inner_tl, inner_tr, inner_br, inner_bl],
                    has_selection_col,
                    has_expansion_col,
                    has_status_col,
                    on_select_row: self.on_select_row,
                    on_toggle_expand: self.on_toggle_expand,
                    ctx: ctx.clone(),
                };
                let rows_out = if let Some((_, build)) = virtual_rows {
                    let rows_id = (self.id.clone(), SharedString::from("virtual-rows")).into();
                    let rows = body_rows.into_virtual(rows_id, build, active_columns, cx);
                    vec![rows.into_any_element()]
                } else {
                    let mut rows_out = Vec::with_capacity(row_count);
                    let mut prev_had_border = has_header;
                    for (i, row) in self.rows.into_iter().enumerate() {
                        let row_will_have_border = row.is_header_row
                            || row.group_header.is_some()
                            || (ctx.dividers.has_rows()
                                && (i + 1 < row_count || (row.expanded && row.detail.is_some())));
                        rows_out.extend(body_rows.render(i, row, prev_had_border, window, cx));
                        prev_had_border = row_will_have_border;
                    }
                    rows_out
                };
                total_aria_rows = usize::from(has_header) + row_count;
                table_sections.push(
                    base_table::TableBody::new(body_id)
                        .flex()
                        .flex_col()
                        .w_full()
                        .children(rows_out)
                        .into_any_element(),
                );
            } else if self.has_data_rows {
                let empty_el = match self.empty_state {
                    EmptyStateMode::Default if loading_rows => None,
                    EmptyStateMode::Default => Some(render_default_empty_state(cx)),
                    EmptyStateMode::Custom(el) => Some(el),
                    EmptyStateMode::Hidden => None,
                };
                if let Some(empty_el) = empty_el {
                    let empty_row_id: ElementId =
                        (self.id.clone(), SharedString::from("empty-row")).into();
                    let empty_cell_id: ElementId =
                        (self.id.clone(), SharedString::from("empty-cell")).into();
                    table_sections.push(
                        base_table::TableBody::new(body_id)
                            .flex()
                            .flex_col()
                            .w_full()
                            .child(
                                mirror::TableRow::new(empty_row_id, if has_header { 2 } else { 1 })
                                    .flex()
                                    .flex_row()
                                    .w_full()
                                    .child(
                                        // Astryx BaseTable.tsx renders emptyState inside a bare
                                        // `<td colSpan={...}>`, which carries the HTML UA 1px cell padding.
                                        mirror::TableCell::new(empty_cell_id, 1)
                                            .w_full()
                                            .p(px(1.0))
                                            .child(empty_el),
                                    ),
                            )
                            .into_any_element(),
                    );
                }
                total_aria_rows = if has_header { 1 } else { 0 };
            }
            if let Some(plan) = &resize_plan
                && !resize_tracks.is_empty()
            {
                table_sections.push(render_resize_overlay(
                    plan,
                    &ctx,
                    &resize_tracks,
                    &scroll_handle,
                    &t,
                    window,
                    cx,
                ));
                has_resize_overlay = true;
            }
        }

        let table_el_id: ElementId = (self.id.clone(), SharedString::from("table")).into();
        let aria_row_count = self.row_count.unwrap_or(total_aria_rows);
        let style = self.style;
        let table = base_table::Table::new(table_el_id)
            .accessibility_label(a11y_label)
            .when(aria_row_count > 0, |this| this.row_count(aria_row_count))
            .when(total_cols > 0, |this| this.column_count(total_cols))
            .when(has_resize_overlay, |this| this.relative())
            .flex()
            .flex_col()
            .w_full()
            .when(table_min_width > 0.0, |this| {
                this.min_w(px(table_min_width))
            })
            .text_color(t.color.text_primary.hsla())
            .children(table_sections)
            .map(|mut this| {
                this.style().refine(&style);
                this
            });

        // Outer scroll wrapper with Card/container bleed (`Table.tsx: scrollWrapperStyles`).
        let [bleed_top, bleed_right, bleed_bottom, bleed_left] = container_ctx
            .map_or([0.0; 4], |c| {
                c.padding.map(|p| (p - c.border_width).max(0.0))
            });
        let (is_first, is_last) = container_ctx.map_or((false, false), |c| (c.first, c.last));
        let bleed_top = if is_first { bleed_top } else { 0.0 };
        let bleed_bottom = if is_last { bleed_bottom } else { 0.0 };

        // Omit w_full() on the negative-margin scroll wrapper so Taffy's
        // flex-col stretch widens it across both inline bleed margins (matching
        // CSS `width: calc(100% + bleed_left + bleed_right)`).
        let load_more_id = self.id.clone();
        let table_id = self.id.clone();
        let scroll_wrapper = div()
            .id(self.id)
            .overflow_x_scroll()
            .track_scroll(&scroll_handle)
            .contain_scroll(&scroll_handle)
            .when(bleed_left > 0.0, |this| this.ml(px(-bleed_left)))
            .when(bleed_right > 0.0, |this| this.mr(px(-bleed_right)))
            .when(bleed_top > 0.0, |this| this.mt(px(-bleed_top)))
            .when(bleed_bottom > 0.0, |this| this.mb(px(-bleed_bottom)))
            .when(inner_tl > 0.0, |this| this.rounded_tl(px(inner_tl)))
            .when(inner_tr > 0.0, |this| this.rounded_tr(px(inner_tr)))
            .when(inner_br > 0.0, |this| this.rounded_br(px(inner_br)))
            .when(inner_bl > 0.0, |this| this.rounded_bl(px(inner_bl)))
            .child(table)
            .when_some(load_more, |this, handler| {
                this.flex().flex_col().child(load_more_surface(
                    (load_more_id, SharedString::from("load-more")).into(),
                    &loading,
                    row_count,
                    table_min_width,
                    &scroll_handle,
                    self.loading_more,
                    handler,
                    cx,
                ))
            })
            .when_some(focused_region, |this, region| this.track_focus(&region))
            .show_scrollbar(&scroll_handle);

        let pagination = self.pagination.take();
        let pagination_side =
            |above: bool| pagination.as_ref().map(|p| p.render(&table_id, above, cx));
        div()
            .w_full()
            .flex()
            .flex_col()
            .when(pagination_above, |this| {
                this.children(pagination_side(true))
            })
            .child(scroll_wrapper)
            .when(pagination_below, |this| {
                this.children(pagination_side(false))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_runs_reach_from_the_edges_through_their_keys() {
        let table = |start: &[&str], end: &[&str]| {
            Table::new("t")
                .columns(["a", "b", "c", "d", "e"].map(|k| TableColumn::new(k, k)))
                .sticky_start_columns(start.iter().copied())
                .sticky_end_columns(end.iter().copied())
        };
        assert_eq!(table(&[], &[]).pinned_runs(0), (0, 0));
        // The start run reaches through its last key, gaps included.
        assert_eq!(table(&["a", "c"], &[]).pinned_runs(0), (3, 0));
        // It takes the selection column before it along.
        assert_eq!(table(&["b"], &[]).pinned_runs(1), (3, 0));
        // The end run reaches from its first key through the last column.
        assert_eq!(table(&[], &["d"]).pinned_runs(1), (0, 2));
        assert_eq!(table(&[], &["c", "e"]).pinned_runs(0), (0, 3));
        // A column in both runs pins to the start.
        assert_eq!(table(&["c"], &["b"]).pinned_runs(0), (3, 2));
    }

    #[test]
    fn grouped_rows_get_headings_in_order_and_collapse() {
        let row = |key: &str, group: &str| TableRow::new(key.to_owned()).group(group.to_owned());
        let mut table = Table::new("t")
            .column(TableColumn::new("a", "A"))
            .rows([row("1", "x"), row("2", "y"), row("3", "x"), row("4", "z")])
            .group_order(["z", "missing"])
            .collapsed_groups(["y"]);
        table.arrange();
        let shown: Vec<String> = table
            .rows
            .iter()
            .map(|r| match &r.group_header {
                Some(h) => format!("[{} {} {}]", h.key, h.count, h.collapsed),
                None => r.key.to_string(),
            })
            .collect();
        assert_eq!(
            shown,
            ["[z 1 false]", "4", "[x 2 false]", "1", "3", "[y 1 true]"]
        );
    }
}
