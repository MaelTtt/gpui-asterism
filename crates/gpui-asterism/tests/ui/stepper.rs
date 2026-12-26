//! `Stepper`.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui_asterism::{AnyElement, IntoElement, Step, Stepper, TestAppContext};

use crate::common::*;

fn stepper(
    active: &Rc<Cell<usize>>,
    reported: &Rc<RefCell<Vec<usize>>>,
    configure: impl Fn(Stepper) -> Stepper + 'static,
) -> impl Fn() -> AnyElement + 'static {
    let (active, reported) = (active.clone(), reported.clone());
    move || {
        let (store, reported) = (active.clone(), reported.clone());
        configure(
            Stepper::new("steps", active.get())
                .step(Step::new("Account"))
                .step(Step::new("Profile").disabled(true))
                .step(Step::new("Payment"))
                .on_step_click(move |step, _, _| {
                    reported.borrow_mut().push(*step);
                    store.set(*step);
                }),
        )
        .into_any_element()
    }
}

#[gpui::test]
fn stepper_steps_report_the_step_clicked(cx: &mut TestAppContext) {
    let active = Rc::new(Cell::new(0));
    let reported = Rc::new(RefCell::new(Vec::new()));
    // Three 100px steps, wide enough not to collapse.
    let cx = mount(
        cx,
        stepper(&active, &reported, |s| s.minimum_step_width(80.0)),
    );
    click(cx, 250.0, 14.0);
    assert_eq!(*reported.borrow(), [2]);
    // A disabled step stays inert.
    click(cx, 150.0, 14.0);
    assert_eq!(*reported.borrow(), [2]);
    click(cx, 50.0, 14.0);
    assert_eq!(*reported.borrow(), [2, 0]);
}

#[gpui::test]
fn stepper_steps_activate_from_the_keyboard(cx: &mut TestAppContext) {
    let active = Rc::new(Cell::new(0));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(
        cx,
        stepper(&active, &reported, |s| s.minimum_step_width(80.0)),
    );
    activate(cx);
    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(*reported.borrow(), [0]);
    // The disabled step keeps its tab stop, as an `aria-disabled` button
    // does, but Enter does nothing there.
    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(*reported.borrow(), [0]);
    press(cx, "tab");
    press(cx, "space");
    assert_eq!(*reported.borrow(), [0, 2]);
}

#[gpui::test]
fn a_collapsed_stepper_steps_past_disabled_steps(cx: &mut TestAppContext) {
    let active = Rc::new(Cell::new(0));
    let reported = Rc::new(RefCell::new(Vec::new()));
    // Three steps in 300px collapse under the default 112px a step; the
    // summary under the track has previous and next buttons.
    let cx = mount(cx, stepper(&active, &reported, |s| s));
    settle(cx);
    // Nothing comes before the first step.
    click(cx, 16.0, 25.0);
    assert!(reported.borrow().is_empty());
    click(cx, 284.0, 25.0);
    assert_eq!(*reported.borrow(), [2], "next skips the disabled step");
    settle(cx);
    click(cx, 16.0, 25.0);
    assert_eq!(*reported.borrow(), [2, 0], "and so does previous");
}
