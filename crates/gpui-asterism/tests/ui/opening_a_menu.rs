//! How menus and popovers open, and where that leaves focus.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui_asterism::{
    AnyElement, Button, DropdownMenu, DropdownMenuItem, IntoElement, KeyDownEvent, KeyUpEvent,
    Keystroke, ParentElement as _, Popover, TestAppContext, VisualTestContext, Window, div, px,
};

use crate::common::*;

/// What the focused control is called, empty for none.
fn focused_label(cx: &mut VisualTestContext) -> String {
    focused_node(cx).unwrap_or_default()
}

#[gpui::test]
fn a_key_held_as_a_menu_opens_picks_nothing(cx: &mut TestAppContext) {
    let chosen = Rc::new(RefCell::new(Vec::new()));
    let opened = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, dropdown(&chosen, &opened));
    activate(cx);
    press(cx, "tab");
    for key in ["enter", "space"] {
        let keystroke = Keystroke::parse(key).unwrap();
        for is_held in [false, true, true] {
            cx.simulate_event(KeyDownEvent {
                keystroke: keystroke.clone(),
                is_held,
                prefer_character_input: false,
            });
            settle(cx);
        }
        cx.simulate_event(KeyUpEvent { keystroke });
        settle(cx);
        assert!(chosen.borrow().is_empty(), "{key}: {:?}", chosen.borrow());
        assert_eq!(opened.borrow().last(), Some(&true), "{key} opened it");
        press_settled(cx, "escape");
    }
}

#[gpui::test]
fn tab_closes_a_menu_and_goes_on_from_its_button(cx: &mut TestAppContext) {
    let chosen = Rc::new(RefCell::new(Vec::new()));
    let opened = Rc::new(RefCell::new(Vec::new()));
    let menu = dropdown(&chosen, &opened);
    let cx = mount_in_root(cx, move || {
        div()
            .child(Button::new("before", "Before"))
            .child(menu())
            .child(Button::new("after", "After"))
            .into_any_element()
    });
    activate(cx);
    for (key, reached) in [("tab", "After"), ("shift-tab", "Before")] {
        while focused_label(cx) != "Actions" {
            press_settled(cx, "tab");
        }
        press_settled(cx, "down");
        assert_eq!(focused_label(cx), "Edit");
        press_settled(cx, key);
        assert_eq!(opened.borrow().last(), Some(&false), "{key} closes it");
        assert_eq!(focused_label(cx), reached);
    }
}

/// A controlled dropdown menu of Undo (disabled), Edit and Copy, after a
/// button.
fn controlled_dropdown(open: &Rc<Cell<bool>>) -> impl Fn() -> AnyElement + 'static {
    let open = open.clone();
    move || {
        let change = open.clone();
        div()
            .child(Button::new("page", "Page"))
            .child(
                DropdownMenu::new("actions")
                    .button(Button::new("actions-button", "Actions"))
                    .open(open.get())
                    .on_open_change(move |next, _, _| change.set(*next))
                    .child(DropdownMenuItem::new("Undo").disabled(true))
                    .child(DropdownMenuItem::new("Edit"))
                    .child(DropdownMenuItem::new("Copy")),
            )
            .into_any_element()
    }
}

#[gpui::test]
fn a_menu_opened_from_code_lands_on_its_first_enabled_row(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(false));
    let cx = mount_in_root(cx, controlled_dropdown(&open));
    activate(cx);
    press_settled(cx, "tab");
    open.set(true);
    settle(cx);
    settle(cx);
    assert_eq!(focused_label(cx), "Edit");
    press_settled(cx, "escape");
    assert!(!open.get());
    assert_eq!(focused_label(cx), "Page", "focus goes back");
    // A press leaves focus on the menu, no row lit.
    let (x, y) = center_of(cx, "Actions");
    click(cx, x, y);
    settle(cx);
    assert!(open.get());
    let menus = nodes_with_role(cx, "Menu");
    assert_eq!(menus.len(), 1);
    assert_eq!(menus[0]["label"], "Actions");
    assert_eq!(nodes_with_role(cx, "MenuItem").len(), 3);
    let rows = ["Undo", "Edit", "Copy"];
    assert!(!rows.contains(&focused_label(cx).as_str()));
}

#[gpui::test]
fn a_menu_drawn_open_takes_no_focus(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(true));
    let cx = mount_in_root(cx, controlled_dropdown(&open));
    activate(cx);
    settle(cx);
    assert!(cx.update(|window, cx| window.focused(cx).is_none()));
    // Tab goes through the page as before; Down on the trigger goes in.
    press_settled(cx, "tab");
    assert_eq!(focused_label(cx), "Page");
    press_settled(cx, "tab");
    assert_eq!(focused_label(cx), "Actions");
    press_settled(cx, "down");
    assert_eq!(focused_label(cx), "Edit");
    press_settled(cx, "escape");
    assert!(!open.get());
    assert_eq!(focused_label(cx), "Actions", "focus goes back");
    // Opened again, it is opened from code.
    open.set(true);
    settle(cx);
    settle(cx);
    assert_eq!(focused_label(cx), "Edit");
}

#[gpui::test]
fn escape_closes_a_menu_drawn_open_from_the_page(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(true));
    let cx = mount_in_root(cx, controlled_dropdown(&open));
    activate(cx);
    press_settled(cx, "tab");
    press_settled(cx, "escape");
    assert!(!open.get());
    assert_eq!(focused_label(cx), "Page");
}

#[gpui::test]
fn a_loading_trigger_opens_nothing(cx: &mut TestAppContext) {
    let opened = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, {
        let opened = opened.clone();
        move || {
            let on_open = |opened: &Rc<Cell<i32>>| {
                let opened = opened.clone();
                move |_: &bool, _: &mut Window, _: &mut gpui::App| opened.set(opened.get() + 1)
            };
            div()
                .child(
                    DropdownMenu::new("menu")
                        .button(Button::new("menu-button", "Actions").loading(true))
                        .on_open_change(on_open(&opened))
                        .child(DropdownMenuItem::new("Edit")),
                )
                .child(
                    Popover::new("popover", Button::new("more", "More").loading(true))
                        .on_open_change(on_open(&opened))
                        .content("Details"),
                )
                .into_any_element()
        }
    });
    activate(cx);
    for label in ["Actions", "More"] {
        press_settled(cx, "tab");
        assert_eq!(focused_label(cx), label);
        for key in ["enter", "space", "down", "up"] {
            press_settled(cx, key);
        }
        let (x, y) = center_of(cx, label);
        click(cx, x, y);
        settle(cx);
        assert_eq!(opened.get(), 0, "{label}");
    }
}

#[gpui::test]
fn page_keys_move_through_a_long_menu_by_what_it_shows(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        DropdownMenu::new("actions")
            .button(Button::new("actions-button", "Actions"))
            .menu_max_height(px(180.0))
            .children((0..30).map(|i| DropdownMenuItem::new(format!("Row {i}")).disabled(i == 0)))
            .into_any_element()
    });
    activate(cx);
    let row = |cx: &mut VisualTestContext| -> usize { focused_label(cx)[4..].parse().unwrap() };
    press(cx, "tab");
    press_settled(cx, "down");
    assert_eq!(row(cx), 1);
    // To the last row shown, then a view further each time, never around.
    press_settled(cx, "pagedown");
    let first = row(cx);
    assert!((3..8).contains(&first), "{first}");
    press_settled(cx, "pagedown");
    let second = row(cx);
    assert!((first + 2..=first + 6).contains(&second), "{second}");
    for _ in 0..12 {
        press_settled(cx, "pagedown");
    }
    assert_eq!(row(cx), 29);
    // Back to the first row shown, then on to the first of all, a disabled
    // one.
    press_settled(cx, "pageup");
    let back = row(cx);
    assert!((23..28).contains(&back), "{back}");
    for _ in 0..12 {
        press_settled(cx, "pageup");
    }
    assert_eq!(row(cx), 0);
}
