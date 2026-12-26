//! `List`, its virtual rows and reordering.

use std::{
    cell::{Cell, RefCell},
    collections::BTreeSet,
    rc::Rc,
    time::Duration,
};

use gpui_asterism::{
    ContainScroll as _, InteractiveElement as _, IntoElement, List, ListDensity, ListItem,
    ListStyle, Modifiers, MouseButton, ParentElement as _, Reorderable, ScrollHandle,
    StatefulInteractiveElement as _, Styled as _, TestAppContext, VisualTestContext, div, point,
    px,
};

use crate::common::*;

#[gpui::test]
fn list_rows_click_by_pointer_and_keyboard(cx: &mut TestAppContext) {
    let picks = Rc::new(RefCell::new(Vec::<&str>::new()));
    let cx = mount(cx, {
        let picks = picks.clone();
        move || {
            let row = |id: &'static str| {
                let picks = picks.clone();
                ListItem::new(id, id).on_click(move |_, _, _| picks.borrow_mut().push(id))
            };
            List::new("rows")
                .item(row("a"))
                .item(row("b").disabled(true))
                .item(ListItem::new("static", "Not interactive"))
                .into_any_element()
        }
    });

    click(cx, 20.0, 10.0);
    assert_eq!(*picks.borrow(), ["a"]);
    // The disabled row, second, reports nothing.
    click(cx, 20.0, 50.0);
    assert_eq!(*picks.borrow(), ["a"]);

    // The clickable row is a tab stop that Enter and Space press.
    cx.update(|window, cx| {
        window.blur(cx);
        window.focus_next(cx);
    });
    press(cx, "enter");
    press(cx, "space");
    assert_eq!(*picks.borrow(), ["a", "a", "a"]);
}

#[gpui::test]
fn virtual_list_rows_look_like_the_others(cx: &mut TestAppContext) {
    let build: [fn(List) -> List; 4] = [
        |list| list,
        |list| list.dividers(true).density(ListDensity::Compact),
        |list| list.list_style(ListStyle::Decimal).start(-3),
        |list| list.header("Rows").list_style(ListStyle::Disc).gap(px(3.0)),
    ];
    let row = |i: usize| {
        ListItem::new(i, format!("Row {i}"))
            .description("Described")
            // Tests paint no text: a box of its own width tells a row.
            .start_content(div().w(px(i as f32)).h(px(8.0)).bg(gpui::red()))
            .selected(i % 5 == 3)
            .on_click(|_, _, _| {})
    };
    let handle = ScrollHandle::new();
    let (style, is_virtual) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(false)));
    let cx = mount(cx, {
        let (handle, style, is_virtual) = (handle.clone(), style.clone(), is_virtual.clone());
        move || {
            let list = List::new("rows");
            let list = if is_virtual.get() {
                list.virtual_items(120, move |i, _, _| row(i))
            } else {
                list.items((0..120).map(row))
            };
            scrolled(&handle, build[style.get()](list))
        }
    });
    for i in 0..build.len() {
        style.set(i);
        assert_virtual_rows_match(&format!("style {i}"), cx, &handle, &is_virtual);
    }
}

#[gpui::test]
fn a_virtual_list_builds_the_rows_in_view_and_the_focused_one(cx: &mut TestAppContext) {
    let (handle, built) = (ScrollHandle::new(), Rc::new(RefCell::new(BTreeSet::new())));
    let picks = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let (handle, built, picks) = (handle.clone(), built.clone(), picks.clone());
        move || {
            let (built, picks) = (built.clone(), picks.clone());
            let list = List::new("rows").virtual_items(10_000, move |i, _, _| {
                built.borrow_mut().insert(i);
                let picks = picks.clone();
                ListItem::new(i, format!("Row {i}"))
                    .on_click(move |_, _, _| picks.borrow_mut().push(i))
            });
            scrolled(&handle, list)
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

    // Tab goes through rows past the view, which follows.
    for _ in 0..30 {
        press(cx, "tab");
    }
    press(cx, "enter");
    assert_eq!(*picks.borrow(), [29]);
    assert!(handle.offset().y < px(0.0), "the view followed the focus");

    // The focused row stays, and works, however far it is scrolled.
    handle.set_offset(point(px(0.0), px(-100_000.0)));
    let rows = frame(cx);
    // The first row is built to measure the others by.
    assert_eq!(rows[..2], [0, 29]);
    assert!(rows[2] > 1000 && rows.len() < 20, "{rows:?}");
    press(cx, "enter");
    assert_eq!(*picks.borrow(), [29, 29]);

    // A click reaches the row under the pointer, and takes the focus.
    handle.set_offset(point(px(0.0), px(-100_000.0)));
    frame(cx);
    click(cx, 50.0, 100.0);
    let clicked = *picks.borrow().last().unwrap();
    assert!(clicked > 1000);
    let rows = frame(cx);
    assert!(!rows.contains(&29), "{rows:?}");
}

#[gpui::test]
fn a_reorderable_list_builds_all_its_virtual_rows(cx: &mut TestAppContext) {
    let moves = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let moves = moves.clone();
        move || {
            let moves = moves.clone();
            List::new("rows")
                .reorderable(Reorderable::new(move |step, _, _| {
                    moves.borrow_mut().push((step.key.clone(), step.to));
                }))
                .virtual_items(3, |i, _, _| {
                    ListItem::new(i, format!("Row {i}")).item_key(format!("key-{i}"))
                })
                .into_any_element()
        }
    });
    // The first row's handle, in reorder mode, moves it down.
    press(cx, "tab");
    press(cx, "enter");
    press(cx, "down");
    assert_eq!(*moves.borrow(), [("key-0".into(), 1)]);
}

fn row_center(index: usize) -> f32 {
    18.0 + 36.0 * index as f32
}

#[gpui::test]
fn list_rows_move_in_reorder_mode(cx: &mut TestAppContext) {
    let order = Rc::new(RefCell::new(vec!["milk", "eggs", "bread"]));
    let cx = mount_groceries(cx, &order);
    activate(cx);

    // Tab reaches the first row's handle; arrows do nothing until Enter
    // turns reorder mode on.
    cx.update(|window, cx| window.focus_next(cx));
    press(cx, "down");
    assert_eq!(*order.borrow(), ["milk", "eggs", "bread"]);
    press(cx, "enter");
    press(cx, "down");
    assert_eq!(*order.borrow(), ["eggs", "milk", "bread"]);
    press(cx, "down");
    assert_eq!(*order.borrow(), ["eggs", "bread", "milk"]);
    // Past the end there is nowhere to go.
    press(cx, "down");
    assert_eq!(*order.borrow(), ["eggs", "bread", "milk"]);
    press(cx, "up");
    assert_eq!(*order.borrow(), ["eggs", "milk", "bread"]);

    // Escape ends the mode; the arrows stop moving the row.
    press(cx, "escape");
    press(cx, "up");
    assert_eq!(*order.borrow(), ["eggs", "milk", "bread"]);

    // A click on a handle turns the mode on too.
    click(cx, HANDLE_X, row_center(2));
    press(cx, "up");
    assert_eq!(*order.borrow(), ["eggs", "bread", "milk"]);

    // The mode outlives the focus: another handle's arrows move nothing,
    // and back on the row's, they move it.
    press(cx, "tab");
    press(cx, "down");
    press(cx, "up");
    assert_eq!(*order.borrow(), ["eggs", "bread", "milk"]);
    press(cx, "shift-tab");
    press(cx, "down");
    assert_eq!(*order.borrow(), ["eggs", "milk", "bread"]);
}

#[gpui::test]
fn a_row_moved_in_reorder_mode_scrolls_into_view(cx: &mut TestAppContext) {
    let order = Rc::new(RefCell::new((0..12).collect::<Vec<usize>>()));
    let scroll = ScrollHandle::new();
    let cx = mount_in_root(cx, {
        let scroll = scroll.clone();
        move || {
            let moves = order.clone();
            let reorderable = Reorderable::new(move |step, window, _| {
                let mut rows = moves.borrow_mut();
                let row: usize = step.key.parse().unwrap();
                rows.retain(|r| *r != row);
                rows.insert(step.to, row);
                window.refresh();
            });
            let rows = order.borrow().clone();
            let rows = rows
                .into_iter()
                .map(|i| ListItem::new(i, format!("Row {i}")).item_key(i.to_string()));
            div()
                .id("area")
                .w(px(240.0))
                .h(px(180.0))
                .overflow_y_scroll()
                .track_scroll(&scroll)
                .contain_scroll(&scroll)
                .child(List::new("rows").reorderable(reorderable).items(rows))
                .into_any_element()
        }
    });
    activate(cx);
    settle(cx);
    cx.update(|window, cx| window.focus_next(cx));
    press(cx, "enter");
    let step = |cx: &mut VisualTestContext, key: &str| {
        press(cx, key);
        settle(cx);
        cx.update(|window, cx| {
            window.simulate_next_frame(cx);
            window.draw(cx).clear(cx);
        });
    };
    for _ in 0..3 {
        step(cx, "down");
    }
    assert_eq!(scroll.offset().y, px(0.0), "the fourth row shows whole");
    step(cx, "down");
    let fifth = scroll.offset().y;
    assert_eq!(fifth, px(-8.0), "just enough for the row");
    step(cx, "down");
    assert_eq!(scroll.offset().y, fifth - px(38.0), "a row and the gap");
    for _ in 0..5 {
        step(cx, "up");
    }
    assert_eq!(scroll.offset().y, px(0.0));
}

#[gpui::test]
fn a_dropped_row_says_whether_the_app_moved_it(cx: &mut TestAppContext) {
    let accepts = Rc::new(Cell::new(false));
    let order = Rc::new(RefCell::new(vec!["milk", "eggs"]));
    let cx = mount_in_root(cx, {
        let accepts = accepts.clone();
        move || {
            let (accepts, moves) = (accepts.clone(), order.clone());
            let reorderable = Reorderable::new(move |_, window, _| {
                if accepts.get() {
                    moves.borrow_mut().reverse();
                    window.refresh();
                }
            });
            let rows = order.borrow().clone().into_iter();
            div()
                .w(px(240.0))
                .child(
                    List::new("groceries")
                        .reorderable(reorderable)
                        .items(rows.map(|key| ListItem::new(key, key).item_key(key))),
                )
                .into_any_element()
        }
    });
    activate(cx);
    let at = |index: usize| point(px(HANDLE_X), px(row_center(index)));
    let drop = |cx: &mut VisualTestContext| {
        cx.simulate_mouse_down(at(0), MouseButton::Left, Modifiers::default());
        settle(cx);
        for to in [
            at(0) + point(px(0.0), px(8.0)),
            at(1) + point(px(0.0), px(6.0)),
        ] {
            cx.simulate_mouse_move(to, Some(MouseButton::Left), Modifiers::default());
            settle(cx);
        }
        cx.simulate_mouse_up(at(1), MouseButton::Left, Modifiers::default());
        settle(cx);
        announced(cx).pop().map(|(text, _)| text)
    };
    let kept = "Reorder cancelled, back to position 1 of 2";
    assert_eq!(drop(cx).as_deref(), Some(kept));
    accepts.set(true);
    assert_eq!(drop(cx).as_deref(), Some("Dropped, position 2 of 2"));
}

#[gpui::test]
fn list_rows_tell_what_they_are_and_their_states(cx: &mut TestAppContext) {
    use gpui::accesskit::AriaCurrent;
    let cx = mount(cx, || {
        List::new("files")
            .item(ListItem::new("notes", "Notes").selected(true))
            .item(ListItem::new("old", "Old").disabled(true))
            .item(
                ListItem::new("photos", "Photos")
                    .selected(true)
                    .on_click(|_, _, _| {}),
            )
            .into_any_element()
    });
    for name in ["Notes", "Photos"] {
        let current = written_node(cx, name).aria_current();
        assert_eq!(current, Some(AriaCurrent::True), "{name}");
    }
    assert!(written_node(cx, "Old").is_disabled());
    assert_eq!(nodes_with_role(cx, "ListItem").len(), 3);
    assert_eq!(nodes_with_role(cx, "Button").len(), 1);
}

#[gpui::test]
fn list_rows_drag_by_their_handle(cx: &mut TestAppContext) {
    let order = Rc::new(RefCell::new(vec!["milk", "eggs", "bread"]));
    let cx = mount_groceries(cx, &order);
    let drag = |cx: &mut VisualTestContext, from: f32, to: f32| {
        let left = Some(MouseButton::Left);
        cx.simulate_mouse_down(
            point(px(HANDLE_X), px(from)),
            MouseButton::Left,
            Modifiers::default(),
        );
        cx.update(|window, cx| window.draw(cx).clear(cx));
        for y in [from + 2.0, from + (to - from) / 2.0, to] {
            cx.simulate_mouse_move(point(px(HANDLE_X), px(y)), left, Modifiers::default());
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }
    };
    let drop = |cx: &mut VisualTestContext, at: f32| {
        cx.simulate_mouse_up(
            point(px(HANDLE_X), px(at)),
            MouseButton::Left,
            Modifiers::default(),
        );
        cx.update(|window, cx| window.draw(cx).clear(cx));
    };

    // The first row, dragged past the last row's center, lands last.
    drag(cx, row_center(0), row_center(2) + 6.0);
    assert_eq!(
        *order.borrow(),
        ["milk", "eggs", "bread"],
        "nothing moves before the drop"
    );
    drop(cx, row_center(2) + 6.0);
    assert_eq!(*order.borrow(), ["eggs", "bread", "milk"]);

    // Escape cancels a drag: the drop then moves nothing.
    drag(cx, row_center(2), row_center(0));
    press(cx, "escape");
    drop(cx, row_center(0));
    assert_eq!(*order.borrow(), ["eggs", "bread", "milk"]);

    // A drag does not turn reorder mode on.
    drag(cx, row_center(1), row_center(0) - 6.0);
    drop(cx, row_center(0) - 6.0);
    assert_eq!(*order.borrow(), ["bread", "eggs", "milk"]);
    press(cx, "down");
    assert_eq!(*order.borrow(), ["bread", "eggs", "milk"]);
}

#[gpui::test]
fn a_dragged_list_row_scrolls_the_container_near_its_edges(cx: &mut TestAppContext) {
    let moves = Rc::new(RefCell::new(Vec::new()));
    let scroll = ScrollHandle::new();
    let cx = mount_in_root(cx, {
        let (moves, scroll) = (moves.clone(), scroll.clone());
        move || {
            let moves = moves.clone();
            let rows = List::new("rows")
                .reorderable(Reorderable::new(move |step, _, _| {
                    moves.borrow_mut().push((step.key.clone(), step.to));
                }))
                .items(
                    (0..20)
                        .map(|i| ListItem::new(i, format!("Row {i}")).item_key(format!("key-{i}"))),
                );
            div()
                .id("area")
                .w(px(240.0))
                .h(px(180.0))
                .overflow_y_scroll()
                .track_scroll(&scroll)
                .contain_scroll(&scroll)
                .child(rows)
                .into_any_element()
        }
    });
    activate(cx);
    settle(cx);
    let at = |y: f32| point(px(HANDLE_X), px(y));
    let left = Some(MouseButton::Left);
    let frames = |cx: &mut VisualTestContext, count: usize| {
        for _ in 0..count {
            cx.executor().advance_clock(Duration::from_millis(20));
            cx.update(|window, cx| {
                window.simulate_next_frame(cx);
                window.draw(cx).clear(cx);
            });
        }
    };
    cx.simulate_mouse_down(at(row_center(0)), MouseButton::Left, Modifiers::default());
    settle(cx);
    cx.simulate_mouse_move(at(row_center(0) + 10.0), left, Modifiers::default());
    cx.simulate_mouse_move(at(row_center(2)), left, Modifiers::default());
    frames(cx, 5);
    assert_eq!(scroll.offset().y, px(0.0), "no edge is near");

    // The row's center stops at the edge, so its bottom is 18 past it: seven
    // pixels a tick.
    cx.simulate_mouse_move(at(400.0), left, Modifiers::default());
    frames(cx, 2);
    let before = scroll.offset().y;
    frames(cx, 10);
    assert_eq!(before - scroll.offset().y, px(70.0));

    // On to the end, where it stops and the row can land last.
    frames(cx, 100);
    assert_eq!(scroll.offset().y, -scroll.max_offset().y);
    cx.simulate_mouse_up(at(400.0), MouseButton::Left, Modifiers::default());
    settle(cx);
    assert_eq!(moves.borrow().as_slice(), [("key-0".into(), 19)]);

    // Up again from the last row, which now lies at the bottom.
    let row = f32::from(scroll.bounds().bottom()) - 18.0;
    cx.simulate_mouse_down(at(row), MouseButton::Left, Modifiers::default());
    settle(cx);
    cx.simulate_mouse_move(at(row - 10.0), left, Modifiers::default());
    cx.simulate_mouse_move(at(0.0), left, Modifiers::default());
    frames(cx, 120);
    assert_eq!(scroll.offset().y, px(0.0));
    cx.simulate_mouse_up(at(0.0), MouseButton::Left, Modifiers::default());
    settle(cx);
    assert_eq!(moves.borrow()[1..], [("key-19".into(), 0)]);
}
