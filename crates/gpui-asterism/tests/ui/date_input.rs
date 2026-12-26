//! `DateInput`.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

use gpui_asterism::{
    Button, Date, DateInput, DateTimeInput, EntryErrorBehavior, FormLayout, IntoElement,
    ParentElement as _, Role, Styled as _, TestAppContext, VisualTestContext, div, px,
    test::TestQueryExt as _,
};

use crate::common::*;

/// What a date field under test holds, and what it reported.
#[derive(Clone, Default)]
struct Due {
    value: Rc<Cell<Option<Date>>>,
    reported: Rc<RefCell<Vec<Option<Date>>>>,
    errors: Rc<RefCell<Vec<Option<&'static str>>>>,
}

/// A date field whose owner keeps what it reports, on January 15, 2026,
/// with a button to its right, out of its calendar's way.
fn mount_date_input(
    cx: &mut TestAppContext,
    value: Option<Date>,
    with: impl Fn(DateInput) -> DateInput + 'static,
) -> (&mut VisualTestContext, Due) {
    let noon = std::time::UNIX_EPOCH + Duration::from_secs(1_768_478_400);
    cx.update(|cx| gpui_asterism::clock::set_now(cx, Some(noon)));
    let due = Due::default();
    due.value.set(value);
    let kept = due.clone();
    let cx = mount_in_root(cx, move || {
        let (due, errors) = (kept.clone(), kept.errors.clone());
        let input = DateInput::new("due", "Due date")
            .width(px(200.0))
            .value(kept.value.get())
            .on_change(move |date, window, _| {
                due.value.set(*date);
                due.reported.borrow_mut().push(*date);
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
    (cx, due)
}

fn click_date_text(cx: &mut VisualTestContext) {
    let center = cx.update(|window, _| {
        let text = window.find_all_by_role(Role::ComboBox).remove(0);
        text.bounds().center()
    });
    click(cx, center.x.into(), center.y.into());
    settle(cx);
}

#[gpui::test]
fn a_date_input_opens_by_keyboard_and_keeps_focus_in_its_text(cx: &mut TestAppContext) {
    for open in ["down", "alt-down"] {
        let (cx, due) = mount_date_input(cx, Some(january(6)), |input| input);
        press_settled(cx, "tab");
        assert_eq!(focused_button(cx).as_deref(), Some("Open calendar"));
        press_settled(cx, "tab");
        assert_eq!(date_text(cx), ("January 6, 2026".to_owned(), true));
        assert!(!date_calendar_shown(cx));
        press_settled(cx, "end");
        press_settled(cx, "backspace");
        press_settled(cx, open);
        assert!(date_calendar_shown(cx), "{open}");
        assert!(date_text(cx).1, "{open}");
        // Escape closes the calendar and leaves the draft alone.
        press_settled(cx, "escape");
        assert!(!date_calendar_shown(cx), "{open}");
        assert_eq!(date_text(cx), ("January 6, 202".to_owned(), true));
        assert!(due.reported.borrow().is_empty());
    }
}

#[gpui::test]
fn a_date_input_button_moves_focus_into_its_calendar(cx: &mut TestAppContext) {
    let (cx, _) = mount_date_input(cx, Some(january(6)), |input| input);
    press_settled(cx, "tab");
    press_settled(cx, "enter");
    assert!(date_calendar_shown(cx));
    assert_eq!(focused_button(cx).as_deref(), Some("Previous month"));
    let named = |cx: &mut VisualTestContext| {
        let nodes = accessibility_nodes(cx);
        nodes.iter().any(|(name, _)| name == "Choose date")
    };
    assert!(named(cx), "the calendar's dialog is named");
    press_settled(cx, "escape");
    assert!(!date_calendar_shown(cx));
    assert!(!named(cx));
    assert!(date_text(cx).1, "focus left on nothing goes to the text");
}

#[gpui::test]
fn a_date_field_that_opened_its_calendar_is_let_go(cx: &mut TestAppContext) {
    // What its handler holds shows whether anything still holds the handler.
    for with_time in [false, true] {
        let held = Rc::new(());
        let shown = Rc::new(Cell::new(true));
        let cx = mount_in_root(cx, {
            let (held, shown) = (held.clone(), shown.clone());
            move || {
                let held = held.clone();
                match (shown.get(), with_time) {
                    (false, _) => div().into_any_element(),
                    (true, false) => DateInput::new("due", "Due date")
                        .on_change(move |_, _, _| drop(held.clone()))
                        .into_any_element(),
                    (true, true) => DateTimeInput::new("due", "Due date")
                        .on_change(move |_, _, _| drop(held.clone()))
                        .into_any_element(),
                }
            }
        });
        assert!(Rc::strong_count(&held) > 2, "the field holds it");
        click_label(cx, "Open calendar");
        assert!(date_calendar_shown(cx));
        shown.set(false);
        for _ in 0..3 {
            cx.update(|window, _| window.refresh());
            settle(cx);
        }
        assert_eq!(Rc::strong_count(&held), 2, "with a time: {with_time}");
    }
}

#[gpui::test]
fn tab_reaches_a_date_inputs_open_calendar_from_its_text(cx: &mut TestAppContext) {
    let (cx, _) = mount_date_input(cx, Some(january(6)), |input| input);
    click_date_text(cx);
    press_settled(cx, "tab");
    assert!(date_calendar_shown(cx));
    assert_eq!(focused_button(cx).as_deref(), Some("Previous month"));
}

#[gpui::test]
fn a_press_outside_closes_a_date_input_calendar(cx: &mut TestAppContext) {
    let (cx, _) = mount_date_input(cx, Some(january(6)), |input| input);
    click_date_text(cx);
    assert!(date_calendar_shown(cx));
    assert!(date_text(cx).1);
    // A press in the text is not outside.
    click_date_text(cx);
    assert!(date_calendar_shown(cx));
    let (x, y) = center_of(cx, "After");
    click(cx, x, y);
    assert!(!date_calendar_shown(cx));
    assert!(!date_text(cx).1, "focus stays where the press put it");
    // The toggle closes what it opened.
    click_label(cx, "Open calendar");
    assert!(date_calendar_shown(cx));
    let toggle = cx.update(|window, _| {
        let buttons = window.find_all_by_label("Close calendar");
        let toggle = buttons.iter().min_by(|a, b| {
            let top =
                |button: &&_| f32::from(gpui_asterism::test::ElementSnapshot::bounds(button).top());
            top(a).total_cmp(&top(b))
        });
        toggle.unwrap().bounds().center()
    });
    click(cx, toggle.x.into(), toggle.y.into());
    assert!(!date_calendar_shown(cx));
}

#[gpui::test]
fn picking_a_day_commits_it_and_closes_the_calendar(cx: &mut TestAppContext) {
    let (cx, due) = mount_date_input(cx, Some(january(6)), |input| input);
    click_date_text(cx);
    press_settled(cx, "end");
    type_date(cx, "x");
    click_label(cx, "Tuesday, January 20, 2026");
    assert!(!date_calendar_shown(cx));
    assert_eq!(*due.reported.borrow(), [Some(january(20))]);
    assert_eq!(date_text(cx), ("January 20, 2026".to_owned(), true));
}

#[gpui::test]
fn a_typed_date_reports_once_and_moves_the_open_calendar(cx: &mut TestAppContext) {
    let (cx, due) = mount_date_input(cx, None, |input| input);
    click_date_text(cx);
    assert_eq!(shown_months(cx), ["January 2026"]);
    type_date(cx, "3/5/2026");
    let march = Date::constant(2026, 3, 5);
    assert_eq!(*due.reported.borrow(), [Some(march)]);
    assert_eq!(shown_months(cx), ["March 2026"]);
    assert_eq!(date_text(cx).0, "3/5/2026", "the text stays as typed");
    press_settled(cx, "enter");
    assert_eq!(date_text(cx).0, "March 5, 2026");
    assert_eq!(due.value.get(), Some(march));
    assert!(due.errors.borrow().is_empty());
}

#[gpui::test]
fn a_date_input_rejects_what_it_cannot_take(cx: &mut TestAppContext) {
    // Text that is no date waits for a commit.
    let (cx, due) = mount_date_input(cx, Some(january(6)), |input| input.max(january(31)));
    click_date_text(cx);
    press_settled(cx, "escape");
    press_settled(cx, "secondary-a");
    type_date(cx, "xy");
    assert!(due.errors.borrow().is_empty());
    press_settled(cx, "enter");
    assert_eq!(*due.errors.borrow(), [Some("unreadable")]);
    assert_eq!(date_text(cx).0, "xy");
    // A complete date past the last one is refused as it is typed.
    press_settled(cx, "secondary-a");
    type_date(cx, "2/3/2026");
    assert_eq!(due.errors.borrow().last(), Some(&Some("outOfRange")));
    assert!(due.reported.borrow().is_empty());
    // A value from outside replaces the text and ends the rejection.
    due.value.set(Some(january(9)));
    cx.update(|window, _| window.refresh());
    settle(cx);
    assert_eq!(date_text(cx).0, "January 9, 2026");
    assert_eq!(due.errors.borrow().last(), Some(&None));
}

#[gpui::test]
fn leaving_a_date_input_commits_its_text(cx: &mut TestAppContext) {
    let (cx, due) = mount_date_input(cx, Some(january(6)), |input| input);
    click_date_text(cx);
    press_settled(cx, "escape");
    press_settled(cx, "secondary-a");
    press_settled(cx, "backspace");
    let (x, y) = center_of(cx, "After");
    click(cx, x, y);
    settle(cx);
    assert_eq!(*due.reported.borrow(), [None]);
}

#[gpui::test]
fn a_form_says_when_its_date_inputs_reject_a_date(cx: &mut TestAppContext) {
    let errors = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let errors = errors.clone();
        move || {
            let errors = errors.clone();
            FormLayout::new("form")
                .default_entry_error_behavior(EntryErrorBehavior::BlurOrEnter)
                .child(DateInput::new("due", "Due date").on_entry_error_change(
                    move |error, _, _| {
                        errors.borrow_mut().push(error.as_ref().map(|e| e.kind()));
                    },
                ))
                .into_any_element()
        }
    });
    activate(cx);
    click_date_text(cx);
    type_date(cx, "2/30/2026");
    assert!(errors.borrow().is_empty());
    press_settled(cx, "enter");
    assert_eq!(*errors.borrow(), [Some("nonexistent")]);
}

#[gpui::test]
fn a_locked_date_input_keeps_its_tab_stops_and_its_date(cx: &mut TestAppContext) {
    for disabled in [true, false] {
        let (cx, due) = mount_date_input(cx, Some(january(6)), move |input| {
            input.has_clear(true).disabled(disabled).loading(!disabled)
        });
        press_settled(cx, "tab");
        assert_eq!(focused_button(cx).as_deref(), Some("Open calendar"));
        press_settled(cx, "enter");
        assert!(!date_calendar_shown(cx), "disabled: {disabled}");
        press_settled(cx, "tab");
        assert!(date_text(cx).1, "disabled: {disabled}");
        press_settled(cx, "down");
        type_date(cx, "x");
        press_settled(cx, "backspace");
        press_settled(cx, "enter");
        click_date_text(cx);
        assert!(!date_calendar_shown(cx), "disabled: {disabled}");
        assert_eq!(date_text(cx).0, "January 6, 2026");
        assert!(due.reported.borrow().is_empty());
        let clear = cx.update(|window, _| window.try_find_by_label("Clear Due date").is_some());
        assert!(!clear, "disabled: {disabled}");
    }
}

#[gpui::test]
fn clearing_a_date_input_reports_none_and_focuses_it(cx: &mut TestAppContext) {
    let (cx, due) = mount_date_input(cx, Some(january(6)), |input| input.has_clear(true));
    click_label(cx, "Clear Due date");
    assert_eq!(*due.reported.borrow(), [None]);
    assert_eq!(date_text(cx), (String::new(), true));
}
