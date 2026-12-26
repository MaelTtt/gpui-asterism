//! `NumberInput`.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui_asterism::{
    IntoElement, Modifiers, MouseButton, NumberInput, ParentElement as _, Role, ScrollDelta,
    ScrollEvent, TestAppContext, VisualTestContext, div, point, prelude::FluentBuilder as _, px,
};

use crate::common::*;

// The 16px stepper column ends at the field's right border; the increment
// fills its top half, the decrement its bottom half.
const INCREMENT: (f32, f32) = (231.0, 36.0);

const DECREMENT: (f32, f32) = (231.0, 52.0);

#[gpui::test]
fn a_number_input_commits_its_draft_on_enter_and_blur(cx: &mut TestAppContext) {
    let entered = Rc::new(RefCell::new(Vec::new()));
    let value = Rc::new(Cell::new(Some(5.0)));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(
        cx,
        number_input(&value, &reported, {
            let entered = entered.clone();
            move |input| {
                let entered = entered.clone();
                input
                    .max(100.0)
                    .on_enter(move |value, _, _| entered.borrow_mut().push(*value))
            }
        }),
    );
    activate(cx);

    click(cx, FIELD.0, FIELD.1);
    press(cx, "end");
    press(cx, "backspace");
    cx.simulate_input("12");
    draw(cx);
    assert!(reported.borrow().is_empty(), "typing only drafts");
    press(cx, "enter");
    assert_eq!(*reported.borrow(), [Some(12.0)]);
    assert_eq!(*entered.borrow(), [Some(12.0)], "the number it commits");
    press(cx, "enter");
    assert_eq!(*entered.borrow(), [Some(12.0); 2], "nothing to commit");

    // Past the range, a draft commits as the bound.
    cx.simulate_input("00");
    draw(cx);
    cx.update(|window, cx| {
        window.blur(cx);
        window.draw(cx).clear(cx);
    });
    assert_eq!(*reported.borrow(), [Some(12.0), Some(100.0)]);
}

#[gpui::test]
fn a_number_input_keeps_text_that_is_no_number_and_says_so(cx: &mut TestAppContext) {
    let value = Rc::new(Cell::new(Some(5.0)));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let errors = Rc::new(RefCell::new(Vec::<Option<String>>::new()));
    let cx = mount(
        cx,
        number_input(&value, &reported, {
            let errors = errors.clone();
            move |input| {
                let errors = errors.clone();
                input.on_entry_error_change(move |error, _, _| {
                    errors
                        .borrow_mut()
                        .push(error.as_ref().map(|e| e.kind().to_owned()));
                })
            }
        }),
    );
    activate(cx);

    click(cx, FIELD.0, FIELD.1);
    press(cx, "end");
    cx.simulate_input("x");
    draw(cx);
    assert!(errors.borrow().is_empty(), "no rejection while typing");
    press(cx, "enter");
    assert_eq!(*errors.borrow(), [Some("unreadable".to_owned())]);
    assert!(reported.borrow().is_empty());

    // Valid again, the rejection ends; Enter commits.
    press(cx, "backspace");
    assert_eq!(*errors.borrow(), [Some("unreadable".to_owned()), None]);
    cx.simulate_input("1");
    draw(cx);
    press(cx, "enter");
    assert_eq!(*reported.borrow(), [Some(51.0)]);
}

#[gpui::test]
fn a_removed_number_input_takes_its_error_back(cx: &mut TestAppContext) {
    let shown = Rc::new(Cell::new(true));
    let errors = Rc::new(RefCell::new(Vec::<bool>::new()));
    let cx = mount(cx, {
        let (shown, errors) = (shown.clone(), errors.clone());
        move || {
            let errors = errors.clone();
            div()
                .when(shown.get(), |this| {
                    this.child(
                        NumberInput::new("quantity", "Quantity")
                            .width(px(240.0))
                            .min(2.0)
                            .max(9.0)
                            .value(5.0)
                            .on_entry_error_change(move |error, _, _| {
                                errors.borrow_mut().push(error.is_some());
                            }),
                    )
                })
                .into_any_element()
        }
    });
    activate(cx);
    let field = &nodes_with_role(cx, "SpinButton")[0].to_string();
    assert!(field.contains("2.0") && field.contains("9.0"), "{field}");
    click(cx, FIELD.0, FIELD.1);
    cx.simulate_input("x");
    press(cx, "enter");
    assert_eq!(*errors.borrow(), [true]);
    shown.set(false);
    cx.update(|window, _| window.refresh());
    settle(cx);
    assert_eq!(*errors.borrow(), [true, false]);
}

#[gpui::test]
fn number_input_keys_step_on_the_grid(cx: &mut TestAppContext) {
    let value = Rc::new(Cell::new(Some(5.0)));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(
        cx,
        number_input(&value, &reported, |input| input.min(0.0).max(8.0).step(2.0)),
    );
    activate(cx);

    click(cx, FIELD.0, FIELD.1);
    press(cx, "up");
    press(cx, "up");
    press(cx, "up");
    press(cx, "down");
    // 5 lands on 6 of the grid from 0, then 8, the bound, holds.
    assert_eq!(*reported.borrow(), [Some(6.0), Some(8.0), Some(6.0)]);
}

#[gpui::test]
fn disabled_and_read_only_number_inputs_do_not_step(cx: &mut TestAppContext) {
    for read_only in [false, true] {
        let value = Rc::new(Cell::new(Some(5.0)));
        let reported = Rc::new(RefCell::new(Vec::new()));
        let cx = mount(
            cx,
            number_input(&value, &reported, move |input| {
                input
                    .disabled(!read_only)
                    .read_only(read_only)
                    .has_number_steppers(true)
            }),
        );
        activate(cx);
        click(cx, FIELD.0, FIELD.1);
        press(cx, "up");
        click(cx, INCREMENT.0, INCREMENT.1);
        assert!(reported.borrow().is_empty(), "read only: {read_only}");
    }
}

#[gpui::test]
fn screen_readers_press_the_number_steppers(cx: &mut TestAppContext) {
    use gpui::accesskit::Action;
    let value = Rc::new(Cell::new(Some(9.0)));
    let reported = Rc::default();
    let cx = mount(
        cx,
        number_input(&value, &reported, |input| {
            input.max(9.0).has_number_steppers(true)
        }),
    );
    let steppers: Vec<_> = written_nodes(cx)
        .into_iter()
        .filter(|node| node.role() == Role::Button)
        .map(|node| (node.supports_action(Action::Click), node.is_disabled()))
        .collect();
    assert_eq!(
        steppers,
        [(false, true), (true, false)],
        "up is at its limit, down is not"
    );
}

#[gpui::test]
fn the_wheel_steps_a_focused_number_input(cx: &mut TestAppContext) {
    let value = Rc::new(Cell::new(Some(5.0)));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(cx, number_input(&value, &reported, |input| input));
    activate(cx);
    let wheel = |cx: &mut VisualTestContext, dy: f32| {
        cx.simulate_event(ScrollEvent {
            position: point(px(FIELD.0), px(FIELD.1)),
            delta: ScrollDelta::Pixels(point(px(0.0), px(dy))),
            ..Default::default()
        });
        draw(cx);
    };
    wheel(cx, 10.0);
    assert!(reported.borrow().is_empty(), "only a focused field steps");
    click(cx, FIELD.0, FIELD.1);
    wheel(cx, 10.0);
    wheel(cx, -10.0);
    wheel(cx, -10.0);
    assert_eq!(*reported.borrow(), [Some(6.0), Some(5.0), Some(4.0)]);
}

#[gpui::test]
fn number_steppers_step_and_a_hold_commits_once_on_release(cx: &mut TestAppContext) {
    let value = Rc::new(Cell::new(Some(5.0)));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(
        cx,
        number_input(&value, &reported, |input| {
            input.max(9.0).has_number_steppers(true)
        }),
    );
    activate(cx);

    click(cx, INCREMENT.0, INCREMENT.1);
    click(cx, DECREMENT.0, DECREMENT.1);
    assert_eq!(*reported.borrow(), [Some(6.0), Some(5.0)]);

    // Held, it repeats after 500ms, then every 250ms and faster, into a
    // draft of its own; the release commits where it got to.
    let at = point(px(INCREMENT.0), px(INCREMENT.1));
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
    draw(cx);
    wait(cx, 500);
    wait(cx, 250);
    draw(cx);
    assert_eq!(reported.borrow().len(), 2, "a hold commits nothing yet");
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
    draw(cx);
    assert_eq!(*reported.borrow(), [Some(6.0), Some(5.0), Some(7.0)]);

    // A held stepper stops at the bound.
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
    draw(cx);
    wait(cx, 5000);
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
    draw(cx);
    assert_eq!(reported.borrow().last(), Some(&Some(9.0)));
    // At the bound, the increment does nothing.
    let count = reported.borrow().len();
    cx.update(|window, cx| window.blur(cx));
    click(cx, INCREMENT.0, INCREMENT.1);
    assert_eq!(reported.borrow().len(), count);
    let focused = |cx: &mut VisualTestContext| cx.update(|window, cx| window.focused(cx).is_some());
    assert!(!focused(cx), "and leaves focus alone");
    click(cx, DECREMENT.0, DECREMENT.1);
    assert!(focused(cx), "a step takes it to the field");
}

#[gpui::test]
fn the_clear_button_empties_a_number_input(cx: &mut TestAppContext) {
    let value = Rc::new(Cell::new(Some(5.0)));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(
        cx,
        number_input(&value, &reported, |input| input.has_clear(true)),
    );
    // The 20px button ends at the field's inline padding.
    click(cx, 217.0, FIELD.1);
    assert_eq!(*reported.borrow(), [None]);
    // The field took focus, so a typed number commits on Enter.
    cx.simulate_input("3");
    draw(cx);
    press(cx, "enter");
    assert_eq!(*reported.borrow(), [None, Some(3.0)]);
}

#[gpui::test]
fn a_number_input_shows_its_format_at_rest(cx: &mut TestAppContext) {
    let value = Rc::new(Cell::new(Some(5.0)));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(
        cx,
        number_input(&value, &reported, |input| {
            input.format_value(|v| format!("{v} items").into())
        }),
    );
    activate(cx);
    // Focused, the plain number is what Enter commits after an edit.
    click(cx, FIELD.0, FIELD.1);
    press(cx, "end");
    cx.simulate_input("0");
    draw(cx);
    press(cx, "enter");
    assert_eq!(*reported.borrow(), [Some(50.0)]);
}

/// The plain number takes the format's place as Tab enters, still selected.
#[gpui::test]
fn tab_selects_the_plain_number_of_a_formatted_field(cx: &mut TestAppContext) {
    let value = Rc::new(Cell::new(Some(5.0)));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(
        cx,
        number_input(&value, &reported, |input| {
            input.format_value(|v| format!("{v} items").into())
        }),
    );
    activate(cx);
    press_settled(cx, "tab");
    cx.simulate_input("7");
    draw(cx);
    press(cx, "enter");
    assert_eq!(*reported.borrow(), [Some(7.0)]);
}
