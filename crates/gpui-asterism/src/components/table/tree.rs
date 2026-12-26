//! Rows with rows of their own (`useTableTreeData`).

use asterism_tokens::{Tokens, TypeStyle};
use gpui::{
    AnyElement, App, ElementId, InteractiveElement as _, IntoElement, ParentElement as _, Role,
    SharedString, StatefulInteractiveElement as _, Styled, Window,
    base::{TestSupportExt as _, motion, motion::Transition},
    prelude::FluentBuilder as _,
    px,
};

use crate::{
    aria::read_as,
    components::{
        chrome_line::ChromeLine, focus::ControlFocus, icon::disclosure_chevron,
        wrapped_text::wrapped_text,
    },
    i18n,
    mirror::div,
    theme::{ActiveTheme as _, ColorExt as _},
};

use super::{
    body::TablePaintCtx,
    cells::ICON_XSM_SIZE,
    options::TableTextOverflow,
    rows::{CellContent, TableRow, TreeMeta},
};

/// A tree row's expander button and a leaf's spacer, turning its chevron in
/// 150ms (`useTableTreeData.tsx`).
pub(super) const TREE_EXPANDER_SIZE: f32 = 24.0;

const TREE_CHEVRON_TURN: std::time::Duration = std::time::Duration::from_millis(150);

/// What a tree table's expand-all control reads: every expandable row and
/// whether all of them are expanded.
pub(super) struct TreeState {
    pub(super) expandable: Vec<SharedString>,
    pub(super) all_expanded: bool,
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
pub(super) fn expandable_tree_keys(rows: &[TableRow], out: &mut Vec<SharedString>) {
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
pub(super) fn flatten_tree(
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
pub(super) fn strut_metrics(style: &TypeStyle, window: &Window) -> (f32, f32) {
    let baseline = ChromeLine::inherited(style, window).baseline;
    (baseline, style.line_height() - baseline)
}

/// A tree row's expander, or the header's expand-all toggle: a 24px ghost
/// button whose chevron turns down while open (`useTableTreeData.tsx`).
pub(super) fn render_tree_toggle(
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
pub(super) fn render_tree_cell(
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::{Table, TableColumn};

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
    fn flat_rows_with_no_expandable_row_stay_plain() {
        let mut table = Table::new("t")
            .column(TableColumn::new("a", "A"))
            .rows([TableRow::new("a").has_sub_rows(false), TableRow::new("b")]);
        table.arrange();
        assert!(table.tree.is_none());
        assert!(table.rows.iter().all(|r| r.tree.is_none()));
    }
}
