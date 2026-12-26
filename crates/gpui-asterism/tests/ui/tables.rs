//! `Table`.

use std::{
    cell::{Cell, RefCell},
    collections::BTreeSet,
    rc::Rc,
};

use gpui_asterism::{
    ActiveTheme as _, AnyElement, Button, Card, ColorExt as _, ColumnWidth,
    InteractiveElement as _, IntoElement, Modifiers, MouseButton, ParentElement as _, Role,
    ScrollDelta, ScrollEvent, ScrollHandle, SharedString, StatefulInteractiveElement as _,
    Styled as _, Table, TableCell, TableColumn, TableDensity, TableDividers, TableLoadTrigger,
    TableRow, TableRowStatus, TableSelectionToolbar, TableSortEntry, TableTextOverflow,
    TestAppContext, Text, VisualTestContext, div, point, px, test::TestQueryExt as _,
};

use crate::common::*;

#[gpui::test]
fn the_selection_toolbar_clears_and_hides_without_a_selection(cx: &mut TestAppContext) {
    let selected = Rc::new(Cell::new(3usize));
    let cx = mount_in_root(cx, {
        let selected = selected.clone();
        move || {
            div()
                .w(px(400.0))
                .child(
                    TableSelectionToolbar::new("bulk", selected.get())
                        .start(Button::new("archive", "Archive"))
                        .on_clear({
                            let selected = selected.clone();
                            move |_, _, _| selected.set(0)
                        }),
                )
                .into_any_element()
        }
    });
    let painted = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            window.rendered_scene().quads.len()
        })
    };
    let shown = painted(cx);
    // Tab reaches Archive, Right the clear button.
    press(cx, "tab");
    press(cx, "right");
    press(cx, "enter");
    assert_eq!(selected.get(), 0, "the clear button clears the selection");
    let hidden = painted(cx);
    assert!(
        hidden < shown,
        "nothing paints without a selection ({hidden} vs {shown})"
    );
}

#[gpui::test]
fn table_sort_header_cycles_and_supports_shift_multi_sort(cx: &mut TestAppContext) {
    let sort = Rc::new(RefCell::new(Vec::<TableSortEntry>::new()));
    let cx = mount_in_root(cx, {
        let sort = sort.clone();
        move || {
            let current = sort.borrow().clone();
            let s = sort.clone();
            div()
                .w(px(300.0))
                .child(
                    Table::new("sort-tbl")
                        .columns([
                            TableColumn::new("name", "Name")
                                .width(ColumnWidth::pixel(150.0))
                                .sortable(true),
                            TableColumn::new("role", "Role")
                                .width(ColumnWidth::pixel(150.0))
                                .sortable(true),
                        ])
                        .sort(current)
                        .multi_sort(true)
                        .on_sort_change(move |next, _, _| {
                            *s.borrow_mut() = next.to_vec();
                        })
                        .rows([TableRow::new("r1")
                            .cells([TableCell::text("Ada"), TableCell::text("Engineer")])]),
                )
                .into_any_element()
        }
    });

    // Clicking the first sortable header cycles: none -> ascending -> descending -> none.
    click(cx, 40.0, 18.0);
    assert_eq!(
        *sort.borrow(),
        vec![TableSortEntry::ascending("name")],
        "first click sorts ascending"
    );

    click(cx, 40.0, 18.0);
    assert_eq!(
        *sort.borrow(),
        vec![TableSortEntry::descending("name")],
        "second click flips to descending"
    );

    // Shift-clicking the second sortable header appends a secondary sort key.
    cx.simulate_mouse_move(point(px(200.0), px(18.0)), None, Modifiers::shift());
    cx.simulate_mouse_down(
        point(px(200.0), px(18.0)),
        MouseButton::Left,
        Modifiers::shift(),
    );
    cx.simulate_mouse_up(
        point(px(200.0), px(18.0)),
        MouseButton::Left,
        Modifiers::shift(),
    );
    cx.run_until_parked();
    assert_eq!(
        *sort.borrow(),
        vec![
            TableSortEntry::descending("name"),
            TableSortEntry::ascending("role"),
        ],
        "shift-click adds a secondary sort entry"
    );

    // Plain click on "name" clears multi-sort and transitions descending -> unsorted.
    click(cx, 40.0, 18.0);
    assert!(
        sort.borrow().is_empty(),
        "third click clears sort when allow_unsorted"
    );

    // A press on a label sorts without focusing anything; the Sort buttons
    // are the tab stops. Tab reaches "name"'s, and Enter steps its cycle.
    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(*sort.borrow(), vec![TableSortEntry::ascending("name")]);

    // A click on a Sort button sorts once, not once for the button and
    // again for the label row around it.
    let button = cx.update(|window, _| window.find_all_by_role(Role::Button)[1].bounds());
    let center = button.center();
    click(cx, center.x.into(), center.y.into());
    assert_eq!(*sort.borrow(), vec![TableSortEntry::ascending("role")]);
}

#[gpui::test]
fn table_selection_checkboxes_report_row_and_select_all_changes(cx: &mut TestAppContext) {
    let selected = Rc::new(RefCell::new(Vec::<SharedString>::new()));
    let cx = mount_in_root(cx, {
        let selected = selected.clone();
        move || {
            let sel_now = selected.borrow().clone();
            let s_row = selected.clone();
            let s_all = selected.clone();
            div()
                .w(px(320.0))
                .child(
                    Table::new("sel-tbl")
                        .selectable(true)
                        .columns([TableColumn::new("name", "Name")])
                        .on_select_row(move |(key, next), _, _| {
                            let mut v = s_row.borrow_mut();
                            if *next {
                                if !v.contains(key) {
                                    v.push(key.clone());
                                }
                            } else {
                                v.retain(|k| k != key);
                            }
                        })
                        .on_select_all(move |next_all, _, _| {
                            let mut v = s_all.borrow_mut();
                            if *next_all {
                                *v = vec!["r1".into(), "r2".into()];
                            } else {
                                v.clear();
                            }
                        })
                        .rows([
                            TableRow::new("r1")
                                .selected(sel_now.iter().any(|k| k == "r1"))
                                .cells([TableCell::text("Ada")]),
                            TableRow::new("r2")
                                .selected(sel_now.iter().any(|k| k == "r2"))
                                .cells([TableCell::text("Alan")]),
                        ]),
                )
                .into_any_element()
        }
    });

    // First body row's checkbox sits inside the leading 36px selection column (y ~ 55px).
    click(cx, 18.0, 55.0);
    assert_eq!(*selected.borrow(), vec![SharedString::from("r1")]);

    // Header select-all checkbox sits at (18, 18) and selects every row.
    click(cx, 18.0, 18.0);
    assert_eq!(
        *selected.borrow(),
        vec![SharedString::from("r1"), SharedString::from("r2")]
    );

    // Clicking select-all again when all rows are selected clears selection.
    click(cx, 18.0, 18.0);
    assert!(selected.borrow().is_empty());
}

#[gpui::test]
fn virtual_table_rows_look_like_the_others(cx: &mut TestAppContext) {
    let columns = || ["a", "b", "c"].map(|key| TableColumn::new(key, key));
    let row = |i: usize| {
        let row = TableRow::new(format!("row-{i}"))
            // Tests paint no text: a box of its own width tells a row.
            .cell(TableCell::new(
                div().w(px(i as f32 / 2.0)).h(px(8.0)).bg(gpui::red()),
            ))
            .cell(format!("Row {i}"))
            .cell(TableCell::new(div().size(px(6.0)).bg(gpui::blue())))
            .selected(i % 5 == 3)
            .label(format!("Row {i}"));
        if i % 7 == 2 {
            row.status(TableRowStatus::Success)
        } else {
            row
        }
    };
    let styles: [(&str, Rc<dyn Fn(Table) -> AnyElement>); 6] = [
        (
            "plain",
            Rc::new(move |table| table.columns(columns()).into_any_element()),
        ),
        (
            "striped, no dividers",
            Rc::new(move |table| {
                table
                    .columns(columns())
                    .dividers(TableDividers::None)
                    .striped(true)
                    .into_any_element()
            }),
        ),
        (
            "grid, no header",
            Rc::new(|table| table.dividers(TableDividers::Grid).into_any_element()),
        ),
        (
            "in a card",
            Rc::new(move |table| {
                let table = table
                    .columns(columns())
                    .density(TableDensity::Compact)
                    .selectable(true)
                    .active_columns(["c", "a"]);
                Card::new().child(table).into_any_element()
            }),
        ),
        (
            "in a card, no header",
            Rc::new(|table| Card::new().child(table).into_any_element()),
        ),
        (
            "sticky",
            Rc::new(move |table| {
                table
                    .columns(columns().map(|column| column.width(ColumnWidth::pixel(180.0))))
                    .striped(true)
                    .sticky_start_columns(["a"])
                    .sticky_end_columns(["c"])
                    .into_any_element()
            }),
        ),
    ];
    let handle = ScrollHandle::new();
    let (style, is_virtual) = (
        Rc::new(RefCell::new(styles[0].1.clone())),
        Rc::new(Cell::new(false)),
    );
    let cx = mount(cx, {
        let (handle, style, is_virtual) = (handle.clone(), style.clone(), is_virtual.clone());
        move || {
            let table = Table::new("rows")
                .text_overflow(TableTextOverflow::Truncate)
                .status_column(true);
            let table = if is_virtual.get() {
                table
                    .virtual_rows(120, move |i, _, _| row(i))
                    .some_selected(true)
            } else {
                table.rows((0..120).map(row))
            };
            scrolled(&handle, style.borrow()(table))
        }
    });
    for (name, build) in styles {
        *style.borrow_mut() = build;
        assert_virtual_rows_match(name, cx, &handle, &is_virtual);
    }
}

#[gpui::test]
fn a_virtual_table_builds_the_rows_in_view_and_the_focused_one(cx: &mut TestAppContext) {
    let (handle, built) = (ScrollHandle::new(), Rc::new(RefCell::new(BTreeSet::new())));
    let picks = Rc::new(RefCell::new(Vec::<String>::new()));
    let all = Rc::new(Cell::new(false));
    let cx = mount_in_root(cx, {
        let (handle, built) = (handle.clone(), built.clone());
        let (picks, all) = (picks.clone(), all.clone());
        move || {
            let (built, picks) = (built.clone(), picks.clone());
            let (is_all, all) = (all.get(), all.clone());
            let table = Table::new("rows")
                .columns([TableColumn::new("name", "Name")])
                .all_selected(is_all)
                .on_select_all(move |next, _, _| all.set(*next))
                .on_select_row(move |(key, _), _, _| picks.borrow_mut().push(key.to_string()))
                .virtual_rows(10_000, move |i, _, _| {
                    built.borrow_mut().insert(i);
                    TableRow::new(i.to_string()).cell(format!("Row {i}"))
                });
            scrolled(&handle, table)
        }
    });
    let frame = |cx: &mut VisualTestContext| {
        built.borrow_mut().clear();
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
        built.borrow().iter().copied().collect::<Vec<_>>()
    };
    let rows = frame(cx);
    assert_eq!(rows[0], 0);
    assert!(rows.len() < 12, "{rows:?}");

    // The select-all box shows the state it is given.
    click(cx, 18.0, 18.0);
    assert!(all.get());
    frame(cx);
    click(cx, 18.0, 18.0);
    assert!(!all.get());

    // Tab goes on to the rows' own boxes, past the view, which follows.
    for _ in 0..30 {
        press(cx, "tab");
    }
    press(cx, "space");
    assert_eq!(*picks.borrow(), ["29"]);
    assert!(handle.offset().y < px(0.0), "the view followed the focus");

    // The focused row stays, and works, however far it is scrolled.
    handle.set_offset(point(px(0.0), px(-100_000.0)));
    let rows = frame(cx);
    // The first row is built to measure the others by.
    assert_eq!(rows[..2], [0, 29]);
    assert!(rows[2] > 1000 && rows.len() < 20, "{rows:?}");
    press(cx, "space");
    assert_eq!(*picks.borrow(), ["29", "29"]);

    // A click reaches the row under the pointer.
    handle.set_offset(point(px(0.0), px(-100_000.0)));
    let rows = frame(cx);
    let height = f32::from(handle.max_offset().y + px(200.0)) / 10_000.0;
    let row = |y: f32| ((100_000.0 + y) / height) as usize;
    assert!(rows.contains(&row(100.0)));
    click(cx, 18.0, 100.0);
    let clicked: usize = picks.borrow().last().unwrap().parse().unwrap();
    assert!(
        clicked.abs_diff(row(100.0)) <= 1,
        "{clicked}, {}",
        row(100.0)
    );
}

#[gpui::test]
fn a_table_of_uneven_rows_builds_all_its_virtual_rows(cx: &mut TestAppContext) {
    fn row(i: usize) -> TableRow {
        let marker = div().w(px(i as f32)).h(px(8.0)).bg(gpui::red());
        TableRow::new(i.to_string()).cell(TableCell::new(marker))
    }
    type Kind = (&'static str, fn(Table) -> Table, fn(usize) -> TableRow);
    let kinds: [Kind; 3] = [
        (
            "expandable",
            |table| table.expandable(true),
            |i| {
                let detail = div().w(px(50.0)).h(px(50.0)).bg(gpui::blue());
                // The first row alone does not tell it is one.
                if i == 1 {
                    row(i).expanded(true).detail(detail)
                } else {
                    row(i)
                }
            },
        ),
        (
            "grouped",
            |table| table,
            |i| row(i).group(if i.is_multiple_of(2) { "even" } else { "odd" }),
        ),
        (
            "nested",
            |table| {
                table
                    .on_toggle_tree_row(|_, _, _| {})
                    .expanded_tree_rows(["1"])
            },
            |i| {
                if i == 1 {
                    row(i).sub_rows([row(200)])
                } else {
                    row(i)
                }
            },
        ),
    ];
    let handle = ScrollHandle::new();
    let (kind, is_virtual) = (Rc::new(Cell::new(kinds[0])), Rc::new(Cell::new(false)));
    let cx = mount(cx, {
        let (handle, kind, is_virtual) = (handle.clone(), kind.clone(), is_virtual.clone());
        move || {
            let (_, build, row) = kind.get();
            let table = Table::new("rows").columns([TableColumn::new("name", "Name")]);
            let table = if is_virtual.get() {
                table.virtual_rows(60, move |i, _, _| row(i))
            } else {
                table.rows((0..60).map(row))
            };
            scrolled(&handle, build(table))
        }
    });
    for now in kinds {
        kind.set(now);
        assert_virtual_rows_match(now.0, cx, &handle, &is_virtual);
    }
}

#[gpui::test]
fn a_virtual_table_with_no_rows_shows_its_empty_state(cx: &mut TestAppContext) {
    let painted = Rc::new(Cell::new(false));
    mount(cx, {
        let painted = painted.clone();
        move || {
            let painted = painted.clone();
            Table::new("rows")
                .columns([TableColumn::new("name", "Name")])
                .virtual_rows(0, |_, _, _| unreachable!())
                .empty_state(gpui_asterism::canvas(
                    move |_, _, _| painted.set(true),
                    |_, _, _, _| {},
                ))
                .into_any_element()
        }
    });
    assert!(painted.get());
}

#[gpui::test]
fn table_expansion_toggle_reports_expand_and_shows_detail(cx: &mut TestAppContext) {
    let expanded = Rc::new(Cell::new(false));
    let detail_painted = Rc::new(Cell::new(false));
    let cx = mount_in_root(cx, {
        let expanded = expanded.clone();
        let detail_painted = detail_painted.clone();
        move || {
            let exp = expanded.clone();
            let painted = detail_painted.clone();
            let is_exp = expanded.get();
            div()
                .w(px(320.0))
                .child(
                    Table::new("exp-tbl")
                        .expandable(true)
                        .columns([TableColumn::new("name", "Name")])
                        .on_toggle_expand(move |(_key, next), _, _| {
                            exp.set(*next);
                        })
                        .rows([TableRow::new("r1")
                            .expanded(is_exp)
                            .detail(
                                div()
                                    .on_children_prepainted(move |_, _, _| painted.set(true))
                                    .child(Text::new("Row detail body")),
                            )
                            .cells([TableCell::text("Ada")])]),
                )
                .into_any_element()
        }
    });

    assert!(!expanded.get());
    assert!(!detail_painted.get(), "detail is hidden while collapsed");

    // Expansion chevron button sits in the leading 40px column on row 1 (y ~ 55px).
    click(cx, 20.0, 55.0);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(expanded.get(), "clicking chevron toggles row expanded");
    assert!(detail_painted.get(), "detail panel renders once expanded");
}

#[gpui::test]
fn a_table_tells_screen_readers_its_text_sort_and_status(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        Table::new("people")
            .columns([
                TableColumn::new("name", "Name").sortable(true),
                TableColumn::with_header("role", Text::new("Role")).sortable(true),
            ])
            .sort([TableSortEntry::ascending("name")])
            .on_sort_change(|_, _, _| {})
            .on_toggle_expand(|_, _, _| {})
            .rows([TableRow::new("ada")
                .label("Ada")
                .status(TableRowStatus::Warning)
                .status_label("Needs review")
                .detail("Wrote the first program")
                .cells([TableCell::text("Ada"), TableCell::text("Engineer")])])
            .into_any_element()
    });
    let labels = |nodes: Vec<serde_json::Value>| -> Vec<String> {
        let label = |node: &serde_json::Value| node["label"].as_str().map(str::to_owned);
        let mut labels: Vec<_> = nodes.iter().filter_map(label).collect();
        labels.sort();
        labels
    };
    assert_eq!(labels(nodes_with_role(cx, "ColumnHeader")), ["Name"]);
    assert_eq!(labels(nodes_with_role(cx, "Cell")), ["Ada", "Engineer"]);
    assert_eq!(labels(nodes_with_role(cx, "Image")), ["Needs review"]);
    let hidden = nodes_with_role(cx, "Label");
    for name in ["Row expansion", "Row status", "Role"] {
        assert!(hidden.iter().any(|node| node["value"] == name), "{name}");
    }

    let buttons = nodes_with_role(cx, "Button");
    let button = |name: &str| buttons.iter().find(|node| node["label"] == name).unwrap();
    assert_eq!(button("Expand Ada")["expanded"], false);
    assert_eq!(button("Name")["description"], "Sort descending");
    assert_eq!(button("Role")["description"], "Sort ascending");
    assert_eq!(
        written_node(cx, "Name").sort_direction(),
        Some(gpui::accesskit::SortDirection::Ascending)
    );
}

#[gpui::test]
fn table_cells_keep_the_style_of_their_text(cx: &mut TestAppContext) {
    let table = || {
        let red = Text::new("Late").bg(gpui::red());
        Table::new("orders")
            .columns([TableColumn::new("state", "State")])
            .rows([TableRow::new("1").cell(TableCell::new(red))])
            .into_any_element()
    };
    let cx = mount_in_root(cx, table);
    assert!(paints(cx, gpui::red()));
}

#[gpui::test]
fn table_group_headings_collapse_by_click_and_keyboard(cx: &mut TestAppContext) {
    let collapsed = Rc::new(RefCell::new(Vec::<SharedString>::new()));
    let painted = Rc::new(Cell::new(0_usize));
    let cx = mount_in_root(cx, {
        let collapsed = collapsed.clone();
        let painted = painted.clone();
        move || {
            painted.set(0);
            let toggle = collapsed.clone();
            let row = |key: &'static str, team: &'static str| {
                let painted = painted.clone();
                TableRow::new(key).group(team).cell(TableCell::new(
                    div()
                        .on_children_prepainted(move |_, _, _| painted.set(painted.get() + 1))
                        .child(key),
                ))
            };
            div()
                .w(px(300.0))
                .child(
                    Table::new("grouped-tbl")
                        .columns([TableColumn::new("name", "Name")])
                        .rows([
                            row("ada", "Core"),
                            row("alan", "Research"),
                            row("grace", "Core"),
                        ])
                        .collapsed_groups(collapsed.borrow().clone())
                        .on_toggle_group(move |group, window, _| {
                            let mut groups = toggle.borrow_mut();
                            match groups.iter().position(|g| g == group) {
                                Some(i) => {
                                    groups.remove(i);
                                }
                                None => groups.push(group.clone()),
                            }
                            window.refresh();
                        }),
                )
                .into_any_element()
        }
    });
    assert_eq!(painted.get(), 3);

    // The first heading ("Core") sits under the column header; a click
    // anywhere on it collapses the group.
    click(cx, 200.0, 55.0);
    assert_eq!(*collapsed.borrow(), ["Core"]);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(painted.get(), 1, "only the Research row shows");

    // Its chevron is the first stop; Enter opens the group again.
    press(cx, "tab");
    press(cx, "enter");
    assert!(collapsed.borrow().is_empty());
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(painted.get(), 3);
}

#[gpui::test]
fn table_tree_rows_expand_by_expander_keyboard_row_click_and_expand_all(cx: &mut TestAppContext) {
    let expanded = Rc::new(RefCell::new(Vec::<SharedString>::new()));
    let painted = Rc::new(RefCell::new(Vec::<&'static str>::new()));
    let cx = mount_in_root(cx, {
        let expanded = expanded.clone();
        let painted = painted.clone();
        move || {
            painted.borrow_mut().clear();
            let row = |key: &'static str| {
                let painted = painted.clone();
                TableRow::new(key).cell(TableCell::new(
                    div()
                        .on_children_prepainted(move |_, _, _| painted.borrow_mut().push(key))
                        .child(key),
                ))
            };
            let (toggle, all) = (expanded.clone(), expanded.clone());
            div()
                .w(px(300.0))
                .child(
                    Table::new("tree-tbl")
                        .columns([TableColumn::new("name", "Name")])
                        .rows([
                            row("src").sub_rows([row("lib"), row("main")]),
                            row("docs").sub_rows([row("guide")]),
                        ])
                        .expanded_tree_rows(expanded.borrow().clone())
                        .tree_row_click(true)
                        .on_toggle_tree_row(move |(key, open), window, _| {
                            let mut keys = toggle.borrow_mut();
                            keys.retain(|k| k != key);
                            if *open {
                                keys.push(key.clone());
                            }
                            window.refresh();
                        })
                        .on_expand_all_tree_rows(move |next, window, _| {
                            *all.borrow_mut() = next.to_vec();
                            window.refresh();
                        }),
                )
                .into_any_element()
        }
    });
    let shown = |painted: &Rc<RefCell<Vec<&'static str>>>| painted.borrow().clone();
    assert_eq!(shown(&painted), ["src", "docs"]);

    // The first row's expander sits at the cell's start (y ~ 61).
    click(cx, 24.0, 61.0);
    assert_eq!(*expanded.borrow(), ["src"]);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(shown(&painted), ["src", "lib", "main", "docs"]);

    // A click anywhere else on an expandable row toggles it too.
    click(cx, 250.0, 61.0);
    assert!(expanded.borrow().is_empty());
    cx.update(|window, cx| window.draw(cx).clear(cx));

    // The click focused the first expander; the header's expand-all toggle
    // is the stop before it, and Enter there opens every expandable row.
    press(cx, "shift-tab");
    press(cx, "enter");
    assert_eq!(*expanded.borrow(), ["src", "docs"]);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(shown(&painted), ["src", "lib", "main", "docs", "guide"]);
    press(cx, "enter");
    assert!(expanded.borrow().is_empty());
}

/// A table of `rows` offering "Load more" while fewer than four show; each
/// press appends two rows and counts in `loads`. The end of its rows coming
/// into view asks for nothing here.
fn load_more_table(
    rows: &Rc<RefCell<Vec<String>>>,
    loads: &Rc<Cell<usize>>,
    loading: bool,
    grouped: bool,
) -> AnyElement {
    let (rows_out, loads) = (rows.clone(), loads.clone());
    let shown = rows.borrow().clone();
    div()
        .w(px(300.0))
        .child(
            Table::new("load-tbl")
                .columns([TableColumn::new("name", "Name")])
                .rows(shown.iter().map(|key| {
                    let row = TableRow::new(key.clone()).cell(key.clone());
                    if grouped { row.group("all") } else { row }
                }))
                .has_more(shown.len() < 4)
                .loading_more(loading)
                .on_load_more(move |trigger, window, _| {
                    if *trigger != TableLoadTrigger::Button {
                        return;
                    }
                    loads.set(loads.get() + 1);
                    let mut rows = rows_out.borrow_mut();
                    let next = rows.len();
                    rows.extend([format!("row {next}"), format!("row {}", next + 1)]);
                    window.refresh();
                }),
        )
        .into_any_element()
}

#[gpui::test]
fn table_load_more_appends_a_batch_until_exhausted(cx: &mut TestAppContext) {
    let rows = Rc::new(RefCell::new(vec!["row 0".to_owned(), "row 1".to_owned()]));
    let loads = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, {
        let (rows, loads) = (rows.clone(), loads.clone());
        move || load_more_table(&rows, &loads, false, false)
    });
    // The button is the table's only tab stop.
    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(loads.get(), 1);
    assert_eq!(rows.borrow().len(), 4);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    // Four rows: no more to load, so the button is gone.
    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(loads.get(), 1);
}

#[gpui::test]
fn a_table_asks_for_more_once_its_end_is_in_view(cx: &mut TestAppContext) {
    let count = Rc::new(Cell::new(20));
    let asked = Rc::new(RefCell::new(Vec::new()));
    let scroll = ScrollHandle::new();
    let cx =
        mount_in_root(cx, {
            let (count, asked, scroll) = (count.clone(), asked.clone(), scroll.clone());
            move || {
                let (rows, asked) = (count.get(), asked.clone());
                div()
                    .id("area")
                    .h(px(200.0))
                    .overflow_y_scroll()
                    .track_scroll(&scroll)
                    .child(
                        Table::new("table")
                            .columns([TableColumn::new("name", "Name")])
                            .rows((0..rows).map(|i| {
                                TableRow::new(format!("row {i}")).cell(format!("row {i}"))
                            }))
                            .has_more(rows < 60)
                            .on_load_more(move |trigger, _, _| {
                                asked.borrow_mut().push((*trigger, rows));
                            }),
                    )
                    .into_any_element()
            }
        });
    let to_end = |cx: &mut VisualTestContext| {
        cx.update(|window, _| {
            scroll.scroll_to_bottom();
            window.refresh();
        });
        settle(cx);
        settle(cx);
    };
    settle(cx);
    assert!(asked.borrow().is_empty(), "the end is out of view");

    to_end(cx);
    let first = (TableLoadTrigger::EndInView, 20);
    assert_eq!(*asked.borrow(), [first]);
    to_end(cx);
    assert_eq!(
        *asked.borrow(),
        [first],
        "nothing came: it is up to the button"
    );

    count.set(40);
    cx.update(|window, _| window.refresh());
    settle(cx);
    assert_eq!(*asked.borrow(), [first], "the new rows moved the end away");
    to_end(cx);
    assert_eq!(asked.borrow()[1..], [(TableLoadTrigger::EndInView, 40)]);

    count.set(60);
    to_end(cx);
    assert_eq!(asked.borrow().len(), 2, "all the rows are here");
}

#[gpui::test]
fn the_last_batch_keeps_the_place_of_a_focused_load_more_button(cx: &mut TestAppContext) {
    let rows = Rc::new(RefCell::new(vec!["row 0".to_owned(), "row 1".to_owned()]));
    let loads = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, {
        let loads = loads.clone();
        move || {
            div()
                .child(Button::new("before", "Before"))
                .child(load_more_table(&rows, &loads, false, false))
                .child(Button::new("after", "After"))
                .into_any_element()
        }
    });
    press(cx, "tab");
    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(loads.get(), 1);
    settle(cx);
    press_settled(cx, "tab");
    assert_eq!(focused_label(cx).as_deref(), Some("After"));
}

/// The button centers under the whole table, and stops at the edge of what
/// shows of it.
#[gpui::test]
fn table_load_more_stays_in_view_while_scrolled_sideways(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        div()
            .w(px(200.0))
            .child(
                Table::new("wide-tbl")
                    .columns(
                        ["a", "b", "c", "d", "e", "f"]
                            .map(|key| TableColumn::new(key, key).width(ColumnWidth::pixel(100.0))),
                    )
                    .rows([TableRow::new("r").cells(["1", "2", "3", "4", "5", "6"])])
                    .has_more(true)
                    .on_load_more(|_, _, _| {}),
            )
            .into_any_element()
    });
    let mut sides = |dx: f32| {
        cx.simulate_event(ScrollEvent {
            position: point(px(100.0), px(20.0)),
            delta: ScrollDelta::Pixels(point(px(dx), px(0.0))),
            ..Default::default()
        });
        settle(cx);
        let bounds = cx.update(|window, _| window.find_by_label("Load more").bounds());
        (f32::from(bounds.left()), f32::from(bounds.right()))
    };
    assert_eq!(sides(0.0).1, 200.0, "at the end edge");
    // The table's middle is in the middle of what shows.
    let (left, right) = sides(-200.0);
    assert!(
        ((left + right) / 2.0 - 100.0).abs() <= 1.0,
        "{left}..{right}"
    );
    assert_eq!(sides(-200.0).0, 0.0, "at the start edge");
}

#[gpui::test]
fn table_load_more_waits_while_loading(cx: &mut TestAppContext) {
    let rows = Rc::new(RefCell::new(vec!["row 0".to_owned()]));
    let loads = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, {
        let loads = loads.clone();
        move || load_more_table(&rows, &loads, true, false)
    });
    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(loads.get(), 0);
}

#[gpui::test]
fn table_load_more_is_not_offered_for_grouped_rows(cx: &mut TestAppContext) {
    let rows = Rc::new(RefCell::new(vec!["row 0".to_owned()]));
    let loads = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, {
        let loads = loads.clone();
        move || load_more_table(&rows, &loads, false, true)
    });
    // The group header's chevron is the first tab stop; the next would be
    // the button, were it offered.
    press(cx, "tab");
    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(loads.get(), 0);
}

fn widths_of(widths: &Rc<RefCell<Vec<(SharedString, f32)>>>) -> Vec<(String, f32)> {
    let mut out: Vec<(String, f32)> = widths
        .borrow()
        .iter()
        .map(|(k, w)| (k.to_string(), w.round()))
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

#[gpui::test]
fn table_column_resize_keys_trade_width_with_the_next_column(cx: &mut TestAppContext) {
    let widths = Rc::new(RefCell::new(Vec::new()));
    let reports = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let (widths, reports) = (widths.clone(), reports.clone());
        move || resize_table(&widths, &reports)
    });
    let ab = |a: f32, b: f32| vec![("a".to_owned(), a), ("b".to_owned(), b)];
    // The first separator is A's; a proportional column hands the resize
    // to B, and the last column, C, is never reported.
    press(cx, "tab");
    press(cx, "right");
    assert_eq!(widths_of(&widths), ab(110.0, 90.0));
    // Shift takes 50px, but B stops at its 60px floor.
    press(cx, "shift-right");
    assert_eq!(widths_of(&widths), ab(140.0, 60.0));
    // Home takes A to its floor.
    press(cx, "home");
    assert_eq!(widths_of(&widths), ab(60.0, 140.0));
    // Unbounded, End does nothing; nor do keys a separator does not own.
    let count = reports.borrow().len();
    press(cx, "end");
    press(cx, "ctrl-right");
    press(cx, "up");
    assert_eq!(reports.borrow().len(), count);
}

#[gpui::test]
fn table_column_resize_has_no_handle_on_the_last_flexible_column(cx: &mut TestAppContext) {
    let widths = Rc::new(RefCell::new(Vec::new()));
    let reports = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let widths = widths.clone();
        move || resize_table(&widths, &reports)
    });
    // Two separators, A's and B's: the Tab after B's comes back to A's.
    press(cx, "tab");
    press(cx, "tab");
    press(cx, "left");
    assert_eq!(
        widths_of(&widths),
        vec![("a".to_owned(), 100.0), ("b".to_owned(), 90.0)]
    );
    press(cx, "tab");
    press(cx, "left");
    assert_eq!(
        widths_of(&widths),
        vec![("a".to_owned(), 90.0), ("b".to_owned(), 100.0)]
    );
}

#[gpui::test]
fn table_column_resize_drags_and_reports_on_release(cx: &mut TestAppContext) {
    let widths = Rc::new(RefCell::new(Vec::new()));
    let reports = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let (widths, reports) = (widths.clone(), reports.clone());
        move || resize_table(&widths, &reports)
    });
    let left = Some(MouseButton::Left);
    let draw = |cx: &mut VisualTestContext| cx.update(|window, cx| window.draw(cx).clear(cx));

    // A's 8px strip ends on the boundary at x = 100; it reaches down the
    // whole table, so a body row's height down grabs it too.
    cx.simulate_mouse_move(point(px(97.0), px(50.0)), None, Modifiers::default());
    draw(cx);
    cx.simulate_mouse_down(
        point(px(97.0), px(50.0)),
        MouseButton::Left,
        Modifiers::default(),
    );
    draw(cx);
    cx.simulate_mouse_move(point(px(127.0), px(50.0)), left, Modifiers::default());
    draw(cx);
    // Nothing is reported until the release.
    assert!(reports.borrow().is_empty());
    cx.simulate_mouse_move(point(px(400.0), px(50.0)), left, Modifiers::default());
    draw(cx);
    cx.simulate_mouse_up(
        point(px(137.0), px(50.0)),
        MouseButton::Left,
        Modifiers::default(),
    );
    draw(cx);
    assert_eq!(reports.borrow().len(), 1);
    assert_eq!(
        widths_of(&widths),
        vec![("a".to_owned(), 140.0), ("b".to_owned(), 60.0)]
    );

    // Moving after the release changes nothing.
    cx.simulate_mouse_move(point(px(50.0), px(50.0)), None, Modifiers::default());
    draw(cx);
    assert_eq!(reports.borrow().len(), 1);
}

/// Columns scrolled under a still pointer show no resize hint until the
/// table settles.
#[gpui::test]
fn table_resize_hints_hide_while_it_scrolls_sideways(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        div()
            .w(px(200.0))
            .child(
                Table::new("resize-wide")
                    .columns(
                        ["a", "b", "c", "d"]
                            .map(|key| TableColumn::new(key, key).width(ColumnWidth::pixel(100.0))),
                    )
                    .rows([TableRow::new("r").cells(["1", "2", "3", "4"])])
                    .on_column_resize_end(|_, _, _| {}),
            )
            .into_any_element()
    });
    // Whether a boundary shows the accent line of one the pointer is on.
    let hinted = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let accent = cx.tokens().color.accent.hsla();
            let quads = &window.rendered_scene().quads;
            quads
                .iter()
                .any(|q| q.background.as_solid() == Some(accent))
        })
    };
    cx.simulate_mouse_move(point(px(97.0), px(10.0)), None, Modifiers::default());
    assert!(hinted(cx));
    cx.simulate_event(ScrollEvent {
        position: point(px(97.0), px(10.0)),
        delta: ScrollDelta::Pixels(point(px(-100.0), px(0.0))),
        ..Default::default()
    });
    // B's strip is under the pointer now.
    cx.simulate_mouse_move(point(px(97.0), px(10.0)), None, Modifiers::default());
    assert!(!hinted(cx), "hidden while scrolling");
    wait(cx, 200);
    assert!(hinted(cx), "back at rest");
}

/// The farthest right edge painted, in logical pixels.
fn painted_right_edge(cx: &mut VisualTestContext) -> f32 {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        window
            .rendered_scene()
            .quads
            .iter()
            .map(|q| (q.bounds.origin.x.0 + q.bounds.size.width.0) / scale)
            .fold(0.0, f32::max)
    })
}

#[gpui::test]
fn table_column_resize_leaves_a_non_resizable_column_its_width(cx: &mut TestAppContext) {
    // A 300px table: A and C resize, B does not. A and B start at 100px
    // and C flexes to the 100px left. Astryx's computeColumnWidths leaves
    // B out of its sum, so a drag hands B's width to C; this port measures
    // B's track and keeps it out of the remainder.
    let widths = Rc::new(RefCell::new(Vec::new()));
    let reports = Rc::new(RefCell::new(Vec::new()));
    let reports_out = reports.clone();
    let cx = mount_in_root(cx, move || {
        let kept_widths = widths.borrow().clone();
        let (widths, reports) = (widths.clone(), reports.clone());
        div()
            .w(px(300.0))
            .child(
                Table::new("resize-fixed-tbl")
                    .columns([
                        TableColumn::new("a", "A").width(ColumnWidth::pixel(100.0)),
                        TableColumn::new("b", "B")
                            .width(ColumnWidth::pixel(100.0))
                            .resizable(false),
                        TableColumn::new("c", "C"),
                    ])
                    .rows([TableRow::new("r").cells(["1", "2", "3"])])
                    .column_widths(kept_widths)
                    .on_column_resize_end(move |updates, window, _| {
                        reports.borrow_mut().push(updates.to_vec());
                        let mut kept = widths.borrow_mut();
                        for (key, width) in updates {
                            match kept.iter_mut().find(|(k, _)| k == key) {
                                Some(entry) => entry.1 = *width,
                                None => kept.push((key.clone(), *width)),
                            }
                        }
                        window.refresh();
                    }),
            )
            .into_any_element()
    });
    let left = Some(MouseButton::Left);

    // Nothing paints past the table's 300px.
    assert!((painted_right_edge(cx) - 300.0).abs() <= 1.0);

    // Drag A's boundary 40px right.
    cx.simulate_mouse_down(
        point(px(97.0), px(50.0)),
        MouseButton::Left,
        Modifiers::default(),
    );
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.simulate_mouse_move(point(px(137.0), px(50.0)), left, Modifiers::default());
    // A ends at 140px and C takes the 60px left after B's 100px, so the
    // rows still end at 300px; Astryx's sum would give C 160px and push
    // them 100px past the table.
    assert!((painted_right_edge(cx) - 300.0).abs() <= 1.0);

    // The release reports A only; C fills the rest and is never reported.
    cx.simulate_mouse_up(
        point(px(137.0), px(50.0)),
        MouseButton::Left,
        Modifiers::default(),
    );
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(
        reports_out.borrow().as_slice(),
        [vec![("a".into(), 140.0)]].as_slice()
    );
    assert!((painted_right_edge(cx) - 300.0).abs() <= 1.0);
}

/// The lowest bottom edge painted under the harness's page, in logical
/// pixels.
fn painted_bottom_edge(cx: &mut VisualTestContext) -> f32 {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        window
            .rendered_scene()
            .quads
            .iter()
            .skip(1)
            .map(|q| (q.bounds.origin.y.0 + q.bounds.size.height.0) / scale)
            .fold(0.0, f32::max)
    })
}

#[gpui::test]
fn pressing_a_resize_handle_keeps_a_proportional_fixed_column(cx: &mut TestAppContext) {
    // The gallery's shape: four proportional columns, the third not
    // resizable. Pressing the second one's handle freezes the resizable
    // columns; the third keeps its share, so no cell wraps and the rows
    // keep their height.
    let cx = mount_in_root(cx, move || {
        div()
            .w(px(300.0))
            .child(
                Table::new("resize-share-tbl")
                    .columns([
                        TableColumn::new("a", "A").width(ColumnWidth::proportional_min(1.0, 50.0)),
                        TableColumn::new("b", "B").width(ColumnWidth::proportional_min(1.0, 50.0)),
                        TableColumn::new("c", "Region")
                            .width(ColumnWidth::proportional_min(1.0, 50.0))
                            .resizable(false),
                        TableColumn::new("d", "D").width(ColumnWidth::proportional_min(1.0, 50.0)),
                    ])
                    .rows([TableRow::new("r").cells(["1", "2", "iad", "4"])])
                    .on_column_resize_end(|_, _, _| {}),
            )
            .into_any_element()
    });
    let before = painted_bottom_edge(cx);
    cx.simulate_mouse_down(
        point(px(147.0), px(10.0)),
        MouseButton::Left,
        Modifiers::default(),
    );
    let pressed = painted_bottom_edge(cx);
    assert!(
        (pressed - before).abs() <= 1.0,
        "rows grew from {before} to {pressed} on press"
    );
}

/// The tops and bottoms of the boxes the last frame filled with `color`, in
/// paint order, without drawing another frame.
fn filled_rows(cx: &mut VisualTestContext, color: gpui::Hsla) -> Vec<[f32; 2]> {
    cx.update(|window, _| {
        let scale = window.scale_factor();
        let scene = window.rendered_scene();
        scene
            .quads
            .iter()
            .filter(|q| q.background.as_solid() == Some(color))
            .map(|q| [q.bounds.top().0 / scale, q.bounds.bottom().0 / scale])
            .collect()
    })
}

#[gpui::test]
fn a_hovered_table_row_fills_up_to_its_divider(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        div()
            .w(px(200.0))
            .child(
                Table::new("hover-tbl")
                    .hover(true)
                    .columns([TableColumn::new("a", "A")])
                    .rows(["1", "2", "3"].map(|key| TableRow::new(key).cells([key]))),
            )
            .into_any_element()
    });
    let color = cx.update(|_, cx| cx.tokens().color.overlay_hover.hsla());
    assert!(filled_rows(cx, color).is_empty());

    let hovered = |cx: &mut VisualTestContext, y: f32| {
        cx.simulate_mouse_move(point(px(100.0), px(y)), None, Modifiers::default());
        filled_rows(cx, color)
    };
    let first = hovered(cx, 55.0);
    let second = hovered(cx, 92.0);
    let ([[_, bottom]], [[top, _]]) = (first.as_slice(), second.as_slice()) else {
        panic!("one row fills at a time: {first:?}, then {second:?}");
    };
    assert_eq!(top - bottom, 1.0, "the divider between them stays clear");
    assert!(hovered(cx, 500.0).is_empty());
}

#[gpui::test]
fn a_table_group_heading_fills_under_half_of_its_dividers(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        div()
            .w(px(200.0))
            .child(
                Table::new("group-tbl")
                    .columns([TableColumn::new("a", "A")])
                    .rows(["1", "2"].map(|key| TableRow::new(key).cells([key]).group("G"))),
            )
            .into_any_element()
    });
    let (fill, divider) = cx.update(|_, cx| {
        let color = &cx.tokens().color;
        (color.background_muted.hsla(), color.border.hsla())
    });
    let [[top, bottom]] = filled_rows(cx, fill)[..] else {
        panic!("one heading fills");
    };
    cx.update(|window, _| {
        let scale = window.scale_factor();
        let quads = &window.rendered_scene().quads;
        let filled = quads
            .iter()
            .position(|q| q.background.as_solid() == Some(fill))
            .expect("the heading's fill");
        for edge in [top, bottom] {
            // GPUI draws a border on one side as a strip of its color.
            let over = quads
                .iter()
                .position(|q| {
                    let strip = q.bounds.intersect(&q.content_mask.bounds);
                    q.background.as_solid() == Some(divider)
                        && (strip.top().0 / scale - (edge - 0.5)).abs() < 0.01
                        && (strip.bottom().0 / scale - (edge + 0.5)).abs() < 0.01
                })
                .unwrap_or_else(|| panic!("no divider is centered on {edge}"));
            assert!(over > filled, "the divider at {edge} lies over the fill");
        }
    });
}

/// Where a pinned table paints its pinned cells' opaque bases (their left
/// edges, deduplicated) and its edge shadows (the gradient strips' left
/// edges), relative to the window.
fn sticky_paint(cx: &mut VisualTestContext) -> (Vec<f32>, Vec<f32>) {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        let base = cx.tokens().color.background_card.hsla();
        let scene = window.rendered_scene();
        let mut bases: Vec<f32> = scene
            .quads
            .iter()
            .filter(|q| {
                q.background.as_solid() == Some(base)
                    && (q.bounds.size.width.0 / scale - 100.0).abs() < 0.5
            })
            .map(|q| (q.bounds.origin.x.0 / scale).round())
            .collect();
        bases.sort_by(f32::total_cmp);
        bases.dedup();
        let mut shadows: Vec<f32> = scene
            .quads
            .iter()
            .filter(|q| q.background.as_solid().is_none())
            .map(|q| (q.bounds.origin.x.0 / scale).round())
            .collect();
        shadows.sort_by(f32::total_cmp);
        shadows.dedup();
        (bases, shadows)
    })
}

#[gpui::test]
fn tab_goes_through_pinned_cells_in_column_order(cx: &mut TestAppContext) {
    let pressed = Rc::new(RefCell::new(Vec::new()));
    let record = pressed.clone();
    let cx = mount(cx, move || {
        let button = |id: &'static str| {
            let record = record.clone();
            Button::new(id, id).on_click(move |_, _, _| record.borrow_mut().push(id))
        };
        div()
            .w(px(200.0))
            .child(button("before"))
            .child(
                Table::new("sticky-tab")
                    .columns(
                        ["a", "b", "c"]
                            .map(|key| TableColumn::new(key, key).width(ColumnWidth::pixel(100.0))),
                    )
                    .rows([TableRow::new("r")
                        .cell(TableCell::new(button("a")))
                        .cell(TableCell::new(button("b")))
                        .cell(TableCell::new(button("c")))])
                    .sticky_start_columns(["a"])
                    .sticky_end_columns(["c"]),
            )
            .child(button("after"))
            .into_any_element()
    });
    let mut order = Vec::new();
    for _ in 0..8 {
        cx.update(|window, cx| {
            window.focus_next(cx);
            window.draw(cx).clear(cx);
        });
        pressed.borrow_mut().clear();
        press(cx, "enter");
        order.extend(pressed.borrow().iter().copied());
    }
    order.dedup();
    assert_eq!(order[..5], ["before", "a", "b", "c", "after"], "{order:?}");
}

#[gpui::test]
fn table_sticky_columns_stay_at_the_edges_while_scrolling(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        div()
            .w(px(200.0))
            .child(
                Table::new("sticky-tbl")
                    .columns(
                        ["a", "b", "c", "d"]
                            .map(|key| TableColumn::new(key, key).width(ColumnWidth::pixel(100.0))),
                    )
                    .rows([TableRow::new("r").cells(["1", "2", "3", "4"])])
                    .sticky_start_columns(["a"])
                    .sticky_end_columns(["d"]),
            )
            .into_any_element()
    });
    let settle = |cx: &mut VisualTestContext| {
        // Past the shadows' 150ms fade.
        std::thread::sleep(std::time::Duration::from_millis(200));
        sticky_paint(cx)
    };
    let scroll = |cx: &mut VisualTestContext, dx: f32| {
        cx.simulate_event(ScrollEvent {
            position: point(px(100.0), px(20.0)),
            delta: ScrollDelta::Pixels(point(px(dx), px(0.0))),
            ..Default::default()
        });
    };

    // At rest the end run is pinned over hidden columns; only its shadow
    // shows, on the scrolled side of its edge.
    assert_eq!(sticky_paint(cx), (vec![0.0, 100.0], vec![94.0]));

    // Scrolled partway, both runs keep to the edges and both cast shadows.
    scroll(cx, -50.0);
    assert_eq!(settle(cx), (vec![0.0, 100.0], vec![94.0, 100.0]));

    // At the end nothing hides past the end edge: its shadow fades out.
    scroll(cx, -500.0);
    assert_eq!(settle(cx), (vec![0.0, 100.0], vec![100.0]));

    // Back at the start, the start shadow goes too.
    scroll(cx, 500.0);
    assert_eq!(settle(cx), (vec![0.0, 100.0], vec![94.0]));
}

#[gpui::test]
fn table_inside_card_clips_bottom_row_to_card_inner_radii(cx: &mut TestAppContext) {
    let expanded = Rc::new(Cell::new(false));
    let cx = mount_in_root(cx, {
        let expanded = expanded.clone();
        move || {
            let is_exp = expanded.get();
            div()
                .w(px(300.0))
                .child(
                    Card::new().child(
                        Table::new("card-bleed-tbl")
                            .selectable(true)
                            .expandable(true)
                            .columns([TableColumn::new("name", "Name")])
                            .rows([
                                TableRow::new("r1").cells([TableCell::text("Ada")]),
                                TableRow::new("r2")
                                    .selected(true)
                                    .expanded(is_exp)
                                    .detail(Text::new("Detail"))
                                    .cells([TableCell::text("Grace")]),
                            ]),
                    ),
                )
                .into_any_element()
        }
    });

    // Selected last row sits inside the Card's border and inherits its inner bottom radii.
    let (scale, card_bounds, card_bw, card_rad, row_quad) = cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        let t = cx.tokens();
        let card_rad = t.radius.container;
        let card_bw = t.size.border_width;
        let scene = window.rendered_scene();
        let card = scene
            .quads
            .iter()
            .find(|q| {
                (q.corner_radii.bottom_left.0 / scale - card_rad).abs() < 0.5
                    && q.border_widths.bottom.0 > 0.0
            })
            .expect("card border quad");
        let row = scene
            .quads
            .iter()
            .filter(|q| {
                q.bounds.size.width.0 / scale > 200.0
                    && q.bounds.bottom().0 <= card.bounds.bottom().0
                    && q.bounds.top().0 > card.bounds.top().0
                    && q.border_widths.bottom.0 == 0.0
            })
            .max_by(|a, b| a.bounds.bottom().0.total_cmp(&b.bounds.bottom().0))
            .expect("selected last row fill quad");
        (scale, card.bounds, card_bw, card_rad, *row)
    });

    let inner_rad = (card_rad - card_bw).max(0.0);
    assert!(
        row_quad.bounds.left().0 / scale >= card_bounds.left().0 / scale + card_bw - 0.1,
        "row fill must stay inside card's left border"
    );
    assert!(
        row_quad.bounds.right().0 / scale <= card_bounds.right().0 / scale - card_bw + 0.1,
        "row fill must stay inside card's right border"
    );
    assert!(
        row_quad.bounds.bottom().0 / scale <= card_bounds.bottom().0 / scale - card_bw + 0.1,
        "row fill must stay inside card's bottom border"
    );
    assert!(
        (row_quad.corner_radii.bottom_left.0 / scale - inner_rad).abs() < 0.5
            && (row_quad.corner_radii.bottom_right.0 / scale - inner_rad).abs() < 0.5,
        "last row fill should round to card inner radius ({inner_rad}), got {:?}",
        row_quad.corner_radii
    );

    // Expanding the last row moves the bottom edge to the detail panel, so the
    // selected row above it drops its bottom rounding and the card grows below it.
    expanded.set(true);
    let (expanded_card_bottom, row_after) = cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        let scene = window.rendered_scene();
        let card = scene
            .quads
            .iter()
            .find(|q| {
                (q.corner_radii.bottom_left.0 / scale - card_rad).abs() < 0.5
                    && q.border_widths.bottom.0 > 0.0
            })
            .expect("expanded card border quad");
        let row = scene
            .quads
            .iter()
            .filter(|q| {
                q.bounds.size.width.0 / scale > 200.0
                    && q.bounds.top().0 > card.bounds.top().0
                    && q.bounds.bottom().0 < card.bounds.bottom().0
                    && q.border_widths.bottom.0 == 0.0
            })
            .max_by(|a, b| a.bounds.bottom().0.total_cmp(&b.bounds.bottom().0))
            .expect("expanded selected row quad");
        (card.bounds.bottom().0 / scale, *row)
    });
    assert!(
        expanded_card_bottom > card_bounds.bottom().0 / scale + 20.0,
        "card should grow for the expanded detail panel"
    );
    assert!(
        row_after.corner_radii.bottom_left.0 == 0.0 && row_after.corner_radii.bottom_right.0 == 0.0,
        "expanded row above detail should have square bottom corners, got {:?}",
        row_after.corner_radii
    );
}
