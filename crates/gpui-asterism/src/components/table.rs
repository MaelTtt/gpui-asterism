use std::{cell::RefCell, collections::HashMap, rc::Rc, time::Duration};

use asterism_tokens::{Color, Component, Tokens, TypeStyle};
use gpui::{
    AccessibleAction, AnyElement, App, Bounds, ClickEvent, ContentMask, Context, Corners,
    CursorStyle, DispatchPhase, ElementId, Entity, FocusHandle, HighlightStyle, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Orientation, PaintQuad, ParentElement as _, Pixels,
    Refineable as _, RenderOnce, Role, ScrollHandle, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, StyledText, Task, Window,
    accesskit::{ActionData, SortDirection},
    base as base_table,
    base::TestSupportExt as _,
    base::motion::{self, Transition},
    canvas, fill, point,
    prelude::FluentBuilder as _,
    px, relative,
};

use crate::mirror::{self, div, is_rtl};

use super::{
    AstryxValue as _, Button, ButtonVariant, Checkbox, ControlSize, ElementSize, EmptyState,
    PopoverPlacement, Tooltip, VisuallyHidden, astryx_values,
    chrome_line::ChromeLine,
    focus::{ControlFocus, hover_group, is_focus_visible},
    icon::{Glyph, current_color_icon, disclosure_chevron, icon, turned},
    nested_press::NestedPress,
    scroll_chain::ContainScroll as _,
    snap_border_width,
    table_filter::{
        FilterColumn, FilterHandler, TableFilter, TableFilterValue, TableFilterVariant,
        inline_slot, popover_trigger,
    },
    table_load_more::{LoadMoreHandler, Loading, TableLoadTrigger, load_more_surface},
    table_pagination::TablePagination,
    table_sticky::{RowCells, Sticky, StickyShadows},
    text::{plain_string, plain_text},
    truncate::{line_width, truncated_line},
    unfold::{Unfold, layout_transition},
    virtual_rows::VirtualRows,
    wrapped_text::{exact_text, wrapped_content, wrapped_text},
};
use crate::{
    AsterismStyled as _,
    aria::{Aria as _, read_as},
    container, i18n,
    theme::{ActiveTheme as _, ColorExt as _},
};

/// How long after a table last scrolled sideways its resize hints stay
/// hidden (`useTableColumnResize.tsx`: `SCROLL_SETTLE_MS`).
const SCROLL_SETTLE: Duration = Duration::from_millis(120);

/// Default minimum width (px) for explicit proportional columns (`Table/columnUtils.ts`).
const DEFAULT_MIN_COLUMN_WIDTH: f32 = 120.0;

/// Compact readability floor (px) for flexible columns with no width (`Table/columnUtils.ts`).
const DEFAULT_FLEXIBLE_COLUMN_MIN_WIDTH: f32 = 60.0;

/// Fixed pixel width for the synthetic selection checkbox column (`useTableSelection.tsx`).
const SELECTION_COLUMN_WIDTH: f32 = 36.0;

/// Fixed pixel width for the synthetic expansion chevron column (`useTableRowExpansion.tsx`).
const EXPANSION_COLUMN_WIDTH: f32 = 40.0;

/// Fixed pixel width for the synthetic row-status column (`useTableRowStatus.tsx`).
const STATUS_COLUMN_WIDTH: f32 = 28.0;

/// `Icon` `xsm` box size (`0.75rem`, `Icon/IconSize.stylex.ts`).
const ICON_XSM_SIZE: f32 = 12.0;

/// Multi-sort rank badge size (`useTableSortable.tsx`).
const SORT_RANK_FONT_SIZE: f32 = 10.0;

/// Unsorted sort-indicator resting opacity (`useTableSortable.tsx`).
const SORT_UNSORTED_OPACITY: f32 = 0.35;

/// Flex shrink of the strut holding a header cell's end room: high enough
/// that it gives up all its width before the label row shrinks by any
/// visible amount.
const HEADER_END_ROOM_SHRINK: f32 = 1.0e6;

/// A group heading's chevron: an `sm` Icon, turning in 150ms
/// (`useTableGroupedRows.tsx`).
const GROUP_CHEVRON_SIZE: f32 = 16.0;
const GROUP_CHEVRON_TURN: std::time::Duration = std::time::Duration::from_millis(150);

/// Row-status dot diameter (`useTableRowStatus.tsx`).
const STATUS_DOT_SIZE: f32 = 8.0;

/// A tree row's expander button and a leaf's spacer, turning its chevron in
/// 150ms (`useTableTreeData.tsx`).
const TREE_EXPANDER_SIZE: f32 = 24.0;
const TREE_CHEVRON_TURN: std::time::Duration = std::time::Duration::from_millis(150);

/// Row density controlling cell padding.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TableDensity {
    Compact,
    #[default]
    Balanced,
    Spacious,
}

astryx_values!(TableDensity {
    Compact => "compact",
    Balanced => "balanced",
    Spacious => "spacious",
});

impl TableDensity {
    const fn padding_block(self, t: &Tokens) -> f32 {
        match self {
            Self::Compact => t.space.s1,
            Self::Balanced => t.space.s2,
            Self::Spacious => t.space.s3,
        }
    }

    const fn padding_inline(self, t: &Tokens) -> f32 {
        match self {
            Self::Compact => t.space.s2,
            Self::Balanced => t.space.s3,
            Self::Spacious => t.space.s4,
        }
    }
}

/// Divider style rendered between cells.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TableDividers {
    #[default]
    Rows,
    Columns,
    Grid,
    None,
}

astryx_values!(TableDividers {
    Rows => "rows",
    Columns => "columns",
    Grid => "grid",
    None => "none",
});

impl TableDividers {
    const fn has_rows(self) -> bool {
        matches!(self, Self::Rows | Self::Grid)
    }

    const fn has_columns(self) -> bool {
        matches!(self, Self::Columns | Self::Grid)
    }
}

/// The indent a tree table steps each level by (`useTableTreeData`'s
/// `indent`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TableTreeIndent {
    Sm,
    #[default]
    Md,
    Lg,
}

astryx_values!(TableTreeIndent {
    Sm => "sm",
    Md => "md",
    Lg => "lg",
});

impl TableTreeIndent {
    const fn step(self, t: &Tokens) -> f32 {
        match self {
            Self::Sm => t.space.s3,
            Self::Md => t.space.s4,
            Self::Lg => t.space.s6,
        }
    }
}

/// Vertical alignment for body row cells.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TableVerticalAlign {
    #[default]
    Middle,
    Top,
    Bottom,
}

astryx_values!(TableVerticalAlign {
    Middle => "middle",
    Top => "top",
    Bottom => "bottom",
});

/// How cell text behaves when it exceeds the column width.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TableTextOverflow {
    #[default]
    Wrap,
    Truncate,
}

astryx_values!(TableTextOverflow {
    Wrap => "wrap",
    Truncate => "truncate",
});

/// Horizontal alignment for a column's header and body cells.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TableColumnAlign {
    #[default]
    Start,
    Center,
    End,
}

astryx_values!(TableColumnAlign {
    Start => "start",
    Center => "center",
    End => "end",
});

/// Sort direction for a column.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TableSortDirection {
    Ascending,
    Descending,
}

astryx_values!(TableSortDirection {
    Ascending => "ascending",
    Descending => "descending",
});

/// One active column sort entry.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TableSortEntry {
    pub sort_key: SharedString,
    pub direction: TableSortDirection,
}

impl TableSortEntry {
    pub fn new(sort_key: impl Into<SharedString>, direction: TableSortDirection) -> Self {
        Self {
            sort_key: sort_key.into(),
            direction,
        }
    }

    pub fn ascending(sort_key: impl Into<SharedString>) -> Self {
        Self::new(sort_key, TableSortDirection::Ascending)
    }

    pub fn descending(sort_key: impl Into<SharedString>) -> Self {
        Self::new(sort_key, TableSortDirection::Descending)
    }
}

/// One column a column picker lists (`ColumnSettingsOption` in
/// `useTableColumnSettings.tsx`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableColumnOption {
    /// The [`TableColumn`]'s key.
    pub key: SharedString,
    /// What the picker calls the column.
    pub label: SharedString,
    /// A column that cannot be hidden, such as a name or an id.
    pub always_visible: bool,
    /// The heading the picker lists the column under.
    pub group: Option<SharedString>,
}

impl TableColumnOption {
    pub fn new(key: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            always_visible: false,
            group: None,
        }
    }

    /// Astryx's `isAlwaysVisible`.
    #[must_use]
    pub fn always_visible(mut self, always_visible: bool) -> Self {
        self.always_visible = always_visible;
        self
    }

    /// Astryx's `group`.
    #[must_use]
    pub fn group(mut self, group: impl Into<SharedString>) -> Self {
        self.group = Some(group.into());
        self
    }
}

/// Which of a [`Table`]'s columns show, and in what order:
/// `useTableColumnSettingsState`. The app keeps the active keys; each
/// operation returns the next keys to store, and
/// [`Table::active_columns`] shows them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TableColumnSettings {
    options: Vec<TableColumnOption>,
    active: Vec<SharedString>,
    default_keys: Option<Vec<SharedString>>,
}

impl TableColumnSettings {
    /// Every column a picker offers, and the keys shown now, in order.
    pub fn new(
        options: impl IntoIterator<Item = TableColumnOption>,
        active: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        Self {
            options: options.into_iter().collect(),
            active: active.into_iter().map(Into::into).collect(),
            default_keys: None,
        }
    }

    /// The keys [`reset`](Self::reset) returns (Astryx's
    /// `defaultColumnKeys`); every column without it.
    #[must_use]
    pub fn default_keys(mut self, keys: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.default_keys = Some(keys.into_iter().map(Into::into).collect());
        self
    }

    pub fn options(&self) -> &[TableColumnOption] {
        &self.options
    }

    /// The keys shown, in display order.
    pub fn active_keys(&self) -> &[SharedString] {
        &self.active
    }

    pub fn is_active(&self, key: &str) -> bool {
        self.active.iter().any(|k| k == key)
    }

    /// False for an [`always_visible`](TableColumnOption::always_visible) column.
    pub fn is_toggleable(&self, key: &str) -> bool {
        !self
            .options
            .iter()
            .any(|o| o.key == key && o.always_visible)
    }

    /// Hides a shown column, or shows a hidden one after the others. An
    /// always-visible column stays as it is.
    pub fn toggled(&self, key: &str) -> Vec<SharedString> {
        if !self.is_toggleable(key) {
            return self.active.clone();
        }
        if self.is_active(key) {
            self.active.iter().filter(|k| *k != key).cloned().collect()
        } else {
            let mut next = self.active.clone();
            next.push(SharedString::from(key.to_owned()));
            next
        }
    }

    /// Every column, in the options' order.
    pub fn all(&self) -> Vec<SharedString> {
        self.options.iter().map(|o| o.key.clone()).collect()
    }

    /// The default keys, or every column.
    pub fn reset(&self) -> Vec<SharedString> {
        self.default_keys.clone().unwrap_or_else(|| self.all())
    }

    /// `keys`, from a picker, with every always-visible column kept.
    pub fn with_keys(
        &self,
        keys: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Vec<SharedString> {
        let mut next: Vec<SharedString> = Vec::new();
        for key in keys.into_iter().map(Into::into) {
            if !next.contains(&key) {
                next.push(key);
            }
        }
        for option in self.options.iter().filter(|o| o.always_visible) {
            if !next.contains(&option.key) {
                next.push(option.key.clone());
            }
        }
        next
    }
}

/// Column width: either proportional (fr-like with a minimum floor) or fixed pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ColumnWidth {
    /// Shares remaining space proportionally, keeping at least `min_width` pixels.
    Proportional { value: f32, min_width: f32 },
    /// Fixed pixel width.
    Pixel(f32),
}

impl ColumnWidth {
    /// Proportional column width with Astryx's default 120px readability floor.
    #[must_use]
    pub const fn proportional(value: f32) -> Self {
        Self::Proportional {
            value,
            min_width: DEFAULT_MIN_COLUMN_WIDTH,
        }
    }

    /// Proportional column width with a custom minimum width in pixels.
    #[must_use]
    pub const fn proportional_min(value: f32, min_width: f32) -> Self {
        Self::Proportional { value, min_width }
    }

    /// Fixed pixel column width.
    #[must_use]
    pub const fn pixel(value: f32) -> Self {
        Self::Pixel(value)
    }

    /// Default flexible width for columns that omit an explicit width (weight 1, 60px floor).
    const fn omitted() -> Self {
        Self::Proportional {
            value: 1.0,
            min_width: DEFAULT_FLEXIBLE_COLUMN_MIN_WIDTH,
        }
    }
}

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

/// Column definition for data-driven [`Table`] rendering.
pub struct TableColumn {
    key: SharedString,
    header_text: Option<SharedString>,
    header_element: Option<AnyElement>,
    width: Option<ColumnWidth>,
    align: TableColumnAlign,
    sortable: bool,
    sort_key: Option<SharedString>,
    resizable: bool,
    filter: Option<TableFilter>,
}

impl TableColumn {
    /// A column with a key and text header.
    pub fn new(key: impl Into<SharedString>, header: impl Into<SharedString>) -> Self {
        Self {
            key: key.into(),
            header_text: Some(header.into()),
            header_element: None,
            width: None,
            align: TableColumnAlign::Start,
            sortable: false,
            sort_key: None,
            resizable: true,
            filter: None,
        }
    }

    /// A column with a custom header element.
    pub fn with_header(key: impl Into<SharedString>, header: impl IntoElement + 'static) -> Self {
        let header_text = plain_text(&header);
        let header_element = plain_string(&header)
            .is_none()
            .then(|| header.into_any_element());
        Self {
            key: key.into(),
            header_text,
            header_element,
            width: None,
            align: TableColumnAlign::Start,
            sortable: false,
            sort_key: None,
            resizable: true,
            filter: None,
        }
    }

    #[must_use]
    pub fn width(mut self, width: ColumnWidth) -> Self {
        self.width = Some(width);
        self
    }

    #[must_use]
    pub fn align(mut self, align: TableColumnAlign) -> Self {
        self.align = align;
        self
    }

    /// Whether clicking this column's header sorts by its key.
    #[must_use]
    pub fn sortable(mut self, sortable: bool) -> Self {
        self.sortable = sortable;
        self
    }

    /// Marks this column as sortable under a custom sort key.
    #[must_use]
    pub fn sort_key(mut self, sort_key: impl Into<SharedString>) -> Self {
        self.sortable = true;
        self.sort_key = Some(sort_key.into());
        self
    }

    /// Whether the column takes part in column resizing (`resizable`): a
    /// column that does not has no handle, and a drag leaves its width.
    #[must_use]
    pub fn resizable(mut self, resizable: bool) -> Self {
        self.resizable = resizable;
        self
    }

    /// The control that filters this column (`filter`), shown as the
    /// table's [`filter_variant`](Table::filter_variant) places it.
    #[must_use]
    pub fn filter(mut self, filter: TableFilter) -> Self {
        self.filter = Some(filter);
        self
    }

    #[must_use]
    pub fn key(&self) -> &SharedString {
        &self.key
    }

    fn resolved_sort_key(&self) -> Option<SharedString> {
        self.sortable
            .then(|| self.sort_key.clone().unwrap_or_else(|| self.key.clone()))
    }

    fn effective_width(&self) -> ColumnWidth {
        self.width.unwrap_or_else(ColumnWidth::omitted)
    }
}

/// Cell content: either plain text (which participates in smart truncation and
/// auto-column measurement) or an arbitrary GPUI element.
enum CellContent {
    Text(SharedString),
    Element(AnyElement),
}

/// A data cell inside a [`TableRow`].
pub struct TableCell {
    content: CellContent,
    col_span: usize,
    align: Option<TableColumnAlign>,
    is_header: bool,
    style: StyleRefinement,
}

impl TableCell {
    /// A cell holding any element. Plain strings are automatically kept as text
    /// so [`TableTextOverflow::Truncate`] can clip them cleanly.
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

/// One row of a [`Table`], used in both data-driven and children modes.
pub struct TableRow {
    key: SharedString,
    cells: Vec<TableCell>,
    is_header_row: bool,
    selected: bool,
    selectable: bool,
    selection_disabled: bool,
    selection_label: Option<SharedString>,
    expanded: bool,
    expandable: bool,
    detail: Option<AnyElement>,
    status: Option<TableRowStatus>,
    status_label: Option<SharedString>,
    group: Option<SharedString>,
    group_header: Option<GroupHeader>,
    sub_rows: Vec<TableRow>,
    has_sub_rows: Option<bool>,
    tree: Option<TreeMeta>,
    style: StyleRefinement,
}

/// The heading row a grouped table puts above each group's rows.
struct GroupHeader {
    key: SharedString,
    count: usize,
    collapsed: bool,
}

/// Where a visible row sits in a tree table.
#[derive(Clone, Copy)]
struct TreeMeta {
    level: usize,
    has_children: bool,
    expanded: bool,
}

/// What a tree table's expand-all control reads: every expandable row and
/// whether all of them are expanded.
struct TreeState {
    expandable: Vec<SharedString>,
    all_expanded: bool,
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
    /// [`Table::collapsed_groups`].
    #[must_use]
    pub fn group(mut self, group: impl Into<SharedString>) -> Self {
        self.group = Some(group.into());
        self
    }

    /// This row's child rows, which a tree table shows indented under it
    /// while it is expanded (`useTableTreeState`'s `childrenKey`). See
    /// [`Table::expanded_tree_rows`].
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
    fn is_flat(&self) -> bool {
        self.group.is_none()
            && self.detail.is_none()
            && self.has_sub_rows.is_none()
            && self.sub_rows.is_empty()
    }

    fn is_tree_expandable(&self) -> bool {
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
    rows: Vec<TableRow>,
    style: StyleRefinement,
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
    rows: Vec<TableRow>,
    style: StyleRefinement,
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
    rows: Vec<TableRow>,
    style: StyleRefinement,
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

enum EmptyStateMode {
    Default,
    Custom(AnyElement),
    Hidden,
}

type SortHandler = Rc<dyn Fn(&[TableSortEntry], &mut Window, &mut App)>;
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

/// Space plan for data-driven columns (`Table/columnUtils.ts: planColumnSpace`).
#[derive(Clone, Copy, Debug)]
struct ColumnSpacePlan {
    table_min_width: f32,
}

fn plan_column_space(widths: &[ColumnWidth]) -> ColumnSpacePlan {
    let mut total_proportion = 0.0_f32;
    let mut pixel_total = 0.0_f32;
    let mut flexible = Vec::new();
    for &w in widths {
        match w {
            ColumnWidth::Pixel(px_val) => pixel_total += px_val.max(0.0),
            ColumnWidth::Proportional { value, min_width } => {
                let proportion = value.max(0.0);
                total_proportion += proportion;
                flexible.push((proportion, min_width.max(0.0)));
            }
        }
    }
    let mut max_proportional_space = 0.0_f32;
    if total_proportion > 0.0 {
        for (proportion, min_width) in flexible {
            if proportion > 0.0 {
                let required = (min_width * total_proportion) / proportion;
                if required > max_proportional_space {
                    max_proportional_space = required;
                }
            }
        }
    }
    ColumnSpacePlan {
        table_min_width: pixel_total + max_proportional_space,
    }
}

/// Resolved column track geometry shared by every row in the table.
#[derive(Clone, Copy, Debug)]
enum TrackWidth {
    Pixel(f32),
    Flex {
        weight: f32,
    },
    /// Once a resize sets widths, Chrome's fixed table layout gives a set
    /// width the room the columns leave, in proportion to its width...
    Fixed(f32),
    /// ...and has a percentage column (a proportional one's share of the
    /// table) give way when they overflow. Every column of a children-mode
    /// table is a share, as `table-layout: auto` widens them in proportion.
    Share(f32),
}

/// Shared styling parameters computed once per table render.
struct TablePaintCtx {
    table_id: ElementId,
    dividers: TableDividers,
    striped: bool,
    hover: bool,
    vertical_align: TableVerticalAlign,
    text_overflow: TableTextOverflow,
    auto_layout: bool,
    animated_layout: bool,
    border_width: f32,
    border_color: Color,
    header_type: TypeStyle,
    body_type: TypeStyle,
    text_primary: Color,
    text_secondary: Color,
    stripe_bg: Color,
    hover_bg: Color,
    selected_bg: Color,
    selection_highlight: bool,
    pad_block: f32,
    pad_inline: f32,
    edge_inline_start: f32,
    edge_inline_end: f32,
    clip_top: f32,
    clip_bottom: f32,
    tracks: Vec<TrackWidth>,
    col_aligns: Vec<TableColumnAlign>,
    on_toggle_group: Option<GroupToggleHandler>,
    group_header: Option<GroupHeaderRenderer>,
    compact: bool,
    /// The track that carries a tree's indent and expanders.
    tree_col: Option<usize>,
    tree_indent_step: f32,
    on_toggle_tree_row: Option<RowToggleHandler>,
    tree_row_click: bool,
    expand_row_click: bool,
    /// The pinned runs (`useTableStickyColumns`).
    sticky: Option<Sticky>,
    under_rows: UnderRows,
}

/// Fills that reach under the divider of the row above theirs: each frame
/// the rows leave them here for `paint_under_rows`, which comes first.
type UnderRows = Rc<RefCell<Vec<(ContentMask<Pixels>, PaintQuad)>>>;

fn paint_under_rows(fills: UnderRows) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |_, (), window, _| {
            for (mask, quad) in fills.take() {
                window.with_content_mask(Some(mask), |window| window.paint_quad(quad));
            }
        },
    )
    .absolute()
    .size_0()
}

impl TablePaintCtx {
    fn cell_pad_inline(
        &self,
        col_start: usize,
        col_end_exclusive: usize,
        total_cols: usize,
    ) -> (f32, f32) {
        let start = if col_start == 0 {
            self.edge_inline_start
        } else {
            self.pad_inline
        };
        let end = if col_end_exclusive >= total_cols {
            self.edge_inline_end
        } else {
            self.pad_inline
        };
        (start, end)
    }

    /// A cell's padding above and below its content. Under
    /// `border-collapse`, Chrome centers a divider on the line between two
    /// rows. Here the row above holds all of it: that row is half a divider
    /// taller than in Chrome and the one below as much shorter, and neither's
    /// padding changes.
    fn cell_pad_block(&self, trim_top: bool, trim_bottom: bool) -> [f32; 2] {
        self.trimmed_pad(self.pad_block, trim_top, trim_bottom)
    }

    /// `pad` above and below, less what the container's border takes of it at
    /// the table's edges.
    fn trimmed_pad(&self, pad: f32, trim_top: bool, trim_bottom: bool) -> [f32; 2] {
        let less = |trim: bool, clip: f32| if trim { (pad - clip).max(0.0) } else { pad };
        [
            less(trim_top, self.clip_top),
            less(trim_bottom, self.clip_bottom),
        ]
    }

    /// Puts a cell in its columns.
    ///
    /// Under `table-layout: auto`, whose columns are shares of the table,
    /// Chrome centers a divider on the line between two columns. Here the
    /// divider is the left cell's right border, so each cell sits half a
    /// divider past its columns' own edges, but for the table's.
    fn place_cell<E: Styled + IntoElement>(
        &self,
        cell: E,
        col_start: usize,
        col_span: usize,
    ) -> AnyElement {
        let total = self.tracks.len();
        if !self.auto_layout || col_start >= total {
            return self
                .apply_track(cell, col_start, col_span)
                .into_any_element();
        }
        let end = (col_start + col_span.max(1)).min(total);
        let share: f32 = self.tracks[col_start..end]
            .iter()
            .map(|track| match *track {
                TrackWidth::Share(share) => share,
                _ => 0.0,
            })
            .sum();
        let half = if self.dividers.has_columns() {
            px(self.border_width * 0.5)
        } else {
            px(0.0)
        };
        div()
            .flex()
            .flex_none()
            .flex_basis(relative(share))
            .min_w_0()
            .child(
                cell.flex_1()
                    .min_w_0()
                    .when(col_start > 0, |this| this.ml(half))
                    .when(end < total, |this| this.mr(-half)),
            )
            .into_any_element()
    }

    /// A row's cells over its fill, with the table's pinned runs.
    fn row_cells(
        &self,
        cells: Vec<AnyElement>,
        fill: Option<Hsla>,
        hover_fill: Option<Hsla>,
        has_bottom_border: bool,
        corners: [f32; 4],
    ) -> RowCells {
        let border = |shown: bool| if shown { self.border_width } else { 0.0 };
        let column_border = border(self.dividers.has_columns());
        RowCells {
            cells,
            sticky: self.sticky.clone(),
            fill,
            hover_fill,
            bottom_border: border(has_bottom_border),
            column_border,
            // See `place_cell`.
            column_border_shift: if self.auto_layout {
                column_border * 0.5
            } else {
                0.0
            },
            corners,
        }
    }

    fn apply_track<E: Styled>(&self, el: E, col_start: usize, col_span: usize) -> E {
        let total = self.tracks.len();
        // Cells past the declared columns, as in a table that has none.
        if col_start >= total {
            return el.flex_1().min_w_0();
        }
        let span = col_span.max(1);
        let end = (col_start + span).min(total);
        if col_start == 0 && end >= total {
            return el.w_full().min_w_0();
        }
        let mut px_sum = 0.0_f32;
        let mut flex_sum = 0.0_f32;
        let mut fixed_sum = 0.0_f32;
        let mut share_sum = 0.0_f32;
        let mut set = false;
        for track in &self.tracks[col_start..end] {
            match *track {
                TrackWidth::Pixel(w) => px_sum += w,
                TrackWidth::Flex { weight } => flex_sum += weight,
                TrackWidth::Fixed(w) => {
                    fixed_sum += w;
                    set = true;
                }
                TrackWidth::Share(f) => {
                    share_sum += f;
                    set = true;
                }
            }
        }
        // Under `border-collapse`, Chrome centers a column divider on the
        // line between pixel-width columns. Here the divider is the left
        // column's right border, so the first column takes half a divider
        // more and the last half a divider less.
        if self.dividers.has_columns() && total > 1 && px_sum > 0.0 && flex_sum == 0.0 && !set {
            let half = self.border_width * 0.5;
            if col_start == 0 {
                px_sum += half;
            }
            if end >= total {
                px_sum -= half;
            }
        }
        if set {
            return if share_sum == 0.0 {
                el.flex_grow(fixed_sum)
                    .flex_shrink(0.0)
                    .flex_basis(px(fixed_sum))
                    .min_w(px(fixed_sum))
            } else if fixed_sum == 0.0 {
                el.flex_grow(0.0)
                    .flex_shrink(1.0)
                    .flex_basis(relative(share_sum))
                    .min_w_0()
            } else {
                el.flex_grow(fixed_sum)
                    .flex_shrink(1.0)
                    .flex_basis(px(fixed_sum))
                    .min_w_0()
            };
        }
        if flex_sum == 0.0 {
            el.w(px(px_sum))
                .min_w(px(px_sum))
                .max_w(px(px_sum))
                .flex_none()
        } else if px_sum == 0.0 {
            el.flex_grow(flex_sum)
                .flex_shrink(1.0)
                .flex_basis(px(0.0))
                .min_w_0()
        } else {
            el.flex_grow(flex_sum)
                .flex_shrink(1.0)
                .flex_basis(px(px_sum))
                .min_w(px(px_sum))
        }
    }
}

/// Computes the next sort state on click / keyboard activation (`useTableSortable.tsx`).
fn next_sort_state(
    current: &[TableSortEntry],
    sort_key: &SharedString,
    allow_unsorted: bool,
    multi_sort: bool,
    shift: bool,
) -> Vec<TableSortEntry> {
    let next_dir = |dir: Option<TableSortDirection>| match dir {
        None => Some(TableSortDirection::Ascending),
        Some(TableSortDirection::Ascending) => Some(TableSortDirection::Descending),
        Some(TableSortDirection::Descending) => {
            if allow_unsorted {
                None
            } else {
                Some(TableSortDirection::Ascending)
            }
        }
    };

    if multi_sort && shift {
        let mut next = current.to_vec();
        if let Some(idx) = next.iter().position(|e| &e.sort_key == sort_key) {
            match next_dir(Some(next[idx].direction)) {
                Some(dir) => next[idx].direction = dir,
                None => {
                    next.remove(idx);
                }
            }
        } else {
            next.push(TableSortEntry::ascending(sort_key.clone()));
        }
        next
    } else {
        let current_dir = current
            .iter()
            .find(|e| &e.sort_key == sort_key)
            .map(|e| e.direction);
        match next_dir(current_dir) {
            Some(dir) => vec![TableSortEntry::new(sort_key.clone(), dir)],
            None => Vec::new(),
        }
    }
}

/// Shapes one line of text in the given type style to estimate its natural CSS
/// max-content width (for children-mode `table-layout: auto`).
pub(super) fn measure_text_width(
    text: &SharedString,
    style: &TypeStyle,
    window: &mut Window,
    cx: &mut App,
) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    let mut text_style = window.text_style();
    let theme = cx.theme();
    text_style.font_family = theme.body_font().family.clone();
    text_style.font_fallbacks = Some(theme.body_font().fallbacks.clone());
    text_style.font_size = px(style.size).into();
    text_style.font_weight = gpui::FontWeight(style.weight);
    let run = text_style.to_run(0);
    f32::from(line_width(text, run, px(style.size), window, cx))
}

/// Estimates natural column widths for a children-mode table (`table-layout: auto`).
fn measure_auto_columns(
    sections: &[&[TableRow]],
    ctx_pad_inline: f32,
    edge_start: f32,
    edge_end: f32,
    border_width: f32,
    has_col_dividers: bool,
    header_type: &TypeStyle,
    body_type: &TypeStyle,
    window: &mut Window,
    cx: &mut App,
) -> (Vec<TrackWidth>, f32) {
    let mut n_cols = 0_usize;
    for rows in sections {
        for row in *rows {
            let span_sum: usize = row.cells.iter().map(|c| c.col_span.max(1)).sum();
            n_cols = n_cols.max(span_sum);
        }
    }
    if n_cols == 0 {
        return (Vec::new(), 0.0);
    }
    let mut col_widths = vec![0.0_f32; n_cols];
    for rows in sections {
        for row in *rows {
            let mut col = 0;
            for cell in &row.cells {
                let span = cell.col_span.max(1);
                let end = (col + span).min(n_cols);
                let pad_l = if col == 0 { edge_start } else { ctx_pad_inline };
                let pad_r = if end >= n_cols {
                    edge_end
                } else {
                    ctx_pad_inline
                };
                let content_w = match &cell.content {
                    CellContent::Text(s) => {
                        let ts = if cell.is_header || row.is_header_row {
                            header_type
                        } else {
                            body_type
                        };
                        measure_text_width(s, ts, window, cx)
                    }
                    CellContent::Element(_) => DEFAULT_FLEXIBLE_COLUMN_MIN_WIDTH,
                };
                // Under `border-collapse`, a cell holds half of each divider
                // beside it.
                let dividers = if has_col_dividers {
                    let sides = u8::from(col > 0) + u8::from(end < n_cols);
                    border_width * 0.5 * f32::from(sides)
                } else {
                    0.0
                };
                let cell_w = (content_w + pad_l + pad_r + dividers).max(1.0);
                if span == 1 && col < n_cols {
                    col_widths[col] = col_widths[col].max(cell_w);
                } else if end > col {
                    // As Chrome's auto layout, a spanning cell's extra width
                    // goes to its columns in proportion to their own widths.
                    let current_sum: f32 = col_widths[col..end].iter().sum();
                    if cell_w > current_sum {
                        let count = (end - col) as f32;
                        for w in &mut col_widths[col..end] {
                            *w = if current_sum > 0.0 {
                                *w * cell_w / current_sum
                            } else {
                                cell_w / count
                            };
                        }
                    }
                }
                col = end;
            }
        }
    }
    for w in &mut col_widths {
        *w = w.max(1.0);
    }
    let total: f32 = col_widths.iter().sum();
    let tracks = col_widths
        .into_iter()
        .map(|w| TrackWidth::Share(w / total))
        .collect();
    (tracks, total)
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

/// Renders one cell's text or custom element, respecting horizontal alignment
/// and `TableTextOverflow`.
fn render_cell_content(
    content: CellContent,
    is_header: bool,
    align: TableColumnAlign,
    overflow: TableTextOverflow,
    auto_layout: bool,
) -> AnyElement {
    match content {
        CellContent::Text(text) => {
            if overflow == TableTextOverflow::Truncate {
                div()
                    .w_full()
                    .min_w_0()
                    .overflow_hidden()
                    .flex()
                    .map(|this| match align {
                        TableColumnAlign::Start => this.justify_start(),
                        TableColumnAlign::Center => this.justify_center(),
                        TableColumnAlign::End => this.justify_end(),
                    })
                    .child(div().min_w_0().overflow_hidden().child(if is_header {
                        truncated_line(text).own_direction()
                    } else {
                        truncated_line(text).full_text(Some(PopoverPlacement::Above))
                    }))
                    .into_any_element()
            } else {
                div()
                    .w_full()
                    .min_w_0()
                    .when(is_header && auto_layout, |this| this.whitespace_nowrap())
                    .map(|this| match align {
                        TableColumnAlign::Start => this.text_left(),
                        TableColumnAlign::Center => this.text_center(),
                        TableColumnAlign::End => this.text_right(),
                    })
                    .child(wrapped_text(text))
                    .into_any_element()
            }
        }
        CellContent::Element(el) => div()
            .w_full()
            .min_w_0()
            .flex()
            .map(|this| match align {
                TableColumnAlign::Start => this.justify_start(),
                TableColumnAlign::Center => this.justify_center(),
                TableColumnAlign::End => this.justify_end(),
            })
            .child(el)
            .into_any_element(),
    }
}

/// A resize handle's grab strip, on its column's trailing edge
/// (`useTableColumnResize.tsx`: `handleStyles`).
const RESIZE_HANDLE_WIDTH: f32 = 8.0;
/// `KEYBOARD_STEP` and `KEYBOARD_LARGE_STEP` in `useTableColumnResize.tsx`.
const RESIZE_KEY_STEP: f32 = 10.0;
const RESIZE_KEY_LARGE_STEP: f32 = 50.0;

/// One resizable column as a resize starts (`ColumnSnapshot`).
#[derive(Clone, Debug, PartialEq)]
struct ResizeSnapshot {
    key: SharedString,
    initial: f32,
    min: f32,
    max: f32,
}

/// The columns a resize moves (`DragState`).
#[derive(Clone, Debug)]
struct ResizeGesture {
    snapshots: Vec<ResizeSnapshot>,
    resize: usize,
    /// The column a proportional column hands its resize to.
    neighbor: Option<usize>,
    table_width: f32,
    /// The width of every track no drag moves, which the last column's
    /// remainder leaves out. Astryx's `computeColumnWidths` sums only the
    /// resizable snapshots, so a non-resizable column between resizable
    /// ones collapses to nothing when a drag starts; this is the port's
    /// deliberate difference from it.
    fixed: f32,
}

impl ResizeGesture {
    /// Every resizable column's width once the boundary moves by `delta`
    /// (`computeColumnWidths`): a proportional column trades width with its
    /// neighbor, any other takes it within its limits, and the last column
    /// gets what remains of the table, less the fixed tracks' width.
    fn widths(&self, delta: f32) -> Vec<f32> {
        let mut widths: Vec<f32> = self.snapshots.iter().map(|s| s.initial).collect();
        let Some(this) = self.snapshots.get(self.resize) else {
            return widths;
        };
        if let Some(n) = self.neighbor {
            let neighbor = &self.snapshots[n];
            let delta = delta
                .min(neighbor.initial - neighbor.min)
                .max(this.min - this.initial);
            widths[n] = neighbor.initial - delta;
            widths[self.resize] = this.initial + delta;
        } else {
            widths[self.resize] = (this.initial + delta).max(this.min).min(this.max);
        }
        if let Some(last) = self.snapshots.len().checked_sub(1)
            && self.table_width > 0.0
        {
            let others: f32 = widths
                .iter()
                .enumerate()
                .filter(|&(i, _)| i != last)
                .map(|(_, w)| w)
                .sum();
            widths[last] = self.snapshots[last]
                .min
                .max(self.table_width - self.fixed - others);
        }
        widths
    }

    /// What a resize reports: every column's width but the last's, which
    /// fills the rest.
    fn updates(&self, widths: &[f32]) -> Vec<(SharedString, f32)> {
        let last = self.snapshots.len().saturating_sub(1);
        self.snapshots
            .iter()
            .zip(widths)
            .take(last)
            .map(|(s, &w)| (s.key.clone(), w))
            .collect()
    }
}

/// A drag in flight.
struct ResizeDrag {
    key: SharedString,
    /// The pointer's x when it pressed.
    start: f32,
    gesture: ResizeGesture,
    /// The widths the drag last reached, which the columns take meanwhile.
    widths: Vec<f32>,
}

impl ResizeDrag {
    /// The columns' widths with the pointer at `x`.
    fn widths_at(&self, x: Pixels) -> Vec<f32> {
        self.gesture
            .widths((f32::from(x) - self.start) * inline_sign())
    }
}

/// Which way along x a column grows: its end is on the left when the table
/// lies right to left (`getRTLMultiplier`).
fn inline_sign() -> f32 {
    if is_rtl() { -1.0 } else { 1.0 }
}

/// The table's and its columns' widths as last laid out, which a resize
/// starts from. `widths` are the resizable columns' rendered widths under
/// their keys; `fixed_widths` are the rendered widths of every track no
/// drag moves (a non-resizable column or a utility column) under its
/// track index, refilled each frame.
#[derive(Default)]
struct ResizeLayout {
    table_width: f32,
    widths: HashMap<SharedString, f32>,
    fixed_widths: HashMap<usize, f32>,
}

#[derive(Default)]
struct ColumnResizeState {
    drag: Option<ResizeDrag>,
    /// Whether the pointer is on the header row, which reveals every
    /// boundary (`--resize-hint`).
    header_hovered: bool,
    /// The column whose handle strip the pointer is on.
    hovered: Option<SharedString>,
    layout: Rc<RefCell<ResizeLayout>>,
    /// How far the table was scrolled sideways when last drawn.
    scrolled: Option<Pixels>,
    /// Runs while the table scrolls and until it settles. The columns then
    /// move under a still pointer, which asks for no hint
    /// (`--resize-hint-gate`).
    scrolling: Option<Task<()>>,
}

impl ColumnResizeState {
    fn follow_scroll(&mut self, scrolled: Pixels, cx: &mut Context<'_, Self>) {
        let last = self.scrolled.replace(scrolled);
        if last.is_none_or(|last| last == scrolled) {
            return;
        }
        self.scrolling = Some(cx.spawn(async move |state, cx| {
            cx.background_executor().timer(SCROLL_SETTLE).await;
            _ = state.update(cx, |state, cx| {
                state.scrolling = None;
                cx.notify();
            });
        }));
    }
}

/// A resizable column (`resizable` not `false`).
struct ResizeColumn {
    key: SharedString,
    min: f32,
    proportional: bool,
}

/// What every handle of one table shares.
struct ResizePlan {
    table_id: ElementId,
    columns: Vec<ResizeColumn>,
    max: f32,
    requested: Vec<(SharedString, f32)>,
    layout: Rc<RefCell<ResizeLayout>>,
    state: Entity<ColumnResizeState>,
    on_end: ColumnResizeHandler,
}

impl ResizePlan {
    fn requested(&self, key: &SharedString) -> Option<f32> {
        self.requested
            .iter()
            .find(|(k, _)| k == key)
            .map(|&(_, w)| w)
    }

    fn column(&self, key: &SharedString) -> Option<&ResizeColumn> {
        self.columns.iter().find(|c| &c.key == key)
    }

    /// The width the column asked for, else the width it was laid out at.
    fn current(&self, key: &SharedString) -> Option<f32> {
        self.requested(key)
            .or_else(|| self.layout.borrow().widths.get(key).copied())
    }

    /// A resize of `key`'s boundary from the widths shown now.
    fn gesture(&self, key: &SharedString) -> Option<ResizeGesture> {
        let resize = self.columns.iter().position(|c| &c.key == key)?;
        let layout = self.layout.borrow();
        let snapshots = self
            .columns
            .iter()
            .map(|c| ResizeSnapshot {
                key: c.key.clone(),
                initial: self
                    .requested(&c.key)
                    .unwrap_or_else(|| layout.widths.get(&c.key).copied().unwrap_or(0.0).max(0.0)),
                min: c.min,
                max: self.max,
            })
            .collect();
        let neighbor = (self.columns[resize].proportional && resize + 1 < self.columns.len())
            .then_some(resize + 1);
        // The tracks a drag leaves alone keep their rendered width, which
        // the remainder then does not reach into.
        let fixed: f32 = layout.fixed_widths.values().sum();
        Some(ResizeGesture {
            snapshots,
            resize,
            neighbor,
            table_width: layout.table_width,
            fixed,
        })
    }

    fn commit(&self, gesture: &ResizeGesture, widths: &[f32], window: &mut Window, cx: &mut App) {
        let updates = gesture.updates(widths);
        if !updates.is_empty() {
            (self.on_end)(&updates, window, cx);
        }
    }

    /// Widens the column by `delta`, or narrows it, in one go.
    fn step(&self, key: &SharedString, delta: f32, window: &mut Window, cx: &mut App) {
        if let Some(gesture) = self.gesture(key) {
            self.commit(&gesture, &gesture.widths(delta), window, cx);
        }
    }

    fn focus(&self, key: &SharedString, window: &mut Window, cx: &mut App) -> FocusHandle {
        window
            .use_keyed_state(
                (
                    self.table_id.clone(),
                    SharedString::from(format!("resize-focus-{key}")),
                ),
                cx,
                |_, cx| cx.focus_handle(),
            )
            .read(cx)
            .clone()
    }
}

/// A column's resize separator, in its header cell: the keyboard's way to
/// resize it, as a WAI-ARIA window splitter. The pointer's strip and the
/// line it shows are in the table's resize overlay.
fn render_resize_handle(
    plan: &Rc<ResizePlan>,
    key: SharedString,
    label: SharedString,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let focus = plan.focus(&key, window, cx);
    let Some(column) = plan.column(&key) else {
        return div().into_any_element();
    };
    let min = column.min;
    let max = plan.max;
    // Announced as Astryx does: the rendered width, else the width asked
    // for, else the minimum; an unbounded column announces the window's
    // width as a stand-in maximum, and its width in words.
    let rendered = plan
        .layout
        .borrow()
        .widths
        .get(&key)
        .copied()
        .filter(|w| *w > 0.0)
        .map(f32::round);
    let now = rendered.or(plan.requested(&key)).unwrap_or(min);
    let unbounded = !max.is_finite();
    let announced_max = if unbounded {
        f32::from(window.viewport_size().width).max(now).max(min)
    } else {
        max.max(now)
    };
    let label = i18n::translate(
        cx,
        "@astryx.table.columnResize.resizeColumn",
        &[("label", i18n::MessageArg::Text(label))],
    );
    let value_text = unbounded.then(|| {
        i18n::translate(
            cx,
            "@astryx.table.columnResize.widthValue",
            &[("width", i18n::MessageArg::Number(f64::from(now.round())))],
        )
    });
    let keys = plan.clone();
    let step_by = |delta: f32| {
        let (plan, key) = (plan.clone(), key.clone());
        move |_: Option<&ActionData>, window: &mut Window, cx: &mut App| {
            plan.step(&key, delta, window, cx);
        }
    };
    let (more, less) = (step_by(RESIZE_KEY_STEP), step_by(-RESIZE_KEY_STEP));
    div()
        .id((
            plan.table_id.clone(),
            SharedString::from(format!("resize-{key}")),
        ))
        .test_support()
        .track_focus(&focus.tab_stop(true))
        .role(Role::Splitter)
        .aria_label(label)
        .aria_orientation(Orientation::Vertical)
        .aria_numeric_value(f64::from(now))
        .aria_min_numeric_value(f64::from(min.min(now)))
        .aria_max_numeric_value(f64::from(announced_max))
        .when_some(value_text, |this, text| this.aria_value(text))
        .absolute()
        .top_0()
        .right_0()
        .h_full()
        .w(px(RESIZE_HANDLE_WIDTH))
        .on_key_down(move |event: &KeyDownEvent, window, cx| {
            let modifiers = &event.keystroke.modifiers;
            if modifiers.control || modifiers.alt || modifiers.platform {
                return;
            }
            let step = if modifiers.shift {
                RESIZE_KEY_LARGE_STEP
            } else {
                RESIZE_KEY_STEP
            };
            let current = || keys.current(&key).unwrap_or(0.0);
            let delta = match event.keystroke.key.as_str() {
                "right" => inline_sign() * step,
                "left" => -inline_sign() * step,
                "home" => min - current(),
                "end" if max.is_finite() => max - current(),
                "end" => {
                    cx.stop_propagation();
                    return;
                }
                _ => return,
            };
            cx.stop_propagation();
            keys.step(&key, delta, window, cx);
        })
        .on_a11y_action(AccessibleAction::Increment, more)
        .on_a11y_action(AccessibleAction::Decrement, less)
        .into_any_element()
}

/// The table's resize layer, over its rows (`z-index: 1`): a column box
/// per track, with each resizable boundary's 8px strip and the line it
/// shows. The line is the header row's hint while the pointer is on the
/// header, and accent on its own strip, while its separator has keyboard
/// focus and, 2px wide, while it is dragged. `tracks` are the resizable
/// columns' tracks and keys, and whether each has a handle.
fn render_resize_overlay(
    plan: &Rc<ResizePlan>,
    ctx: &TablePaintCtx,
    tracks: &[(usize, SharedString, bool)],
    scroll: &ScrollHandle,
    t: &Tokens,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let total = ctx.tracks.len();
    // A column that becomes resizable, hides or moves must not leave its
    // old track's width behind: this frame's paint measures them again.
    plan.layout.borrow_mut().fixed_widths.clear();
    plan.state
        .update(cx, |state, cx| state.follow_scroll(scroll.offset().x, cx));
    let state = plan.state.read(cx);
    let dragged = state.drag.as_ref().map(|d| d.key.clone());
    let at_rest = state.scrolling.is_none();
    let header_hovered = state.header_hovered && at_rest;
    let hovered = state.hovered.clone().filter(|_| at_rest);
    let accent = t.color.accent.hsla();
    let hint = t.color.border.hsla();
    let mut columns = Vec::with_capacity(total);
    for track in 0..total {
        let resizable = tracks.iter().find(|(i, _, _)| *i == track);
        let mut column = ctx.apply_track(div().relative().h_full(), track, 1);
        // Every track publishes its rendered width: a resizable one under
        // its key, the next resize starts from; a track no drag moves under
        // its index, which the next gesture's remainder leaves out.
        let layout = plan.layout.clone();
        match resizable {
            Some((_, key, _)) => {
                let key = key.clone();
                column = column.child(
                    canvas(
                        move |bounds, _, _| {
                            layout
                                .borrow_mut()
                                .widths
                                .insert(key, f32::from(bounds.size.width));
                        },
                        |_, (), _, _| {},
                    )
                    .absolute()
                    .size_full(),
                );
            }
            None => {
                column = column.child(
                    canvas(
                        move |bounds, _, _| {
                            layout
                                .borrow_mut()
                                .fixed_widths
                                .insert(track, f32::from(bounds.size.width));
                        },
                        |_, (), _, _| {},
                    )
                    .absolute()
                    .size_full(),
                );
            }
        }
        if let Some((_, key, true)) = resizable {
            let key = key.clone();
            let focus = plan.focus(&key, window, cx);
            let dragging = dragged.as_ref() == Some(&key);
            // Without a drag, the pointer's strip; during one, only its own.
            let pointed = dragged.is_none() && hovered.as_ref() == Some(&key);
            let active = dragging || pointed || is_focus_visible(&focus, window);
            let strip_id: ElementId = (
                plan.table_id.clone(),
                SharedString::from(format!("resize-strip-{key}")),
            )
                .into();
            let on_hover = {
                let state = plan.state.clone();
                let key = key.clone();
                move |hovered: &bool, _: &mut Window, cx: &mut App| {
                    state.update(cx, |s, cx| {
                        if *hovered {
                            s.hovered = Some(key.clone());
                        } else if s.hovered.as_ref() == Some(&key) {
                            s.hovered = None;
                        } else {
                            return;
                        }
                        cx.notify();
                    });
                }
            };
            // With column dividers the boundary is the divider's middle.
            let inset = if ctx.dividers.has_columns() && track + 1 < total {
                ctx.border_width * 0.5
            } else {
                0.0
            };
            let press = {
                let plan = plan.clone();
                move |event: &MouseDownEvent, window: &mut Window, cx: &mut App| {
                    cx.stop_propagation();
                    window.prevent_default();
                    let Some(gesture) = plan.gesture(&key) else {
                        return;
                    };
                    let widths = gesture.widths(0.0);
                    let start = f32::from(event.position.x);
                    plan.state.update(cx, |s, cx| {
                        if s.drag.is_none() {
                            s.drag = Some(ResizeDrag {
                                key: key.clone(),
                                start,
                                gesture,
                                widths,
                            });
                            cx.notify();
                        }
                    });
                }
            };
            let line = div()
                .absolute()
                .top_0()
                .bottom_0()
                .right_0()
                .w(px(if dragging { 2.0 } else { 1.0 }))
                .map(|this| {
                    if active {
                        this.bg(accent)
                    } else {
                        this.when(header_hovered, |this| this.bg(hint))
                    }
                });
            column = column.child(
                div()
                    .id(strip_id)
                    .on_hover(on_hover)
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .right(px(inset))
                    .w(px(RESIZE_HANDLE_WIDTH))
                    .cursor(CursorStyle::ResizeLeftRight)
                    .on_mouse_down(MouseButton::Left, press)
                    .child(line),
            );
        }
        columns.push(column.into_any_element());
    }

    let layout = plan.layout.clone();
    let measure_table = canvas(
        move |bounds, _, _| layout.borrow_mut().table_width = f32::from(bounds.size.width),
        |_, (), _, _| {},
    )
    .absolute()
    .size_full();

    // While a drag is in flight the window follows the pointer, and shows
    // the resize cursor wherever it goes.
    let follow = dragged.is_some().then(|| {
        let plan = plan.clone();
        canvas(
            |_, _, _| {},
            move |_, (), window, _| {
                window.set_window_cursor_style(CursorStyle::ResizeLeftRight);
                let moved = plan.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture {
                        return;
                    }
                    if event.pressed_button != Some(MouseButton::Left) {
                        // Let go outside the window: the drag ends where it
                        // got to.
                        let ended = moved.state.update(cx, |s, cx| {
                            let drag = s.drag.take()?;
                            cx.notify();
                            Some(drag)
                        });
                        if let Some(drag) = ended {
                            moved.commit(&drag.gesture, &drag.widths, window, cx);
                        }
                        return;
                    }
                    moved.state.update(cx, |s, cx| {
                        let Some(drag) = s.drag.as_mut() else {
                            return;
                        };
                        let widths = drag.widths_at(event.position.x);
                        if widths != drag.widths {
                            drag.widths = widths;
                            cx.notify();
                        }
                    });
                });
                window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture || event.button != MouseButton::Left {
                        return;
                    }
                    let ended = plan.state.update(cx, |s, cx| {
                        let drag = s.drag.take()?;
                        cx.notify();
                        let widths = drag.widths_at(event.position.x);
                        Some((drag.gesture, widths))
                    });
                    if let Some((gesture, widths)) = ended {
                        plan.commit(&gesture, &widths, window, cx);
                    }
                });
            },
        )
        .absolute()
        .size_0()
    });

    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .flex()
        .flex_row()
        .child(measure_table)
        .children(columns)
        .children(follow)
        .into_any_element()
}
/// The compact default empty state (`<EmptyState title="No data" isCompact />`).
fn render_default_empty_state(cx: &App) -> AnyElement {
    EmptyState::new(i18n::translate(cx, "@astryx.table.noData", &[]))
        .compact(true)
        .w_full()
        .into_any_element()
}

/// Renders a row status indicator (semantic icon or colored dot).
/// Astryx `useTableRowStatus.tsx` renders icon signifiers at `size="xsm"` (12px)
/// and resolves named `blue` custom markers to `--color-icon-blue`.
fn render_row_status(status: TableRowStatus, t: &Tokens, cx: &App) -> AnyElement {
    let icons = &cx.theme().astryx().icons;
    match status {
        TableRowStatus::Success => icon(
            Glyph::Success.of(icons),
            ICON_XSM_SIZE,
            t.color.icon_success.hsla(),
        )
        .into_any_element(),
        TableRowStatus::Warning => icon(
            Glyph::Warning.of(icons),
            ICON_XSM_SIZE,
            t.color.icon_warning.hsla(),
        )
        .into_any_element(),
        TableRowStatus::Error => icon(
            Glyph::Error.of(icons),
            ICON_XSM_SIZE,
            t.color.icon_error.hsla(),
        )
        .into_any_element(),
        TableRowStatus::Info => icon(
            Glyph::Info.of(icons),
            ICON_XSM_SIZE,
            t.color.icon_blue.hsla(),
        )
        .into_any_element(),
        TableRowStatus::Accent => div()
            .size(px(STATUS_DOT_SIZE))
            .rounded_full()
            .bg(t.color.icon_accent.hsla())
            .into_any_element(),
        TableRowStatus::Neutral => div()
            .size(px(STATUS_DOT_SIZE))
            .rounded_full()
            .bg(t.color.icon_gray.hsla())
            .into_any_element(),
    }
}

/// What a plugin adds to a header cell besides its label (`BaseTable`'s
/// header slots): `after` the label on its row, `below` under it. `group`
/// names the cell's hover group, for controls the cell's hover reveals.
/// `name` is the column's, for the sort button of a header drawn by the app.
#[derive(Default)]
struct HeaderSlots {
    after: Option<AnyElement>,
    below: Option<AnyElement>,
    group: Option<SharedString>,
    name: Option<SharedString>,
}

/// Places a header label row so it may take the cell's end padding as well
/// as its content width, CSS's `max-width: calc(100% + end-room)`: the box
/// reaches into the padding, and a trailing strut the padding's width keeps
/// that room free until the row needs it. The strut gives up its width
/// before the row shrinks, and keeps the column's alignment measured from
/// the content box.
fn header_end_room(row: impl IntoElement, end_room: f32, align: TableColumnAlign) -> AnyElement {
    div()
        .mr(px(-end_room))
        .min_w_0()
        .flex()
        .map(|this| match align {
            TableColumnAlign::Start => this.justify_start(),
            TableColumnAlign::Center => this.justify_center(),
            TableColumnAlign::End => this.justify_end(),
        })
        .child(row)
        .child(
            div()
                .flex_basis(px(end_room))
                .flex_shrink(HEADER_END_ROOM_SHRINK),
        )
        .into_any_element()
}

/// Renders a header cell (`<th>`) with optional sort control.
fn render_header_cell(
    id: ElementId,
    col_idx: usize,
    col_span: usize,
    total_cols: usize,
    content: CellContent,
    align: TableColumnAlign,
    lead: Option<AnyElement>,
    sort_info: Option<(SharedString, Option<(TableSortDirection, Option<usize>)>)>,
    on_sort_change: Option<&SortHandler>,
    current_sort: &[TableSortEntry],
    allow_unsorted: bool,
    multi_sort: bool,
    above_has_border: bool,
    below_has_row: bool,
    extra_style: Option<&StyleRefinement>,
    resize_handle: Option<AnyElement>,
    slots: HeaderSlots,
    ctx: &TablePaintCtx,
    t: &Tokens,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let HeaderSlots {
        after,
        below,
        group: cell_group,
        name,
    } = slots;
    let said = match &content {
        CellContent::Text(text) => Some(text.clone()),
        CellContent::Element(_) => None,
    };
    let direction = sort_info
        .as_ref()
        .and_then(|(_, active)| Some(active.as_ref()?.0));
    let has_after = after.is_some();
    let sorted_row = sort_info.is_some();
    let end = (col_idx + col_span.max(1)).min(total_cols);
    let (pad_l, pad_r) = ctx.cell_pad_inline(col_idx, end, total_cols);
    let right_border = ctx.dividers.has_columns() && end < total_cols;

    // A sortable header's resting Sort button shows in full while the cell
    // is hovered (`:is(th:hover *)`), so the cell needs a hover group.
    let cell_group =
        cell_group.or_else(|| sort_info.is_some().then(|| hover_group("table-head", &id)));
    let inner = if let Some((sort_key, active)) = sort_info {
        let direction = active.map(|(d, _)| d);
        let rank = active.and_then(|(_, r)| r);
        let row_id: ElementId = (id.clone(), SharedString::from("sort-row")).into();
        let btn_id: ElementId = (id.clone(), SharedString::from("sort")).into();
        // The Button's own focus, read to show the resting button in full
        // while it has a visible ring.
        let focus_visible = ControlFocus::new(&btn_id, false, window, cx).visible;
        let icons = &cx.theme().astryx().icons;
        let rem = f32::from(window.rem_size());
        let glyph = match direction {
            Some(TableSortDirection::Ascending) => Glyph::ArrowUp,
            Some(TableSortDirection::Descending) => Glyph::ArrowDown,
            None => Glyph::ArrowsUpDown,
        };
        let icon_color = if direction.is_some() {
            t.color.accent
        } else {
            t.color.icon_secondary
        };
        let button_label = said.clone().or(name).unwrap_or_default();
        // What the next press does and the order among several sorts, which
        // the header's sort direction leaves out.
        let description = window.is_a11y_active().then(|| {
            let next = next_sort_state(current_sort, &sort_key, allow_unsorted, multi_sort, false);
            let next = next.iter().find(|entry| entry.sort_key == sort_key);
            let action = match next.map(|entry| entry.direction) {
                Some(TableSortDirection::Ascending) => "@astryx.table.sort.ascending",
                Some(TableSortDirection::Descending) => "@astryx.table.sort.descending",
                None => "@astryx.table.sort.clear",
            };
            let action = i18n::translate(cx, action, &[]);
            let Some(rank) = rank else { return action };
            let priority = i18n::translate(
                cx,
                "@astryx.table.sort.priority",
                &[
                    ("rank", i18n::MessageArg::Number(rank as f64)),
                    ("total", i18n::MessageArg::Number(current_sort.len() as f64)),
                ],
            );
            format!("{action} {priority}").into()
        });

        let label_el = match content {
            CellContent::Text(text) => {
                if ctx.text_overflow == TableTextOverflow::Truncate {
                    div()
                        .min_w_0()
                        .overflow_hidden()
                        .child(truncated_line(text).own_direction())
                        .into_any_element()
                } else {
                    div()
                        .min_w_0()
                        .child(exact_text(text).own_direction())
                        .into_any_element()
                }
            }
            CellContent::Element(el) => div().min_w_0().child(el).into_any_element(),
        };

        let sort_press = on_sort_change.cloned().map(|handler| {
            let sort_snapshot = current_sort.to_vec();
            Rc::new(move |shift: bool, window: &mut Window, cx: &mut App| {
                let next =
                    next_sort_state(&sort_snapshot, &sort_key, allow_unsorted, multi_sort, shift);
                handler(&next, window, cx);
            })
        });
        // Astryx's Sort button: a ghost `sm` IconButton in a 1.25rem box
        // (`tableHeaderControl.stylex.ts`), kept the ring's reach from the
        // label. A press on the label row sorts as the button does, except on
        // a control inside it.
        let side = rem * 1.25;
        let button = Button::new(btn_id, button_label)
            .description(description)
            .variant(ButtonVariant::Ghost)
            .size(ElementSize::Sm)
            .icon_only(true)
            .icon(
                div()
                    .flex()
                    .text_color(icon_color.hsla())
                    .child(current_color_icon(glyph.of(icons), rem, 0.0)),
            )
            .w(px(side))
            .h(px(side))
            .when_some(sort_press.clone(), |this, press| {
                this.on_click(move |event: &ClickEvent, window, cx| {
                    press(event.modifiers().shift, window, cx);
                })
            });
        let button = div()
            .flex()
            .flex_none()
            .ml(px(t.focus.outline_width + t.focus.outline_offset))
            .when(direction.is_none() && !focus_visible, |this| {
                this.opacity(SORT_UNSORTED_OPACITY)
                    .when_some(cell_group.clone(), |this, group| {
                        this.group_hover(group, |s| s.opacity(1.0))
                    })
            })
            .child(button);

        let nested = NestedPress::of(&row_id, window, cx);
        div()
            .id(row_id)
            .flex()
            .flex_row()
            .items_center()
            .gap(px(t.space.s1))
            // At least the cell's content width (`minWidth: 100%`); beside an
            // `after` slot as wide as its content, its label truncating before
            // the slot does.
            .when(!has_after, |this| this.flex_grow(1.0))
            .min_w_0()
            .cursor_pointer()
            .map(|this| match align {
                TableColumnAlign::Start => this.justify_start(),
                TableColumnAlign::Center => this.justify_center(),
                TableColumnAlign::End => this.justify_end(),
            })
            .when_some(sort_press, |this, press| {
                this.on_any_mouse_down(nested.watch()).on_click(
                    move |event: &ClickEvent, window, cx| {
                        if !event.is_keyboard() && nested.is_on_surface(event, window, cx) {
                            press(event.modifiers().shift, window, cx);
                        }
                    },
                )
            })
            .child(label_el)
            .child(button)
            .when_some(rank, |this, rank| {
                this.child(
                    div()
                        .flex_none()
                        .text_size(px(SORT_RANK_FONT_SIZE))
                        .line_height(px(SORT_RANK_FONT_SIZE))
                        .text_color(t.color.text_accent.hsla())
                        .child(rank.to_string()),
                )
            })
            .into_any_element()
    } else if has_after {
        match content {
            CellContent::Text(text) if ctx.text_overflow == TableTextOverflow::Truncate => div()
                .min_w_0()
                .overflow_hidden()
                .child(truncated_line(text).own_direction())
                .into_any_element(),
            CellContent::Text(text) => div()
                .min_w_0()
                .child(exact_text(text).own_direction())
                .into_any_element(),
            CellContent::Element(el) => div().min_w_0().child(el).into_any_element(),
        }
    } else if lead.is_some() {
        // As in a tree cell, the label is a flex item the ellipsis skips.
        match content {
            CellContent::Text(text) if ctx.text_overflow == TableTextOverflow::Truncate => div()
                .flex_none()
                .whitespace_nowrap()
                .child(wrapped_text(text))
                .into_any_element(),
            CellContent::Text(text) => div().min_w_0().child(wrapped_text(text)).into_any_element(),
            CellContent::Element(el) => div().min_w_0().child(el).into_any_element(),
        }
    } else {
        render_cell_content(content, true, align, ctx.text_overflow, ctx.auto_layout)
    };
    // The tree's expand-all toggle sits before the label in an inline-flex
    // box on the header's line. That box's baseline is the toggle's: the
    // bottom of its 12px icon. Where the label's line reaches further above
    // or below that baseline, the line box outgrows the toggle.
    let lead_overhang = lead.is_some().then(|| {
        let (baseline, below) = strut_metrics(&ctx.header_type, window);
        let icon_below = (TREE_EXPANDER_SIZE - ICON_XSM_SIZE) * 0.5;
        (
            (baseline - (TREE_EXPANDER_SIZE - icon_below)).max(0.0),
            (below - icon_below).max(0.0),
        )
    });
    let (over_top, over_bottom) = lead_overhang.unwrap_or_default();
    let inner = match lead {
        Some(lead) => div()
            .w_full()
            .min_w_0()
            .pt(px(over_top))
            .pb(px(over_bottom))
            .flex()
            .items_center()
            .gap(px(t.space.s1))
            .map(|this| match align {
                TableColumnAlign::Start => this.justify_start(),
                TableColumnAlign::Center => this.justify_center(),
                TableColumnAlign::End => this.justify_end(),
            })
            .child(lead)
            .child(inner)
            .into_any_element(),
        None => inner,
    };
    // `BaseTable`'s label row: the label then the `after` slot, as wide as
    // they are and placed by the column's alignment. The row may grow into
    // the cell's end padding (`--_table-header-end-room`) before the label
    // gives up width, but as an `inline-flex` only for a label that cannot
    // break: one that wraps at any letter does so at the content's width.
    let unbreakable =
        sorted_row || ctx.auto_layout || ctx.text_overflow == TableTextOverflow::Truncate;
    let after_room = if unbreakable { pad_r } else { 0.0 };
    let inner = match after {
        Some(after) => header_end_room(
            div()
                .flex()
                .items_center()
                .gap(px(t.space.s1))
                .min_w_0()
                .child(inner)
                .child(after),
            after_room,
            align,
        ),
        None if sorted_row => header_end_room(inner, pad_r, align),
        None => inner,
    };
    let inner = match below {
        Some(below) => div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .child(inner)
            .child(below)
            .into_any_element(),
        None => inner,
    };

    let [pad_t, pad_b] = ctx.cell_pad_block(!above_has_border, !below_has_row);
    let padded = div()
        .w_full()
        .min_w_0()
        .pt(px(pad_t))
        .pb(px(pad_b))
        .pl(px(pad_l))
        .pr(px(pad_r))
        .child(inner);

    let cell = mirror::TableHead::new(id, col_idx + 1)
        .when_some(said, |this, text| this.aria_label(text))
        .when_some(direction, |this, direction| {
            this.aria(move |node| {
                node.set_sort_direction(match direction {
                    TableSortDirection::Ascending => SortDirection::Ascending,
                    TableSortDirection::Descending => SortDirection::Descending,
                });
            })
        })
        .flex()
        .flex_col()
        .justify_center()
        .overflow_hidden()
        .border_b(px(ctx.border_width))
        .when(right_border, |this| this.border_r(px(ctx.border_width)))
        .border_color(ctx.border_color.hsla())
        .type_style(&ctx.header_type)
        .text_color(ctx.text_secondary.hsla())
        .when_some(cell_group, |this, group| this.group(group))
        .child(padded)
        .when_some(resize_handle, |this, handle| this.relative().child(handle))
        .when_some(extra_style, |mut this, style| {
            this.style().refine(style);
            this
        });

    ctx.place_cell(cell, col_idx, col_span)
}

/// Renders one body or footer data cell (`<td>`).
fn render_data_cell(
    id: ElementId,
    col_idx: usize,
    col_span: usize,
    total_cols: usize,
    content: CellContent,
    align: TableColumnAlign,
    has_bottom_border: bool,
    trim_top: bool,
    trim_bottom: bool,
    extra_style: Option<&StyleRefinement>,
    ctx: &TablePaintCtx,
) -> AnyElement {
    let end = (col_idx + col_span.max(1)).min(total_cols);
    let (pad_l, pad_r) = ctx.cell_pad_inline(col_idx, end, total_cols);
    let right_border = ctx.dividers.has_columns() && end < total_cols;
    let [pad_t, pad_b] = ctx.cell_pad_block(trim_top, trim_bottom);
    let said = match &content {
        CellContent::Text(text) => Some(text.clone()),
        CellContent::Element(_) => None,
    };

    let padded = div()
        .w_full()
        .min_w_0()
        .pt(px(pad_t))
        .pb(px(pad_b))
        .pl(px(pad_l))
        .pr(px(pad_r))
        .child(render_cell_content(
            content,
            false,
            align,
            ctx.text_overflow,
            ctx.auto_layout,
        ));

    let cell = mirror::TableCell::new(id, col_idx + 1)
        .when_some(said, |this, text| this.aria_label(text))
        .flex()
        .flex_col()
        .overflow_hidden()
        .map(|this| match ctx.vertical_align {
            TableVerticalAlign::Middle => this.justify_center(),
            TableVerticalAlign::Top => this.justify_start(),
            TableVerticalAlign::Bottom => this.justify_end(),
        })
        .when(has_bottom_border, |this| {
            this.border_b(px(ctx.border_width))
        })
        .when(right_border, |this| this.border_r(px(ctx.border_width)))
        .when(has_bottom_border || right_border, |this| {
            this.border_color(ctx.border_color.hsla())
        })
        .type_style(&ctx.body_type)
        .text_color(ctx.text_primary.hsla())
        .child(padded)
        .when_some(extra_style, |mut this, style| {
            this.style().refine(style);
            this
        });

    ctx.place_cell(cell, col_idx, col_span)
}

/// Renders a synthetic narrow utility cell (selection checkbox, expand chevron, or row status).
fn render_utility_cell(
    id: ElementId,
    col_idx: usize,
    total_cols: usize,
    is_header: bool,
    has_bottom_border: bool,
    trim_top: bool,
    trim_bottom: bool,
    inline_shift: f32,
    content: Option<AnyElement>,
    ctx: &TablePaintCtx,
) -> AnyElement {
    let right_border = ctx.dividers.has_columns() && col_idx + 1 < total_cols;
    let [pad_t, pad_b] = ctx.cell_pad_block(trim_top, trim_bottom);
    let body = div()
        .w_full()
        .flex()
        .items_center()
        .justify_center()
        .when(inline_shift > 0.0, |this| this.pl(px(inline_shift * 2.0)))
        .children(content);

    if is_header {
        let cell = mirror::TableHead::new(id, col_idx + 1)
            .flex()
            .flex_col()
            .justify_center()
            .items_center()
            .pt(px(pad_t))
            .pb(px(pad_b))
            .border_b(px(ctx.border_width))
            .when(right_border, |this| this.border_r(px(ctx.border_width)))
            .border_color(ctx.border_color.hsla())
            .child(body);
        ctx.apply_track(cell, col_idx, 1).into_any_element()
    } else {
        let cell = mirror::TableCell::new(id, col_idx + 1)
            .flex()
            .flex_col()
            .items_center()
            .map(|this| match ctx.vertical_align {
                TableVerticalAlign::Middle => this.justify_center(),
                TableVerticalAlign::Top => this.justify_start(),
                TableVerticalAlign::Bottom => this.justify_end(),
            })
            .pt(px(pad_t))
            .pb(px(pad_b))
            .when(has_bottom_border, |this| {
                this.border_b(px(ctx.border_width))
            })
            .when(right_border, |this| this.border_r(px(ctx.border_width)))
            .when(has_bottom_border || right_border, |this| {
                this.border_color(ctx.border_color.hsla())
            })
            .child(body);
        ctx.apply_track(cell, col_idx, 1).into_any_element()
    }
}

/// The heading row of a group (`useTableGroupedRows.tsx`): one cell across
/// the table, on the muted background with a divider under it, holding the
/// chevron that collapses the group and the group's label.
fn render_group_header(
    row_id: ElementId,
    aria_row_index: usize,
    header: GroupHeader,
    above_has_border: bool,
    trim_top: bool,
    trim_bottom: bool,
    row_corners: [f32; 4],
    ctx: &TablePaintCtx,
    t: &Tokens,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let GroupHeader {
        key,
        count,
        collapsed,
    } = header;
    let [pad_t, pad_b] = ctx.trimmed_pad(t.space.s2, trim_top, trim_bottom);

    let toggle_id: ElementId = (row_id.clone(), SharedString::from("group-toggle")).into();
    let focus = ControlFocus::new(&toggle_id, false, window, cx);
    let degrees = motion::transition(
        (row_id.clone(), SharedString::from("group-chevron")),
        if collapsed { 0.0 } else { 90.0 },
        Transition::new(GROUP_CHEVRON_TURN).ease(css_ease),
        window,
        cx,
    );
    let label = if collapsed {
        i18n::translate(
            cx,
            "@astryx.tableGroupedRows.expandGroup",
            &[("groupKey", key.clone().into())],
        )
    } else {
        i18n::translate(
            cx,
            "@astryx.tableGroupedRows.collapseGroup",
            &[("groupKey", key.clone().into())],
        )
    };
    let toggle = ctx.on_toggle_group.clone();
    let on_click = {
        let (toggle, key) = (toggle.clone(), key.clone());
        move |window: &mut Window, cx: &mut App| {
            if let Some(toggle) = &toggle {
                toggle(&key, window, cx);
            }
        }
    };
    let on_click = Rc::new(on_click);
    let icons = &cx.theme().astryx().icons;
    let chevron = div()
        .id(toggle_id)
        .relative()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .track_focus(&focus.handle.clone().tab_stop(true))
        .role(Role::Button)
        .aria_label(label)
        .aria_expanded(!collapsed)
        .cursor_pointer()
        .text_color(t.color.icon_secondary.hsla())
        .hover(|s| s.text_color(t.color.icon_primary.hsla()))
        .on_click({
            let on_click = on_click.clone();
            move |_, window, cx| {
                cx.stop_propagation();
                on_click(window, cx);
            }
        })
        .child(disclosure_chevron(icons, GROUP_CHEVRON_SIZE, degrees))
        .children(focus.ring(t, t.focus.outline_color, 0.0, 0.0));

    let content = match &ctx.group_header {
        Some(render) => render(&key, count, collapsed),
        None => {
            let name = format!("{key} ");
            let text = format!("{name}({count})");
            StyledText::new(text)
                .with_highlights([(
                    0..name.len(),
                    HighlightStyle {
                        font_weight: Some(gpui::FontWeight(t.font.weight.semibold)),
                        color: Some(t.color.text_primary.hsla()),
                        ..HighlightStyle::default()
                    },
                )])
                .into_any_element()
        }
    };
    let custom = ctx.group_header.is_some();
    let said = (!custom).then(|| format!("{key} ({count})"));

    let cell_id: ElementId = (row_id.clone(), SharedString::from("group-cell")).into();
    let cell = mirror::TableCell::new(cell_id, 1)
        .when_some(said, |this, said| this.aria_label(said))
        .w_full()
        .min_w_0()
        .pt(px(pad_t))
        .pb(px(pad_b))
        .pr(px(t.space.s3))
        .type_style(&ctx.body_type)
        .font_weight(gpui::FontWeight(t.font.weight.normal))
        .text_color(ctx.text_secondary.hsla())
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(t.space.s1))
                .pl(px(t.space.s1))
                .when(custom, |this| this.w_full())
                .child(chevron)
                .child(content),
        );

    // Chrome centers a divider on the line between two rows, and paints this
    // row's background up to those lines: its cell, unlike the others, does
    // not clip its overflow. So half of the divider above and half of its own
    // lie over it.
    let half = px(ctx.border_width * 0.5);
    let above = if above_has_border { half } else { px(0.0) };
    let color = t.color.background_muted.hsla();
    let [tl, tr, br, bl] = row_corners.map(px);
    let under_rows = ctx.under_rows.clone();
    let background = canvas(
        move |bounds, window, _| {
            let reach = Bounds::from_corners(
                point(bounds.left(), bounds.top() - above),
                point(bounds.right(), bounds.bottom() + half),
            );
            let quad = fill(reach, color).corner_radii(Corners {
                top_left: tl,
                top_right: tr,
                bottom_right: br,
                bottom_left: bl,
            });
            under_rows.borrow_mut().push((window.content_mask(), quad));
        },
        |_, (), _, _| {},
    )
    .absolute()
    .inset_0();

    let [c_tl, c_tr, c_br, c_bl] = row_corners;
    mirror::TableRow::new(row_id, aria_row_index)
        .relative()
        .flex()
        .flex_row()
        .w_full()
        .when(c_tl > 0.0, |this| this.rounded_tl(px(c_tl)))
        .when(c_tr > 0.0, |this| this.rounded_tr(px(c_tr)))
        .when(c_br > 0.0, |this| this.rounded_br(px(c_br)))
        .when(c_bl > 0.0, |this| this.rounded_bl(px(c_bl)))
        .border_b(px(ctx.border_width))
        .border_color(ctx.border_color.hsla())
        .cursor_pointer()
        .on_click(move |_, window, cx| on_click(window, cx))
        .child(background)
        .child(cell)
        .into_any_element()
}

/// CSS's `ease` curve, `cubic-bezier(0.25, 0.1, 0.25, 1)`, which a
/// transition without a timing function takes.
pub(super) fn css_ease(progress: f32) -> f32 {
    // Solve x(s) = progress for the curve's parameter, then read y(s).
    let (x1, y1, x2, y2) = (0.25_f32, 0.1_f32, 0.25_f32, 1.0_f32);
    let bezier = |a: f32, b: f32, s: f32| {
        3.0 * a * s * (1.0 - s).powi(2) + 3.0 * b * s.powi(2) * (1.0 - s) + s.powi(3)
    };
    let (mut lo, mut hi) = (0.0_f32, 1.0_f32);
    for _ in 0..24 {
        let mid = (lo + hi) / 2.0;
        if bezier(x1, x2, mid) < progress {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    bezier(y1, y2, (lo + hi) / 2.0)
}

/// Every row under `rows`, at any depth, that shows a tree expander.
fn expandable_tree_keys(rows: &[TableRow], out: &mut Vec<SharedString>) {
    for row in rows {
        if row.is_tree_expandable() {
            out.push(row.key.clone());
        }
        expandable_tree_keys(&row.sub_rows, out);
    }
}

/// The rows a tree table shows, depth first, with each one's place in the
/// tree: a row's children follow it while it is expanded
/// (`useTableTreeState`).
fn flatten_tree(
    rows: Vec<TableRow>,
    level: usize,
    expanded: &[SharedString],
    out: &mut Vec<TableRow>,
) {
    for mut row in rows {
        let has_children = row.is_tree_expandable();
        let is_expanded = has_children && expanded.contains(&row.key);
        let children = std::mem::take(&mut row.sub_rows);
        row.tree = Some(TreeMeta {
            level,
            has_children,
            expanded: is_expanded,
        });
        out.push(row);
        if is_expanded {
            flatten_tree(children, level + 1, expanded, out);
        }
    }
}

/// Where text of `style` puts its baseline in its line box, and how far the
/// line box reaches below it.
fn strut_metrics(style: &TypeStyle, window: &Window) -> (f32, f32) {
    let baseline = ChromeLine::inherited(style, window).baseline;
    (baseline, style.line_height() - baseline)
}

/// A tree row's expander, or the header's expand-all toggle: a 24px ghost
/// button whose chevron turns down while open (`useTableTreeData.tsx`).
fn render_tree_toggle(
    id: ElementId,
    expanded: bool,
    label: SharedString,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
    compact: bool,
    t: &Tokens,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let focus = ControlFocus::new(&id, false, window, cx);
    let degrees = motion::transition(
        (id.clone(), SharedString::from("turn")),
        if expanded { 90.0 } else { 0.0 },
        Transition::new(TREE_CHEVRON_TURN).ease(css_ease),
        window,
        cx,
    );
    let icons = &cx.theme().astryx().icons;
    // A compact row is shorter than the ring around the toggle, so there the
    // ring sits inside it.
    let ring = if compact {
        focus.inset_ring(t, t.focus.outline_color, t.radius.inner)
    } else {
        focus.ring(t, t.focus.outline_color, t.radius.inner, 0.0)
    };
    div()
        .id(id)
        .relative()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .size(px(TREE_EXPANDER_SIZE))
        .rounded(px(t.radius.inner))
        .test_support()
        .track_focus(&focus.handle.tab_stop(true))
        .role(Role::Button)
        .aria_label(label)
        .aria_expanded(expanded)
        .cursor_pointer()
        .text_color(t.color.icon_secondary.hsla())
        .hover(|s| {
            s.bg(t.color.overlay_hover.hsla())
                .text_color(t.color.icon_primary.hsla())
        })
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            on_click(window, cx);
        })
        .child(disclosure_chevron(icons, ICON_XSM_SIZE, degrees))
        .children(ring)
        .into_any_element()
}

/// A tree column cell's content: indented by its level, after its row's
/// expander or a leaf's spacer of the same width.
fn render_tree_cell(
    row_id: &ElementId,
    key: &SharedString,
    label: Option<&SharedString>,
    meta: TreeMeta,
    content: CellContent,
    ctx: &TablePaintCtx,
    t: &Tokens,
    window: &mut Window,
    cx: &mut App,
) -> CellContent {
    let lead = if meta.has_children {
        let (named, plain) = if meta.expanded {
            (
                "@astryx.tableTree.collapseRowNamed",
                "@astryx.tableTree.collapseRow",
            )
        } else {
            (
                "@astryx.tableTree.expandRowNamed",
                "@astryx.tableTree.expandRow",
            )
        };
        let label = match label.filter(|l| !l.trim().is_empty()) {
            Some(l) => i18n::translate(cx, named, &[("label", l.trim().to_owned().into())]),
            None => i18n::translate(cx, plain, &[]),
        };
        let toggle = ctx.on_toggle_tree_row.clone();
        let next = (key.clone(), !meta.expanded);
        render_tree_toggle(
            (row_id.clone(), SharedString::from("tree-toggle")).into(),
            meta.expanded,
            label,
            move |window, cx| {
                if let Some(toggle) = &toggle {
                    toggle(&next, window, cx);
                }
            },
            ctx.compact,
            t,
            window,
            cx,
        )
    } else {
        div()
            .flex_none()
            .size(px(TREE_EXPANDER_SIZE))
            .into_any_element()
    };
    // The content is a flex item, so the cell's `text-overflow: ellipsis`
    // never reaches it: truncating text keeps to one line, clipped by the cell.
    let body = match content {
        CellContent::Text(text) => {
            let body = div()
                .map(|this| match ctx.text_overflow {
                    TableTextOverflow::Truncate => this.flex_none().whitespace_nowrap(),
                    _ => this.min_w_0(),
                })
                .child(wrapped_text(text.clone()));
            read_as(body, &text, None, window, cx)
        }
        CellContent::Element(el) => div().min_w_0().child(el).into_any_element(),
    };
    CellContent::Element(
        div()
            .w_full()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(t.space.s1))
            .when(meta.level > 0, |this| {
                this.pl(px(meta.level as f32 * ctx.tree_indent_step))
            })
            .child(lead)
            .child(body)
            .into_any_element(),
    )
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

/// The columns a table's settings leave, as positions among all `count`.
struct ActiveColumns {
    count: usize,
    picks: Vec<usize>,
}

impl ActiveColumns {
    fn pick<T>(&self, items: &mut Vec<T>) {
        let mut all: Vec<Option<T>> = std::mem::take(items).into_iter().map(Some).collect();
        items.extend(self.picks.iter().filter_map(|&i| all[i].take()));
    }

    fn arrange(&self, row: &mut TableRow) {
        // A row whose cells span columns keeps its own layout.
        if row.cells.len() == self.count && row.cells.iter().all(|c| c.col_span <= 1) {
            self.pick(&mut row.cells);
        }
    }
}

/// What the body rows of a data-driven table share.
struct BodyRows {
    count: usize,
    has_header: bool,
    /// The first row's ARIA index.
    first_aria: usize,
    /// The container corners a bleeding table takes.
    corners: [f32; 4],
    has_selection_col: bool,
    has_expansion_col: bool,
    has_status_col: bool,
    on_select_row: Option<RowToggleHandler>,
    on_toggle_expand: Option<RowToggleHandler>,
    ctx: Rc<TablePaintCtx>,
}

impl BodyRows {
    fn render(
        &self,
        index: usize,
        row: TableRow,
        above_has_border: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<AnyElement> {
        let is_last = index + 1 == self.count;
        let is_top = !self.has_header && index == 0;
        let [tl, tr, br, bl] = self.corners;
        let corner = |at_edge: bool, corner: f32| if at_edge { corner } else { 0.0 };
        render_row(
            row,
            index,
            self.first_aria + index,
            above_has_border,
            is_top,
            is_last,
            is_last,
            !is_last,
            [
                corner(is_top, tl),
                corner(is_top, tr),
                corner(is_last, br),
                corner(is_last, bl),
            ],
            self.has_selection_col,
            self.has_expansion_col,
            self.has_status_col,
            self.on_select_row.as_ref(),
            self.on_toggle_expand.as_ref(),
            &self.ctx,
            &cx.tokens(),
            window,
            cx,
        )
    }

    /// Whether a divider runs above row `index` when every row is flat.
    fn flat_row_has_border_above(&self, index: usize) -> bool {
        if index == 0 {
            self.has_header
        } else {
            self.ctx.dividers.has_rows()
        }
    }

    /// The height flat row `index` has besides its content.
    fn flat_row_edges(&self, index: usize) -> f32 {
        let is_last = index + 1 == self.count;
        let bottom_border = self.ctx.dividers.has_rows() && !is_last;
        let [top, bottom] = self
            .ctx
            .cell_pad_block(!self.has_header && index == 0, is_last);
        let border = if bottom_border {
            self.ctx.border_width
        } else {
            0.0
        };
        top + bottom + border
    }

    /// The rows `build` makes, built as they come into view.
    fn into_virtual(
        self,
        id: ElementId,
        build: BuildRow,
        active_columns: Option<ActiveColumns>,
        cx: &App,
    ) -> VirtualRows {
        let count = self.count;
        // A row between two others, as every row but the first and last is.
        let middle = if count > 2 {
            self.flat_row_edges(1)
        } else {
            self.flat_row_edges(0)
        };
        let first_extra = self.flat_row_edges(0) - middle;
        let last_trim = middle - self.flat_row_edges(count - 1);
        VirtualRows::new(
            id,
            count,
            move |index, window, cx| {
                let mut row = build(index, window, cx);
                row.detail = None;
                if let Some(active) = &active_columns {
                    active.arrange(&mut row);
                }
                let above = self.flat_row_has_border_above(index);
                self.render(index, row, above, window, cx).remove(0)
            },
            cx,
        )
        .first_extra(first_extra)
        .last_trim(last_trim)
    }
}

/// Renders one row (header, body, or footer) plus its optional expanded detail panel.
fn render_row(
    mut row: TableRow,
    display_index: usize,
    aria_row_index: usize,
    above_has_border: bool,
    is_top_row: bool,
    is_bottom_row: bool,
    is_last_in_section: bool,
    below_has_row: bool,
    row_corners: [f32; 4],
    has_selection_col: bool,
    has_expansion_col: bool,
    has_status_col: bool,
    on_select_row: Option<&RowToggleHandler>,
    on_toggle_expand: Option<&RowToggleHandler>,
    ctx: &TablePaintCtx,
    t: &Tokens,
    window: &mut Window,
    cx: &mut App,
) -> Vec<AnyElement> {
    let total_cols = ctx.tracks.len();
    let is_header = row.is_header_row;
    let is_even = display_index % 2 == 1;
    let row_id: ElementId = (
        ctx.table_id.clone(),
        SharedString::from(format!("row-{aria_row_index}-{}", row.key)),
    )
        .into();
    let panel_target = if row.expanded { 1.0 } else { 0.0 };
    let panel_shown = if ctx.animated_layout && !is_header && row.detail.is_some() {
        motion::transition(
            ElementId::from((row_id.clone(), "panel")),
            panel_target,
            layout_transition(cx),
            window,
            cx,
        )
    } else {
        panel_target
    };
    let has_detail = !is_header && row.detail.is_some() && (row.expanded || panel_shown > 0.0);
    // When expanded, the row hands its bottom divider to the detail panel so
    // the row-plus-panel pair reads as one unit (`useTableRowExpansion.tsx`).
    let row_bottom_border = if is_header {
        true
    } else {
        ctx.dividers.has_rows() && !is_last_in_section && !has_detail
    };
    let row_bg = if is_header {
        None
    } else if row.selected && ctx.selection_highlight {
        Some(ctx.selected_bg)
    } else if ctx.striped && is_even {
        Some(ctx.stripe_bg)
    } else {
        None
    };

    if let Some(header) = row.group_header.take() {
        return vec![render_group_header(
            row_id,
            aria_row_index,
            header,
            above_has_border,
            is_top_row && ctx.clip_top > 0.0,
            is_bottom_row && ctx.clip_bottom > 0.0,
            row_corners,
            ctx,
            t,
            window,
            cx,
        )];
    }

    let trim_top = is_top_row && ctx.clip_top > 0.0;
    let trim_bottom = !has_detail && is_bottom_row && ctx.clip_bottom > 0.0;
    let sel_inline_shift = if ctx.edge_inline_start > ctx.pad_inline {
        (ctx.edge_inline_start - ctx.pad_inline) * 0.5
    } else {
        0.0
    };

    let mut rendered_cells: Vec<AnyElement> = Vec::with_capacity(total_cols);
    let mut col_cursor = 0;
    let tree_toggles = !is_header
        && ctx.tree_row_click
        && ctx.on_toggle_tree_row.is_some()
        && row.tree.is_some_and(|meta| meta.has_children);
    let detail_toggles =
        !is_header && ctx.expand_row_click && on_toggle_expand.is_some() && row.expandable;
    let row_clicks = tree_toggles || detail_toggles;

    if !is_header && has_selection_col {
        let cb_id: ElementId = (row_id.clone(), SharedString::from("select")).into();
        let cb_el = if row.selectable {
            let label = match &row.selection_label {
                Some(label) => i18n::translate(
                    cx,
                    "@astryx.table.selection.selectRowNamed",
                    &[("label", label.clone().into())],
                ),
                None => i18n::translate(cx, "@astryx.table.selection.selectRow", &[]),
            };
            let row_key = row.key.clone();
            let handler = on_select_row.cloned();
            let mut cb = Checkbox::new(cb_id, label)
                .size(ControlSize::Sm)
                .label_hidden(true)
                .checked(row.selected)
                .disabled(row.selection_disabled);
            if let Some(handler) = handler {
                cb = cb.on_change(move |next, window, cx| {
                    handler(&(row_key.clone(), *next), window, cx)
                });
            }
            // A click on the checkbox, even a disabled one, does not toggle
            // a row that expands on click.
            Some(if row_clicks {
                div()
                    .id((row_id.clone(), SharedString::from("select-guard")))
                    .flex()
                    .on_click(|_, _, cx| cx.stop_propagation())
                    .child(cb)
                    .into_any_element()
            } else {
                cb.into_any_element()
            })
        } else {
            None
        };
        let cell_id: ElementId = (row_id.clone(), SharedString::from("sel-cell")).into();
        rendered_cells.push(render_utility_cell(
            cell_id,
            col_cursor,
            total_cols,
            false,
            row_bottom_border,
            trim_top,
            trim_bottom,
            if col_cursor == 0 {
                sel_inline_shift
            } else {
                0.0
            },
            cb_el,
            ctx,
        ));
        col_cursor += 1;
    }

    if !is_header && has_expansion_col {
        let exp_id: ElementId = (row_id.clone(), SharedString::from("expand")).into();
        let exp_el = if row.expandable && (row.detail.is_some() || on_toggle_expand.is_some()) {
            let focus = ControlFocus::new(&exp_id, false, window, cx);
            let icons = cx.theme().astryx().icons;
            let btn_size = t.space.s6.min(EXPANSION_COLUMN_WIDTH);
            let degrees = turned(
                (row_id.clone(), SharedString::from("expand-chevron")),
                if row.expanded { 90.0 } else { 0.0 },
                window,
                cx,
            );
            let row_key = row.key.clone();
            let next_expanded = !row.expanded;
            let a11y_label = match (row.expanded, &row.selection_label) {
                (true, Some(l)) => i18n::translate(
                    cx,
                    "@astryx.tableRowExpansion.collapseRowNamed",
                    &[("label", l.clone().into())],
                ),
                (false, Some(l)) => i18n::translate(
                    cx,
                    "@astryx.tableRowExpansion.expandRowNamed",
                    &[("label", l.clone().into())],
                ),
                (true, None) => i18n::translate(cx, "@astryx.tableRowExpansion.collapseRow", &[]),
                (false, None) => i18n::translate(cx, "@astryx.tableRowExpansion.expandRow", &[]),
            };
            // Astryx `useTableRowExpansion.tsx`: the chevron `<button>` is
            // `inline-flex` aligned on its 12px `glyphBox` bottom baseline
            // inside the body line box. When the body font's descent + half-
            // leading extends further below the baseline than `(btn_size - 12)/2`,
            // the line box extends below the button by that overhang.
            let (_, strut_below) = strut_metrics(&ctx.body_type, window);
            let btn_below = (btn_size - ICON_XSM_SIZE) * 0.5;
            let baseline_overhang = (strut_below - btn_below).max(0.0);

            let btn = div()
                .id(exp_id)
                .relative()
                .track_focus(&focus.handle.clone().tab_stop(true))
                .role(Role::Button)
                .aria_label(a11y_label)
                .aria_expanded(row.expanded)
                .size(px(btn_size))
                .when(baseline_overhang > 0.0, |this| {
                    this.mb(px(baseline_overhang))
                })
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(t.radius.inner))
                .cursor_pointer()
                .text_color(t.color.icon_secondary.hsla())
                .hover(|s| {
                    s.bg(t.color.overlay_hover.hsla())
                        .text_color(t.color.icon_primary.hsla())
                })
                .when_some(on_toggle_expand.cloned(), |this, handler| {
                    this.on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        handler(&(row_key.clone(), next_expanded), window, cx);
                    })
                })
                .child(disclosure_chevron(icons, ICON_XSM_SIZE, degrees))
                .children(focus.ring(t, t.focus.outline_color, t.radius.inner, 0.0));
            Some(btn.into_any_element())
        } else {
            None
        };
        let cell_id: ElementId = (row_id.clone(), SharedString::from("exp-cell")).into();
        rendered_cells.push(render_utility_cell(
            cell_id,
            col_cursor,
            total_cols,
            false,
            row_bottom_border,
            trim_top,
            trim_bottom,
            0.0,
            exp_el,
            ctx,
        ));
        col_cursor += 1;
    }

    if !is_header && has_status_col {
        let status = row.status.map(|s| render_row_status(s, t, cx));
        let st_el = status.map(|icon| match row.status_label {
            Some(label) => {
                let id = |part: &'static str| ElementId::from((row_id.clone(), part));
                let icon = div()
                    .id(id("status"))
                    .role(Role::Image)
                    .aria_label(label.clone())
                    .child(icon);
                Tooltip::new(id("status-tooltip"), icon)
                    .content(label)
                    .into_any_element()
            }
            None => icon,
        });
        let cell_id: ElementId = (row_id.clone(), SharedString::from("status-cell")).into();
        rendered_cells.push(render_utility_cell(
            cell_id,
            col_cursor,
            total_cols,
            false,
            row_bottom_border,
            trim_top,
            trim_bottom,
            0.0,
            st_el,
            ctx,
        ));
        col_cursor += 1;
    }

    for (i, cell) in row.cells.into_iter().enumerate() {
        let span = cell.col_span.max(1);
        let align = cell
            .align
            .or_else(|| ctx.col_aligns.get(col_cursor).copied())
            .unwrap_or(TableColumnAlign::Start);
        let cell_id: ElementId = (row_id.clone(), SharedString::from(format!("c-{i}"))).into();
        let content = match row.tree {
            Some(meta) if ctx.tree_col == Some(col_cursor) && !cell.is_header && !is_header => {
                render_tree_cell(
                    &row_id,
                    &row.key,
                    row.selection_label.as_ref(),
                    meta,
                    cell.content,
                    ctx,
                    t,
                    window,
                    cx,
                )
            }
            _ => cell.content,
        };
        let el = if cell.is_header || is_header {
            render_header_cell(
                cell_id,
                col_cursor,
                span,
                total_cols,
                content,
                align,
                None,
                None,
                None,
                &[],
                true,
                false,
                above_has_border,
                below_has_row,
                Some(&cell.style),
                None,
                HeaderSlots::default(),
                ctx,
                t,
                window,
                cx,
            )
        } else {
            render_data_cell(
                cell_id,
                col_cursor,
                span,
                total_cols,
                content,
                align,
                row_bottom_border,
                trim_top,
                trim_bottom,
                Some(&cell.style),
                ctx,
            )
        };
        rendered_cells.push(el);
        col_cursor += span;
    }

    let hover_bg = ctx.hover_bg;
    let apply_hover = ctx.hover && !is_header;
    let row_click = row_clicks.then(|| {
        let tree = tree_toggles
            .then(|| ctx.on_toggle_tree_row.clone())
            .flatten()
            .zip(row.tree)
            .map(|(toggle, meta)| (toggle, (row.key.clone(), !meta.expanded)));
        let detail = detail_toggles
            .then(|| on_toggle_expand.cloned())
            .flatten()
            .map(|toggle| (toggle, (row.key.clone(), !row.expanded)));
        let nested = NestedPress::of(&row_id, window, cx);
        let pressed = nested.clone();
        let on_click = move |event: &ClickEvent, window: &mut Window, cx: &mut App| {
            if event.is_keyboard() || !pressed.is_on_surface(event, window, cx) {
                return;
            }
            for (toggle, next) in tree.iter().chain(&detail) {
                toggle(next, window, cx);
            }
        };
        (nested, on_click)
    });
    let row_style = row.style;
    let own_background = row_style.background.is_some();
    let row_bg = row_bg.filter(|_| !own_background);
    let [c_tl, c_tr, c_br, c_bl] = row_corners;
    // When an expanded row has a detail panel below it, the bottom container
    // corners belong to that panel rather than the row itself.
    let (row_br, row_bl) = if has_detail { (0.0, 0.0) } else { (c_br, c_bl) };
    let row_el = mirror::TableRow::new(row_id.clone(), aria_row_index)
        .flex()
        .flex_row()
        .w_full()
        .when(c_tl > 0.0, |this| this.rounded_tl(px(c_tl)))
        .when(c_tr > 0.0, |this| this.rounded_tr(px(c_tr)))
        .when(row_br > 0.0, |this| this.rounded_br(px(row_br)))
        .when(row_bl > 0.0, |this| this.rounded_bl(px(row_bl)))
        // The cells' element paints the hover, except over a background of the
        // row's own, which it replaces. Either way this has the row drawn
        // again as the pointer comes and goes.
        .when(apply_hover, |this| {
            this.hover(move |s| {
                if own_background {
                    s.bg(hover_bg.hsla())
                } else {
                    s
                }
            })
        })
        .when_some(row_click, |this, (nested, on_click)| {
            this.cursor_pointer()
                .on_any_mouse_down(nested.watch())
                .on_click(on_click)
        })
        .when(has_selection_col && row.selected && !is_header, |this| {
            this.aria_selected(true)
        })
        .map(|this| {
            if ctx.sticky.is_none() && row_bg.is_none() && !apply_hover {
                return this.children(rendered_cells);
            }
            this.child(ctx.row_cells(
                rendered_cells,
                row_bg.map(|bg| bg.hsla()),
                apply_hover.then(|| hover_bg.hsla()),
                row_bottom_border,
                [c_tl, c_tr, row_br, row_bl],
            ))
        })
        .map(|mut this| {
            this.style().refine(&row_style);
            this
        })
        .into_any_element();

    let mut out = vec![row_el];

    if let Some(detail) = row.detail.filter(|_| has_detail) {
        let detail_border = ctx.dividers.has_rows() && !is_last_in_section;
        let detail_id: ElementId = (row_id, SharedString::from("detail")).into();
        let indent = if has_selection_col {
            SELECTION_COLUMN_WIDTH
        } else {
            0.0
        } + if has_expansion_col {
            EXPANSION_COLUMN_WIDTH
        } else {
            0.0
        };
        // Astryx `useTableRowExpansion.tsx`: `expandedCell` uses `spacing-4`
        // block padding and `spacing-5` inline-end padding.
        let [detail_pt, detail_pb] = ctx.trimmed_pad(t.space.s4, false, is_bottom_row);
        let panel = div()
            .id(detail_id.clone())
            .w_full()
            .pt(px(detail_pt))
            .pb(px(detail_pb))
            .pl(px(if indent > 0.0 {
                indent + ctx.pad_inline
            } else {
                ctx.edge_inline_start
            }))
            .pr(px(t.space.s5))
            .type_style(&ctx.body_type)
            .text_color(ctx.text_primary.hsla())
            .child(wrapped_content(detail));
        let panel = if ctx.animated_layout {
            Unfold::faded(&detail_id, panel_shown, panel, window, cx)
                .spills_open()
                .into_any_element()
        } else {
            panel.into_any_element()
        };
        // The row under a folded panel is trimmed, one over a panel is not:
        // the panel takes the difference back as it folds.
        let [untrimmed, trimmed] =
            [false, is_bottom_row].map(|trim| ctx.cell_pad_block(false, trim)[1]);
        let folded = (untrimmed - trimmed) * (1.0 - panel_shown);
        // The divider stays out of the fold, which would clip it.
        let detail_el = div()
            .w_full()
            .when(c_br > 0.0, |this| this.rounded_br(px(c_br)))
            .when(c_bl > 0.0, |this| this.rounded_bl(px(c_bl)))
            .when(folded > 0.0, |this| this.mb(px(-folded)))
            .when(detail_border, |this| {
                this.border_b(px(ctx.border_width))
                    .border_color(ctx.border_color.hsla())
            })
            .child(panel)
            .into_any_element();
        out.push(detail_el);
    }

    out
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

    fn snapshot(key: &str, initial: f32, min: f32) -> ResizeSnapshot {
        ResizeSnapshot {
            key: key.to_owned().into(),
            initial,
            min,
            max: f32::INFINITY,
        }
    }

    #[test]
    fn a_proportional_resize_trades_with_its_neighbor_within_both_floors() {
        let gesture = ResizeGesture {
            snapshots: vec![
                snapshot("a", 100.0, 60.0),
                snapshot("b", 100.0, 80.0),
                snapshot("c", 100.0, 60.0),
            ],
            resize: 0,
            neighbor: Some(1),
            table_width: 300.0,
            fixed: 0.0,
        };
        assert_eq!(gesture.widths(15.0), [115.0, 85.0, 100.0]);
        assert_eq!(gesture.widths(50.0), [120.0, 80.0, 100.0]);
        assert_eq!(gesture.widths(-70.0), [60.0, 140.0, 100.0]);
        assert_eq!(
            gesture.updates(&gesture.widths(15.0)),
            [("a".into(), 115.0), ("b".into(), 85.0)]
        );
    }

    #[test]
    fn a_direct_resize_clamps_and_the_last_column_takes_the_rest() {
        let mut gesture = ResizeGesture {
            snapshots: vec![snapshot("a", 120.0, 120.0), snapshot("b", 180.0, 60.0)],
            resize: 0,
            neighbor: None,
            table_width: 300.0,
            fixed: 0.0,
        };
        gesture.snapshots[0].max = 200.0;
        assert_eq!(gesture.widths(40.0), [160.0, 140.0]);
        assert_eq!(gesture.widths(-40.0), [120.0, 180.0]);
        // Past the maximum, and the last column keeps its own floor even
        // when the others overflow the table.
        assert_eq!(gesture.widths(500.0), [200.0, 100.0]);
        gesture.snapshots[0].max = f32::INFINITY;
        assert_eq!(gesture.widths(500.0), [620.0, 60.0]);
        // Resizing the last column itself leaves it the remainder.
        gesture.resize = 1;
        assert_eq!(gesture.widths(40.0), [120.0, 180.0]);
    }

    #[test]
    fn the_last_column_stays_clear_of_the_fixed_tracks() {
        // A 400px table with a 120px track no drag moves: the last
        // column takes 180px of the 280px left, not the whole remainder,
        // and keeps its own floor when the fixed track crowds it.
        let gesture = ResizeGesture {
            snapshots: vec![snapshot("a", 100.0, 60.0), snapshot("b", 100.0, 60.0)],
            resize: 0,
            neighbor: None,
            table_width: 400.0,
            fixed: 120.0,
        };
        assert_eq!(gesture.widths(20.0), [120.0, 160.0]);
        assert_eq!(gesture.widths(-20.0), [80.0, 200.0]);
        let mut crowded = gesture;
        crowded.fixed = 300.0;
        assert_eq!(crowded.widths(0.0), [100.0, 60.0]);
    }

    #[test]
    fn tree_rows_flatten_by_expansion_with_levels() {
        let mut table = Table::new("t")
            .column(TableColumn::new("a", "A"))
            .rows([
                TableRow::new("src").sub_rows([
                    TableRow::new("lib").sub_rows([TableRow::new("mod")]),
                    TableRow::new("main"),
                ]),
                TableRow::new("lazy").has_sub_rows(true),
                TableRow::new("readme"),
            ])
            .expanded_tree_rows(["src", "readme"]);
        table.arrange();
        let shown: Vec<String> = table
            .rows
            .iter()
            .map(|r| {
                let m = r.tree.expect("tree meta");
                format!(
                    "{}:{}{}{}",
                    r.key,
                    m.level,
                    if m.has_children { "+" } else { "" },
                    if m.expanded { "o" } else { "" }
                )
            })
            .collect();
        assert_eq!(
            shown,
            ["src:0+o", "lib:1+", "main:1", "lazy:0+", "readme:0"]
        );
        let tree = table.tree.expect("tree state");
        assert_eq!(tree.expandable, ["src", "lib", "lazy"]);
        assert!(!tree.all_expanded);
    }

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
    fn flat_rows_with_no_expandable_row_stay_plain() {
        let mut table = Table::new("t")
            .column(TableColumn::new("a", "A"))
            .rows([TableRow::new("a").has_sub_rows(false), TableRow::new("b")]);
        table.arrange();
        assert!(table.tree.is_none());
        assert!(table.rows.iter().all(|r| r.tree.is_none()));
    }

    #[test]
    fn column_settings_toggle_reset_and_keep_always_visible_columns() {
        let settings = TableColumnSettings::new(
            [
                TableColumnOption::new("name", "Name").always_visible(true),
                TableColumnOption::new("email", "Email"),
                TableColumnOption::new("role", "Role").group("Work"),
            ],
            ["name", "email"],
        )
        .default_keys(["name"]);
        assert!(settings.is_active("email"));
        assert!(!settings.is_toggleable("name"));
        assert_eq!(settings.toggled("email"), ["name"]);
        assert_eq!(settings.toggled("role"), ["name", "email", "role"]);
        assert_eq!(settings.toggled("name"), ["name", "email"]);
        assert_eq!(settings.all(), ["name", "email", "role"]);
        assert_eq!(settings.reset(), ["name"]);
        assert_eq!(settings.with_keys(["role", "role"]), ["role", "name"]);
    }

    #[test]
    fn active_columns_filter_and_reorder_columns_and_cells() {
        let mut table = Table::new("t")
            .columns([
                TableColumn::new("a", "A"),
                TableColumn::new("b", "B"),
                TableColumn::new("c", "C"),
            ])
            .row(TableRow::new("r").cells(["1", "2", "3"]))
            .active_columns(["c", "a", "missing"]);
        table.arrange();
        let keys: Vec<&str> = table.columns.iter().map(|c| c.key.as_ref()).collect();
        assert_eq!(keys, ["c", "a"]);
        let cells: Vec<String> = table.rows[0]
            .cells
            .iter()
            .map(|c| match &c.content {
                CellContent::Text(text) => text.to_string(),
                CellContent::Element(_) => String::new(),
            })
            .collect();
        assert_eq!(cells, ["3", "1"]);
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

    #[test]
    fn column_space_plan_matches_astryx() {
        // Two omitted columns (60px floor each) -> 120px min width.
        let plan = plan_column_space(&[ColumnWidth::omitted(), ColumnWidth::omitted()]);
        assert_eq!(plan.table_min_width, 120.0);

        // Pixel 80 + proportional(2, min 120) + proportional(1, min 100):
        // total_proportion = 3; required for col1 = 120*3/2 = 180; for col2 = 100*3/1 = 300;
        // max_proportional_space = 300 -> table_min_width = 80 + 300 = 380.
        let plan = plan_column_space(&[
            ColumnWidth::pixel(80.0),
            ColumnWidth::proportional_min(2.0, 120.0),
            ColumnWidth::proportional_min(1.0, 100.0),
        ]);
        assert_eq!(plan.table_min_width, 380.0);
    }

    #[test]
    fn sort_cycle_and_multi_sort() {
        let k_name: SharedString = "name".into();
        let k_age: SharedString = "age".into();

        // Single sort with allow_unsorted = true: none -> asc -> desc -> none
        let s1 = next_sort_state(&[], &k_name, true, false, false);
        assert_eq!(s1, vec![TableSortEntry::ascending("name")]);
        let s2 = next_sort_state(&s1, &k_name, true, false, false);
        assert_eq!(s2, vec![TableSortEntry::descending("name")]);
        let s3 = next_sort_state(&s2, &k_name, true, false, false);
        assert!(s3.is_empty());

        // Single sort with allow_unsorted = false: desc -> asc
        let s4 = next_sort_state(&s2, &k_name, false, false, false);
        assert_eq!(s4, vec![TableSortEntry::ascending("name")]);

        // Multi-sort with Shift+click appends secondary key and toggles in place
        let m1 = next_sort_state(&s1, &k_age, true, true, true);
        assert_eq!(
            m1,
            vec![
                TableSortEntry::ascending("name"),
                TableSortEntry::ascending("age"),
            ]
        );
        let m2 = next_sort_state(&m1, &k_age, true, true, true);
        assert_eq!(
            m2,
            vec![
                TableSortEntry::ascending("name"),
                TableSortEntry::descending("age"),
            ]
        );
        let m3 = next_sort_state(&m2, &k_age, true, true, true);
        assert_eq!(m3, vec![TableSortEntry::ascending("name")]);
    }
}
