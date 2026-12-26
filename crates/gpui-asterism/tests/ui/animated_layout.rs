//! Components that move to their new place.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

use gpui_asterism::{
    AnyElement, Button, Card, Collapsible, InputStatus, IntoElement, List, ListItem, Modifiers,
    MouseButton, ParentElement as _, Reorderable, Role, SharedString, Styled as _, Switch, Table,
    TableCell, TableColumn, TableRow, TestAppContext, TreeList, TreeListItem, VisualTestContext,
    div, point, prelude::FluentBuilder as _, px, test::TestQueryExt as _,
};

use crate::common::*;

fn step(cx: &mut VisualTestContext, ms: u64) {
    cx.executor().advance_clock(Duration::from_millis(ms));
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn top(cx: &mut VisualTestContext, label: &str) -> f32 {
    center_of(cx, label).1
}

/// `content` over a button named After, which it moves along.
fn over_after(content: impl IntoElement) -> AnyElement {
    div()
        .w(px(260.0))
        .child(content)
        .child(Button::new("after", "After"))
        .into_any_element()
}

/// Checks that After goes to where it was from `there` step by step,
/// never past either end.
fn glides_back(cx: &mut VisualTestContext, from: f32, to: f32) {
    let start = top(cx, "After");
    assert!((start - from).abs() < 1.0, "starts at {start}, not {from}");
    let mut last = start;
    let mut between = 0;
    for _ in 0..100 {
        step(cx, 16);
        let now = top(cx, "After");
        assert!((to - from) * (now - last) >= 0.0, "went back");
        if (now - from).abs() > 1.0 && (now - to).abs() > 1.0 {
            between += 1;
        }
        last = now;
    }
    assert!((last - to).abs() < 0.01, "ends at {last}, not {to}");
    assert!(between > 3, "only {between} frames in between");
}

fn section(animated: bool) -> impl Fn() -> AnyElement + 'static {
    move || {
        over_after(
            Collapsible::new("details", "Details")
                .animated_layout(animated)
                .child(Button::new("inside", "Inside")),
        )
    }
}

#[gpui::test]
fn a_status_message_slides_in_on_a_field_already_shown(cx: &mut TestAppContext) {
    let wrong = Rc::new(Cell::new(true));
    let cx = mount(cx, {
        let wrong = wrong.clone();
        move || {
            Switch::new("wifi", "Wi-Fi")
                .when(wrong.get(), |this| {
                    this.status(InputStatus::error("No network"))
                })
                .into_any_element()
        }
    });
    let message = |cx: &mut VisualTestContext| layer_surface(cx, |t| t.color.error_muted);
    let show = |cx: &mut VisualTestContext, next: bool| {
        wrong.set(next);
        cx.update(|window, _| window.refresh());
        step(cx, 0);
    };
    let rest = message(cx).expect("the message shows");
    assert_eq!(rest.0, 1.0, "drawn with the switch, it does not animate");

    show(cx, false);
    assert_eq!(message(cx), None);
    show(cx, true);
    assert_eq!(message(cx), None, "starts out clear");
    step(cx, 16);
    let (opacity, top) = message(cx).expect("the message shows");
    assert!(opacity < 0.5 && top < rest.1 - 2.0, "{opacity} at {top}");
    step(cx, 50);
    let (halfway, lower) = message(cx).expect("the message shows");
    assert!(halfway > opacity && halfway < 1.0 && lower > top && lower < rest.1);
    step(cx, 500);
    assert_eq!(message(cx), Some(rest));

    cx.update(|_, cx| cx.set_reduce_motion(true));
    show(cx, false);
    show(cx, true);
    assert_eq!(message(cx), Some(rest), "at once");
}

#[gpui::test]
fn a_nested_side_nav_item_unfolds(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        over_after(
            gpui_asterism::SideNavItem::new("group", "Projects")
                .collapsible(true)
                .child(gpui_asterism::SideNavItem::new("alpha", "Alpha")),
        )
    });
    let open = top(cx, "After");
    let row = top(cx, "Alpha") - top(cx, "Projects");
    click(cx, 20.0, 12.0);
    glides_back(cx, open, open - row);
    assert!(
        cx.update(|window, _| window.try_find_by_label("Alpha").is_none()),
        "a closed section is out of reach"
    );
    click(cx, 20.0, 12.0);
    glides_back(cx, open - row, open);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    click(cx, 20.0, 12.0);
    step(cx, 0);
    assert!((top(cx, "After") - (open - row)).abs() < 0.01, "at once");
}

#[gpui::test]
fn a_collapsible_unfolds(cx: &mut TestAppContext) {
    let cx = mount(cx, section(true));
    let open = top(cx, "After");
    click(cx, 20.0, 8.0);
    glides_back(cx, open, open - 36.0);
    let closed = top(cx, "After");
    assert!(
        cx.update(|window, _| window.try_find_by_label("Inside").is_none()),
        "closed content is out of reach"
    );
    click(cx, 20.0, 8.0);
    glides_back(cx, closed, open);
}

#[gpui::test]
fn a_collapsible_opens_at_once_by_default_or_with_reduced_motion(cx: &mut TestAppContext) {
    let cx = mount(cx, section(false));
    let open = top(cx, "After");
    click(cx, 20.0, 8.0);
    assert!((top(cx, "After") - (open - 36.0)).abs() < 0.01);
}

#[gpui::test]
fn reduced_motion_keeps_sections_and_rows_still(cx: &mut TestAppContext) {
    let cx = mount(cx, section(true));
    cx.update(|_, cx| cx.set_reduce_motion(true));
    let open = top(cx, "After");
    click(cx, 20.0, 8.0);
    assert!((top(cx, "After") - (open - 36.0)).abs() < 0.01);
}

#[gpui::test]
fn a_tree_row_unfolds_its_children(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        over_after(
            TreeList::new("files").animated_layout(true).items([
                TreeListItem::new("src", "src").items([
                    TreeListItem::new("ui", "ui")
                        .expanded(true)
                        .item(TreeListItem::new("list", "list.rs")),
                    TreeListItem::new("lib", "lib.rs"),
                ]),
                TreeListItem::new("readme", "README.md"),
            ]),
        )
    });
    activate(cx);
    let closed = top(cx, "After");
    let row = top(cx, "README.md") - top(cx, "src");
    press(cx, "tab");
    press(cx, "right");
    glides_back(cx, closed, closed + 3.0 * row);
    assert!((top(cx, "list.rs") - top(cx, "src") - 2.0 * row).abs() < 0.01);

    // On its way out a row takes no focus: Down goes to the row after.
    press(cx, "left");
    step(cx, 32);
    assert!(top(cx, "After") > closed + 1.0, "still folding");
    press(cx, "down");
    let focused = cx.update(|window, _| {
        window
            .find_all_by_role(Role::TreeItem)
            .iter()
            .find(|row| row.focused() == Some(true))
            .and_then(|row| row.label().map(|label| label.to_string()))
    });
    assert_eq!(focused.as_deref(), Some("README.md"));
    for _ in 0..60 {
        step(cx, 16);
    }
    assert!((top(cx, "After") - closed).abs() < 0.01);
}

#[gpui::test]
fn a_tables_detail_panel_unfolds(cx: &mut TestAppContext) {
    let open = Rc::new(RefCell::new(None::<SharedString>));
    let cx = mount(cx, {
        move || {
            let row = |key: &'static str| {
                TableRow::new(key)
                    .label(key)
                    .expanded(open.borrow().as_deref() == Some(key))
                    .detail(Button::new(format!("in-{key}"), format!("In {key}")))
                    .cell(TableCell::new(Button::new(key, key)))
            };
            // The card's border trims the last row's padding.
            over_after(
                Card::new().child(
                    Table::new("people")
                        .animated_layout(true)
                        .on_toggle_expand({
                            let open = open.clone();
                            move |(key, next), window, _| {
                                *open.borrow_mut() = next.then(|| key.clone());
                                window.refresh();
                            }
                        })
                        .columns([TableColumn::new("name", "Name")])
                        .rows([row("Ada"), row("Alan")]),
                ),
            )
        }
    });
    // The row's chevron is in its first column.
    let toggle = |cx: &mut VisualTestContext, name: &str| {
        let y = top(cx, name);
        click(cx, 22.0, y);
    };
    let closed = top(cx, "After");
    for (name, below) in [("Ada", "Alan"), ("Alan", "After")] {
        let rest = top(cx, below);
        toggle(cx, name);
        for _ in 0..60 {
            step(cx, 16);
        }
        let opened = top(cx, "After");
        assert!(opened > closed + 40.0, "{name} opens");
        assert!(top(cx, below) > rest + 40.0, "{name} moves what follows");
        toggle(cx, name);
        glides_back(cx, opened, closed);
        let inside = format!("In {name}");
        assert!(
            cx.update(|window, _| window.try_find_by_label(&inside).is_none()),
            "a closed panel is out of reach"
        );
        toggle(cx, name);
        glides_back(cx, closed, opened);
        toggle(cx, name);
        glides_back(cx, opened, closed);
    }

    cx.update(|_, cx| cx.set_reduce_motion(true));
    toggle(cx, "Ada");
    step(cx, 0);
    assert!(top(cx, "After") > closed + 40.0, "at once");
}

fn rows(order: &Rc<RefCell<Vec<&'static str>>>) -> impl Fn() -> AnyElement + use<> {
    let order = order.clone();
    move || {
        over_after(
            List::new("rows")
                .animated_layout(true)
                .items(order.borrow().iter().map(|&key| {
                    ListItem::new(key, "Row")
                        .item_key(key)
                        .end_content(Button::new(key, key))
                })),
        )
    }
}

#[gpui::test]
fn list_rows_glide_to_their_new_places(cx: &mut TestAppContext) {
    let order = Rc::new(RefCell::new(vec!["a", "b", "c"]));
    let cx = mount(cx, rows(&order));
    let (a, b, c) = (top(cx, "a"), top(cx, "b"), top(cx, "c"));
    let after = top(cx, "After");

    // Reordered: each row starts where it was.
    *order.borrow_mut() = vec!["c", "a", "b"];
    step(cx, 0);
    for (label, was) in [("a", a), ("b", b), ("c", c)] {
        assert!((top(cx, label) - was).abs() < 0.01, "{label} jumped");
    }
    step(cx, 100);
    let midway = top(cx, "c");
    assert!(midway > a + 1.0 && midway < c - 1.0);
    assert!((top(cx, "After") - after).abs() < 0.01);

    // Sent back on the way, they start from there.
    *order.borrow_mut() = vec!["a", "b", "c"];
    step(cx, 0);
    assert!((top(cx, "c") - midway).abs() < 0.01);
    for _ in 0..60 {
        step(cx, 16);
    }
    assert_eq!((top(cx, "a"), top(cx, "c")), (a, c));

    // Added and removed: what follows moves along.
    *order.borrow_mut() = vec!["d", "a", "b", "c"];
    step(cx, 0);
    assert!((top(cx, "a") - a).abs() < 0.01);
    glides_back(cx, after, after + (b - a));
    assert_eq!(top(cx, "a"), b);
    *order.borrow_mut() = vec!["a", "c"];
    step(cx, 0);
    glides_back(cx, after + (b - a), after - (b - a));
    assert_eq!(top(cx, "c"), b);
}

#[gpui::test]
fn a_dropped_row_glides_from_the_pointer(cx: &mut TestAppContext) {
    let order = Rc::new(RefCell::new(vec!["a", "b", "c"]));
    let cx = mount(cx, {
        let order = order.clone();
        move || {
            let moves = order.clone();
            let reorderable = Reorderable::new(move |step, window, _| {
                let mut rows = moves.borrow_mut();
                let at = rows.iter().position(|r| *r == step.key.as_ref()).unwrap();
                let row = rows.remove(at);
                rows.insert(step.to, row);
                window.refresh();
            });
            let items = order.borrow().clone().into_iter().map(|key| {
                ListItem::new(key, "Row")
                    .item_key(key)
                    .end_content(Button::new(key, key))
            });
            div()
                .w(px(240.0))
                .child(
                    List::new("rows")
                        .animated_layout(true)
                        .reorderable(reorderable)
                        .items(items),
                )
                .into_any_element()
        }
    });
    let (first, last) = (top(cx, "a"), top(cx, "c"));
    let at = |y: f32| point(px(HANDLE_X), px(y));
    cx.simulate_mouse_down(at(first), MouseButton::Left, Modifiers::default());
    step(cx, 0);
    // Held between the last two rows, past the middle one's center.
    let between = f32::midpoint(first, last) + 9.0;
    for y in [first + 4.0, between - 10.0, between] {
        cx.simulate_mouse_move(at(y), Some(MouseButton::Left), Modifiers::default());
        step(cx, 0);
    }
    assert!((top(cx, "a") - between).abs() < 0.01);
    cx.simulate_mouse_up(at(between), MouseButton::Left, Modifiers::default());
    step(cx, 0);
    assert_eq!(*order.borrow(), ["b", "a", "c"]);
    assert!((top(cx, "a") - between).abs() < 0.01, "left the pointer");
    let middle = f32::midpoint(first, last);
    assert!((top(cx, "b") - middle).abs() < 0.01, "b jumped");
    for _ in 0..60 {
        step(cx, 16);
    }
    assert!((top(cx, "a") - middle).abs() < 0.01);
    assert!((top(cx, "b") - first).abs() < 0.01);
}

#[gpui::test]
fn a_row_gliding_over_others_still_takes_clicks(cx: &mut TestAppContext) {
    let order = Rc::new(RefCell::new(vec!["a", "b", "c"]));
    let clicked = Rc::new(Cell::new(0));
    let cx = mount(cx, {
        let (order, clicked) = (order.clone(), clicked.clone());
        move || {
            List::new("rows")
                .animated_layout(true)
                .items(order.borrow().iter().map(|&key| {
                    let clicked = clicked.clone();
                    ListItem::new(key, "Row").item_key(key).end_content(
                        Button::new(key, key).on_click(move |_, _, _| {
                            if key == "c" {
                                clicked.set(clicked.get() + 1);
                            }
                        }),
                    )
                }))
                .into_any_element()
        }
    });
    *order.borrow_mut() = vec!["c", "a", "b"];
    step(cx, 0);
    step(cx, 48);
    let (x, y) = center_of(cx, "c");
    click(cx, x, y);
    assert_eq!(clicked.get(), 1);
}
