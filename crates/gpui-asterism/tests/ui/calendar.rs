//! `Calendar`.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

use gpui_asterism::{
    Button, Calendar, CalendarHandle, CalendarValue, Date, DateRange, IntoElement,
    ParentElement as _, Styled as _, TestAppContext, VisualTestContext, Weekday, div,
    test::TestQueryExt as _,
};

use crate::common::*;

/// The value a calendar under test holds, and each one it reported.
#[derive(Clone)]
struct Picks {
    value: Rc<Cell<CalendarValue>>,
    reported: Rc<RefCell<Vec<CalendarValue>>>,
}

/// A calendar whose owner keeps what it reports, on January 15, 2026, with
/// keyboard focus on its first control.
fn mount_calendar(
    cx: &mut TestAppContext,
    value: impl Into<CalendarValue>,
    with: impl Fn(Calendar) -> Calendar + 'static,
) -> (&mut VisualTestContext, Picks) {
    let noon = std::time::UNIX_EPOCH + Duration::from_secs(1_768_478_400);
    cx.update(|cx| gpui_asterism::clock::set_now(cx, Some(noon)));
    let picks = Picks {
        value: Rc::new(Cell::new(value.into())),
        reported: Rc::default(),
    };
    let kept = picks.clone();
    let cx = mount_in_root(cx, move || {
        let picks = kept.clone();
        div()
            .flex()
            .child(
                with(Calendar::new("days").value(kept.value.get())).on_change(
                    move |value, window, _| {
                        picks.value.set(*value);
                        picks.reported.borrow_mut().push(*value);
                        window.refresh();
                    },
                ),
            )
            .child(Button::new("after", "After"))
            .into_any_element()
    });
    activate(cx);
    press_settled(cx, "tab");
    (cx, picks)
}

#[gpui::test]
fn a_calendar_picks_a_date_by_pointer_and_keyboard(cx: &mut TestAppContext) {
    let (cx, picks) = mount_calendar(cx, None::<Date>, |c| c);
    click_label(cx, "Tuesday, January 20, 2026");
    assert_eq!(picks.value.get().date(), Some(january(20)));
    // The days of the months around it are not picked there.
    let outside = cx.update(|window, _| window.find_by_label("Sunday, February 1, 2026").bounds());
    click(cx, outside.center().x.into(), outside.center().y.into());
    assert_eq!(picks.reported.borrow().len(), 1);
    // Clicking a day focused it.
    press_settled(cx, "right");
    press_settled(cx, "enter");
    assert_eq!(picks.value.get().date(), Some(january(21)));
    assert_eq!(
        focused_button(cx).as_deref(),
        Some("Wednesday, January 21, 2026, selected")
    );
}

#[gpui::test]
fn a_calendar_keeps_the_value_its_owner_holds(cx: &mut TestAppContext) {
    let (cx, picks) = mount_calendar(cx, january(6), |c| c);
    click_label(cx, "Tuesday, January 20, 2026");
    picks.value.set(january(6).into());
    cx.update(|window, _| window.refresh());
    settle(cx);
    center_of(cx, "Tuesday, January 6, 2026, selected");
    center_of(cx, "Tuesday, January 20, 2026");
}

#[gpui::test]
fn a_calendar_picks_a_range_in_date_order(cx: &mut TestAppContext) {
    let (cx, picks) = mount_calendar(cx, None::<DateRange>, |c| c);
    click_label(cx, "Tuesday, January 20, 2026");
    assert!(picks.reported.borrow().is_empty(), "only a first day");
    center_of(cx, "Tuesday, January 20, 2026, range start");
    click_label(cx, "Tuesday, January 13, 2026");
    let range = DateRange::new(january(13), january(20));
    assert_eq!(*picks.reported.borrow(), [CalendarValue::from(range)]);
    center_of(cx, "Tuesday, January 13, 2026, range start");
    center_of(cx, "Wednesday, January 14, 2026, in range");
    center_of(cx, "Tuesday, January 20, 2026, range end");

    // Escape lets go of a new first day, and the range is still there.
    click_label(cx, "Thursday, January 8, 2026");
    center_of(cx, "Tuesday, January 13, 2026");
    press_settled(cx, "escape");
    center_of(cx, "Tuesday, January 13, 2026, range start");
    assert_eq!(picks.reported.borrow().len(), 1);

    // The same day twice is a range of one.
    click_label(cx, "Thursday, January 8, 2026");
    click_label(cx, "Thursday, January 8, 2026, range start");
    center_of(cx, "Thursday, January 8, 2026, range start and range end");
}

#[gpui::test]
fn a_calendar_range_keeps_to_its_spans(cx: &mut TestAppContext) {
    let (cx, picks) = mount_calendar(cx, None::<DateRange>, |c| {
        c.min_range_span(3).max_range_span(5)
    });
    click_label(cx, "Tuesday, January 13, 2026");
    click_label(cx, "Wednesday, January 14, 2026");
    click_label(cx, "Sunday, January 18, 2026");
    assert!(picks.reported.borrow().is_empty(), "too short and too long");
    // Too short a range of one lets go of its day instead.
    click_label(cx, "Tuesday, January 13, 2026, range start");
    center_of(cx, "Tuesday, January 13, 2026");
    click_label(cx, "Tuesday, January 13, 2026");
    click_label(cx, "Saturday, January 17, 2026");
    let range = DateRange::new(january(13), january(17));
    assert_eq!(picks.value.get(), range.into());
}

#[gpui::test]
fn calendar_keys_move_by_day_week_month_and_year(cx: &mut TestAppContext) {
    let (cx, _) = mount_calendar(cx, january(15), |c| c);
    press_settled(cx, "tab");
    press_settled(cx, "tab");
    assert_eq!(
        focused_button(cx).as_deref(),
        Some("Thursday, January 15, 2026, selected")
    );
    for (key, day) in [
        ("left", "Wednesday, January 14, 2026"),
        ("down", "Wednesday, January 21, 2026"),
        ("home", "Sunday, January 18, 2026"),
        ("end", "Saturday, January 24, 2026"),
        ("ctrl-home", "Thursday, January 1, 2026"),
        ("ctrl-end", "Saturday, January 31, 2026"),
        // February is shorter.
        ("pagedown", "Saturday, February 28, 2026"),
        ("right", "Sunday, March 1, 2026"),
        ("up", "Sunday, February 22, 2026"),
        ("shift-pageup", "Saturday, February 22, 2025"),
        ("shift-pagedown", "Sunday, February 22, 2026"),
        ("pageup", "Thursday, January 22, 2026"),
    ] {
        press_settled(cx, key);
        assert_eq!(focused_button(cx).as_deref(), Some(day), "{key}");
    }
}

#[gpui::test]
fn calendar_keys_pass_over_disabled_days_and_stop_at_the_bounds(cx: &mut TestAppContext) {
    let (cx, picks) = mount_calendar(cx, january(16), |c| {
        c.min(january(6))
            .max(january(29))
            .date_constraint(|date| !matches!(date.weekday(), Weekday::Saturday | Weekday::Sunday))
    });
    press_settled(cx, "tab");
    press_settled(cx, "tab");
    press_settled(cx, "right");
    let monday = "Monday, January 19, 2026";
    assert_eq!(focused_button(cx).as_deref(), Some(monday));
    press_settled(cx, "pagedown");
    assert_eq!(focused_button(cx).as_deref(), Some(monday), "past the max");
    press_settled(cx, "ctrl-home");
    press_settled(cx, "left");
    assert_eq!(
        focused_button(cx).as_deref(),
        Some("Tuesday, January 6, 2026")
    );
    click_label(cx, "Saturday, January 17, 2026");
    assert!(picks.reported.borrow().is_empty());
}

#[gpui::test]
fn a_calendar_month_is_one_tab_stop(cx: &mut TestAppContext) {
    let (cx, _) = mount_calendar(cx, None::<Date>, |c| c.min(january(1)).max(january(31)));
    // The month buttons have nowhere to go, yet keep their tab stops.
    assert_eq!(focused_button(cx).as_deref(), Some("Previous month"));
    press_settled(cx, "enter");
    assert_eq!(shown_months(cx), ["January 2026"]);
    press_settled(cx, "tab");
    assert_eq!(focused_button(cx).as_deref(), Some("Next month"));
    press_settled(cx, "tab");
    let today = "Thursday, January 15, 2026";
    assert_eq!(focused_button(cx).as_deref(), Some(today));
    press_settled(cx, "right");
    press_settled(cx, "tab");
    assert_eq!(focused_button(cx).as_deref(), Some("After"));
    press_settled(cx, "shift-tab");
    assert_eq!(
        focused_button(cx).as_deref(),
        Some("Friday, January 16, 2026"),
        "Tab comes back to the day it left"
    );
}

#[gpui::test]
fn calendar_keys_cross_between_two_months(cx: &mut TestAppContext) {
    let (cx, _) = mount_calendar(cx, january(31), |c| c.months(2));
    assert_eq!(shown_months(cx), ["January 2026", "February 2026"]);
    press_settled(cx, "tab");
    press_settled(cx, "tab");
    press_settled(cx, "right");
    assert_eq!(
        focused_button(cx).as_deref(),
        Some("Sunday, February 1, 2026")
    );
    assert_eq!(shown_months(cx), ["January 2026", "February 2026"]);
    // Past the second month, the months move by one.
    press_settled(cx, "pagedown");
    assert_eq!(focused_button(cx).as_deref(), Some("Sunday, March 1, 2026"));
    assert_eq!(shown_months(cx), ["February 2026", "March 2026"]);
}

#[gpui::test]
fn a_calendar_owner_decides_the_month_it_controls(cx: &mut TestAppContext) {
    let shown = Rc::new(Cell::new(january(1)));
    let asked = Rc::new(RefCell::new(Vec::new()));
    let (cx, _) = mount_calendar(cx, january(31), {
        let (shown, asked) = (shown.clone(), asked.clone());
        move |calendar| {
            let asked = asked.clone();
            calendar
                .focus_date(shown.get())
                .on_focus_date_change(move |date, _, _| asked.borrow_mut().push(*date))
        }
    });
    press_settled(cx, "tab");
    press_settled(cx, "tab");
    press_settled(cx, "right");
    assert_eq!(*asked.borrow(), [Date::constant(2026, 2, 1)]);
    assert_eq!(shown_months(cx), ["January 2026"], "the owner refused");
    let last = "Saturday, January 31, 2026, selected";
    assert_eq!(focused_button(cx).as_deref(), Some(last));

    // Focus that went elsewhere stays there when the month comes later.
    press_settled(cx, "tab");
    shown.set(Date::constant(2026, 2, 1));
    cx.update(|window, _| window.refresh());
    settle(cx);
    assert_eq!(shown_months(cx), ["February 2026"]);
    assert_eq!(focused_button(cx).as_deref(), Some("After"));
}

#[gpui::test]
fn a_calendar_handle_shows_another_month(cx: &mut TestAppContext) {
    let handle = CalendarHandle::new();
    let (cx, _) = mount_calendar(cx, january(15), {
        let handle = handle.clone();
        move |calendar| calendar.handle(&handle)
    });
    cx.update(|window, cx| handle.navigate_to(Date::constant(2027, 5, 9), window, cx));
    settle(cx);
    assert_eq!(shown_months(cx), ["May 2027"]);
    click_label(cx, "Previous month");
    assert_eq!(shown_months(cx), ["April 2027"]);
}

#[gpui::test]
fn a_right_to_left_calendar_mirrors_its_days_and_arrows(cx: &mut TestAppContext) {
    let (cx, _) = mount_calendar(cx, january(15), |c| c);
    cx.update(|_, cx| gpui_asterism::base::LayoutDirection::Rtl.set_global(cx));
    settle(cx);
    let (sunday, _) = center_of(cx, "Sunday, January 11, 2026");
    let (saturday, _) = center_of(cx, "Saturday, January 17, 2026");
    assert!(sunday > saturday, "{sunday} > {saturday}");
    let (previous, _) = center_of(cx, "Previous month");
    let (next, _) = center_of(cx, "Next month");
    assert!(previous > next, "{previous} > {next}");
    click_label(cx, "Thursday, January 15, 2026, selected");
    press_settled(cx, "left");
    assert_eq!(
        focused_button(cx).as_deref(),
        Some("Friday, January 16, 2026")
    );
}
