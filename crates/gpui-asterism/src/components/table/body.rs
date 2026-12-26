//! Drawing a table's rows.

use std::{cell::RefCell, rc::Rc};

use asterism_tokens::{Color, Tokens, TypeStyle};
use gpui::{
    AnyElement, App, ClickEvent, ContentMask, ElementId, Hsla, InteractiveElement as _,
    IntoElement, PaintQuad, ParentElement as _, Pixels, Refineable as _, Role, SharedString,
    StatefulInteractiveElement as _, Styled, Window, base::motion, canvas,
    prelude::FluentBuilder as _, px, relative,
};

use crate::{
    AsterismStyled as _,
    components::{
        Checkbox, ControlSize, Tooltip,
        focus::ControlFocus,
        icon::{disclosure_chevron, turned},
        nested_press::NestedPress,
        unfold::{Unfold, layout_transition},
        virtual_rows::VirtualRows,
        wrapped_text::wrapped_content,
    },
    i18n, mirror,
    mirror::div,
    theme::{ActiveTheme as _, ColorExt as _},
};

use super::{
    BuildRow, GroupHeaderRenderer, GroupToggleHandler, RowToggleHandler,
    cells::{
        HeaderSlots, ICON_XSM_SIZE, render_data_cell, render_group_header, render_header_cell,
        render_row_status, render_utility_cell,
    },
    columns::{EXPANSION_COLUMN_WIDTH, SELECTION_COLUMN_WIDTH, TrackWidth, UtilityColumns},
    options::{TableColumnAlign, TableDividers, TableTextOverflow, TableVerticalAlign},
    render::part,
    rows::TableRow,
    sticky::{RowCells, Sticky},
    tree::{render_tree_cell, strut_metrics},
};

/// Shared styling parameters computed once per table render.
pub(super) struct TablePaintCtx {
    pub(super) table_id: ElementId,
    pub(super) dividers: TableDividers,
    pub(super) striped: bool,
    pub(super) hover: bool,
    pub(super) vertical_align: TableVerticalAlign,
    pub(super) text_overflow: TableTextOverflow,
    pub(super) auto_layout: bool,
    pub(super) animated_layout: bool,
    pub(super) border_width: f32,
    pub(super) border_color: Color,
    pub(super) header_type: TypeStyle,
    pub(super) body_type: TypeStyle,
    pub(super) text_primary: Color,
    pub(super) text_secondary: Color,
    pub(super) stripe_bg: Color,
    pub(super) hover_bg: Color,
    pub(super) selected_bg: Color,
    pub(super) selection_highlight: bool,
    pub(super) pad_block: f32,
    pub(super) pad_inline: f32,
    pub(super) edge_inline_start: f32,
    pub(super) edge_inline_end: f32,
    pub(super) clip_top: f32,
    pub(super) clip_bottom: f32,
    /// The container corners a bleeding table takes.
    pub(super) corners: [f32; 4],
    pub(super) tracks: Vec<TrackWidth>,
    pub(super) col_aligns: Vec<TableColumnAlign>,
    pub(super) utility: UtilityColumns,
    pub(super) on_select_row: Option<RowToggleHandler>,
    pub(super) on_toggle_expand: Option<RowToggleHandler>,
    pub(super) on_toggle_group: Option<GroupToggleHandler>,
    pub(super) group_header: Option<GroupHeaderRenderer>,
    pub(super) compact: bool,
    /// The track that carries a tree's indent and expanders.
    pub(super) tree_col: Option<usize>,
    pub(super) tree_indent_step: f32,
    pub(super) on_toggle_tree_row: Option<RowToggleHandler>,
    pub(super) tree_row_click: bool,
    pub(super) expand_row_click: bool,
    /// The pinned runs (`useTableStickyColumns`).
    pub(super) sticky: Option<Sticky>,
    pub(super) under_rows: UnderRows,
}

/// Fills that reach under the divider of the row above theirs: each frame
/// the rows leave them here for `paint_under_rows`, which comes first.
pub(super) type UnderRows = Rc<RefCell<Vec<(ContentMask<Pixels>, PaintQuad)>>>;

pub(super) fn paint_under_rows(fills: UnderRows) -> impl IntoElement {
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
    /// Whether a divider runs under `row`, or under its open detail, for the
    /// row that comes next.
    fn has_border_below(&self, row: &TableRow, is_last: bool) -> bool {
        row.is_header_row
            || row.group_header.is_some()
            || (self.dividers.has_rows() && (!is_last || (row.expanded && row.detail.is_some())))
    }

    /// The corners a row takes there.
    fn corners_at(&self, place: &RowPlace) -> [f32; 4] {
        let [top_left, top_right, bottom_right, bottom_left] = self.corners;
        let at = |edge: bool, corner: f32| if edge { corner } else { 0.0 };
        [
            at(place.is_top, top_left),
            at(place.is_top, top_right),
            at(place.is_bottom, bottom_right),
            at(place.is_bottom, bottom_left),
        ]
    }

    /// How far the selection column's checkbox sits past its cell's middle,
    /// centered as the table's wider outer padding has it.
    pub(super) fn selection_shift(&self) -> f32 {
        ((self.edge_inline_start - self.pad_inline) * 0.5).max(0.0)
    }

    pub(super) fn cell_pad_inline(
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
    pub(super) fn cell_pad_block(&self, trim_top: bool, trim_bottom: bool) -> [f32; 2] {
        self.trimmed_pad(self.pad_block, trim_top, trim_bottom)
    }

    /// `pad` above and below, less what the container's border takes of it at
    /// the table's edges.
    pub(super) fn trimmed_pad(&self, pad: f32, trim_top: bool, trim_bottom: bool) -> [f32; 2] {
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
    pub(super) fn place_cell<E: Styled + IntoElement>(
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
    pub(super) fn row_cells(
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

    pub(super) fn apply_track<E: Styled>(&self, el: E, col_start: usize, col_span: usize) -> E {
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

/// The columns a table's settings leave, as positions among all `count`.
pub(super) struct ActiveColumns {
    pub(super) count: usize,
    pub(super) picks: Vec<usize>,
}

impl ActiveColumns {
    pub(super) fn pick<T>(&self, items: &mut Vec<T>) {
        let mut all: Vec<Option<T>> = std::mem::take(items).into_iter().map(Some).collect();
        items.extend(self.picks.iter().filter_map(|&i| all[i].take()));
    }

    pub(super) fn arrange(&self, row: &mut TableRow) {
        // A row whose cells span columns keeps its own layout.
        if row.cells.len() == self.count && row.cells.iter().all(|c| c.col_span <= 1) {
            self.pick(&mut row.cells);
        }
    }
}

/// What the body rows of a data-driven table share.
pub(super) struct BodyRows {
    pub(super) count: usize,
    pub(super) has_header: bool,
    /// The first row's ARIA index.
    pub(super) first_aria: usize,
    pub(super) ctx: Rc<TablePaintCtx>,
}

impl BodyRows {
    /// Draws `rows`, which are all of them.
    pub(super) fn render_all(
        &self,
        rows: Vec<TableRow>,
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<AnyElement> {
        let mut out = Vec::with_capacity(rows.len());
        let mut above_has_border = self.has_header;
        for (index, row) in rows.into_iter().enumerate() {
            let has_border = self.ctx.has_border_below(&row, index + 1 == self.count);
            out.extend(self.render(index, row, above_has_border, window, cx));
            above_has_border = has_border;
        }
        out
    }

    fn render(
        &self,
        index: usize,
        row: TableRow,
        above_has_border: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<AnyElement> {
        let is_last = index + 1 == self.count;
        let place = RowPlace {
            index,
            aria_index: self.first_aria + index,
            above_has_border,
            is_top: !self.has_header && index == 0,
            is_bottom: is_last,
            is_last,
        };
        render_row(row, &place, &self.ctx, &cx.tokens(), window, cx)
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
    pub(super) fn into_virtual(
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

/// Draws the rows of a table given as sections, one section after another.
pub(super) struct SectionRows<'a> {
    ctx: &'a TablePaintCtx,
    next_aria: usize,
    above_has_border: bool,
}

impl<'a> SectionRows<'a> {
    /// `first_aria` is the first row's ARIA index.
    pub(super) fn new(first_aria: usize, ctx: &'a TablePaintCtx) -> Self {
        Self {
            ctx,
            next_aria: first_aria,
            above_has_border: false,
        }
    }

    /// Draws the next section, told whether others have rows above and
    /// below it.
    pub(super) fn render(
        &mut self,
        rows: Vec<TableRow>,
        has_rows_above: bool,
        has_rows_below: bool,
        t: &Tokens,
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<AnyElement> {
        let count = rows.len();
        let mut out = Vec::with_capacity(count);
        for (index, row) in rows.into_iter().enumerate() {
            let is_last = index + 1 == count;
            let has_border = self.ctx.has_border_below(&row, is_last);
            let place = RowPlace {
                index,
                aria_index: self.next_aria,
                above_has_border: self.above_has_border,
                is_top: !has_rows_above && index == 0,
                is_bottom: is_last && !has_rows_below,
                is_last,
            };
            out.extend(render_row(row, &place, self.ctx, t, window, cx));
            self.above_has_border = has_border;
            self.next_aria += 1;
        }
        out
    }

    /// The ARIA index of the last row drawn.
    pub(super) fn last_aria(&self) -> usize {
        self.next_aria.saturating_sub(1)
    }
}

/// Where a row stands in its table.
struct RowPlace {
    /// Its position in its section.
    index: usize,
    aria_index: usize,
    above_has_border: bool,
    /// Whether it is the table's first row, and its last.
    is_top: bool,
    is_bottom: bool,
    /// Whether it is its section's last row.
    is_last: bool,
}

/// The checkbox that selects a row. A click on it, even a disabled one, does
/// not toggle a row that does so on click (`row_clicks`).
fn selection_box(
    row: &TableRow,
    row_id: &ElementId,
    row_clicks: bool,
    ctx: &TablePaintCtx,
    cx: &App,
) -> AnyElement {
    let label = match &row.selection_label {
        Some(label) => i18n::translate(
            cx,
            "@astryx.table.selection.selectRowNamed",
            &[("label", label.clone().into())],
        ),
        None => i18n::translate(cx, "@astryx.table.selection.selectRow", &[]),
    };
    let row_key = row.key.clone();
    let checkbox = Checkbox::new(part(row_id, "select"), label)
        .size(ControlSize::Sm)
        .label_hidden(true)
        .checked(row.selected)
        .disabled(row.selection_disabled)
        .when_some(ctx.on_select_row.clone(), |this, handler| {
            this.on_change(move |next, window, cx| handler(&(row_key.clone(), *next), window, cx))
        });
    if !row_clicks {
        return checkbox.into_any_element();
    }
    div()
        .id(part(row_id, "select-guard"))
        .flex()
        .on_click(|_, _, cx| cx.stop_propagation())
        .child(checkbox)
        .into_any_element()
}

/// The chevron that opens or closes a row's detail.
fn expand_button(
    row: &TableRow,
    row_id: &ElementId,
    ctx: &TablePaintCtx,
    t: &Tokens,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let id = part(row_id, "expand");
    let focus = ControlFocus::new(&id, false, window, cx);
    let icons = cx.theme().astryx().icons;
    let size = t.space.s6.min(EXPANSION_COLUMN_WIDTH);
    let degrees = turned(
        part(row_id, "expand-chevron"),
        if row.expanded { 90.0 } else { 0.0 },
        window,
        cx,
    );
    let row_key = row.key.clone();
    let next_expanded = !row.expanded;
    let label = match (row.expanded, &row.selection_label) {
        (true, Some(label)) => i18n::translate(
            cx,
            "@astryx.tableRowExpansion.collapseRowNamed",
            &[("label", label.clone().into())],
        ),
        (false, Some(label)) => i18n::translate(
            cx,
            "@astryx.tableRowExpansion.expandRowNamed",
            &[("label", label.clone().into())],
        ),
        (true, None) => i18n::translate(cx, "@astryx.tableRowExpansion.collapseRow", &[]),
        (false, None) => i18n::translate(cx, "@astryx.tableRowExpansion.expandRow", &[]),
    };
    // Astryx `useTableRowExpansion.tsx`: the chevron `<button>` is
    // `inline-flex` aligned on its 12px `glyphBox` bottom baseline
    // inside the body line box. When the body font's descent + half-
    // leading extends further below the baseline than `(size - 12)/2`,
    // the line box extends below the button by that overhang.
    let (_, strut_below) = strut_metrics(&ctx.body_type, window);
    let baseline_overhang = (strut_below - (size - ICON_XSM_SIZE) * 0.5).max(0.0);

    div()
        .id(id)
        .relative()
        .track_focus(&focus.handle.clone().tab_stop(true))
        .role(Role::Button)
        .aria_label(label)
        .aria_expanded(row.expanded)
        .size(px(size))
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
        .when_some(ctx.on_toggle_expand.clone(), |this, handler| {
            this.on_click(move |_, window, cx| {
                cx.stop_propagation();
                handler(&(row_key.clone(), next_expanded), window, cx);
            })
        })
        .child(disclosure_chevron(icons, ICON_XSM_SIZE, degrees))
        .children(focus.ring(t, t.focus.outline_color, t.radius.inner, 0.0))
        .into_any_element()
}

/// The icon of a row's status, which its label names.
fn status_mark(row: &TableRow, row_id: &ElementId, t: &Tokens, cx: &App) -> Option<AnyElement> {
    let icon = render_row_status(row.status?, t, cx);
    let Some(label) = row.status_label.clone() else {
        return Some(icon);
    };
    let icon = div()
        .id(part(row_id, "status"))
        .role(Role::Image)
        .aria_label(label.clone())
        .child(icon);
    Some(
        Tooltip::new(part(row_id, "status-tooltip"), icon)
            .content(label)
            .into_any_element(),
    )
}

/// The panel under an expanded row, `shown` from 0 (folded) to 1.
fn detail_panel(
    detail: AnyElement,
    row_id: &ElementId,
    shown: f32,
    place: &RowPlace,
    ctx: &TablePaintCtx,
    t: &Tokens,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let id = part(row_id, "detail");
    let width = |has_column: bool, width: f32| if has_column { width } else { 0.0 };
    let indent = width(ctx.utility.selection, SELECTION_COLUMN_WIDTH)
        + width(ctx.utility.expansion, EXPANSION_COLUMN_WIDTH);
    // Astryx `useTableRowExpansion.tsx`: `expandedCell` uses `spacing-4`
    // block padding and `spacing-5` inline-end padding.
    let [pad_top, pad_bottom] = ctx.trimmed_pad(t.space.s4, false, place.is_bottom);
    let panel = div()
        .id(id.clone())
        .w_full()
        .pt(px(pad_top))
        .pb(px(pad_bottom))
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
        Unfold::faded(&id, shown, panel, window, cx)
            .spills_open()
            .into_any_element()
    } else {
        panel.into_any_element()
    };
    // The row under a folded panel is trimmed, one over a panel is not:
    // the panel takes the difference back as it folds.
    let [untrimmed, trimmed] =
        [false, place.is_bottom].map(|trim| ctx.cell_pad_block(false, trim)[1]);
    let folded = (untrimmed - trimmed) * (1.0 - shown);
    let [_, _, bottom_right, bottom_left] = ctx.corners_at(place);
    // The divider stays out of the fold, which would clip it.
    div()
        .w_full()
        .when(bottom_right > 0.0, |this| this.rounded_br(px(bottom_right)))
        .when(bottom_left > 0.0, |this| this.rounded_bl(px(bottom_left)))
        .when(folded > 0.0, |this| this.mb(px(-folded)))
        .when(ctx.dividers.has_rows() && !place.is_last, |this| {
            this.border_b(px(ctx.border_width))
                .border_color(ctx.border_color.hsla())
        })
        .child(panel)
        .into_any_element()
}

/// Renders one row (header, body, or footer) plus its optional expanded detail panel.
fn render_row(
    mut row: TableRow,
    place: &RowPlace,
    ctx: &TablePaintCtx,
    t: &Tokens,
    window: &mut Window,
    cx: &mut App,
) -> Vec<AnyElement> {
    let &RowPlace {
        index,
        aria_index: aria_row_index,
        above_has_border,
        is_top: is_top_row,
        is_bottom: is_bottom_row,
        is_last: is_last_in_section,
    } = place;
    let row_corners = ctx.corners_at(place);
    let total_cols = ctx.tracks.len();
    let is_header = row.is_header_row;
    let is_even = index % 2 == 1;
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

    let mut rendered_cells: Vec<AnyElement> = Vec::with_capacity(total_cols);
    let mut col_cursor = 0;
    let tree_toggles = !is_header
        && ctx.tree_row_click
        && ctx.on_toggle_tree_row.is_some()
        && row.tree.is_some_and(|meta| meta.has_children);
    let detail_toggles =
        !is_header && ctx.expand_row_click && ctx.on_toggle_expand.is_some() && row.expandable;
    let row_clicks = tree_toggles || detail_toggles;

    let utility = if is_header {
        UtilityColumns::default()
    } else {
        ctx.utility
    };
    let utility_cells = [
        utility.selection.then(|| {
            let select = row
                .selectable
                .then(|| selection_box(&row, &row_id, row_clicks, ctx, cx));
            ("sel-cell", ctx.selection_shift(), select)
        }),
        utility.expansion.then(|| {
            let expands =
                row.expandable && (row.detail.is_some() || ctx.on_toggle_expand.is_some());
            let expand = expands.then(|| expand_button(&row, &row_id, ctx, t, window, cx));
            ("exp-cell", 0.0, expand)
        }),
        utility
            .status
            .then(|| ("status-cell", 0.0, status_mark(&row, &row_id, t, cx))),
    ];
    for (name, shift, content) in utility_cells.into_iter().flatten() {
        rendered_cells.push(render_utility_cell(
            part(&row_id, name),
            col_cursor,
            total_cols,
            false,
            row_bottom_border,
            trim_top,
            trim_bottom,
            shift,
            content,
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
                !is_bottom_row,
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
            .then(|| ctx.on_toggle_expand.clone())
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
        .when(utility.selection && row.selected, |this| {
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
        out.push(detail_panel(
            detail,
            &row_id,
            panel_shown,
            place,
            ctx,
            t,
            window,
            cx,
        ));
    }

    out
}

#[cfg(test)]
mod tests {
    use crate::components::{Table, TableColumn, TableRow, table::rows::CellContent};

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
}
