//! Astryx's Table.

mod body;
mod cells;
mod columns;
mod filter;
mod load_more;
mod options;
mod pagination;
mod render;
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

use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, IntoElement, SharedString, StyleRefinement, Styled, Window,
};

use body::ActiveColumns;
use filter::FilterHandler;
use load_more::LoadMoreHandler;
use options::SortHandler;
use rows::GroupHeader;
use tree::{TreeState, expandable_tree_keys, flatten_tree};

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
