//! `TimeInput`.

use std::time::Duration;

use gpui_asterism::{
    Button, IntoElement, ParentElement as _, Styled as _, TestAppContext, Time, TimeInput,
    VisualTestContext, div, px, test::TestQueryExt as _,
};

use crate::common::*;

/// A time field whose owner keeps what it reports, before a button.
fn mount_time_input(
    cx: &mut TestAppContext,
    value: Option<Time>,
    with: impl Fn(TimeInput) -> TimeInput + 'static,
) -> (&mut VisualTestContext, Start) {
    let start = Start::default();
    start.value.set(value);
    let kept = start.clone();
    let cx = mount_in_root(cx, move || {
        let (start, errors) = (kept.clone(), kept.errors.clone());
        let input = TimeInput::new("start", "Start")
            .width(px(200.0))
            .value(kept.value.get())
            .on_change(move |time, window, _| {
                start.value.set(*time);
                start.reported.borrow_mut().push(*time);
                window.refresh();
            })
            .on_entry_error_change(move |error, _, _| {
                let kind = error.as_ref().map(|error| error.kind());
                errors.borrow_mut().push(kind);
            });
        div()
            .flex()
            .gap(px(20.0))
            .child(with(input))
            .child(Button::new("after", "After"))
            .into_any_element()
    });
    activate(cx);
    (cx, start)
}

#[gpui::test]
fn a_typed_time_reports_as_it_is_read_and_is_rewritten_on_blur(cx: &mut TestAppContext) {
    let (cx, start) = mount_time_input(cx, None, |input| input);
    press_settled(cx, "tab");
    type_date(cx, "2:30 pm");
    // "2" is two in the morning until more is typed.
    assert_eq!(start.reported.borrow().first(), Some(&Some(at(2, 0))));
    assert_eq!(start.reported.borrow().last(), Some(&Some(at(14, 30))));
    press_settled(cx, "enter");
    assert_eq!(date_text(cx), ("2:30 pm".to_owned(), true));
    press_settled(cx, "tab");
    assert_eq!(date_text(cx), ("2:30 PM".to_owned(), false));
    assert_eq!(start.value.get(), Some(at(14, 30)));
    assert!(start.errors.borrow().is_empty());
}

#[gpui::test]
fn arrow_keys_step_a_time_around_midnight(cx: &mut TestAppContext) {
    let (cx, start) = mount_time_input(cx, Some(at(23, 50)), |input| input.increment(15));
    press_settled(cx, "tab");
    // A draft that is no time gives way to the step.
    press_settled(cx, "secondary-a");
    type_date(cx, "x");
    press_settled(cx, "up");
    assert_eq!(date_text(cx), ("12:05 AM".to_owned(), true));
    assert!(announces(cx, "12:05 AM"));
    press_settled(cx, "down");
    assert_eq!(date_text(cx).0, "11:50 PM");
    assert_eq!(*start.reported.borrow(), [Some(at(0, 5)), Some(at(23, 50))]);
    press_settled(cx, "tab");
    assert!(!announces(cx, "11:50 PM"));
    assert_eq!(start.reported.borrow().len(), 2);
}

#[gpui::test]
fn a_step_keeps_to_a_time_inputs_bounds(cx: &mut TestAppContext) {
    let (cx, start) = mount_time_input(cx, Some(at(16, 50)), |input| {
        input.min(at(9, 0)).max(at(17, 0)).increment(15)
    });
    press_settled(cx, "tab");
    press_settled(cx, "up");
    assert!(start.reported.borrow().is_empty());
    press_settled(cx, "down");
    assert_eq!(*start.reported.borrow(), [Some(at(16, 35))]);
}

#[gpui::test]
fn an_empty_time_input_steps_from_the_time_it_is(cx: &mut TestAppContext) {
    let now = std::time::UNIX_EPOCH + Duration::from_secs(1_768_478_435);
    let (cx, start) = mount_time_input(cx, None, |input| input);
    cx.update(|_, cx| gpui_asterism::clock::set_now(cx, Some(now)));
    press_settled(cx, "tab");
    press_settled(cx, "up");
    let wall = jiff::Timestamp::try_from(now)
        .unwrap()
        .to_zoned_datetime(jiff::tz::TimeZone::system());
    let next = i32::from(wall.hour()) * 60 + i32::from(wall.minute()) + 1;
    let expected = at((next / 60 % 24) as i8, (next % 60) as i8);
    assert_eq!(*start.reported.borrow(), [Some(expected)]);
}

#[gpui::test]
fn a_time_input_rejects_what_it_cannot_take(cx: &mut TestAppContext) {
    let (cx, start) = mount_time_input(cx, Some(at(10, 0)), |input| input.max(at(17, 0)));
    press_settled(cx, "tab");
    press_settled(cx, "secondary-a");
    type_date(cx, "xy");
    assert!(start.errors.borrow().is_empty());
    press_settled(cx, "enter");
    assert_eq!(*start.errors.borrow(), [Some("unreadable")]);
    // Whole, it is refused as it is typed.
    press_settled(cx, "secondary-a");
    type_date(cx, "18:30");
    assert_eq!(start.errors.borrow().last(), Some(&Some("outOfRange")));
    press_settled(cx, "tab");
    assert_eq!(date_text(cx), ("18:30".to_owned(), false));
    assert_ne!(start.value.get(), Some(at(18, 30)));
    // A value from outside replaces the text and ends the rejection.
    start.value.set(Some(at(11, 15)));
    cx.update(|window, _| window.refresh());
    settle(cx);
    assert_eq!(date_text(cx).0, "11:15 AM");
    assert_eq!(start.errors.borrow().last(), Some(&None));
}

#[gpui::test]
fn a_time_input_takes_edits_while_loading_and_none_while_disabled(cx: &mut TestAppContext) {
    for disabled in [true, false] {
        let (cx, start) = mount_time_input(cx, Some(at(10, 0)), move |input| {
            input.has_clear(true).disabled(disabled).loading(!disabled)
        });
        press_settled(cx, "tab");
        assert!(date_text(cx).1, "disabled: {disabled}");
        press_settled(cx, "up");
        press_settled(cx, "secondary-a");
        type_date(cx, "3 pm");
        press_settled(cx, "enter");
        let clear = cx.update(|window, _| window.try_find_by_label("Clear Start").is_some());
        assert_eq!(clear, !disabled);
        if disabled {
            assert_eq!(date_text(cx).0, "10:00 AM");
            assert!(start.reported.borrow().is_empty());
        } else {
            assert_eq!(start.reported.borrow().first(), Some(&Some(at(10, 1))));
            assert_eq!(start.value.get(), Some(at(15, 0)));
        }
    }
}

#[gpui::test]
fn emptying_a_time_input_reports_none(cx: &mut TestAppContext) {
    let (cx, start) = mount_time_input(cx, Some(at(10, 0)), |input| input.has_clear(true));
    click_label(cx, "Clear Start");
    assert_eq!(*start.reported.borrow(), [None]);
    assert_eq!(date_text(cx), (String::new(), true));
    // By hand, it reports once the field commits.
    start.value.set(Some(at(10, 0)));
    cx.update(|window, _| window.refresh());
    settle(cx);
    press_settled(cx, "secondary-a");
    press_settled(cx, "backspace");
    assert_eq!(start.reported.borrow().len(), 1);
    press_settled(cx, "tab");
    assert_eq!(*start.reported.borrow(), [None, None]);
}
