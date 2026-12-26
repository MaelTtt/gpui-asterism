//! Tables.

use serde::Deserialize;
use serde_json::{Map, Value};

use gpui_asterism::{
    AnyElement, ColumnWidth, ElementId, IntoElement, PaginationSize, ParentElement as _,
    Styled as _, Table, TableBody, TableCell, TableColumn, TableColumnAlign, TableDensity,
    TableDividers, TableFilter, TableFilterValue, TableFilterVariant, TableFooter, TableHeader,
    TableHeaderCell, TablePagination, TablePaginationAlign, TablePaginationPosition,
    TablePaginationVariant, TableRow, TableRowStatus, TableSortEntry, TableTextOverflow,
    TableTreeIndent, TableVerticalAlign, prelude::FluentBuilder as _,
};

use super::{Astryx, Child, Children, ElementProp, parse};

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum TableColumnWidthProp {
    Pixel {
        value: f32,
    },
    #[serde(rename_all = "camelCase")]
    Proportional {
        value: f32,
        min_width: Option<f32>,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TableColumnProp {
    key: String,
    header: Option<String>,
    width: Option<TableColumnWidthProp>,
    #[serde(default)]
    align: Astryx<TableColumnAlign>,
    #[serde(default)]
    sortable: bool,
    resizable: Option<bool>,
    /// The `useTableFiltering` field this column filters on.
    filter: Option<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum TableEmptyStateProp {
    Bool(bool),
    Element(ElementProp),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TableSortEntryProp {
    sort_key: String,
    direction: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TableSortablePluginProp {
    #[serde(default)]
    sort: Vec<TableSortEntryProp>,
    #[serde(default)]
    multi_sort: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TableSelectionPluginProp {
    #[serde(default)]
    selected_keys: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TableExpansionPluginProp {
    #[serde(default)]
    expanded_keys: Vec<String>,
    detail_key: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TableRowStatusPluginProp {
    status_key: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TablePluginsProp {
    sortable: Option<TableSortablePluginProp>,
    selection: Option<TableSelectionPluginProp>,
    row_expansion: Option<TableExpansionPluginProp>,
    row_status: Option<TableRowStatusPluginProp>,
    column_settings: Option<TableColumnSettingsPluginProp>,
    grouped_rows: Option<TableGroupedRowsPluginProp>,
    tree: Option<TableTreePluginProp>,
    infinite_scroll: Option<TableInfiniteScrollPluginProp>,
    column_resize: Option<TableColumnResizePluginProp>,
    sticky_columns: Option<TableStickyColumnsPluginProp>,
    pagination: Option<TablePaginationPluginProp>,
    filtering: Option<TableFilteringPluginProp>,
}

/// `useTableFiltering`'s config: `filters` by column key, and `fields`
/// for its `searchConfig`, each field's one operator value by field key;
/// `onFilterChange` is implied.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TableFilteringPluginProp {
    #[serde(default)]
    filters: std::collections::BTreeMap<String, Value>,
    #[serde(default)]
    variant: Astryx<TableFilterVariant>,
    #[serde(default)]
    fields: std::collections::BTreeMap<String, TableFilterFieldProp>,
}

/// A PowerSearch operator value: the kinds of filter Table ports.
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum TableFilterFieldProp {
    String,
    #[serde(rename_all = "camelCase")]
    Integer {
        min_value: Option<f64>,
        max_value: Option<f64>,
    },
    #[serde(rename_all = "camelCase")]
    Float {
        min_value: Option<f64>,
        max_value: Option<f64>,
    },
    Enum {
        values: Vec<TableFilterEnumItemProp>,
    },
    EnumList {
        values: Vec<TableFilterEnumItemProp>,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TableFilterEnumItemProp {
    value: String,
    label: String,
}

impl TableFilterFieldProp {
    fn filter(&self) -> TableFilter {
        let range = |filter: TableFilter, min: Option<f64>, max: Option<f64>| {
            let filter = match min {
                Some(min) => filter.min(min),
                None => filter,
            };
            match max {
                Some(max) => filter.max(max),
                None => filter,
            }
        };
        let pairs = |values: &[TableFilterEnumItemProp]| {
            values
                .iter()
                .map(|item| (item.value.clone(), item.label.clone()))
                .collect::<Vec<_>>()
        };
        match self {
            Self::String => TableFilter::text(),
            Self::Integer {
                min_value,
                max_value,
            } => range(TableFilter::integer(), *min_value, *max_value),
            Self::Float {
                min_value,
                max_value,
            } => range(TableFilter::float(), *min_value, *max_value),
            Self::Enum { values } => TableFilter::choice(pairs(values)),
            Self::EnumList { values } => TableFilter::choices(pairs(values)),
        }
    }
}

/// `useTablePagination`'s config; `onPageChange` and `onPageSizeChange`
/// are implied.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TablePaginationPluginProp {
    page: usize,
    total_items: Option<usize>,
    total_pages: Option<usize>,
    #[serde(default)]
    has_more: bool,
    page_size: Option<usize>,
    #[serde(default)]
    page_size_options: Vec<usize>,
    #[serde(default)]
    variant: Astryx<TablePaginationVariant>,
    #[serde(default)]
    size: Astryx<PaginationSize>,
    #[serde(default)]
    position: Astryx<TablePaginationPosition>,
    #[serde(default)]
    align: Astryx<TablePaginationAlign>,
    label: Option<String>,
}

/// `useTableStickyColumns`' config.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TableStickyColumnsPluginProp {
    #[serde(default)]
    start_keys: Vec<String>,
    #[serde(default)]
    end_keys: Vec<String>,
}

/// `useTableColumnResize`'s config; `columns` are the table's own and
/// `onColumnResizeEnd` is implied.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TableColumnResizePluginProp {
    #[serde(default)]
    column_widths: std::collections::BTreeMap<String, f32>,
    min_width: Option<f32>,
    max_width: Option<f32>,
}

/// `useTableInfiniteScroll`'s controlled state; `onLoadMore` is implied.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TableInfiniteScrollPluginProp {
    has_more: bool,
    #[serde(default)]
    is_loading: bool,
}

/// `useTableTreeState` and `useTableTreeData`'s config: rows carry their
/// children under `childrenKey`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TableTreePluginProp {
    #[serde(default)]
    expanded_ids: Vec<String>,
    children_key: Option<String>,
    #[serde(default)]
    indent: Astryx<TableTreeIndent>,
    tree_column_key: Option<String>,
    #[serde(default)]
    has_expand_all_control: bool,
    #[serde(default)]
    has_row_click_expansion: bool,
}

/// `useTableColumnSettings`'s config, the columns shown in order.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TableColumnSettingsPluginProp {
    active_column_keys: Vec<String>,
}

/// `useTableGroupedRows`'s config: `groupBy` names the field a row's
/// group is read from.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TableGroupedRowsPluginProp {
    group_by: String,
    #[serde(default)]
    collapsed_groups: Vec<String>,
    #[serde(default)]
    group_order: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct TableProps {
    data: Option<Vec<Map<String, Value>>>,
    columns: Option<Vec<TableColumnProp>>,
    id_key: Option<String>,
    plugins: Option<TablePluginsProp>,
    #[serde(default)]
    density: Astryx<TableDensity>,
    #[serde(default)]
    dividers: Astryx<TableDividers>,
    #[serde(default)]
    is_striped: bool,
    #[serde(default)]
    has_hover: bool,
    #[serde(default)]
    vertical_align: Astryx<TableVerticalAlign>,
    #[serde(default)]
    text_overflow: Astryx<TableTextOverflow>,
    row_index_start: Option<usize>,
    row_count: Option<usize>,
    empty_state: Option<TableEmptyStateProp>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TableSectionProps {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct TableRowProps {
    #[serde(default)]
    is_header_row: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct TableCellProps {
    col_span: Option<usize>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct TableHeaderCellProps {
    col_span: Option<usize>,
}

fn value_to_cell_text(val: Option<&Value>) -> String {
    match val {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(b)) => b.to_string(),
        Some(_) => String::new(),
    }
}

fn build_table_cell(child: Child<'_>, parent: &ElementId, idx: usize) -> Result<TableCell, String> {
    let cell_id = ElementId::Name(format!("{parent}-c{idx}").into());
    match child.component {
        "TableCell" => {
            let p: TableCellProps = parse(child.props).map_err(|e| format!("TableCell: {e}"))?;
            let mut kids = Children {
                value: child.children,
                used: false,
            };
            let cell = match kids.value {
                None => TableCell::text(""),
                Some(Value::String(s)) => TableCell::text(s.clone()),
                Some(_) => {
                    let mut els = kids.elements(&cell_id)?;
                    if els.len() == 1 {
                        TableCell::new(els.pop().unwrap())
                    } else {
                        TableCell::new(gpui_asterism::div().flex().items_center().children(els))
                    }
                }
            };
            Ok(match p.col_span {
                Some(span) => cell.col_span(span),
                None => cell,
            })
        }
        "TableHeaderCell" => {
            let p: TableHeaderCellProps =
                parse(child.props).map_err(|e| format!("TableHeaderCell: {e}"))?;
            let mut kids = Children {
                value: child.children,
                used: false,
            };
            let cell = match kids.value {
                None => TableHeaderCell::text(""),
                Some(Value::String(s)) => TableHeaderCell::text(s.clone()),
                Some(_) => {
                    let mut els = kids.elements(&cell_id)?;
                    if els.len() == 1 {
                        TableHeaderCell::new(els.pop().unwrap())
                    } else {
                        TableHeaderCell::new(
                            gpui_asterism::div().flex().items_center().children(els),
                        )
                    }
                }
            };
            Ok(TableCell::from(match p.col_span {
                Some(span) => cell.col_span(span),
                None => cell,
            }))
        }
        other => Err(format!(
            "expected TableCell or TableHeaderCell, got {other}"
        )),
    }
}

fn build_table_rows(children: Option<&Value>, parent: &ElementId) -> Result<Vec<TableRow>, String> {
    let mut kids = Children {
        value: children,
        used: false,
    };
    let rows = kids.components()?;
    let mut out = Vec::with_capacity(rows.len());
    for (i, row_child) in rows.into_iter().enumerate() {
        if row_child.component != "TableRow" {
            return Err(format!("expected TableRow, got {}", row_child.component));
        }
        let p: TableRowProps = parse(row_child.props).map_err(|e| format!("TableRow: {e}"))?;
        let row_id = ElementId::Name(format!("{parent}-r{i}").into());
        let mut cell_kids = Children {
            value: row_child.children,
            used: false,
        };
        let mut row = TableRow::new(format!("{i}")).header_row(p.is_header_row);
        for (j, cell_child) in cell_kids.components()?.into_iter().enumerate() {
            row = row.cell(build_table_cell(cell_child, &row_id, j)?);
        }
        out.push(row);
    }
    Ok(out)
}

/// Data rows, each with the rows under its `children_key` as sub-rows.
fn table_tree_rows(
    items: &[Map<String, Value>],
    build: &dyn Fn(usize, &Map<String, Value>) -> TableRow,
    children_key: Option<&str>,
) -> Vec<TableRow> {
    items
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let row = build(i, item);
            let kids: Vec<Map<String, Value>> = children_key
                .and_then(|key| item.get(key))
                .and_then(Value::as_array)
                .map(|kids| {
                    kids.iter()
                        .filter_map(|kid| kid.as_object().cloned())
                        .collect()
                })
                .unwrap_or_default();
            if kids.is_empty() {
                row
            } else {
                row.sub_rows(table_tree_rows(&kids, build, children_key))
            }
        })
        .collect()
}

pub(super) fn table(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: TableProps = parse(props)?;
    let mut table = Table::new(id.clone())
        .density(p.density.0)
        .dividers(p.dividers.0)
        .striped(p.is_striped)
        .hover(p.has_hover)
        .vertical_align(p.vertical_align.0)
        .text_overflow(p.text_overflow.0)
        .when_some(p.row_index_start, Table::row_index_start)
        .when_some(p.row_count, Table::row_count);

    if let Some(empty_state) = p.empty_state {
        match empty_state {
            TableEmptyStateProp::Bool(false) => table = table.no_empty_state(),
            TableEmptyStateProp::Bool(true) => {}
            TableEmptyStateProp::Element(el) => {
                table = table.empty_state(el.build(&id, "empty")?);
            }
        }
    }

    let child_sections = children.components()?;
    if !child_sections.is_empty() {
        for (i, section) in child_sections.into_iter().enumerate() {
            let sec_id = ElementId::Name(format!("{id}-s{i}").into());
            let _: TableSectionProps =
                parse(section.props).map_err(|e| format!("{}: {e}", section.component))?;
            let rows = build_table_rows(section.children, &sec_id)?;
            match section.component {
                "TableHeader" => table = table.header(TableHeader::new().rows(rows)),
                "TableBody" => table = table.body(TableBody::new().rows(rows)),
                "TableFooter" => table = table.footer(TableFooter::new().rows(rows)),
                other => {
                    return Err(format!(
                        "Table child must be TableHeader, TableBody, or TableFooter, got {other}"
                    ));
                }
            }
        }
    } else {
        let plugins = p.plugins;
        let id_key = p.id_key.as_deref().unwrap_or("id");
        if let Some(ref pl) = plugins {
            if let Some(ref s) = pl.sortable {
                let entries: Vec<TableSortEntry> = s
                    .sort
                    .iter()
                    .map(|e| match e.direction.as_str() {
                        "descending" => TableSortEntry::descending(e.sort_key.clone()),
                        _ => TableSortEntry::ascending(e.sort_key.clone()),
                    })
                    .collect();
                table = table.sort(entries).multi_sort(s.multi_sort);
            }
            if pl.selection.is_some() {
                table = table.selectable(true);
            }
            if pl.row_expansion.is_some() {
                table = table.expandable(true);
            }
            if let Some(ref c) = pl.column_settings {
                table = table.active_columns(c.active_column_keys.clone());
            }
            if let Some(ref g) = pl.grouped_rows {
                table = table
                    .collapsed_groups(g.collapsed_groups.clone())
                    .group_order(g.group_order.clone());
            }
            if let Some(ref tr) = pl.tree {
                table = table
                    .expanded_tree_rows(tr.expanded_ids.clone())
                    .tree_indent(tr.indent.0)
                    .tree_row_click(tr.has_row_click_expansion)
                    .on_toggle_tree_row(|_, _, _| {})
                    .when_some(tr.tree_column_key.clone(), Table::tree_column)
                    .when(tr.has_expand_all_control, |this| {
                        this.on_expand_all_tree_rows(|_, _, _| {})
                    });
            }
            if let Some(ref r) = pl.column_resize {
                table = table
                    .column_widths(r.column_widths.clone())
                    .on_column_resize_end(|_, _, _| {})
                    .when_some(r.min_width, Table::resize_min_width)
                    .when_some(r.max_width, Table::resize_max_width);
            }
            if let Some(ref s) = pl.sticky_columns {
                table = table
                    .sticky_start_columns(s.start_keys.clone())
                    .sticky_end_columns(s.end_keys.clone());
            }
            if let Some(ref s) = pl.infinite_scroll {
                table = table
                    .has_more(s.has_more)
                    .loading_more(s.is_loading)
                    .on_load_more(|_, _, _| {});
            }
            if let Some(ref p) = pl.pagination {
                let mut pagination = TablePagination::new(p.page)
                    .has_more(p.has_more)
                    .page_size_options(p.page_size_options.iter().copied())
                    .variant(p.variant.0)
                    .size(p.size.0)
                    .position(p.position.0)
                    .align(p.align.0)
                    .on_change(|_, _, _| {})
                    .on_page_size_change(|_, _, _| {});
                if let Some(n) = p.total_items {
                    pagination = pagination.total_items(n);
                }
                if let Some(n) = p.total_pages {
                    pagination = pagination.total_pages(n);
                }
                if let Some(n) = p.page_size {
                    pagination = pagination.page_size(n);
                }
                if let Some(ref label) = p.label {
                    pagination = pagination.label(label.clone());
                }
                table = table.pagination(pagination);
            }
            if let Some(ref f) = pl.filtering {
                let filters = f
                    .filters
                    .iter()
                    .map(|(key, value)| {
                        let value = match value {
                            Value::Number(n) => TableFilterValue::Number(
                                n.as_f64().ok_or("filters: a number out of range")?,
                            ),
                            Value::String(s) => TableFilterValue::Text(s.clone().into()),
                            Value::Array(values) => TableFilterValue::Choices(
                                values
                                    .iter()
                                    .map(|v| v.as_str().map(|v| v.to_owned().into()))
                                    .collect::<Option<_>>()
                                    .ok_or_else(|| format!("filters: {key} lists a non-string"))?,
                            ),
                            other => return Err(format!("filters: {key} is {other}")),
                        };
                        Ok((key.clone(), value))
                    })
                    .collect::<Result<Vec<_>, String>>()?;
                table = table
                    .filters(filters)
                    .filter_variant(f.variant.0)
                    .on_filter_change(|_, _, _| {});
            }
        }
        let filter_fields = plugins.as_ref().and_then(|pl| pl.filtering.as_ref());
        let cols_spec = p.columns.unwrap_or_default();
        let keys: Vec<String> = cols_spec.iter().map(|c| c.key.clone()).collect();
        let columns = cols_spec
            .into_iter()
            .map(|c| -> Result<TableColumn, String> {
                let header = c.header.unwrap_or_else(|| c.key.clone());
                let mut col = TableColumn::new(c.key, header)
                    .align(c.align.0)
                    .sortable(c.sortable)
                    .resizable(c.resizable.unwrap_or(true));
                if let Some(field) = c.filter {
                    let field = filter_fields
                        .and_then(|f| f.fields.get(&field))
                        .ok_or_else(|| format!("filter: no field {field}"))?;
                    col = col.filter(field.filter());
                }
                if let Some(w) = c.width {
                    col = col.width(match w {
                        TableColumnWidthProp::Pixel { value } => ColumnWidth::pixel(value),
                        TableColumnWidthProp::Proportional { value, min_width } => {
                            match min_width {
                                Some(min) => ColumnWidth::proportional_min(value, min),
                                None => ColumnWidth::proportional(value),
                            }
                        }
                    });
                }
                Ok(col)
            })
            .collect::<Result<Vec<_>, _>>()?;
        table = table.columns(columns);
        if let Some(data) = p.data {
            let selected_keys: &[String] = plugins
                .as_ref()
                .and_then(|pl| pl.selection.as_ref())
                .map_or(&[], |s| s.selected_keys.as_slice());
            let expanded_keys: &[String] = plugins
                .as_ref()
                .and_then(|pl| pl.row_expansion.as_ref())
                .map_or(&[], |e| e.expanded_keys.as_slice());
            let detail_key = plugins
                .as_ref()
                .and_then(|pl| pl.row_expansion.as_ref())
                .and_then(|e| e.detail_key.as_deref())
                .unwrap_or("detail");
            let status_key = plugins
                .as_ref()
                .and_then(|pl| pl.row_status.as_ref())
                .map(|s| s.status_key.as_deref().unwrap_or("status"));
            let has_expansion = plugins
                .as_ref()
                .is_some_and(|pl| pl.row_expansion.is_some());
            let group_by = plugins
                .as_ref()
                .and_then(|pl| pl.grouped_rows.as_ref())
                .map(|g| g.group_by.as_str());

            let children_key = plugins
                .as_ref()
                .and_then(|pl| pl.tree.as_ref())
                .map(|tr| tr.children_key.as_deref().unwrap_or("children"));
            let build = |i: usize, item: &Map<String, Value>| {
                let row_key = item
                    .get(id_key)
                    .map(|v| value_to_cell_text(Some(v)))
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| format!("{i}"));
                let mut row = TableRow::new(row_key.clone());
                if selected_keys.iter().any(|k| k == &row_key) {
                    row = row.selected(true);
                }
                if has_expansion {
                    if expanded_keys.iter().any(|k| k == &row_key) {
                        row = row.expanded(true);
                    }
                    if let Some(detail) = item.get(detail_key).and_then(Value::as_str) {
                        row = row.detail(detail.to_owned());
                    }
                }
                if let Some(sk) = status_key
                    && let Some(st) = item.get(sk).and_then(Value::as_str)
                {
                    let parsed = match st {
                        "success" => Some(TableRowStatus::Success),
                        "warning" => Some(TableRowStatus::Warning),
                        "error" => Some(TableRowStatus::Error),
                        "info" => Some(TableRowStatus::Info),
                        "accent" => Some(TableRowStatus::Accent),
                        "neutral" => Some(TableRowStatus::Neutral),
                        _ => None,
                    };
                    if let Some(s) = parsed {
                        row = row.status(s).status_label(st.to_owned());
                    }
                }
                if let Some(field) = group_by {
                    row = row.group(value_to_cell_text(item.get(field)));
                }
                for key in &keys {
                    row = row.cell(value_to_cell_text(item.get(key)));
                }
                row
            };
            table = table.rows(table_tree_rows(&data, &build, children_key));
        }
    }

    Ok(table.into_any_element())
}
