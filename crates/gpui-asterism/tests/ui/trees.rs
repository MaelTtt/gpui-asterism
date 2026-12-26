//! `TreeList`.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui_asterism::{
    Badge, Button, ElementSize, IntoElement, ParentElement as _, Role, TestAppContext, TreeList,
    TreeListItem, VisualTestContext, Window, div, test::TestQueryExt as _,
};

use crate::common::*;

/// The labels of the tree's shown rows.
fn tree_rows(cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|window, _| {
        window
            .find_all_by_role(Role::TreeItem)
            .iter()
            .map(|row| row.label().unwrap().to_string())
            .collect()
    })
}

/// The label of the tree row with focus.
fn tree_focus(cx: &mut VisualTestContext) -> Option<String> {
    cx.update(|window, _| {
        window
            .find_all_by_role(Role::TreeItem)
            .iter()
            .find(|row| row.focused() == Some(true))
            .map(|row| row.label().unwrap().to_string())
    })
}

/// A tree with keyboard focus on its tab stop.
fn mount_tree(
    cx: &mut TestAppContext,
    build: impl Fn() -> TreeList + 'static,
) -> &mut VisualTestContext {
    let cx = mount_in_root(cx, move || build().into_any_element());
    activate(cx);
    press(cx, "tab");
    settle(cx);
    cx
}

#[gpui::test]
fn tree_rows_toggle_by_pointer(cx: &mut TestAppContext) {
    let cx = mount(cx, || files().into_any_element());
    let all = [
        "src",
        "components",
        "button.rs",
        "list.rs",
        "lib.rs",
        "tests",
        "README.md",
    ];
    assert_eq!(tree_rows(cx), all);
    // Anywhere on a row with children, its chevron included, toggles once.
    click(cx, 200.0, 57.0);
    settle(cx);
    let collapsed = ["src", "components", "lib.rs", "tests", "README.md"];
    assert_eq!(tree_rows(cx), collapsed);
    click(cx, 32.0, 57.0);
    settle(cx);
    assert_eq!(tree_rows(cx), all);
    // A plain row does nothing.
    click(cx, 200.0, 95.0);
    settle(cx);
    assert_eq!(tree_rows(cx), all);
}

#[gpui::test]
fn a_tree_row_action_leaves_expanding_to_its_chevron(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    let nested = Rc::new(Cell::new(0));
    let cx = mount(cx, {
        let (clicks, nested) = (clicks.clone(), nested.clone());
        move || {
            let count = |cell: &Rc<Cell<i32>>| {
                let cell = cell.clone();
                move |_: &gpui_asterism::ClickEvent, _: &mut Window, _: &mut gpui_asterism::App| {
                    cell.set(cell.get() + 1);
                }
            };
            TreeList::new("nav")
                .items([
                    TreeListItem::new("api", "API")
                        .on_click(count(&clicks))
                        .end_content(
                            Button::new("add", "Add")
                                .size(ElementSize::Sm)
                                .on_click(count(&nested)),
                        )
                        .item(TreeListItem::new("hooks", "Hooks")),
                    TreeListItem::new("old", "Old")
                        .disabled(true)
                        .on_click(count(&clicks))
                        .end_content(
                            Button::new("drop", "Drop")
                                .size(ElementSize::Sm)
                                .on_click(count(&nested)),
                        )
                        .item(TreeListItem::new("legacy", "Legacy")),
                ])
                .into_any_element()
        }
    });
    click(cx, 120.0, 20.0);
    assert_eq!((clicks.get(), nested.get()), (1, 0));
    assert_eq!(tree_rows(cx), ["API", "Old"]);
    // A control in the row keeps its click.
    let add = cx.update(|window, _| window.find_by_label("Add").bounds().center());
    click(cx, f32::from(add.x), f32::from(add.y));
    assert_eq!((clicks.get(), nested.get()), (1, 1));
    // The chevron only expands.
    click(cx, 16.0, f32::from(add.y));
    settle(cx);
    assert_eq!((clicks.get(), nested.get()), (1, 1));
    assert_eq!(tree_rows(cx), ["API", "Hooks", "Old"]);
    // A disabled row takes no click, nor does anything in it.
    let drop = cx.update(|window, _| window.find_by_label("Drop").bounds().center());
    for x in [16.0, 120.0, f32::from(drop.x)] {
        click(cx, x, f32::from(drop.y));
    }
    settle(cx);
    assert_eq!((clicks.get(), nested.get()), (1, 1));
    assert_eq!(tree_rows(cx), ["API", "Hooks", "Old"]);
}

#[gpui::test]
fn tree_keys_move_between_rows_and_toggle_them(cx: &mut TestAppContext) {
    let cx = mount_tree(cx, files);
    assert_eq!(tree_focus(cx).as_deref(), Some("src"));
    let mut go = |key: &str, row: &str| {
        press_settled(cx, key);
        assert_eq!(tree_focus(cx).as_deref(), Some(row), "after {key}");
    };
    // The ends do not wrap.
    go("up", "src");
    go("end", "README.md");
    go("down", "README.md");
    go("home", "src");
    // Right moves into an expanded row; a leaf has nowhere to go.
    go("right", "components");
    go("right", "button.rs");
    go("right", "button.rs");
    // Left moves out to the parent, then collapses it, then moves out.
    go("left", "components");
    go("left", "components");
    go("down", "lib.rs");
    go("up", "components");
    go("left", "src");
    // Right on a collapsed row expands it.
    go("right", "components");
    go("right", "components");
    go("down", "button.rs");
    // Enter and Space toggle a row without an action.
    go("up", "components");
    go("enter", "components");
    go("down", "lib.rs");
    go("up", "components");
    go("space", "components");
    go("down", "button.rs");
    // Letters move to the next row starting with them.
    go("l", "list.rs");
    go("l", "lib.rs");
    go("t", "lib.rs");
}

#[gpui::test]
fn right_to_left_tree_keys_go_in_with_left_and_out_with_right(cx: &mut TestAppContext) {
    let cx = mount_tree(cx, files);
    cx.update(|window, cx| {
        gpui_asterism::base::LayoutDirection::Rtl.set_global(cx);
        window.refresh();
    });
    settle(cx);
    let mut go = |key: &str, row: &str| {
        press_settled(cx, key);
        assert_eq!(tree_focus(cx).as_deref(), Some(row), "after {key}");
    };
    go("home", "src");
    go("left", "components");
    go("left", "button.rs");
    go("right", "components");
    // It collapses there, then moves out.
    go("right", "components");
    go("down", "lib.rs");
    go("up", "components");
    go("right", "src");
}

#[gpui::test]
fn tree_keys_run_row_actions_and_skip_disabled_rows(cx: &mut TestAppContext) {
    let clicked = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_tree(cx, {
        let clicked = clicked.clone();
        move || {
            let log = |name: &'static str| {
                let clicked = clicked.clone();
                move |_: &gpui_asterism::ClickEvent, _: &mut Window, _: &mut gpui_asterism::App| {
                    clicked.borrow_mut().push(name);
                }
            };
            TreeList::new("nav").items([
                TreeListItem::new("one", "One").on_click(log("one")),
                TreeListItem::new("off", "Off")
                    .disabled(true)
                    .on_click(log("off")),
                TreeListItem::new("two", "Two")
                    .selected(true)
                    .on_click(log("two"))
                    .item(TreeListItem::new("child", "Child")),
            ])
        }
    });
    // Tab lands on the selected row.
    assert_eq!(tree_focus(cx).as_deref(), Some("Two"));
    press_settled(cx, "enter");
    press_settled(cx, "up");
    assert_eq!(tree_focus(cx).as_deref(), Some("One"));
    press_settled(cx, "space");
    assert_eq!(*clicked.borrow(), ["two", "one"]);
    assert_eq!(tree_rows(cx), ["One", "Off", "Two"]);
    press_settled(cx, "o");
    assert_eq!(
        tree_focus(cx).as_deref(),
        Some("One"),
        "typing skips it too"
    );
}

#[gpui::test]
fn a_tree_is_one_tab_stop(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        div()
            .child(files())
            .child(Button::new("after", "After"))
            .into_any_element()
    });
    activate(cx);
    press_settled(cx, "tab");
    press_settled(cx, "down");
    press_settled(cx, "down");
    assert_eq!(tree_focus(cx).as_deref(), Some("button.rs"));
    press_settled(cx, "tab");
    let after = cx.update(|window, _| window.find_by_label("After").focused());
    assert_eq!(after, Some(true));
    // Tab comes back to the row it left.
    press_settled(cx, "shift-tab");
    assert_eq!(tree_focus(cx).as_deref(), Some("button.rs"));
}

#[gpui::test]
fn collapsing_a_tree_row_takes_the_focus_it_hides(cx: &mut TestAppContext) {
    let expanded = Rc::new(Cell::new(true));
    let cx = mount_tree(cx, {
        let expanded = expanded.clone();
        move || {
            TreeList::new("tree").items([
                TreeListItem::new("a", "A").expanded(expanded.get()).item(
                    TreeListItem::new("b", "B")
                        .expanded(true)
                        .item(TreeListItem::new("c", "C")),
                ),
                TreeListItem::new("d", "D"),
            ])
        }
    });
    press_settled(cx, "down");
    press_settled(cx, "down");
    assert_eq!(tree_focus(cx).as_deref(), Some("C"));
    // The data collapses the outer row.
    expanded.set(false);
    cx.update(|window, _| window.refresh());
    settle(cx);
    assert_eq!(tree_rows(cx), ["A", "D"]);
    assert_eq!(tree_focus(cx).as_deref(), Some("A"));
    // What the user toggles then wins over the data.
    press_settled(cx, "right");
    assert_eq!(tree_rows(cx), ["A", "B", "C", "D"]);
    expanded.set(true);
    cx.update(|window, _| window.refresh());
    settle(cx);
    press_settled(cx, "left");
    expanded.set(false);
    cx.update(|window, _| window.refresh());
    settle(cx);
    expanded.set(true);
    cx.update(|window, _| window.refresh());
    settle(cx);
    assert_eq!(tree_rows(cx), ["A", "D"]);
}

#[gpui::test]
fn a_tree_link_opens_from_its_row_or_only_its_label(cx: &mut TestAppContext) {
    let cx = mount_tree(cx, || {
        TreeList::new("nav").items([
            TreeListItem::new("start", "Start").href("https://example.com/start"),
            TreeListItem::new("guides", "Guides")
                .href("https://example.com/guides")
                .end_content(Badge::new("4"))
                .item(TreeListItem::new("theme", "Theming")),
            TreeListItem::new("bad", "Bad").href("javascript:alert(1)"),
        ])
    });
    // Past the end of the row's content, in its padding.
    click(cx, 296.0, 19.0);
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://example.com/start")
    );
    // A row that also expands does that instead, except on its label.
    click(cx, 296.0, 57.0);
    settle(cx);
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://example.com/start")
    );
    assert_eq!(tree_rows(cx), ["Start", "Guides", "Theming", "Bad"]);
    click(cx, 60.0, 57.0);
    settle(cx);
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://example.com/guides")
    );
    assert_eq!(tree_rows(cx), ["Start", "Guides", "Theming", "Bad"]);
    click(cx, 60.0, 133.0);
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://example.com/guides")
    );
    press_settled(cx, "home");
    press_settled(cx, "enter");
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://example.com/start")
    );
}
