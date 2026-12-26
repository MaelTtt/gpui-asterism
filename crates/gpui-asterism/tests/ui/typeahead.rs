//! `Typeahead`.

use std::time::Duration;

use gpui_asterism::{
    FieldStatusVariant, InputStatus, Role, TestAppContext, VisualTestContext,
    test::TestQueryExt as _,
};

use crate::common::*;

const TYPEAHEAD: (f32, f32) = (150.0, 40.0);

/// The clear button at the end of the field.
const TYPEAHEAD_CLEAR: (f32, f32) = (241.0, 40.0);

#[gpui::test]
fn a_typeahead_searches_picks_and_clears_by_keyboard(cx: &mut TestAppContext) {
    let log = TypeaheadLog::default();
    let cx = mount_typeahead(cx, &log, team(), |field| field);
    press(cx, "tab");
    type_text(cx, "a");
    assert!(commands(cx).is_empty(), "the search waits for its delay");
    wait(cx, 150);
    settle_palette(cx);
    assert_eq!(commands(cx), ["Ada", "Alan", "Grace", "Barbara"]);
    assert!(announces(cx, "4 results"));
    type_text(cx, "l");
    wait(cx, 150);
    settle_palette(cx);
    assert_eq!(commands(cx), ["Alan", "Barbara"]);
    press(cx, "enter");
    settle_palette(cx);
    assert_eq!(log.label().as_deref(), Some("Alan"));
    assert_eq!(
        log.take(),
        [
            "query: a",
            "open: true",
            "query: al",
            "value: Alan",
            "query: ",
            "open: false"
        ]
    );
    // The value took focus, and Backspace on it clears.
    assert_eq!(
        focused_of(cx, Role::Button).as_deref(),
        Some("Assignee Alan")
    );
    press(cx, "backspace");
    settle_palette(cx);
    assert_eq!(log.take(), ["value: none"]);
    assert!(announces(cx, "Cleared Alan"));
    // Typing goes on in the field.
    search_for(cx, "gr");
    assert_eq!(commands(cx), ["Grace"]);
}

#[gpui::test]
fn an_autofocused_typeahead_focuses_its_value_once(cx: &mut TestAppContext) {
    let log = TypeaheadLog::with("Ada");
    let cx = mount_typeahead(cx, &log, team(), |field| field.autofocus(true));
    assert_eq!(
        focused_of(cx, Role::Button).as_deref(),
        Some("Assignee Ada")
    );
    // The app clears the value once focus is elsewhere, where it stays.
    press(cx, "tab");
    press(cx, "tab");
    assert_eq!(focused_of(cx, Role::Button).as_deref(), Some("After"));
    *log.value.borrow_mut() = None;
    cx.update(|window, _| window.refresh());
    settle_palette(cx);
    assert_eq!(focused_of(cx, Role::Button).as_deref(), Some("After"));
}

#[gpui::test]
fn typeahead_keys_go_around_and_to_the_ends(cx: &mut TestAppContext) {
    for (keys, picked) in [
        (&[][..], "Ada"),
        (&["down"], "Alan"),
        (&["up"], "Barbara"),
        (&["up", "down"], "Ada"),
        (&["end"], "Barbara"),
        (&["end", "home"], "Ada"),
    ] {
        let log = TypeaheadLog::default();
        let cx = mount_typeahead(cx, &log, team(), |field| field);
        press(cx, "tab");
        search_for(cx, "a");
        for key in keys {
            press(cx, key);
        }
        press(cx, "enter");
        assert_eq!(log.label().as_deref(), Some(picked), "{keys:?}");
    }
}

#[gpui::test]
fn enter_picks_only_what_answers_the_text(cx: &mut TestAppContext) {
    let log = TypeaheadLog::default();
    let cx = mount_typeahead(cx, &log, team(), |field| field);
    press(cx, "tab");
    search_for(cx, "a");
    type_text(cx, "l");
    press(cx, "enter");
    assert_eq!(log.label(), None, "the list still answers \"a\"");
    wait(cx, 150);
    settle_palette(cx);
    press(cx, "enter");
    assert_eq!(log.label().as_deref(), Some("Alan"));
}

#[gpui::test]
fn a_typeahead_edits_its_value_and_puts_it_back(cx: &mut TestAppContext) {
    let log = TypeaheadLog::with("Ada");
    let cx = mount_typeahead(cx, &log, team(), |field| field);
    let editing = |cx: &mut VisualTestContext| !is_shown(cx, "Assignee Ada");
    // On the value itself, and beside it.
    for x in [20.0, 200.0] {
        click(cx, x, TYPEAHEAD.1);
        wait(cx, 150);
        settle_palette(cx);
        assert!(editing(cx), "at {x}");
        assert_eq!(log.take(), ["query: Ada", "open: true"], "at {x}");
        assert_eq!(commands(cx), ["Ada"]);
        // Escape closes the list, then puts the value back, focused.
        press(cx, "escape");
        settle_palette(cx);
        assert!(editing(cx) && commands(cx).is_empty());
        press(cx, "escape");
        settle_palette(cx);
        assert!(!editing(cx));
        assert_eq!(
            focused_of(cx, Role::Button).as_deref(),
            Some("Assignee Ada")
        );
        assert_eq!(log.take(), ["open: false"], "nothing changed");
    }
    // The text is selected, so typing replaces it.
    press(cx, "enter");
    settle_palette(cx);
    log.take();
    search_for(cx, "g");
    assert_eq!(log.take()[0], "query: g");
    assert_eq!(commands(cx), ["Grace"]);
    // Leaving the field puts the value back too.
    press(cx, "tab");
    settle_palette(cx);
    assert!(!editing(cx) && commands(cx).is_empty());
    assert_eq!(log.label().as_deref(), Some("Ada"));
}

#[gpui::test]
fn the_clear_button_empties_a_typeahead(cx: &mut TestAppContext) {
    let log = TypeaheadLog::with("Ada");
    let cx = mount_typeahead(cx, &log, team(), |field| field);
    click(cx, TYPEAHEAD_CLEAR.0, TYPEAHEAD_CLEAR.1);
    settle_palette(cx);
    assert_eq!(log.take(), ["value: none"], "it does not edit the value");
    search_for(cx, "gr");
    assert_eq!(commands(cx), ["Grace"], "the field has focus");
}

#[gpui::test]
fn backspace_edits_the_value_of_a_typeahead_without_a_clear_button(cx: &mut TestAppContext) {
    let log = TypeaheadLog::with("Ada");
    let cx = mount_typeahead(cx, &log, team(), |field| field.has_clear(false));
    press(cx, "tab");
    press(cx, "backspace");
    settle_palette(cx);
    assert_eq!(log.label().as_deref(), Some("Ada"));
    assert_eq!(log.take(), ["query: Ada"], "it edits the value instead");
}

#[gpui::test]
fn a_typeahead_picks_by_pointer_and_closes_on_a_press_elsewhere(cx: &mut TestAppContext) {
    let log = TypeaheadLog::default();
    let cx = mount_typeahead(cx, &log, team(), |field| field);
    click(cx, TYPEAHEAD.0, TYPEAHEAD.1);
    search_for(cx, "a");
    let row = |cx: &mut VisualTestContext, label: &str| {
        cx.update(|window, _| window.find_by_label(label).bounds().center())
    };
    click(cx, 290.0, 290.0);
    settle_palette(cx);
    assert!(commands(cx).is_empty());
    assert_eq!(log.label(), None);
    // A press in the field lists what it found again.
    click(cx, TYPEAHEAD.0, TYPEAHEAD.1);
    settle_palette(cx);
    assert_eq!(commands(cx).len(), 4);
    let grace = row(cx, "Grace");
    click(cx, grace.x.into(), grace.y.into());
    settle_palette(cx);
    assert_eq!(log.label().as_deref(), Some("Grace"));
    assert!(commands(cx).is_empty());
}

#[gpui::test]
fn a_typeahead_lists_entries_on_focus(cx: &mut TestAppContext) {
    let log = TypeaheadLog::default();
    let cx = mount_typeahead(cx, &log, team(), |field| {
        field.has_entries_on_focus(true).max_menu_items(2)
    });
    press(cx, "tab");
    settle_palette(cx);
    assert_eq!(commands(cx), ["Ada", "Alan"]);
    search_for(cx, "a");
    assert!(announces(cx, "4 results"), "those not shown count");
    press(cx, "tab");
    settle_palette(cx);
    assert!(commands(cx).is_empty());
    assert_eq!(focused_of(cx, Role::Button).as_deref(), Some("After"));
}

#[gpui::test]
fn a_typeahead_says_when_nothing_matches(cx: &mut TestAppContext) {
    let log = TypeaheadLog::default();
    let cx = mount_typeahead(cx, &log, team(), |field| field.min_query_length(2));
    press(cx, "tab");
    search_for(cx, "x");
    assert!(!announces(cx, "No results found"), "\"x\" is not searched");
    search_for(cx, "y");
    assert!(announces(cx, "No results found"));
    press(cx, "enter");
    assert_eq!(log.label(), None);
}

#[gpui::test]
fn a_typeahead_shows_the_newest_search(cx: &mut TestAppContext) {
    let log = TypeaheadLog::default();
    let cx = mount_typeahead(cx, &log, slow_search(600), |field| {
        field.debounce(Duration::ZERO)
    });
    press(cx, "tab");
    type_text(cx, "b");
    type_text(cx, "e");
    assert!(announces(cx, "Loading"));
    wait(cx, 300);
    settle_palette(cx);
    assert_eq!(commands(cx), ["Found be"]);
    wait(cx, 1000);
    settle_palette(cx);
    assert_eq!(commands(cx), ["Found be"], "the older answer is dropped");
    // Escape drops a search with the list, and Down runs it again.
    type_text(cx, "t");
    press(cx, "escape");
    press(cx, "escape");
    wait(cx, 1000);
    settle_palette(cx);
    assert!(commands(cx).is_empty());
    press(cx, "down");
    wait(cx, 200);
    settle_palette(cx);
    assert_eq!(commands(cx), ["Found bet"]);
}

#[gpui::test]
fn a_disabled_typeahead_keeps_its_value(cx: &mut TestAppContext) {
    let log = TypeaheadLog::with("Ada");
    let cx = mount_typeahead(cx, &log, team(), |field| field.disabled(true));
    click(cx, 20.0, TYPEAHEAD.1);
    click(cx, TYPEAHEAD_CLEAR.0, TYPEAHEAD_CLEAR.1);
    press(cx, "tab");
    press(cx, "backspace");
    press(cx, "enter");
    settle_palette(cx);
    assert!(log.take().is_empty());
    assert_eq!(log.label().as_deref(), Some("Ada"));
}

#[gpui::test]
fn a_typeahead_status_button_does_not_edit_the_value(cx: &mut TestAppContext) {
    let log = TypeaheadLog::with("Ada");
    let cx = mount_typeahead(cx, &log, team(), |field| {
        field
            .has_clear(false)
            .status(InputStatus::error("Ada is away"))
            .status_variant(FieldStatusVariant::Tooltip)
    });
    click(cx, TYPEAHEAD_CLEAR.0, TYPEAHEAD_CLEAR.1);
    settle_palette(cx);
    assert!(log.take().is_empty());
}
