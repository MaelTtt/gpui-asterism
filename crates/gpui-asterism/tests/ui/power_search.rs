//! `PowerSearch`.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui_asterism::{
    Button, Date, IntoElement, ParentElement as _, Role, SearchSource, SearchableItem, Styled as _,
    TestAppContext, VisualTestContext, div, point, px, test::TestQueryExt as _,
};

use crate::common::*;

use gpui_asterism::{
    PowerSearch, PowerSearchConfig, PowerSearchField, PowerSearchFilter, PowerSearchInput,
    PowerSearchNumbers, PowerSearchOperator, PowerSearchValue,
};

#[derive(Clone, Default)]
struct Log {
    filters: Rc<RefCell<Vec<PowerSearchFilter>>>,
    changes: Rc<RefCell<Vec<String>>>,
}

impl Log {
    fn holding(filters: impl IntoIterator<Item = PowerSearchFilter>) -> Self {
        let log = Self::default();
        log.filters.borrow_mut().extend(filters);
        log
    }

    fn changes(&self) -> Vec<String> {
        self.changes.borrow_mut().drain(..).collect()
    }

    fn value(&self, index: usize) -> PowerSearchValue {
        self.filters.borrow()[index].value.clone()
    }
}

fn config() -> PowerSearchConfig {
    let people = || {
        SearchSource::new([
            SearchableItem::new("ada", "Ada"),
            SearchableItem::new("alan", "Alan"),
        ])
    };
    let status = [("open", "Open"), ("done", "Done")];
    PowerSearchConfig::new([
        PowerSearchField::string("title", "Title"),
        PowerSearchField::options("status", "Status", status),
        PowerSearchField::boolean("late", "Late"),
        PowerSearchField::string_list("tags", "Tags"),
        PowerSearchField::date("due", "Due"),
        PowerSearchField::new(
            "team",
            "Team",
            [PowerSearchOperator::new(
                "is",
                "is",
                PowerSearchInput::string_from(people()),
            )],
        ),
        PowerSearchField::new(
            "owner",
            "Owner",
            [PowerSearchOperator::new(
                "is",
                "is",
                PowerSearchInput::entities(people()),
            )],
        ),
        PowerSearchField::new(
            "size",
            "Size",
            [PowerSearchOperator::new(
                "over",
                "over",
                PowerSearchInput::Integer(PowerSearchNumbers::default()),
            )],
        ),
        PowerSearchField::new(
            "all",
            "All of",
            [PowerSearchOperator::new(
                "and",
                "match",
                PowerSearchInput::Nested,
            )],
        ),
    ])
}

fn text(field: &str, value: &str) -> PowerSearchFilter {
    let operator = if field == "team" { "is" } else { "contains" };
    PowerSearchFilter::new(
        field.to_owned(),
        operator,
        PowerSearchValue::String(value.to_owned().into()),
    )
}

fn open<'a>(
    cx: &'a mut TestAppContext,
    log: &Log,
    configure: impl Fn(PowerSearch) -> PowerSearch + 'static,
) -> &'a mut VisualTestContext {
    let log = log.clone();
    let cx = mount_in_root(cx, move || {
        let kept = log.clone();
        let field = PowerSearch::new("search", config())
            .width(px(700.0))
            .filters(log.filters.borrow().clone())
            .on_change(move |change, window, _| {
                let note = format!("{:?} {}", change.kind, change.index);
                kept.changes.borrow_mut().push(note);
                kept.filters.borrow_mut().clone_from(&change.filters);
                window.refresh();
            });
        div()
            .w(px(700.0))
            .child(configure(field))
            .child(div().h(px(400.0)))
            .child(Button::new("after", "After"))
            .into_any_element()
    });
    activate(cx);
    settle_palette(cx);
    cx
}

/// Whether the editor shows.
fn edits(cx: &mut VisualTestContext) -> bool {
    shown_buttons(cx).iter().any(|name| name == "Cancel")
}

fn key(cx: &mut VisualTestContext, name: &str) {
    press(cx, name);
    settle_palette(cx);
}

fn click_named(cx: &mut VisualTestContext, name: &str) {
    click_label(cx, name);
    settle_palette(cx);
}

fn string(value: &str) -> PowerSearchValue {
    PowerSearchValue::String(value.to_owned().into())
}

#[gpui::test]
fn a_filter_is_added_by_keyboard(cx: &mut TestAppContext) {
    let log = Log::default();
    let cx = open(cx, &log, |search| search);
    key(cx, "tab");
    assert_eq!(commands(cx).len(), 9, "focus lists the fields");
    type_text(cx, "titl");
    assert_eq!(commands(cx)[0], "Title");
    key(cx, "enter");
    assert!(edits(cx));
    assert!(commands(cx).is_empty(), "the list gives way to the editor");
    key(cx, "enter");
    assert!(edits(cx), "Enter waits for a value");
    type_text(cx, "launch");
    key(cx, "enter");
    assert!(!edits(cx));
    assert_eq!(log.changes(), ["Add 0"]);
    assert_eq!(log.value(0), string("launch"));
    // Focus is back on the text, for the next filter.
    type_text(cx, "late");
    key(cx, "down");
    key(cx, "enter");
    assert!(!edits(cx), "an operator that says it all has no editor");
    assert_eq!(log.changes(), ["Add 1"]);
    assert_eq!(log.value(1), PowerSearchValue::Empty);
}

#[gpui::test]
fn escape_closes_the_editor_without_a_change(cx: &mut TestAppContext) {
    let log = Log::holding([text("title", "launch")]);
    let cx = open(cx, &log, |search| search);
    click_named(cx, "Title: contains launch");
    assert!(edits(cx));
    assert!(commands(cx).is_empty());
    type_text(cx, "es");
    key(cx, "escape");
    assert!(!edits(cx));
    assert!(log.changes().is_empty());
    // Focus is on the text of the search.
    type_text(cx, "tag");
    assert_eq!(commands(cx)[0], "Tags");
}

#[gpui::test]
fn focus_passing_through_the_search_opens_no_list(cx: &mut TestAppContext) {
    use gpui::{MouseDownEvent, MouseUpEvent, PlatformInput};

    let log = Log::holding([text("team", "Ada")]);
    let cx = open(cx, &log, |search| search);
    let (x, y) = center_of(cx, "Team: is Ada");
    let position = point(px(x), px(y));
    // Frames come before what the last one left to do, as on a screen.
    cx.update(|window, cx| {
        let down = MouseDownEvent {
            position,
            click_count: 1,
            ..Default::default()
        };
        window.dispatch_event(PlatformInput::MouseDown(down), cx);
        let up = MouseUpEvent {
            position,
            click_count: 1,
            ..Default::default()
        };
        window.dispatch_event(PlatformInput::MouseUp(up), cx);
        for _ in 0..3 {
            window.draw(cx).clear(cx);
            window.simulate_next_frame(cx);
        }
    });
    for _ in 0..6 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert!(commands(cx).is_empty());
    }
    assert!(edits(cx));
}

#[gpui::test]
fn picking_a_value_edits_the_filter_at_once(cx: &mut TestAppContext) {
    let status = PowerSearchValue::Enum("open".into());
    let log = Log::holding([
        PowerSearchFilter::new("status", "is", status),
        text("team", "Ada"),
    ]);
    let cx = open(cx, &log, |search| search);
    click_named(cx, "Status: is Open");
    key(cx, "down");
    key(cx, "down");
    key(cx, "enter");
    assert!(!edits(cx));
    assert_eq!(log.changes(), ["Edit 0"]);
    assert_eq!(log.value(0), PowerSearchValue::Enum("done".into()));

    // The text a source finds, in place of the one held.
    click_named(cx, "Team: is Ada");
    key(cx, "backspace");
    search_for(cx, "al");
    wait(cx, 200);
    settle_palette(cx);
    assert_eq!(commands(cx), ["Alan"]);
    key(cx, "enter");
    assert_eq!(log.changes(), ["Edit 1"]);
    assert_eq!(log.value(1), string("Alan"));
    assert!(!edits(cx));
}

#[gpui::test]
fn a_number_being_typed_can_be_applied(cx: &mut TestAppContext) {
    let log = Log::default();
    let cx = open(cx, &log, |search| search);
    key(cx, "tab");
    type_text(cx, "size");
    key(cx, "enter");
    let apply = |cx: &mut VisualTestContext| {
        click_named(cx, "Apply");
        for _ in 0..2 {
            cx.update(|window, cx| window.simulate_next_frame(cx));
            settle_palette(cx);
        }
    };
    apply(cx);
    assert!(edits(cx) && log.changes().is_empty(), "nothing is typed");
    // Past the field and its operator.
    for _ in 0..3 {
        key(cx, "tab");
    }
    type_text(cx, "15");
    apply(cx);
    assert_eq!(log.changes(), ["Add 0"]);
    assert_eq!(log.value(0), PowerSearchValue::Integer(15));
    assert!(!edits(cx));
}

#[gpui::test]
fn enter_on_a_deleted_number_saves_nothing(cx: &mut TestAppContext) {
    let held = PowerSearchFilter::new("size", "over", PowerSearchValue::Integer(15));
    let log = Log::holding([held]);
    let cx = open(cx, &log, |search| search);
    click_named(cx, "Size: over 15");
    key(cx, "secondary-a");
    key(cx, "backspace");
    key(cx, "enter");
    assert!(edits(cx) && log.changes().is_empty());
    type_text(cx, "20");
    key(cx, "enter");
    assert_eq!(log.changes(), ["Edit 0"]);
    assert_eq!(log.value(0), PowerSearchValue::Integer(20));
    assert!(!edits(cx));
}

#[gpui::test]
fn several_values_wait_for_apply(cx: &mut TestAppContext) {
    let log = Log::default();
    let cx = open(cx, &log, |search| search);
    key(cx, "tab");
    type_text(cx, "tags");
    key(cx, "enter");
    type_text(cx, "web");
    key(cx, "enter");
    assert!(edits(cx), "Enter keeps the text as a tag");
    type_text(cx, "docs");
    key(cx, "enter");
    assert!(log.changes().is_empty());
    key(cx, "enter");
    assert!(!edits(cx), "without a text, Enter applies");
    assert_eq!(log.changes(), ["Add 0"]);
    let tags = PowerSearchValue::StringList(vec!["web".into(), "docs".into()]);
    assert_eq!(log.value(0), tags);
}

#[gpui::test]
fn a_date_no_calendar_has_is_not_applied(cx: &mut TestAppContext) {
    let day = Date::constant(2026, 3, 5);
    let filter = PowerSearchFilter::new("due", "after", PowerSearchValue::Date(day));
    let log = Log::holding([filter]);
    let cx = open(cx, &log, |search| search);
    click_named(cx, "Due: is after Mar 5, 2026");
    key(cx, "tab");
    key(cx, "secondary-a");
    type_text(cx, "2/30/2026");
    key(cx, "enter");
    assert!(edits(cx), "{:?}", log.changes());
    assert!(log.changes().is_empty());
    key(cx, "secondary-a");
    type_text(cx, "4/6/2026");
    key(cx, "enter");
    assert_eq!(log.changes(), ["Edit 0"]);
    let day = Date::constant(2026, 4, 6);
    assert_eq!(log.value(0), PowerSearchValue::Date(day));
}

#[gpui::test]
fn a_group_holds_filters_of_its_own(cx: &mut TestAppContext) {
    let held = PowerSearchValue::Nested(vec![text("title", "launch")]);
    let log = Log::holding([PowerSearchFilter::new("all", "and", held)]);
    let cx = open(cx, &log, |search| search);
    click_named(cx, "All of: match 1 filter");
    assert!(edits(cx));
    let add = cx.update(|window, _| {
        let buttons = window.find_all_by_role(Role::Button);
        let mut named = buttons.iter().filter(|b| b.label() == Some("+ Add filter"));
        named.next().unwrap().bounds().center()
    });
    click(cx, add.x.into(), add.y.into());
    settle_palette(cx);
    click_named(cx, "Apply");
    assert!(edits(cx), "the new filter has no value yet");
    assert!(log.changes().is_empty());
    let mut remove = shown_buttons(cx);
    remove.retain(|name| name.starts_with("Remove"));
    assert_eq!(remove.len(), 3, "{remove:?}");
}

#[gpui::test]
fn a_press_outside_closes_the_editor(cx: &mut TestAppContext) {
    let log = Log::holding([text("title", "launch")]);
    let cx = open(cx, &log, |search| search);
    click_named(cx, "Title: contains launch");
    // The menu of the operator is a layer of its own.
    let (x, y) = center_of(cx, "Apply");
    click_named(cx, "Operator");
    for _ in 0..6 {
        key(cx, "down");
    }
    key(cx, "enter");
    assert!(edits(cx));
    click(cx, x, y);
    settle_palette(cx);
    assert_eq!(log.changes(), ["Edit 0"], "the text outlives the operator");
    assert_eq!(log.filters.borrow()[0].operator.as_ref(), "is");
    click_named(cx, "Title: is launch");
    assert!(edits(cx));
    click(cx, 690.0, 380.0);
    settle_palette(cx);
    assert!(!edits(cx));
    assert!(log.changes().is_empty());
}

#[gpui::test]
fn a_typed_value_finds_its_filter(cx: &mut TestAppContext) {
    let log = Log::default();
    let cx = open(cx, &log, |search| search);
    key(cx, "tab");
    type_text(cx, "status done");
    assert_eq!(commands(cx)[0], "Status is Done");
    key(cx, "enter");
    assert_eq!(log.changes(), ["Add 0"]);
    assert_eq!(log.value(0), PowerSearchValue::Enum("done".into()));
    assert!(!edits(cx));
}

#[gpui::test]
fn a_locked_filter_stays(cx: &mut TestAppContext) {
    let log = Log::holding([
        text("title", "launch"),
        text("title", "site").read_only(true),
    ]);
    let cx = open(cx, &log, |search| search);
    key(cx, "tab");
    key(cx, "tab");
    type_text(cx, "x");
    key(cx, "backspace");
    key(cx, "backspace");
    assert!(
        log.filters
            .borrow()
            .iter()
            .any(|filter| filter.is_read_only)
    );
    click_named(cx, "Clear all");
    assert_eq!(log.filters.borrow().len(), 1);
    assert!(log.filters.borrow()[0].is_read_only);
    let buttons = shown_buttons(cx);
    assert_eq!(buttons, ["After"], "it can be neither edited nor removed");
}

#[gpui::test]
fn a_new_count_is_announced(cx: &mut TestAppContext) {
    let count = Rc::new(Cell::new(12_usize));
    let shown = count.clone();
    let log = Log::default();
    let cx = open(cx, &log, move |search| search.result_count(shown.get()));
    assert!(!says(cx, "12 results"), "not as it first shows");
    count.set(1);
    cx.update(|window, _| window.refresh());
    settle_palette(cx);
    assert!(says(cx, "1 result"));
}

#[gpui::test]
fn a_token_opens_the_editor_of_its_filter(cx: &mut TestAppContext) {
    let log = Log::holding([text("title", "launch"), text("team", "Ada")]);
    let cx = open(cx, &log, |search| search);
    click_named(cx, "Title: contains launch");
    type_text(cx, "es");
    click_named(cx, "Apply");
    assert!(!edits(cx));
    assert_eq!(log.changes(), ["Edit 0"]);
    assert_eq!(log.value(0), string("launches"));
    click_named(cx, "Team: is Ada");
    assert!(edits(cx));
    assert!(commands(cx).is_empty(), "the search lists nothing under it");
    click_named(cx, "Delete");
    assert_eq!(log.changes(), ["Remove 1"]);
    assert!(!edits(cx));
}
