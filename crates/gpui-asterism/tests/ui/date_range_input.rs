//! `DateRangeInput`.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

use gpui_asterism::{
    Button, DateRange, DateRangeInput, DateRangePreset, IntoElement, ParentElement as _,
    Styled as _, TestAppContext, VisualTestContext, Weekday, div, px, test::TestQueryExt as _,
};

use crate::common::*;

/// What a date range field under test holds, and what it reported.
#[derive(Clone, Default)]
struct Nights {
    value: Rc<Cell<Option<DateRange>>>,
    reported: Rc<RefCell<Vec<Option<DateRange>>>>,
}

/// A date range field of one month whose owner keeps what it reports, on
/// January 15, 2026, with a button to its right, out of its calendar's way.
fn mount_date_range_input(
    cx: &mut TestAppContext,
    value: Option<DateRange>,
    with: impl Fn(DateRangeInput) -> DateRangeInput + 'static,
) -> (&mut VisualTestContext, Nights) {
    let noon = std::time::UNIX_EPOCH + Duration::from_secs(1_768_478_400);
    cx.update(|cx| gpui_asterism::clock::set_now(cx, Some(noon)));
    let nights = Nights::default();
    nights.value.set(value);
    let kept = nights.clone();
    let cx = mount_in_root(cx, move || {
        let nights = kept.clone();
        let input = DateRangeInput::new("stay", "Stay")
            .width(px(240.0))
            .months(1)
            .value(kept.value.get())
            .on_change(move |range, window, _| {
                nights.value.set(*range);
                nights.reported.borrow_mut().push(*range);
                window.refresh();
            });
        div()
            .flex()
            .gap(px(260.0))
            .child(with(input))
            .child(Button::new("after", "After"))
            .into_any_element()
    });
    activate(cx);
    (cx, nights)
}

const EMPTY_STAY: &str = "Stay: Select date range";

#[gpui::test]
fn a_date_range_input_reports_a_range_once_both_ends_are_picked(cx: &mut TestAppContext) {
    let (cx, nights) = mount_date_range_input(cx, None, |input| input);
    click_label(cx, EMPTY_STAY);
    assert!(date_calendar_shown(cx));
    click_label(cx, "Tuesday, January 20, 2026");
    assert!(nights.reported.borrow().is_empty(), "only a first day");
    assert!(date_calendar_shown(cx));
    click_label(cx, "Tuesday, January 13, 2026");
    let range = DateRange::new(january(13), january(20));
    assert_eq!(*nights.reported.borrow(), [Some(range)]);
    assert!(!date_calendar_shown(cx));
    assert_eq!(
        focused_button(cx).as_deref(),
        Some("Stay: Jan 13 – Jan 20"),
        "focus goes back to the field"
    );
}

#[gpui::test]
fn a_date_range_input_opens_and_closes_by_keyboard(cx: &mut TestAppContext) {
    for open in ["enter", "space"] {
        let (cx, nights) = mount_date_range_input(cx, None, |input| input);
        // The calendar icon does what the field does, and is no Tab stop.
        press_settled(cx, "tab");
        assert_eq!(focused_button(cx).as_deref(), Some(EMPTY_STAY));
        press_settled(cx, open);
        assert!(date_calendar_shown(cx), "{open}");
        assert_eq!(focused_button(cx).as_deref(), Some("Previous month"));
        press_settled(cx, "escape");
        assert!(!date_calendar_shown(cx), "{open}");
        assert_eq!(focused_button(cx).as_deref(), Some(EMPTY_STAY));
        assert!(nights.reported.borrow().is_empty());
    }
}

#[gpui::test]
fn a_press_outside_closes_a_date_range_input_calendar(cx: &mut TestAppContext) {
    let (cx, nights) = mount_date_range_input(cx, None, |input| input);
    click_label(cx, "Open calendar");
    assert!(date_calendar_shown(cx));
    // The first day picked goes with the calendar.
    click_label(cx, "Tuesday, January 20, 2026");
    click_label(cx, "After");
    assert!(!date_calendar_shown(cx));
    assert!(nights.reported.borrow().is_empty());
    click_label(cx, EMPTY_STAY);
    click_label(cx, "Tuesday, January 13, 2026");
    assert!(nights.reported.borrow().is_empty(), "a first day again");
    // The field closes what it opened.
    click_label(cx, EMPTY_STAY);
    assert!(!date_calendar_shown(cx));
}

#[gpui::test]
fn a_date_range_input_keeps_to_its_constraints(cx: &mut TestAppContext) {
    let (cx, nights) = mount_date_range_input(cx, None, |input| {
        input
            .min(january(5))
            .min_range_span(3)
            .max_range_span(5)
            .date_constraint(|date| date.weekday() != Weekday::Sunday)
    });
    press_settled(cx, "tab");
    press_settled(cx, "enter");
    assert_eq!(
        focused_button(cx).as_deref(),
        Some("Next month"),
        "no month before the first date, so focus passes its button"
    );
    for refused in ["Friday, January 2, 2026", "Sunday, January 11, 2026"] {
        click_label(cx, refused);
    }
    click_label(cx, "Tuesday, January 13, 2026");
    click_label(cx, "Wednesday, January 14, 2026");
    click_label(cx, "Monday, January 19, 2026");
    assert!(nights.reported.borrow().is_empty());
    click_label(cx, "Saturday, January 17, 2026");
    let range = DateRange::new(january(13), january(17));
    assert_eq!(*nights.reported.borrow(), [Some(range)]);
}

#[gpui::test]
fn a_date_range_preset_commits_and_closes(cx: &mut TestAppContext) {
    let week = DateRange::new(january(5), january(11));
    let (cx, nights) = mount_date_range_input(cx, None, move |input| {
        input.max_range_span(14).presets([
            DateRangePreset::new("Whole month", DateRange::new(january(1), january(31))),
            DateRangePreset::new("Second week", week),
        ])
    });
    press_settled(cx, "tab");
    press_settled(cx, "enter");
    assert_eq!(
        focused_button(cx).as_deref(),
        Some("Second week"),
        "focus passes a preset that is disabled"
    );
    click_label(cx, "Whole month");
    assert!(date_calendar_shown(cx), "too long");
    // The press left focus on it, and a key does no more there.
    assert_eq!(focused_button(cx).as_deref(), Some("Whole month"));
    press_settled(cx, "enter");
    assert!(nights.reported.borrow().is_empty());
    click_label(cx, "Second week");
    assert!(!date_calendar_shown(cx));
    assert_eq!(*nights.reported.borrow(), [Some(week)]);
    assert_eq!(focused_button(cx).as_deref(), Some("Stay: Jan 5 – Jan 11"));
}

#[gpui::test]
fn clearing_a_date_range_input_reports_none(cx: &mut TestAppContext) {
    let week = DateRange::new(january(5), january(11));
    let (cx, nights) = mount_date_range_input(cx, Some(week), |input| input);
    press_settled(cx, "tab");
    press_settled(cx, "tab");
    assert_eq!(focused_button(cx).as_deref(), Some("Clear Stay"));
    press_settled(cx, "enter");
    assert_eq!(*nights.reported.borrow(), [None]);
    assert!(!date_calendar_shown(cx));
    assert_eq!(focused_button(cx).as_deref(), Some(EMPTY_STAY));
}

#[gpui::test]
fn a_locked_date_range_input_keeps_its_tab_stop_and_its_range(cx: &mut TestAppContext) {
    let week = DateRange::new(january(5), january(11));
    for disabled in [true, false] {
        let (cx, nights) = mount_date_range_input(cx, Some(week), move |input| {
            input.disabled(disabled).loading(!disabled)
        });
        let name = "Stay: Jan 5 – Jan 11";
        press_settled(cx, "tab");
        assert_eq!(focused_button(cx).as_deref(), Some(name), "{disabled}");
        press_settled(cx, "enter");
        assert!(!date_calendar_shown(cx), "disabled: {disabled}");
        press_settled(cx, "tab");
        assert_eq!(focused_button(cx).as_deref(), Some("After"));
        click_label(cx, name);
        click_label(cx, "Open calendar");
        assert!(!date_calendar_shown(cx), "disabled: {disabled}");
        let clear = cx.update(|window, _| window.try_find_by_label("Clear Stay").is_some());
        assert!(!clear, "disabled: {disabled}");
        assert!(nights.reported.borrow().is_empty());
    }
}
