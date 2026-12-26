//! A table's rows and cells, as an app gives them.

use gpui::{AnyElement, IntoElement, SharedString, StyleRefinement, Styled};

use crate::components::text::plain_string;

use super::options::TableColumnAlign;

/// Optional status indicator displayed in a leading gutter column (`useTableRowStatus`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TableRowStatus {
    Success,
    Warning,
    Error,
    Info,
    Accent,
    Neutral,
}

/// Cell content: either plain text (which participates in smart truncation and
/// auto-column measurement) or an arbitrary GPUI element.
pub(super) enum CellContent {
    Text(SharedString),
    Element(AnyElement),
}

/// A data cell inside a [`TableRow`].
pub struct TableCell {
    pub(super) content: CellContent,
    pub(super) col_span: usize,
    pub(super) align: Option<TableColumnAlign>,
    pub(super) is_header: bool,
    pub(super) style: StyleRefinement,
}

impl TableCell {
    /// A cell holding any element. Plain strings are automatically kept as text
    /// so [`TableTextOverflow::Truncate`](super::TableTextOverflow::Truncate)
    /// can clip them cleanly.
    pub fn new(content: impl IntoElement + 'static) -> Self {
        let content = match plain_string(&content) {
            Some(text) => CellContent::Text(text),
            None => CellContent::Element(content.into_any_element()),
        };
        Self {
            content,
            col_span: 1,
            align: None,
            is_header: false,
            style: StyleRefinement::default(),
        }
    }

    /// A cell holding plain text.
    pub fn text(text: impl Into<SharedString>) -> Self {
        Self {
            content: CellContent::Text(text.into()),
            col_span: 1,
            align: None,
            is_header: false,
            style: StyleRefinement::default(),
        }
    }

    /// Number of columns this cell spans (minimum 1).
    #[must_use]
    pub fn col_span(mut self, span: usize) -> Self {
        self.col_span = span.max(1);
        self
    }

    /// Overrides the column's horizontal alignment for this cell.
    #[must_use]
    pub fn align(mut self, align: TableColumnAlign) -> Self {
        self.align = Some(align);
        self
    }
}

impl Styled for TableCell {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl From<&str> for TableCell {
    fn from(text: &str) -> Self {
        Self::text(text.to_owned())
    }
}

impl From<String> for TableCell {
    fn from(text: String) -> Self {
        Self::text(text)
    }
}

impl From<SharedString> for TableCell {
    fn from(text: SharedString) -> Self {
        Self::text(text)
    }
}

/// A header cell inside a [`TableHeader`] row (children mode).
pub struct TableHeaderCell {
    content: CellContent,
    col_span: usize,
    align: Option<TableColumnAlign>,
    style: StyleRefinement,
}

impl TableHeaderCell {
    /// A header cell holding any element or text.
    pub fn new(content: impl IntoElement + 'static) -> Self {
        let content = match plain_string(&content) {
            Some(text) => CellContent::Text(text),
            None => CellContent::Element(content.into_any_element()),
        };
        Self {
            content,
            col_span: 1,
            align: None,
            style: StyleRefinement::default(),
        }
    }

    /// A header cell holding plain text.
    pub fn text(text: impl Into<SharedString>) -> Self {
        Self {
            content: CellContent::Text(text.into()),
            col_span: 1,
            align: None,
            style: StyleRefinement::default(),
        }
    }

    /// Number of columns this header cell spans (minimum 1).
    #[must_use]
    pub fn col_span(mut self, span: usize) -> Self {
        self.col_span = span.max(1);
        self
    }

    #[must_use]
    pub fn align(mut self, align: TableColumnAlign) -> Self {
        self.align = Some(align);
        self
    }
}

impl Styled for TableHeaderCell {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl From<TableHeaderCell> for TableCell {
    fn from(cell: TableHeaderCell) -> Self {
        Self {
            content: cell.content,
            col_span: cell.col_span,
            align: cell.align,
            is_header: true,
            style: cell.style,
        }
    }
}

/// One row of a [`Table`](super::Table), used in both data-driven and children modes.
pub struct TableRow {
    pub(super) key: SharedString,
    pub(super) cells: Vec<TableCell>,
    pub(super) is_header_row: bool,
    pub(super) selected: bool,
    pub(super) selectable: bool,
    pub(super) selection_disabled: bool,
    pub(super) selection_label: Option<SharedString>,
    pub(super) expanded: bool,
    pub(super) expandable: bool,
    pub(super) detail: Option<AnyElement>,
    pub(super) status: Option<TableRowStatus>,
    pub(super) status_label: Option<SharedString>,
    pub(super) group: Option<SharedString>,
    pub(super) group_header: Option<GroupHeader>,
    pub(super) sub_rows: Vec<TableRow>,
    pub(super) has_sub_rows: Option<bool>,
    pub(super) tree: Option<TreeMeta>,
    pub(super) style: StyleRefinement,
}

/// The heading row a grouped table puts above each group's rows.
pub(super) struct GroupHeader {
    pub(super) key: SharedString,
    pub(super) count: usize,
    pub(super) collapsed: bool,
}

/// Where a visible row sits in a tree table.
#[derive(Clone, Copy)]
pub(super) struct TreeMeta {
    pub(super) level: usize,
    pub(super) has_children: bool,
    pub(super) expanded: bool,
}

impl TableRow {
    /// Creates a row with a stable identity key.
    pub fn new(key: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            cells: Vec::new(),
            is_header_row: false,
            selected: false,
            selectable: true,
            selection_disabled: false,
            selection_label: None,
            expanded: false,
            expandable: true,
            detail: None,
            status: None,
            status_label: None,
            group: None,
            group_header: None,
            sub_rows: Vec::new(),
            has_sub_rows: None,
            tree: None,
            style: StyleRefinement::default(),
        }
    }

    /// Appends one cell (`TableCell`, `TableHeaderCell`, `&str`, `String`, `SharedString`).
    #[must_use]
    pub fn cell(mut self, cell: impl Into<TableCell>) -> Self {
        self.cells.push(cell.into());
        self
    }

    /// Appends multiple cells.
    #[must_use]
    pub fn cells(mut self, cells: impl IntoIterator<Item = impl Into<TableCell>>) -> Self {
        self.cells.extend(cells.into_iter().map(Into::into));
        self
    }

    /// Marks this row as a header row (skips striping and hover highlight).
    #[must_use]
    pub fn header_row(mut self, is_header_row: bool) -> Self {
        self.is_header_row = is_header_row;
        self
    }

    /// Whether this row is selected (when the table has selection enabled).
    #[must_use]
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Whether this row shows a selection checkbox (defaults to `true`).
    #[must_use]
    pub fn selectable(mut self, selectable: bool) -> Self {
        self.selectable = selectable;
        self
    }

    /// Disables this row's selection checkbox.
    #[must_use]
    pub fn selection_disabled(mut self, disabled: bool) -> Self {
        self.selection_disabled = disabled;
        self
    }

    /// Human-readable row identity for checkbox and expand button accessibility labels.
    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.selection_label = Some(label.into());
        self
    }

    /// Whether this row's detail panel is expanded.
    #[must_use]
    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = expanded;
        self
    }

    /// Whether this row can be expanded (defaults to `true`).
    #[must_use]
    pub fn expandable(mut self, expandable: bool) -> Self {
        self.expandable = expandable;
        self
    }

    /// Detail panel rendered below this row when [`expanded`](Self::expanded) is `true`.
    #[must_use]
    pub fn detail(mut self, detail: impl IntoElement) -> Self {
        self.detail = Some(detail.into_any_element());
        self
    }

    /// Optional status indicator displayed in a leading status gutter.
    #[must_use]
    pub fn status(mut self, status: TableRowStatus) -> Self {
        self.status = Some(status);
        self
    }

    /// What the [`status`](Self::status) means, such as "Needs review": shown
    /// in a tooltip on its icon, and read out by screen readers, which are
    /// told of no status without it.
    #[must_use]
    pub fn status_label(mut self, label: impl Into<SharedString>) -> Self {
        self.status_label = Some(label.into());
        self
    }

    /// The section this row belongs to: rows with the same group show under
    /// one collapsible heading (`useTableGroupedRows`'s `groupBy`). See
    /// [`Table::collapsed_groups`](super::Table::collapsed_groups).
    #[must_use]
    pub fn group(mut self, group: impl Into<SharedString>) -> Self {
        self.group = Some(group.into());
        self
    }

    /// This row's child rows, which a tree table shows indented under it
    /// while it is expanded (`useTableTreeState`'s `childrenKey`). See
    /// [`Table::expanded_tree_rows`](super::Table::expanded_tree_rows).
    #[must_use]
    pub fn sub_rows(mut self, rows: impl IntoIterator<Item = TableRow>) -> Self {
        self.sub_rows.extend(rows);
        self
    }

    /// Whether this row shows a tree expander, instead of whether it has
    /// [`sub_rows`](Self::sub_rows): a row whose children load later
    /// (`isItemExpandable`).
    #[must_use]
    pub fn has_sub_rows(mut self, has_sub_rows: bool) -> Self {
        self.has_sub_rows = Some(has_sub_rows);
        self
    }

    /// Whether the row neither unfolds, nests nor belongs to a group.
    pub(super) fn is_flat(&self) -> bool {
        self.group.is_none()
            && self.detail.is_none()
            && self.has_sub_rows.is_none()
            && self.sub_rows.is_empty()
    }

    pub(super) fn is_tree_expandable(&self) -> bool {
        self.has_sub_rows.unwrap_or(!self.sub_rows.is_empty())
    }
}

impl Styled for TableRow {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Header section (`<thead>`) for children-mode tables.
#[derive(Default)]
pub struct TableHeader {
    pub(super) rows: Vec<TableRow>,
    pub(super) style: StyleRefinement,
}

impl TableHeader {
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn row(mut self, mut row: TableRow) -> Self {
        row.is_header_row = true;
        self.rows.push(row);
        self
    }

    #[must_use]
    pub fn rows(mut self, rows: impl IntoIterator<Item = TableRow>) -> Self {
        for mut row in rows {
            row.is_header_row = true;
            self.rows.push(row);
        }
        self
    }
}

impl Styled for TableHeader {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Body section (`<tbody>`) for children-mode tables.
#[derive(Default)]
pub struct TableBody {
    pub(super) rows: Vec<TableRow>,
    pub(super) style: StyleRefinement,
}

impl TableBody {
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn row(mut self, row: TableRow) -> Self {
        self.rows.push(row);
        self
    }

    #[must_use]
    pub fn rows(mut self, rows: impl IntoIterator<Item = TableRow>) -> Self {
        self.rows.extend(rows);
        self
    }
}

impl Styled for TableBody {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Footer section (`<tfoot>`) for children-mode tables.
#[derive(Default)]
pub struct TableFooter {
    pub(super) rows: Vec<TableRow>,
    pub(super) style: StyleRefinement,
}

impl TableFooter {
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn row(mut self, row: TableRow) -> Self {
        self.rows.push(row);
        self
    }

    #[must_use]
    pub fn rows(mut self, rows: impl IntoIterator<Item = TableRow>) -> Self {
        self.rows.extend(rows);
        self
    }
}

impl Styled for TableFooter {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}
