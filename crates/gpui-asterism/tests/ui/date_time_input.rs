//! `DateTimeInput`.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

use gpui_asterism::{
    Button, DateTime, DateTimeInput, IntoElement, ParentElement as _, Styled as _, TestAppContext,
    VisualTestContext, div, px, test::TestQueryExt as _,
};

use crate::common::*;

/// What a date and time field under test holds, what it reported, and its
/// bounds.
#[derive(Clone, Default)]
struct Meeting {
    value: Rc<Cell<Option<DateTime>>>,
    max: Rc<Cell<Option<DateTime>>>,
    reported: Rc<RefCell<Vec<Option<DateTime>>>>,
    errors: Rc<RefCell<Vec<Option<&'static str>>>>,
}

fn meeting(day: i8, hour: i8, minute: i8) -> DateTime {
    january(day).to_datetime(at(hour, minute))
}

/// A date and time field whose owner keeps what it reports, on January 15,
/// 2026, with a button to its right.
fn mount_date_time_input(
    cx: &mut TestAppContext,
    value: Option<DateTime>,
    with: impl Fn(DateTimeInput) -> DateTimeInput + 'static,
) -> (&mut VisualTestContext, Meeting) {
    let noon = std::time::UNIX_EPOCH + Duration::from_secs(1_768_478_400);
    cx.update(|cx| gpui_asterism::clock::set_now(cx, Some(noon)));
    let meeting = Meeting::default();
    meeting.value.set(value);
    let kept = meeting.clone();
    let cx = mount_in_root(cx, move || {
        let (meeting, errors) = (kept.clone(), kept.errors.clone());
        let input = DateTimeInput::new("meeting", "Meeting")
            .width(px(420.0))
            .value(kept.value.get())
            .max(kept.max.get())
            .on_change(move |value, window, _| {
                meeting.value.set(*value);
                meeting.reported.borrow_mut().push(*value);
                window.refresh();
            })
            .on_entry_error_change(move |error, _, _| {
                let kind = error.as_ref().map(|error| error.kind());
                errors.borrow_mut().push(kind);
            });
        div()
            .flex()
            .gap(px(60.0))
            .child(with(input))
            .child(Button::new("after", "After"))
            .into_any_element()
    });
    activate(cx);
    (cx, meeting)
}

/// The time's text beside a date, and whether it has focus.
fn meeting_time(cx: &mut VisualTestContext) -> (String, bool) {
    cx.update(|window, _| {
        let text = window.find_by_label("Meeting time");
        let value = text.value().unwrap_or_default().to_owned();
        (value, text.focused() == Some(true))
    })
}

/// The times listed under the field, and the one of them that is selected.
fn listed_times(cx: &mut VisualTestContext) -> (Vec<String>, Option<String>) {
    settle(cx);
    let nodes = accessibility_tree(cx);
    let list = nodes.as_object().unwrap().values().find(|node| {
        node["aria"]["role"] == "ListBox" && node["aria"]["label"] == "Meeting time options"
    });
    let Some(list) = list else {
        return (Vec::new(), None);
    };
    let options = list["children"].as_array().unwrap().iter();
    let options: Vec<_> = options
        .map(|id| &nodes[id.as_str().unwrap()]["aria"])
        .collect();
    let name = |option: &serde_json::Value| option["label"].as_str().unwrap().to_owned();
    let selected = options.iter().find(|option| option["selected"] == true);
    let selected = selected.map(|option| name(option));
    (
        options.iter().map(|option| name(option)).collect(),
        selected,
    )
}

/// Presses the listed time `row` rows from the top: the list lies flush
/// under the field, 4px around 32px rows.
fn click_listed_time(cx: &mut VisualTestContext, row: f32) {
    let time = cx.update(|window, _| window.find_by_label("Meeting time").bounds());
    let (x, y) = (f32::from(time.left()), f32::from(time.center().y));
    click(cx, x, y + 16.0 + 4.0 + 32.0 * row + 16.0);
    settle(cx);
}

/// Moves focus to the time with the keyboard, which opens nothing.
fn tab_to_time(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        press_settled(cx, "tab");
    }
    assert!(meeting_time(cx).1);
}

#[gpui::test]
fn a_new_date_keeps_the_time_within_its_days_bounds(cx: &mut TestAppContext) {
    let (cx, held) = mount_date_time_input(cx, Some(meeting(6, 18, 30)), |input| {
        input.min(meeting(5, 9, 0))
    });
    held.max.set(Some(meeting(20, 17, 0)));
    cx.update(|window, _| window.refresh());
    settle(cx);
    click_label(cx, "Open calendar");
    assert!(date_calendar_shown(cx));
    click_label(cx, "Monday, January 19, 2026");
    assert!(!date_calendar_shown(cx));
    assert_eq!(*held.reported.borrow(), [Some(meeting(19, 18, 30))]);
    assert_eq!(date_text(cx), ("January 19, 2026".to_owned(), true));
    // The last day ends at 5 PM.
    press_settled(cx, "secondary-a");
    type_date(cx, "1/20/2026");
    assert_eq!(held.value.get(), Some(meeting(20, 17, 0)));
    assert_eq!(meeting_time(cx).0, "5:00 PM");
}

#[gpui::test]
fn a_first_date_takes_the_time_it_is(cx: &mut TestAppContext) {
    let (cx, held) = mount_date_time_input(cx, None, |input| input);
    let wall = jiff::Timestamp::from_second(1_768_478_400)
        .unwrap()
        .to_zoned_datetime(jiff::tz::TimeZone::system());
    click_label(cx, "Open calendar");
    click_label(cx, "Tuesday, January 20, 2026");
    let expected = january(20).to_datetime(at(wall.hour(), wall.minute()));
    assert_eq!(*held.reported.borrow(), [Some(expected)]);
}

#[gpui::test]
fn emptying_the_date_reports_none_and_emptying_the_time_nothing(cx: &mut TestAppContext) {
    let (cx, held) = mount_date_time_input(cx, Some(meeting(6, 14, 30)), |input| input);
    tab_to_time(cx);
    press_settled(cx, "secondary-a");
    press_settled(cx, "backspace");
    press_settled(cx, "tab");
    assert!(held.reported.borrow().is_empty());
    assert_eq!(meeting_time(cx), ("2:30 PM".to_owned(), false));
    press_settled(cx, "shift-tab");
    press_settled(cx, "shift-tab");
    assert!(date_text(cx).1);
    press_settled(cx, "secondary-a");
    press_settled(cx, "backspace");
    press_settled(cx, "tab");
    assert_eq!(*held.reported.borrow(), [None]);
    assert_eq!(meeting_time(cx).0, "");
}

#[gpui::test]
fn a_time_is_typed_and_stepped_on_its_date(cx: &mut TestAppContext) {
    let (cx, held) = mount_date_time_input(cx, Some(meeting(6, 14, 30)), |input| {
        input.time_increment(15).min(meeting(6, 14, 0))
    });
    tab_to_time(cx);
    press_settled(cx, "up");
    assert_eq!(held.value.get(), Some(meeting(6, 14, 45)));
    assert!(says(cx, "2:45 PM"));
    for _ in 0..5 {
        press_settled(cx, "down");
    }
    assert_eq!(held.value.get(), Some(meeting(6, 14, 0)), "the first time");
    press_settled(cx, "secondary-a");
    type_date(cx, "4:07 pm");
    assert_eq!(held.value.get(), Some(meeting(6, 16, 7)));
    press_settled(cx, "tab");
    assert_eq!(meeting_time(cx), ("4:07 PM".to_owned(), false));
    // The bound holds on its own day alone.
    held.value.set(Some(meeting(7, 14, 0)));
    cx.update(|window, _| window.refresh());
    settle(cx);
    press_settled(cx, "shift-tab");
    press_settled(cx, "down");
    assert_eq!(held.value.get(), Some(meeting(7, 13, 45)));
}

#[gpui::test]
fn a_time_without_a_date_is_not_reported(cx: &mut TestAppContext) {
    let (cx, held) = mount_date_time_input(cx, None, |input| input.time_option_interval(60));
    press_settled(cx, "tab");
    press_settled(cx, "tab");
    press_settled(cx, "tab");
    assert!(meeting_time(cx).1);
    press_settled(cx, "up");
    type_date(cx, "3 pm");
    press_settled(cx, "enter");
    press_settled(cx, "alt-down");
    assert_eq!(listed_times(cx).0.len(), 24);
    press_settled(cx, "down");
    press_settled(cx, "enter");
    assert!(listed_times(cx).0.is_empty());
    assert_eq!(meeting_time(cx).0, "");
    assert!(held.reported.borrow().is_empty());
}

#[gpui::test]
fn a_rejected_date_comes_before_a_rejected_time(cx: &mut TestAppContext) {
    const TIME: &str = "Invalid time";
    let (cx, held) = mount_date_time_input(cx, Some(meeting(6, 14, 30)), |input| input);
    tab_to_time(cx);
    press_settled(cx, "secondary-a");
    type_date(cx, "xy");
    press_settled(cx, "enter");
    assert!(held.errors.borrow().is_empty(), "times are not reported");
    assert_eq!(meeting_time(cx).0, "xy");
    let count = |cx: &mut VisualTestContext| {
        let said = announced(cx);
        said.iter()
            .filter(|(text, now)| text == TIME && *now)
            .count()
    };
    assert_eq!(count(cx), 1, "with the message under the field");
    press_settled(cx, "shift-tab");
    press_settled(cx, "secondary-a");
    type_date(cx, "zz");
    press_settled(cx, "enter");
    assert_eq!(*held.errors.borrow(), [Some("unreadable")]);
    assert_eq!(date_text(cx).0, "zz");
    assert_eq!(count(cx), 1, "though the date's message took its place");
    assert!(held.reported.borrow().is_empty());
    // A value from outside ends both.
    held.value.set(Some(meeting(9, 9, 0)));
    cx.update(|window, _| window.refresh());
    settle(cx);
    assert_eq!(held.errors.borrow().last(), Some(&None));
    assert_eq!(date_text(cx).0, "January 9, 2026");
    assert_eq!(meeting_time(cx).0, "9:00 AM");
    assert_eq!(count(cx), 0);
}

#[gpui::test]
fn a_locked_date_time_input_keeps_its_tab_stops_and_its_value(cx: &mut TestAppContext) {
    for disabled in [true, false] {
        let (cx, held) = mount_date_time_input(cx, Some(meeting(6, 14, 30)), move |input| {
            input
                .has_clear(true)
                .time_option_interval(30)
                .disabled(disabled)
                .loading(!disabled)
        });
        press_settled(cx, "tab");
        assert_eq!(focused_button(cx).as_deref(), Some("Open calendar"));
        press_settled(cx, "enter");
        press_settled(cx, "tab");
        assert!(date_text(cx).1, "disabled: {disabled}");
        press_settled(cx, "down");
        type_date(cx, "x");
        assert!(!date_calendar_shown(cx), "disabled: {disabled}");
        press_settled(cx, "tab");
        assert!(meeting_time(cx).1, "disabled: {disabled}");
        for key in ["up", "down", "alt-down", "backspace", "enter"] {
            press_settled(cx, key);
        }
        type_date(cx, "x");
        let (x, y) = center_of(cx, "Meeting time");
        click(cx, x, y);
        assert!(listed_times(cx).0.is_empty(), "disabled: {disabled}");
        assert_eq!(date_text(cx).0, "January 6, 2026");
        assert_eq!(meeting_time(cx).0, "2:30 PM");
        assert!(held.reported.borrow().is_empty());
        let clear = cx.update(|window, _| window.try_find_by_label("Clear Meeting").is_some());
        assert!(!clear, "disabled: {disabled}");
    }
}

#[gpui::test]
fn clearing_a_date_time_input_reports_none_and_focuses_the_date(cx: &mut TestAppContext) {
    let (cx, held) =
        mount_date_time_input(cx, Some(meeting(6, 14, 30)), |input| input.has_clear(true));
    click_label(cx, "Clear Meeting");
    assert_eq!(*held.reported.borrow(), [None]);
    assert_eq!(date_text(cx), (String::new(), true));
    assert_eq!(meeting_time(cx), (String::new(), false));
}

#[gpui::test]
fn preset_times_are_picked_with_focus_in_the_text(cx: &mut TestAppContext) {
    let (cx, held) = mount_date_time_input(cx, Some(meeting(6, 14, 30)), |input| {
        input.time_option_interval(60)
    });
    tab_to_time(cx);
    assert!(listed_times(cx).0.is_empty(), "focus alone opens nothing");
    press_settled(cx, "alt-down");
    let (times, selected) = listed_times(cx);
    assert_eq!(times.len(), 24);
    assert_eq!(
        (times[0].as_str(), times[23].as_str()),
        ("12:00 AM", "11:00 PM")
    );
    assert_eq!(selected, None, "2:30 is between two of them");
    assert!(meeting_time(cx).1);
    assert!(says(cx, "2:00 PM"), "the last one before the time");
    press_settled(cx, "down");
    assert!(says(cx, "3:00 PM") && !says(cx, "2:00 PM"));
    assert!(held.reported.borrow().is_empty(), "the time is not stepped");
    press_settled(cx, "enter");
    assert_eq!(*held.reported.borrow(), [Some(meeting(6, 15, 0))]);
    assert!(listed_times(cx).0.is_empty());
    assert_eq!(meeting_time(cx), ("3:00 PM".to_owned(), true));
    // The ends hold the highlight.
    press_settled(cx, "alt-down");
    assert_eq!(listed_times(cx).1.as_deref(), Some("3:00 PM"));
    press_settled(cx, "end");
    press_settled(cx, "down");
    assert!(says(cx, "11:00 PM"));
    press_settled(cx, "home");
    press_settled(cx, "up");
    assert!(says(cx, "12:00 AM"));
    press_settled(cx, "escape");
    assert!(listed_times(cx).0.is_empty());
    assert_eq!(meeting_time(cx), ("3:00 PM".to_owned(), true));
    assert_eq!(held.reported.borrow().len(), 1);
}

#[gpui::test]
fn a_time_typed_over_the_list_wins_until_a_key_moves_the_highlight(cx: &mut TestAppContext) {
    let (cx, held) = mount_date_time_input(cx, Some(meeting(6, 9, 0)), |input| {
        input.time_option_interval(60)
    });
    tab_to_time(cx);
    press_settled(cx, "alt-down");
    press_settled(cx, "secondary-a");
    type_date(cx, "1:07 pm");
    assert_eq!(listed_times(cx).0.len(), 24, "typing filters nothing");
    press_settled(cx, "enter");
    assert_eq!(held.value.get(), Some(meeting(6, 13, 7)));
    assert!(listed_times(cx).0.is_empty());
    press_settled(cx, "alt-down");
    press_settled(cx, "secondary-a");
    type_date(cx, "4:20 pm");
    press_settled(cx, "down");
    press_settled(cx, "enter");
    assert_eq!(held.value.get(), Some(meeting(6, 17, 0)));
}

#[gpui::test]
fn a_press_picks_a_preset_time_and_one_outside_closes_the_list(cx: &mut TestAppContext) {
    let (cx, held) = mount_date_time_input(cx, Some(meeting(6, 9, 0)), |input| {
        input
            .min(meeting(6, 9, 0))
            .max(meeting(6, 12, 0))
            .time_option_interval(60)
    });
    click_label(cx, "Meeting time");
    assert_eq!(
        listed_times(cx),
        (
            ["9:00 AM", "10:00 AM", "11:00 AM", "12:00 PM"]
                .map(str::to_owned)
                .to_vec(),
            Some("9:00 AM".to_owned())
        )
    );
    assert!(meeting_time(cx).1);
    // Text no time can be read from gives way to the press.
    press_settled(cx, "secondary-a");
    type_date(cx, "x");
    click_listed_time(cx, 2.0);
    assert_eq!(*held.reported.borrow(), [Some(meeting(6, 11, 0))]);
    assert_eq!(meeting_time(cx), ("11:00 AM".to_owned(), true));
    assert!(listed_times(cx).0.is_empty());

    click_label(cx, "Meeting time");
    click_label(cx, "Meeting time");
    assert_eq!(listed_times(cx).0.len(), 4, "the field is not outside");
    let (x, y) = center_of(cx, "After");
    click(cx, x, y);
    assert!(listed_times(cx).0.is_empty());
    assert!(!meeting_time(cx).1);

    click_label(cx, "Meeting time");
    press_settled(cx, "tab");
    assert!(listed_times(cx).0.is_empty(), "Tab leaves the list");
    assert_eq!(held.reported.borrow().len(), 1);
}

#[gpui::test]
fn an_open_list_of_times_follows_bounds_that_change(cx: &mut TestAppContext) {
    let (cx, held) = mount_date_time_input(cx, Some(meeting(6, 12, 30)), |input| {
        input.min(meeting(6, 9, 30)).time_option_interval(60)
    });
    tab_to_time(cx);
    press_settled(cx, "alt-down");
    press_settled(cx, "end");
    assert_eq!(listed_times(cx).0.len(), 14);
    held.max.set(Some(meeting(6, 12, 45)));
    cx.update(|window, _| window.refresh());
    assert_eq!(listed_times(cx).0, ["10:00 AM", "11:00 AM", "12:00 PM"]);
    press_settled(cx, "up");
    press_settled(cx, "enter");
    assert_eq!(held.value.get(), Some(meeting(6, 11, 0)));
    // Bounds no preset time fits in leave no list.
    press_settled(cx, "alt-down");
    assert_eq!(listed_times(cx).0.len(), 3);
    held.max.set(Some(meeting(6, 9, 45)));
    cx.update(|window, _| window.refresh());
    assert!(listed_times(cx).0.is_empty());
    press_settled(cx, "alt-down");
    assert!(listed_times(cx).0.is_empty());
}
