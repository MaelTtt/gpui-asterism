//! A table's columns: what they are and how wide.

use asterism_tokens::TypeStyle;
use gpui::{AnyElement, App, IntoElement, SharedString, Window, px};

use crate::{
    components::{
        text::{plain_string, plain_text},
        truncate::line_width,
    },
    theme::ActiveTheme as _,
};

use super::{
    filter::TableFilter,
    options::TableColumnAlign,
    rows::{CellContent, TableRow},
};

/// Default minimum width (px) for explicit proportional columns (`Table/columnUtils.ts`).
const DEFAULT_MIN_COLUMN_WIDTH: f32 = 120.0;

/// Compact readability floor (px) for flexible columns with no width (`Table/columnUtils.ts`).
const DEFAULT_FLEXIBLE_COLUMN_MIN_WIDTH: f32 = 60.0;

/// Fixed pixel width for the synthetic selection checkbox column (`useTableSelection.tsx`).
pub(super) const SELECTION_COLUMN_WIDTH: f32 = 36.0;

/// Fixed pixel width for the synthetic expansion chevron column (`useTableRowExpansion.tsx`).
pub(super) const EXPANSION_COLUMN_WIDTH: f32 = 40.0;

/// Fixed pixel width for the synthetic row-status column (`useTableRowStatus.tsx`).
const STATUS_COLUMN_WIDTH: f32 = 28.0;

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

/// Which of a [`Table`](super::Table)'s columns show, and in what order:
/// `useTableColumnSettingsState`. The app keeps the active keys; each
/// operation returns the next keys to store, and
/// [`Table::active_columns`](super::Table::active_columns) shows them.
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

/// Column definition for data-driven [`Table`](super::Table) rendering.
pub struct TableColumn {
    pub(super) key: SharedString,
    pub(super) header_text: Option<SharedString>,
    pub(super) header_element: Option<AnyElement>,
    pub(super) width: Option<ColumnWidth>,
    pub(super) align: TableColumnAlign,
    sortable: bool,
    sort_key: Option<SharedString>,
    pub(super) resizable: bool,
    pub(super) filter: Option<TableFilter>,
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
    /// table's [`filter_variant`](super::Table::filter_variant) places it.
    #[must_use]
    pub fn filter(mut self, filter: TableFilter) -> Self {
        self.filter = Some(filter);
        self
    }

    #[must_use]
    pub fn key(&self) -> &SharedString {
        &self.key
    }

    pub(super) fn resolved_sort_key(&self) -> Option<SharedString> {
        self.sortable
            .then(|| self.sort_key.clone().unwrap_or_else(|| self.key.clone()))
    }

    pub(super) fn effective_width(&self) -> ColumnWidth {
        self.width.unwrap_or_else(ColumnWidth::omitted)
    }
}

/// Space plan for data-driven columns (`Table/columnUtils.ts: planColumnSpace`).
#[derive(Clone, Copy, Debug)]
pub(super) struct ColumnSpacePlan {
    pub(super) table_min_width: f32,
}

pub(super) fn plan_column_space(widths: &[ColumnWidth]) -> ColumnSpacePlan {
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
pub(super) enum TrackWidth {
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

/// The columns a table adds before its own.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct UtilityColumns {
    pub(super) selection: bool,
    pub(super) expansion: bool,
    pub(super) status: bool,
}

impl UtilityColumns {
    pub(super) fn count(self) -> usize {
        usize::from(self.selection) + usize::from(self.expansion) + usize::from(self.status)
    }

    /// Their widths, the first less the `clip_left` that the container's
    /// border takes of it.
    pub(super) fn widths(self, clip_left: f32, pad_inline: f32) -> Vec<ColumnWidth> {
        [
            self.selection.then_some(SELECTION_COLUMN_WIDTH),
            self.expansion.then_some(EXPANSION_COLUMN_WIDTH),
            self.status
                .then_some(STATUS_COLUMN_WIDTH.max(pad_inline * 2.0)),
        ]
        .into_iter()
        .flatten()
        .enumerate()
        .map(|(i, width)| {
            let trim = if i == 0 { clip_left } else { 0.0 };
            ColumnWidth::pixel((width - trim).max(0.0))
        })
        .collect()
    }
}

/// The tracks of columns that ask for `widths`, of which a resize `set`
/// some, and the table's least width.
pub(super) fn column_tracks(widths: &[ColumnWidth], set: &[Option<f32>]) -> (Vec<TrackWidth>, f32) {
    let any_set = set.iter().any(Option::is_some);
    let total_proportion: f32 = widths
        .iter()
        .map(|width| match width {
            ColumnWidth::Proportional { value, .. } => value.max(0.0),
            ColumnWidth::Pixel(_) => 0.0,
        })
        .sum();
    let tracks: Vec<TrackWidth> = widths
        .iter()
        .zip(set)
        .map(|(&width, &set)| match (set, width) {
            (Some(width), _) => TrackWidth::Fixed(width.max(0.0)),
            (None, ColumnWidth::Pixel(width)) if any_set => TrackWidth::Fixed(width.max(0.0)),
            (None, ColumnWidth::Pixel(width)) => TrackWidth::Pixel(width.max(0.0)),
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
        })
        .collect();
    // Set widths that overflow the table widen it.
    let fixed: f32 = tracks
        .iter()
        .map(|track| match *track {
            TrackWidth::Fixed(width) => width,
            _ => 0.0,
        })
        .sum();
    let min_width = plan_column_space(widths).table_min_width.max(fixed);
    (tracks, min_width)
}

/// Shapes one line of text in the given type style to estimate its natural CSS
/// max-content width (for children-mode `table-layout: auto`).
pub(crate) fn measure_text_width(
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
pub(super) fn measure_auto_columns(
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
