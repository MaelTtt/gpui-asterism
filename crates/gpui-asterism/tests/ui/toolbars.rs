//! `Toolbar`, `ButtonGroup` and `ToggleButton`.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

use gpui_asterism::{
    Button, ButtonGroup, ButtonVariant, IntoElement, ParentElement as _, Popover, SegmentedControl,
    SegmentedControlItem, SharedString, Styled as _, TestAppContext, TextInput, ToggleButton,
    ToggleButtonGroup, ToggleButtonGroupType, Toolbar, div,
};

use crate::common::*;

#[gpui::test]
fn toolbar_arrows_move_across_its_lanes(cx: &mut TestAppContext) {
    let clicks = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let clicks = clicks.clone();
        move || {
            let button = |name: &'static str| {
                let clicks = clicks.clone();
                Button::new(name, name)
                    .variant(ButtonVariant::Ghost)
                    .on_click(move |_, _, _| clicks.borrow_mut().push(name))
            };
            Toolbar::new("editing", "Editing")
                .start(button("cut"))
                .start(button("copy"))
                .end(button("save"))
                .into_any_element()
        }
    });
    press(cx, "tab");
    for key in ["right", "right", "right", "left"] {
        press(cx, "enter");
        press(cx, key);
    }
    press(cx, "enter");
    assert_eq!(
        *clicks.borrow(),
        ["cut", "copy", "save", "cut", "save"],
        "arrows cross from the start lane to the end lane and wrap"
    );
}

/// A toolbar between two buttons, holding buttons, a button group, a text
/// field and a segmented control.
#[gpui::test]
fn a_toolbar_is_one_tab_stop(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        div()
            .child(Button::new("before", "Before"))
            .child(
                Toolbar::new("tools", "Tools")
                    .start(Button::new("cut", "Cut"))
                    .start(Button::new("copy", "Copy"))
                    .start(
                        ButtonGroup::new("history", "History")
                            .child(Button::new("undo", "Undo"))
                            .child(Button::new("redo", "Redo")),
                    )
                    .start(TextInput::new("find", "Find").label_hidden(true))
                    .start(
                        SegmentedControl::new("view", "View")
                            .value("list")
                            .item(SegmentedControlItem::new("list", "List"))
                            .item(SegmentedControlItem::new("grid", "Grid"))
                            .on_change(|_, _, _| {}),
                    )
                    .end(Button::new("save", "Save")),
            )
            .child(Button::new("after", "After"))
            .into_any_element()
    });
    activate(cx);
    let mut go = |keys: &[&str], to: &str, why: &str| {
        for key in keys {
            press_settled(cx, key);
        }
        assert_eq!(focused_label(cx).as_deref(), Some(to), "{why}");
    };
    go(&["tab"], "Before", "the first stop of the window");
    go(&["tab"], "Cut", "Tab enters at the first item");
    go(&["tab"], "After", "and leaves from there");
    go(
        &["shift-tab"],
        "Cut",
        "entered backward, the same item has it",
    );
    go(&["right"], "Copy", "arrows move inside");
    go(&["shift-tab"], "Before", "Shift-Tab leaves");
    go(&["tab"], "Copy", "the item that had focus gets it back");
    go(&["end"], "Save", "End goes to the last item");
    go(&["home"], "Cut", "and Home to the first");
    go(&["left", "tab"], "After", "the last item leaves too");
    go(
        &["shift-tab", "home", "right", "right"],
        "Undo",
        "into a group",
    );
    go(&["right"], "Redo", "whose arrows stay in it");
    go(&["tab"], "Find", "so Tab goes on in the toolbar");
    go(&["tab"], "List", "a field's arrows move its caret");
    go(&["tab"], "Save", "a control's own arrows choose in it");
    go(&["tab"], "After", "and the last item leaves");
    go(&["tab"], "Before", "around the window's end");

    cx.update(|window, cx| {
        gpui::base::LayoutDirection::Rtl.set_global(cx);
        window.refresh();
    });
    settle(cx);
    let mut go = |keys: &[&str], to: &str| {
        for key in keys {
            press_settled(cx, key);
        }
        assert_eq!(focused_label(cx).as_deref(), Some(to), "right to left");
    };
    go(&["tab", "home"], "Cut");
    go(&["left"], "Copy");
    go(&["tab"], "After");
}

/// A menu's keys stay its own while it is open from a toolbar.
#[gpui::test]
fn a_menu_opened_from_a_toolbar_keeps_its_keys(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        div()
            .child(
                Toolbar::new("tools", "Tools")
                    .start(Button::new("cut", "Cut"))
                    .start(
                        Popover::new("more", Button::new("open", "Open"))
                            .has_close_button(false)
                            .content(
                                div()
                                    .child(Button::new("one", "One"))
                                    .child(Button::new("two", "Two")),
                            ),
                    ),
            )
            .child(Button::new("after", "After"))
            .into_any_element()
    });
    activate(cx);
    for key in ["tab", "right", "enter"] {
        press_settled(cx, key);
        settle(cx);
    }
    settle(cx);
    let mut go = |keys: &[&str], to: &str, why: &str| {
        for key in keys {
            press_settled(cx, key);
            settle(cx);
        }
        assert_eq!(focused_label(cx).as_deref(), Some(to), "{why}");
    };
    go(&[], "One", "the popover takes focus");
    go(&["tab"], "Two", "Tab moves in it");
    go(&["tab"], "One", "and stays in it");
    go(
        &["right"],
        "One",
        "arrows do not take it back to the toolbar",
    );
    go(&["end"], "One", "nor does End");
    go(&["escape"], "Open", "closing it returns to its button");
    go(&["tab"], "After", "which is an item of the toolbar again");
}

#[gpui::test]
fn button_group_arrows_move_between_its_buttons(cx: &mut TestAppContext) {
    let clicks = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let clicks = clicks.clone();
        move || {
            let button = |name: &'static str| {
                let clicks = clicks.clone();
                Button::new(name, name).on_click(move |_, _, _| clicks.borrow_mut().push(name))
            };
            div()
                .flex()
                .gap_2()
                .child(
                    ButtonGroup::new("clipboard", "Clipboard")
                        .child(button("copy"))
                        .child(button("cut").tooltip("Cut the selection"))
                        .child(button("paste")),
                )
                .child(
                    ButtonGroup::new("history", "History")
                        .orientation(gpui::Axis::Vertical)
                        .child(button("undo"))
                        .child(button("redo")),
                )
                .into_any_element()
        }
    });
    press(cx, "tab");
    for key in ["right", "right", "right", "left"] {
        press(cx, "enter");
        press(cx, key);
    }
    press(cx, "enter");
    assert_eq!(
        *clicks.borrow(),
        ["copy", "cut", "paste", "copy", "paste"],
        "arrows move along a horizontal group, through a tooltip's button, and wrap"
    );
    clicks.borrow_mut().clear();
    press(cx, "tab");
    press(cx, "enter");
    press(cx, "down");
    press(cx, "enter");
    press(cx, "up");
    press(cx, "enter");
    assert_eq!(
        *clicks.borrow(),
        ["undo", "redo", "undo"],
        "up and down move along a vertical group"
    );
}

#[gpui::test]
fn a_disabled_button_group_disables_its_buttons(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    let disabled = Rc::new(Cell::new(false));
    let cx = mount(cx, {
        let (clicks, disabled) = (clicks.clone(), disabled.clone());
        move || {
            let button = |name: &'static str| {
                let clicks = clicks.clone();
                Button::new(name, name).on_click(move |_, _, _| clicks.set(clicks.get() + 1))
            };
            ButtonGroup::new("clipboard", "Clipboard")
                .disabled(disabled.get())
                .child(button("copy"))
                .child(button("paste"))
                .into_any_element()
        }
    });
    click(cx, 10.0, 16.0);
    assert_eq!(
        clicks.get(),
        1,
        "a member of an enabled group takes a press"
    );
    disabled.set(true);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    click(cx, 10.0, 16.0);
    assert_eq!(
        clicks.get(),
        1,
        "a member of a disabled group takes no press"
    );
}

#[gpui::test]
fn a_toggle_button_reports_its_next_state(cx: &mut TestAppContext) {
    let pressed = Rc::new(Cell::new(false));
    let cx = mount(cx, {
        let pressed = pressed.clone();
        move || {
            let setter = pressed.clone();
            ToggleButton::new("bold", "Bold")
                .pressed(pressed.get())
                .on_change(move |next, _, _| setter.set(*next))
                .into_any_element()
        }
    });
    click(cx, 10.0, 16.0);
    assert!(pressed.get(), "a click presses it");
    click(cx, 10.0, 16.0);
    assert!(!pressed.get(), "a second click releases it");
    press(cx, "tab");
    press(cx, "space");
    assert!(pressed.get(), "Space toggles it too");
}

#[gpui::test]
fn a_toggle_button_shows_its_next_state_while_its_action_runs(cx: &mut TestAppContext) {
    let reported = Rc::new(RefCell::new(Vec::new()));
    let actions = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(cx, {
        let (reported, actions) = (reported.clone(), actions.clone());
        move || {
            let (reported, actions) = (reported.clone(), actions.clone());
            // The owner never commits the state, so only the optimistic
            // state can change what the next click asks for.
            ToggleButton::new("favorite", "Favorite")
                .on_change(move |next, _, _| reported.borrow_mut().push(*next))
                .pressed_change_action(move |next, _, cx| {
                    actions.borrow_mut().push(next);
                    cx.background_executor().timer(Duration::from_secs(1))
                })
                .into_any_element()
        }
    });
    click(cx, 10.0, 16.0);
    click(cx, 10.0, 16.0);
    assert_eq!(
        *reported.borrow(),
        [true, false],
        "a click while the action runs reverses the shown state"
    );
    assert_eq!(*actions.borrow(), [true, false]);
    cx.executor().advance_clock(Duration::from_secs(2));
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    click(cx, 10.0, 16.0);
    assert_eq!(
        reported.borrow().last(),
        Some(&true),
        "once the actions settle it shows the owner's state again"
    );
}

#[gpui::test]
fn a_toggle_button_group_selects_one_or_several(cx: &mut TestAppContext) {
    let multiple = Rc::new(Cell::new(false));
    let value: Rc<RefCell<Vec<SharedString>>> = Rc::new(RefCell::new(Vec::new()));
    let disabled = Rc::new(Cell::new(false));
    let cx = mount(cx, {
        let (multiple, value, disabled) = (multiple.clone(), value.clone(), disabled.clone());
        move || {
            let toggle = |name: &'static str| {
                ToggleButton::new(name, name)
                    .icon(name)
                    .icon_only(true)
                    .value(name)
            };
            let setter = value.clone();
            ToggleButtonGroup::new("format", "Formatting")
                .kind(if multiple.get() {
                    ToggleButtonGroupType::Multiple
                } else {
                    ToggleButtonGroupType::Single
                })
                .value(value.borrow().clone())
                .on_change(move |next, _, _| *setter.borrow_mut() = next.to_vec())
                .disabled(disabled.get())
                .child(toggle("a"))
                .child(toggle("b"))
                .into_any_element()
        }
    });
    // Icon-only toggles 32px square, 4px apart.
    let (a, b) = (16.0, 52.0);
    let values = |value: &Rc<RefCell<Vec<SharedString>>>| {
        value
            .borrow()
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
    };
    click(cx, a, 16.0);
    assert_eq!(values(&value), ["a"]);
    click(cx, b, 16.0);
    assert_eq!(
        values(&value),
        ["b"],
        "a single group presses one at a time"
    );
    click(cx, b, 16.0);
    assert!(
        values(&value).is_empty(),
        "pressing the pressed one releases it"
    );

    multiple.set(true);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    click(cx, a, 16.0);
    click(cx, b, 16.0);
    assert_eq!(
        values(&value),
        ["a", "b"],
        "a multiple group presses several"
    );
    click(cx, a, 16.0);
    assert_eq!(values(&value), ["b"]);

    disabled.set(true);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    click(cx, a, 16.0);
    assert_eq!(values(&value), ["b"], "a disabled group takes no press");
}
