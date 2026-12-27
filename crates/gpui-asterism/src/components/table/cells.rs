//! Drawing a header cell, a cell of data, and what a cell holds.

use std::rc::Rc;

use asterism_tokens::Tokens;
use gpui::{
    AnyElement, App, Bounds, ClickEvent, Corners, ElementId, HighlightStyle,
    InteractiveElement as _, IntoElement, ParentElement as _, Refineable as _, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, StyledText, Window,
    accesskit::SortDirection,
    base::{motion, motion::Transition},
    canvas, fill, point,
    prelude::FluentBuilder as _,
    px,
};

use crate::{
    AsterismStyled as _,
    aria::Aria as _,
    components::{
        Button, ButtonVariant, ElementSize, PopoverPlacement,
        focus::{ControlFocus, hover_group},
        icon::{Glyph, current_color_icon, disclosure_chevron, icon},
        nested_press::NestedPress,
        truncate::truncated_line,
        wrapped_text::{exact_text, wrapped_text},
    },
    i18n, mirror,
    mirror::div,
    theme::{ActiveTheme as _, ColorExt as _},
};

use super::{
    body::TablePaintCtx,
    options::{
        SortHandler, TableColumnAlign, TableSortDirection, TableSortEntry, TableTextOverflow,
        TableVerticalAlign, next_sort_state,
    },
    rows::{CellContent, GroupHeader, TableRowStatus},
    tree::{TREE_EXPANDER_SIZE, css_ease, strut_metrics},
};

/// `Icon` `xsm` box size (`0.75rem`, `Icon/IconSize.stylex.ts`).
pub(super) const ICON_XSM_SIZE: f32 = 12.0;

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
                TableColumnAlign::Start => this.justify_start().text_left(),
                TableColumnAlign::Center => this.justify_center().text_center(),
                TableColumnAlign::End => this.justify_end().text_right(),
            })
            .child(el)
            .into_any_element(),
    }
}

/// Renders a row status indicator (semantic icon or colored dot).
/// Astryx `useTableRowStatus.tsx` renders icon signifiers at `size="xsm"` (12px)
/// and resolves named `blue` custom markers to `--color-icon-blue`.
pub(super) fn render_row_status(status: TableRowStatus, t: &Tokens, cx: &App) -> AnyElement {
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
pub(super) struct HeaderSlots {
    pub(super) after: Option<AnyElement>,
    pub(super) below: Option<AnyElement>,
    pub(super) group: Option<SharedString>,
    pub(super) name: Option<SharedString>,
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
pub(super) fn render_header_cell(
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
        .map(|this| match align {
            TableColumnAlign::Start => this.text_left(),
            TableColumnAlign::Center => this.text_center(),
            TableColumnAlign::End => this.text_right(),
        })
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
pub(super) fn render_data_cell(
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
pub(super) fn render_utility_cell(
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
pub(super) fn render_group_header(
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
