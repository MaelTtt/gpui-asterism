//! `TransferList`.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui_asterism::{
    IntoElement, ParentElement as _, Reorderable, SharedString, Styled as _, TestAppContext,
    VisualTestContext, div, px,
};

use crate::common::*;

use gpui_asterism::{TransferList, TransferListOption};

type Value = Rc<RefCell<Vec<SharedString>>>;

fn holding(names: &[&'static str]) -> Value {
    Rc::new(RefCell::new(names.iter().map(|&n| n.into()).collect()))
}

/// A list of columns `width` wide that applies what it reports.
fn open<'a>(
    cx: &'a mut TestAppContext,
    value: &Value,
    width: f32,
    configure: impl Fn(TransferList) -> TransferList + 'static,
) -> &'a mut VisualTestContext {
    let value = value.clone();
    let cx = mount_in_root(cx, move || {
        let kept = value.clone();
        let list = TransferList::new("columns", "Columns")
            .options([
                TransferListOption::new("name", "Name").description("Who it is"),
                TransferListOption::new("status", "Status"),
                TransferListOption::new("owner", "Owner").group("People"),
                TransferListOption::new("id", "Number").transfer_disabled(true),
            ])
            .value(value.borrow().clone())
            .on_change(move |next, window, _| {
                *kept.borrow_mut() = next.to_vec();
                window.refresh();
            });
        div().w(px(width)).child(configure(list)).into_any_element()
    });
    activate(cx);
    settle(cx);
    cx
}

/// Lets focus follow the button a transfer took away.
fn next_frame(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.simulate_next_frame(cx));
    settle(cx);
}

fn focus(cx: &mut VisualTestContext, name: &str) {
    for _ in 0..20 {
        if focused_button(cx).as_deref() == Some(name) {
            return;
        }
        press_settled(cx, "tab");
    }
    panic!("Tab does not reach {name}");
}

#[gpui::test]
fn options_move_across_and_it_is_said(cx: &mut TestAppContext) {
    let value = holding(&["name"]);
    let cx = open(cx, &value, 720.0, |list| list);
    click_label(cx, "Add Owner");
    assert_eq!(*value.borrow(), ["name", "owner"]);
    assert!(says(cx, "Owner added. 2 items selected."));
    click_label(cx, "Remove Name");
    assert_eq!(*value.borrow(), ["owner"]);
    assert!(says(cx, "Name removed. 1 item selected."));
    assert!(shown_buttons(cx).contains(&"Add Name".to_owned()));
    // An option that stays has a button that does nothing.
    click_label(cx, "Add Number");
    assert_eq!(*value.borrow(), ["owner"]);
}

#[gpui::test]
fn a_change_the_owner_refuses_is_not_said(cx: &mut TestAppContext) {
    let value = holding(&["name"]);
    let cx = open(cx, &value, 720.0, |list| list.on_change(|_, _, _| {}));
    click_label(cx, "Add Owner");
    assert_eq!(*value.borrow(), ["name"]);
    let said = announced(cx);
    assert!(
        !said.iter().any(|(said, _)| said.contains("added")),
        "{said:?}"
    );
}

#[gpui::test]
fn focus_goes_to_the_button_in_its_place(cx: &mut TestAppContext) {
    let value = holding(&["name", "status", "owner"]);
    let cx = open(cx, &value, 720.0, |list| list.has_search(true));
    focus(cx, "Remove Status");
    press_settled(cx, "enter");
    next_frame(cx);
    assert_eq!(*value.borrow(), ["name", "owner"]);
    assert_eq!(focused_button(cx).as_deref(), Some("Remove Owner"));
    // After the last one, the one before it.
    press_settled(cx, "enter");
    next_frame(cx);
    assert_eq!(focused_button(cx).as_deref(), Some("Remove Name"));
    // With none left, the search field, which takes what is typed.
    press_settled(cx, "enter");
    next_frame(cx);
    assert!(value.borrow().is_empty());
    cx.simulate_input("own");
    settle(cx);
    assert!(says(cx, "1 item found."));
}

#[gpui::test]
fn a_search_filters_both_lists(cx: &mut TestAppContext) {
    let value = holding(&["name"]);
    let moves = Rc::new(Cell::new(0));
    let counted = moves.clone();
    let cx = open(cx, &value, 720.0, move |list| {
        let counted = counted.clone();
        list.has_search(true)
            .reorderable(Reorderable::new(move |_, _, _| {
                counted.set(counted.get() + 1);
            }))
    });
    let handles = |cx: &mut VisualTestContext| {
        shown_buttons(cx)
            .iter()
            .filter(|name| name.starts_with("Reorder"))
            .count()
    };
    assert_eq!(handles(cx), 1);
    press_settled(cx, "tab");
    // A description, a label and a group are all searched.
    for (query, left) in [
        ("who", vec!["Remove Name"]),
        ("STAT", vec!["Add Status"]),
        ("people", vec!["Add Owner"]),
    ] {
        press_settled(cx, "secondary-a");
        cx.simulate_input(query);
        settle(cx);
        let shown = shown_buttons(cx);
        let shown: Vec<_> = shown
            .iter()
            .filter(|name| !name.starts_with("Clear"))
            .collect();
        assert_eq!(shown, left.iter().collect::<Vec<_>>(), "{query}");
    }
    press_settled(cx, "secondary-a");
    cx.simulate_input("zzz");
    settle(cx);
    assert!(says(cx, "No results"));
    assert_eq!(handles(cx), 0);
    assert_eq!(moves.get(), 0);
}

#[gpui::test]
fn all_that_can_move_moves_at_once(cx: &mut TestAppContext) {
    let value = holding(&["gone", "status"]);
    let cx = open(cx, &value, 720.0, |list| {
        list.has_clear(true).has_select_all(true)
    });
    click_label(cx, "Add all");
    assert_eq!(*value.borrow(), ["gone", "status", "name", "owner"]);
    assert!(says(cx, "2 items added."));
    // A value no option has stays, as does an option that cannot move.
    value.borrow_mut().push("id".into());
    cx.update(|window, _| window.refresh());
    settle(cx);
    click_label(cx, "Clear");
    assert_eq!(*value.borrow(), ["gone", "id"]);
    assert!(says(cx, "3 items removed."));
    click_label(cx, "Clear");
    assert_eq!(*value.borrow(), ["gone", "id"]);
}

#[gpui::test]
fn a_reorder_reports_a_place_among_the_values(cx: &mut TestAppContext) {
    let value = holding(&["name", "gone", "status"]);
    let moves = Rc::new(RefCell::new(Vec::new()));
    let kept = moves.clone();
    let cx = open(cx, &value, 720.0, move |list| {
        let kept = kept.clone();
        list.reorderable(Reorderable::new(move |step, _, _| {
            kept.borrow_mut().push((step.key.clone(), step.to));
        }))
    });
    press_settled(cx, "tab");
    press_settled(cx, "tab");
    press_settled(cx, "enter");
    press_settled(cx, "down");
    press_settled(cx, "up");
    assert_eq!(*moves.borrow(), [("name".into(), 2)]);
}

#[gpui::test]
fn a_disabled_list_changes_nothing(cx: &mut TestAppContext) {
    let value = holding(&["name", "status"]);
    let cx = open(cx, &value, 720.0, |list| {
        list.disabled(true)
            .has_clear(true)
            .has_select_all(true)
            .reorderable(Reorderable::new(|_, _, _| panic!("reordered")))
    });
    for name in ["Add Owner", "Remove Name", "Clear", "Add all"] {
        click_label(cx, name);
    }
    assert_eq!(*value.borrow(), ["name", "status"]);
}

#[gpui::test]
fn the_lists_stack_where_there_is_little_width(cx: &mut TestAppContext) {
    let value = holding(&["name"]);
    for (width, apart) in [(640.0, 0.0), (641.0, 320.5)] {
        let cx = open(cx, &value, width, |list| list);
        let ((remove, _), (add, _)) = (center_of(cx, "Remove Name"), center_of(cx, "Add Status"));
        assert!(
            (add - remove - apart).abs() <= 1.0,
            "{width}: {remove} {add}"
        );
    }
}
