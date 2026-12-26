//! Drawing a table: its geometry, its header row, its body and what scrolls
//! them.

use std::{cell::RefCell, mem, rc::Rc};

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
    container::{self, Container},
    i18n, mirror,
    mirror::div,
    theme::{ActiveTheme as _, ColorExt as _},
};

use super::{
    BuildRow, ColumnWidth, EmptyStateMode, Table, TableColumn, TableColumnAlign, TableDensity,
    TableFilterVariant, TablePagination, TableRow, TableTextOverflow,
    body::{BodyRows, SectionRows, TablePaintCtx, UnderRows, paint_under_rows},
    cells::{HeaderSlots, render_header_cell, render_utility_cell},
    columns::{TrackWidth, UtilityColumns, column_tracks, measure_auto_columns},
    filter::{FilterColumn, inline_slot, popover_trigger},
    load_more::{Loading, load_more_surface},
    resize::{ResizePlan, render_resize_handle, render_resize_overlay},
    rows::CellContent,
    sticky::{Sticky, StickyShadows},
    tree::render_tree_toggle,
};

/// How a table meets the edges of the container it is in, such as a Card
/// (`Table.tsx`: `scrollWrapperStyles`): it reaches into the padding, and
/// its first and last cells keep the text on the container's content line.
struct Edges {
    /// The container's corners inside its border: top-left, top-right,
    /// bottom-right, bottom-left.
    corners: [f32; 4],
    /// What the container's border takes of the table's edges. Keeping the
    /// bleed inside it leaves the border unpainted, with the text where the
    /// padding puts it.
    clip_top: f32,
    clip_bottom: f32,
    clip_left: f32,
    /// The outer padding of the first and the last cell.
    inline_start: f32,
    inline_end: f32,
    /// How far the table reaches into the padding: top, right, bottom, left.
    bleed: [f32; 4],
}

impl Edges {
    fn new(container: Option<Container>, pad_inline: f32, t: &Tokens) -> Self {
        let Some(c) = container else {
            return Self {
                corners: [0.0; 4],
                clip_top: 0.0,
                clip_bottom: 0.0,
                clip_left: 0.0,
                inline_start: pad_inline,
                inline_end: pad_inline,
                bleed: [0.0; 4],
            };
        };
        let inside = |length: f32| (length - c.border_width).max(0.0);
        let when = |reaches: bool, length: f32| if reaches { length } else { 0.0 };
        let [top, right, bottom, left] = c.padding.map(inside);
        Self {
            corners: c.corners.map(inside),
            clip_top: when(c.first, c.border_width),
            clip_bottom: when(c.last, c.border_width),
            clip_left: c.border_width,
            inline_start: inside(c.padding[3].max(t.space.s2)),
            inline_end: inside(c.padding[1].max(t.space.s2)),
            bleed: [when(c.first, top), right, when(c.last, bottom), left],
        }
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

/// The id of the table's part `name`.
pub(super) fn part(id: &ElementId, name: &'static str) -> ElementId {
    (id.clone(), SharedString::from(name)).into()
}

/// The `<tbody>` or `<tfoot>` around `rows`.
fn row_group(
    id: ElementId,
    rows: impl IntoIterator<Item = AnyElement>,
    style: &StyleRefinement,
) -> AnyElement {
    base_table::TableBody::new(id)
        .flex()
        .flex_col()
        .w_full()
        .children(rows)
        .map(|mut this| {
            this.style().refine(style);
            this
        })
        .into_any_element()
}

/// The `<thead>` around `rows`.
fn header_group(
    id: ElementId,
    rows: impl IntoIterator<Item = AnyElement>,
    style: &StyleRefinement,
) -> AnyElement {
    base_table::TableHeader::new(id)
        .flex()
        .flex_col()
        .w_full()
        .children(rows)
        .map(|mut this| {
            this.style().refine(style);
            this
        })
        .into_any_element()
}

impl Table {
    /// Takes the rows to build as they come into view. Rows that need not
    /// be as tall as one another are all built now instead.
    fn take_virtual_rows(
        &mut self,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<(usize, BuildRow)> {
        let (count, build) = self.virtual_rows.take()?;
        let same_height = count > 0
            && !self.expandable
            && self.on_toggle_group.is_none()
            && self.on_toggle_tree_row.is_none()
            && build(0, window, cx).is_flat();
        if same_height {
            self.rows.clear();
            self.text_overflow = TableTextOverflow::Truncate;
            Some((count, build))
        } else {
            self.rows = (0..count).map(|i| build(i, window, cx)).collect();
            None
        }
    }

    /// The tracks of a table given as sections, their alignments and the
    /// table's least width.
    fn section_tracks(
        &self,
        pad_inline: f32,
        edges: &Edges,
        border_width: f32,
        header_type: &TypeStyle,
        body_type: &TypeStyle,
        window: &mut Window,
        cx: &mut App,
    ) -> (Vec<TrackWidth>, Vec<TableColumnAlign>, f32) {
        let sections: Vec<&[TableRow]> = [
            self.header.as_ref().map(|header| &header.rows[..]),
            self.body.as_ref().map(|body| &body.rows[..]),
            self.footer.as_ref().map(|footer| &footer.rows[..]),
        ]
        .into_iter()
        .flatten()
        .collect();
        let (tracks, min_width) = measure_auto_columns(
            &sections,
            pad_inline,
            edges.inline_start,
            edges.inline_end,
            border_width,
            self.dividers.has_columns(),
            header_type,
            body_type,
            window,
            cx,
        );
        let aligns = vec![TableColumnAlign::Start; tracks.len()];
        (tracks, aligns, min_width)
    }

    /// The tracks of a table given as columns and rows, their alignments
    /// and the table's least width.
    fn data_tracks(
        &self,
        utility: UtilityColumns,
        resize: Option<&ResizePlan>,
        pad_inline: f32,
        edges: &Edges,
        cx: &App,
    ) -> (Vec<TrackWidth>, Vec<TableColumnAlign>, f32) {
        let mut widths = utility.widths(edges.clip_left, pad_inline);
        let mut set = vec![None; widths.len()];
        let mut aligns = vec![TableColumnAlign::Center; widths.len()];
        widths.extend(self.columns.iter().map(TableColumn::effective_width));
        set.extend(self.set_widths(resize, cx));
        aligns.extend(self.columns.iter().map(|column| column.align));
        let (tracks, min_width) = column_tracks(&widths, &set);
        (tracks, aligns, min_width)
    }

    /// The pinned runs, `utility_tracks` being the tracks before the columns.
    fn sticky(
        &self,
        utility_tracks: usize,
        scroll_handle: &ScrollHandle,
        t: &Tokens,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<Sticky> {
        let (start, end) = self.pinned_runs(utility_tracks);
        if start + end == 0 {
            return None;
        }
        let shadows = window
            .use_keyed_state(part(&self.id, "sticky-shadows"), cx, |_, _| {
                Rc::new(RefCell::new(StickyShadows::default()))
            })
            .read(cx)
            .clone();
        let sticky = Sticky::new(
            start,
            end,
            scroll_handle.clone(),
            t.color.background_card.hsla(),
            t.color.border.hsla(),
            t.color.shadow.hsla(),
        );
        Some(sticky.with_shadows(shadows))
    }

    /// Draws the header, body and footer an app gave, and counts their rows.
    fn render_sections(
        &mut self,
        ctx: &TablePaintCtx,
        t: &Tokens,
        window: &mut Window,
        cx: &mut App,
    ) -> (Vec<AnyElement>, usize) {
        let mut out = Vec::new();
        let (header, body, footer) = (self.header.take(), self.body.take(), self.footer.take());
        let has_header = header.as_ref().is_some_and(|h| !h.rows.is_empty());
        let has_body = body.as_ref().is_some_and(|b| !b.rows.is_empty());
        let has_footer = footer.as_ref().is_some_and(|f| !f.rows.is_empty());
        let mut rows = SectionRows::new(self.row_index_start.unwrap_or(1), ctx);
        if let Some(mut header) = header {
            for row in &mut header.rows {
                row.is_header_row = true;
            }
            let below = has_body || has_footer;
            let drawn = rows.render(header.rows, false, below, t, window, cx);
            out.push(header_group(part(&self.id, "thead"), drawn, &header.style));
        }
        if let Some(body) = body {
            let drawn = rows.render(body.rows, has_header, has_footer, t, window, cx);
            out.push(row_group(part(&self.id, "tbody"), drawn, &body.style));
        }
        if let Some(footer) = footer {
            let above = has_header || has_body;
            let drawn = rows.render(footer.rows, above, false, t, window, cx);
            out.push(row_group(part(&self.id, "tfoot"), drawn, &footer.style));
        }
        let count = rows.last_aria();
        (out, count)
    }

    /// The checkbox that selects every row, or none.
    fn select_all(&self, cx: &App) -> Checkbox {
        // Rows whose checkbox is disabled keep their state whatever the
        // header's does.
        let selectable: Vec<&TableRow> = self
            .rows
            .iter()
            .filter(|r| r.selectable && !r.selection_disabled)
            .collect();
        let selected = selectable.iter().filter(|r| r.selected).count();
        let all_selected = self
            .all_selected
            .unwrap_or(!selectable.is_empty() && selected == selectable.len());
        let indeterminate = !all_selected && self.some_selected.unwrap_or(selected > 0);
        let label = i18n::translate(cx, "@astryx.table.selection.selectAllRows", &[]);
        Checkbox::new(part(&self.id, "select-all"), label)
            .size(ControlSize::Sm)
            .label_hidden(true)
            .checked(all_selected)
            .indeterminate(indeterminate)
            .when_some(self.on_select_all.clone(), |this, handler| {
                this.on_change(move |_, window, cx| handler(&!all_selected, window, cx))
            })
    }

    /// The header cells of the selection, expansion and status columns.
    fn utility_header_cells(
        &self,
        row_id: &ElementId,
        has_below: bool,
        ctx: &TablePaintCtx,
        cx: &App,
    ) -> Vec<AnyElement> {
        let hidden = |key: &'static str| {
            VisuallyHidden::new(i18n::translate(cx, key, &[])).into_any_element()
        };
        let UtilityColumns {
            selection,
            expansion,
            status,
        } = ctx.utility;
        [
            selection.then(|| {
                let select_all = self.select_all(cx).into_any_element();
                ("sel-h", ctx.selection_shift(), select_all)
            }),
            expansion.then(|| {
                let name = hidden("@astryx.tableRowExpansion.columnHeader");
                ("exp-h", 0.0, name)
            }),
            status.then(|| {
                let name = hidden("@astryx.table.rowStatus.columnHeader");
                ("status-h", 0.0, name)
            }),
        ]
        .into_iter()
        .flatten()
        .enumerate()
        .map(|(col, (name, shift, content))| {
            render_utility_cell(
                part(row_id, name),
                col,
                ctx.tracks.len(),
                true,
                true,
                true,
                !has_below,
                shift,
                Some(content),
                ctx,
            )
        })
        .collect()
    }

    /// What `column`'s header cell has besides its title: its filter,
    /// beside it or under it.
    fn header_slots(
        &self,
        column: &TableColumn,
        cell_id: &ElementId,
        filtering: bool,
        t: &Tokens,
        window: &mut Window,
        cx: &mut App,
    ) -> HeaderSlots {
        let title = column
            .header_text
            .clone()
            .unwrap_or_else(|| column.key.clone());
        let mut slots = HeaderSlots {
            name: Some(title.clone()),
            ..HeaderSlots::default()
        };
        if !filtering {
            return slots;
        }
        let filter = column.filter.as_ref().map(|filter| FilterColumn {
            id: cell_id.clone(),
            key: column.key.clone(),
            header: title,
            filter,
            value: self
                .filters
                .iter()
                .find(|(key, _)| *key == column.key)
                .map(|(_, value)| value.clone()),
            on_change: self.on_filter_change.clone(),
        });
        match self.filter_variant {
            TableFilterVariant::Popover => {
                if let Some(filter) = filter {
                    let group = hover_group("table-th", cell_id);
                    slots.after = Some(popover_trigger(filter, group.clone(), t, window, cx));
                    slots.group = Some(group);
                }
            }
            TableFilterVariant::Inline | TableFilterVariant::InlineCompact => {
                let compact = self.filter_variant == TableFilterVariant::InlineCompact;
                slots.below = Some(inline_slot(filter, compact, t, cx));
            }
        }
        slots
    }

    /// The button that opens or closes every row of a tree.
    fn expand_all(
        &self,
        cell_id: &ElementId,
        t: &Tokens,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        let tree = self.tree.as_ref()?;
        let handler = self.on_expand_all_tree_rows.clone()?;
        let all = tree.all_expanded;
        let (label, next) = if all {
            ("@astryx.tableTree.collapseAllRows", Vec::new())
        } else {
            ("@astryx.tableTree.expandAllRows", tree.expandable.clone())
        };
        Some(render_tree_toggle(
            part(cell_id, "expand-all"),
            all,
            i18n::translate(cx, label, &[]),
            move |window, cx| handler(&next, window, cx),
            self.density == TableDensity::Compact,
            t,
            window,
            cx,
        ))
    }

    /// Draws the row of column headers, taking the columns. Returns with it
    /// each resizable column's track and key, and whether it has a handle.
    fn header_row(
        &mut self,
        resize: Option<&Rc<ResizePlan>>,
        has_below: bool,
        ctx: &TablePaintCtx,
        t: &Tokens,
        window: &mut Window,
        cx: &mut App,
    ) -> (AnyElement, Vec<(usize, SharedString, bool)>) {
        let row_id = part(&self.id, "header-row");
        let mut cells = self.utility_header_cells(&row_id, has_below, ctx, cx);
        let mut resize_tracks = Vec::new();
        let flexing = self.flexing_column();
        let ranked = self.multi_sort && self.sort.len() > 1;
        let filtering = self.columns.iter().any(|c| c.filter.is_some());
        for (i, col) in mem::take(&mut self.columns).into_iter().enumerate() {
            let track = cells.len();
            let handle = resize
                .filter(|_| col.resizable && flexing != Some(i))
                .map(|plan| {
                    let label = col.header_text.clone().unwrap_or_else(|| col.key.clone());
                    render_resize_handle(plan, col.key.clone(), label, window, cx)
                });
            if col.resizable {
                resize_tracks.push((track, col.key.clone(), handle.is_some()));
            }
            let sort = col.resolved_sort_key().map(|sort_key| {
                let active = self
                    .sort
                    .iter()
                    .position(|entry| entry.sort_key == sort_key)
                    .map(|at| (self.sort[at].direction, ranked.then_some(at + 1)));
                (sort_key, active)
            });
            let cell_id: ElementId = (row_id.clone(), SharedString::from(format!("h-{i}"))).into();
            let slots = self.header_slots(&col, &cell_id, filtering, t, window, cx);
            let lead = if ctx.tree_col == Some(track) {
                self.expand_all(&cell_id, t, window, cx)
            } else {
                None
            };
            let content = match col.header_element {
                Some(element) => CellContent::Element(element),
                None => CellContent::Text(col.header_text.unwrap_or(col.key)),
            };
            cells.push(render_header_cell(
                cell_id,
                track,
                1,
                ctx.tracks.len(),
                content,
                col.align,
                lead,
                sort,
                self.on_sort_change.as_ref(),
                &self.sort,
                self.allow_unsorted,
                self.multi_sort,
                false,
                has_below,
                None,
                handle,
                slots,
                ctx,
                t,
                window,
                cx,
            ));
        }
        let row = mirror::TableRow::new(row_id, 1)
            .when_some(resize, |this, plan| this.on_hover(plan.header_hover()))
            .flex()
            .flex_row()
            .w_full()
            .map(|this| {
                if ctx.sticky.is_none() {
                    return this.children(cells);
                }
                let [top_left, top_right, ..] = ctx.corners;
                let corners = [top_left, top_right, 0.0, 0.0];
                this.child(ctx.row_cells(cells, None, None, true, corners))
            });
        let group = header_group(
            part(&self.id, "thead"),
            [row.into_any_element()],
            &StyleRefinement::default(),
        );
        (group, resize_tracks)
    }

    /// What stands where the rows would be when there are none, `loading`
    /// being whether the first ones are on their way.
    fn take_empty_state(&mut self, loading: bool, cx: &App) -> Option<AnyElement> {
        match mem::replace(&mut self.empty_state, EmptyStateMode::Hidden) {
            EmptyStateMode::Hidden => None,
            // "No data" would be wrong while the first rows load.
            EmptyStateMode::Default => (!loading).then(|| render_default_empty_state(cx)),
            EmptyStateMode::Custom(element) => Some(element),
        }
    }

    /// The row across the whole table that holds the empty state.
    fn empty_row(&self, has_header: bool, content: AnyElement) -> AnyElement {
        let row =
            mirror::TableRow::new(part(&self.id, "empty-row"), if has_header { 2 } else { 1 })
                .flex()
                .flex_row()
                .w_full()
                .child(
                    // Astryx BaseTable.tsx renders emptyState inside a bare
                    // `<td colSpan={...}>`, which carries the HTML UA 1px cell padding.
                    mirror::TableCell::new(part(&self.id, "empty-cell"), 1)
                        .w_full()
                        .p(px(1.0))
                        .child(content),
                );
        row_group(
            part(&self.id, "tbody"),
            [row.into_any_element()],
            &StyleRefinement::default(),
        )
    }
}

impl RenderOnce for Table {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        read_table_theme_targets(&t, self.density, self.striped);
        let has_sections = self.header.is_some() || self.body.is_some() || self.footer.is_some();
        let children_mode = self.columns.is_empty() && has_sections;
        let virtual_rows = if children_mode {
            None
        } else {
            self.take_virtual_rows(window, cx)
        };
        // Astryx admits loading only for flat rows (`rowModel: 'flat'`).
        let flat = !children_mode && !self.expandable && self.rows.iter().all(TableRow::is_flat);
        let load_more = self.on_load_more.take().filter(|_| flat && self.has_more);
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
        let active_columns = if has_sections { None } else { self.arrange() };
        let row_count = virtual_rows
            .as_ref()
            .map_or(self.rows.len(), |(count, _)| *count);

        let (pagination_above, pagination_below) = self
            .pagination
            .as_ref()
            .map_or((false, false), TablePagination::sides);
        // Controls beside the scroll area take its place as the container's
        // first or last child, so it neither bleeds nor rounds on that edge.
        let container = container::current(cx).map(|mut c| {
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
        let pad_inline = self.density.padding_inline(&t);
        let edges = Edges::new(container, pad_inline, &t);
        let border_width = snap_border_width(t.size.border_width, window.scale_factor());

        let header_type = TypeStyle {
            size: t.text.label.size,
            weight: t.font.weight.semibold,
            leading: t.text.label.leading,
        };
        let body_type = t.text.body;

        let utility = if children_mode {
            UtilityColumns::default()
        } else {
            UtilityColumns {
                selection: self.selectable,
                expansion: self.expandable || self.rows.iter().any(|r| r.detail.is_some()),
                status: self.status_column || self.rows.iter().any(|r| r.status.is_some()),
            }
        };
        let resize_plan = self.resize_plan(window, cx);
        let (tracks, col_aligns, table_min_width) = if children_mode {
            self.section_tracks(
                pad_inline,
                &edges,
                border_width,
                &header_type,
                &body_type,
                window,
                cx,
            )
        } else {
            self.data_tracks(utility, resize_plan.as_deref(), pad_inline, &edges, cx)
        };

        let total_cols = tracks.len();
        let scroll_handle = window
            .use_keyed_state(part(&self.id, "scroll"), cx, |_, _| ScrollHandle::new())
            .read(cx)
            .clone();
        let sticky = if children_mode {
            None
        } else {
            self.sticky(utility.count(), &scroll_handle, &t, window, cx)
        };
        let tree_col = self.tree.as_ref().map(|_| {
            let column = self
                .tree_column
                .as_ref()
                .and_then(|key| self.columns.iter().position(|c| &c.key == key))
                .unwrap_or(0);
            utility.count() + column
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
            pad_block: self.density.padding_block(&t),
            pad_inline,
            edge_inline_start: edges.inline_start,
            edge_inline_end: edges.inline_end,
            clip_top: edges.clip_top,
            clip_bottom: edges.clip_bottom,
            corners: edges.corners,
            tracks,
            col_aligns,
            utility,
            on_select_row: self.on_select_row.take(),
            on_toggle_expand: self.on_toggle_expand.take().filter(|_| !children_mode),
            on_toggle_group: self.on_toggle_group.take(),
            group_header: self.group_header.take(),
            compact: self.density == TableDensity::Compact,
            tree_col,
            tree_indent_step: self.tree_indent.step(&t),
            on_toggle_tree_row: self.on_toggle_tree_row.take(),
            tree_row_click: self.tree_row_click,
            expand_row_click: self.expand_row_click,
            sticky,
            under_rows: UnderRows::default(),
        });

        let mut resize_tracks = Vec::new();
        let (mut sections, total_aria_rows) = if children_mode {
            self.render_sections(&ctx, &t, window, cx)
        } else {
            let mut sections = Vec::new();
            if self.rows.iter().any(|row| row.group_header.is_some()) {
                sections.push(paint_under_rows(ctx.under_rows.clone()).into_any_element());
            }
            let empty_state = if row_count == 0 && self.has_data_rows {
                self.take_empty_state(loading_rows, cx)
            } else {
                None
            };
            let has_header = !self.columns.is_empty();
            if has_header {
                let has_below = row_count > 0 || empty_state.is_some();
                let plan = resize_plan.as_ref();
                let header;
                (header, resize_tracks) = self.header_row(plan, has_below, &ctx, &t, window, cx);
                sections.push(header);
            }
            if row_count > 0 {
                let body_rows = BodyRows {
                    count: row_count,
                    has_header,
                    first_aria: self
                        .row_index_start
                        .unwrap_or(if has_header { 2 } else { 1 }),
                    ctx: ctx.clone(),
                };
                let rows = if let Some((_, build)) = virtual_rows {
                    let rows_id = part(&self.id, "virtual-rows");
                    let rows = body_rows.into_virtual(rows_id, build, active_columns, cx);
                    vec![rows.into_any_element()]
                } else {
                    body_rows.render_all(mem::take(&mut self.rows), window, cx)
                };
                let id = part(&self.id, "tbody");
                sections.push(row_group(id, rows, &StyleRefinement::default()));
            } else if let Some(content) = empty_state {
                sections.push(self.empty_row(has_header, content));
            }
            // A table with neither rows nor `rows(..)` leaves its count out.
            let counted = has_header && (row_count > 0 || self.has_data_rows);
            (sections, usize::from(counted) + row_count)
        };
        let resize_overlay = resize_plan
            .filter(|_| !resize_tracks.is_empty())
            .map(|plan| {
                render_resize_overlay(&plan, &ctx, &resize_tracks, &scroll_handle, &t, window, cx)
            });
        let has_resize_overlay = resize_overlay.is_some();
        sections.extend(resize_overlay);

        let a11y_label = self
            .accessibility_label
            .unwrap_or_else(|| i18n::translate(cx, "@astryx.table.label", &[]));
        let aria_row_count = self.row_count.unwrap_or(total_aria_rows);
        let style = self.style;
        let table = base_table::Table::new(part(&self.id, "table"))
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
            .children(sections)
            .map(|mut this| {
                this.style().refine(&style);
                this
            });

        // Omit w_full() on the negative-margin scroll wrapper so Taffy's
        // flex-col stretch widens it across both inline bleed margins (matching
        // CSS `width: calc(100% + bleed_left + bleed_right)`).
        let load_more_id = part(&self.id, "load-more");
        let table_id = self.id.clone();
        let [bleed_top, bleed_right, bleed_bottom, bleed_left] = edges.bleed;
        let [top_left, top_right, bottom_right, bottom_left] = edges.corners;
        let scroll_wrapper = div()
            .id(self.id)
            .overflow_x_scroll()
            .track_scroll(&scroll_handle)
            .contain_scroll(&scroll_handle)
            .when(bleed_left > 0.0, |this| this.ml(px(-bleed_left)))
            .when(bleed_right > 0.0, |this| this.mr(px(-bleed_right)))
            .when(bleed_top > 0.0, |this| this.mt(px(-bleed_top)))
            .when(bleed_bottom > 0.0, |this| this.mb(px(-bleed_bottom)))
            .when(top_left > 0.0, |this| this.rounded_tl(px(top_left)))
            .when(top_right > 0.0, |this| this.rounded_tr(px(top_right)))
            .when(bottom_right > 0.0, |this| this.rounded_br(px(bottom_right)))
            .when(bottom_left > 0.0, |this| this.rounded_bl(px(bottom_left)))
            .child(table)
            .when_some(load_more, |this, handler| {
                this.flex().flex_col().child(load_more_surface(
                    load_more_id,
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
