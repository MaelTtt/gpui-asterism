//! `Selector` and `MultiSelector`.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui_asterism::{
    Button, IntoElement, MultiSelector, ParentElement as _, Role, Selector, SelectorEntry,
    SelectorOption, SharedString, Styled as _, TestAppContext, VisualTestContext, div,
    prelude::FluentBuilder as _, px, test::TestQueryExt as _,
};

use crate::common::*;

#[gpui::test]
fn a_disabled_selector_shows_its_message_on_hover(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        Selector::new("fruit", "Fruit")
            .label_hidden(true)
            .disabled(true)
            .disabled_message("Ask an editor to change this")
            .option("Apple")
            .width(px(220.0))
            .into_any_element()
    });
    hover(cx, 60.0, 16.0);
    wait(cx, 250);
    assert!(tooltip_surface(cx).is_some(), "the message shows on hover");
}

#[gpui::test]
fn a_disabled_selector_shows_its_message_on_keyboard_focus(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        Selector::new("fruit", "Fruit")
            .label_hidden(true)
            .disabled(true)
            .disabled_message("Ask an editor to change this")
            .option("Apple")
            .width(px(220.0))
            .into_any_element()
    });
    activate(cx);
    press(cx, "tab");
    wait(cx, 250);
    let focused = cx.update(|window, cx| window.focused(cx).is_some());
    assert!(focused, "the trigger keeps its Tab stop");
    assert!(tooltip_surface(cx).is_some(), "the message shows on focus");
}

#[gpui::test]
fn selector_opens_navigates_and_picks_by_keyboard(cx: &mut TestAppContext) {
    let value: Rc<RefCell<Option<SharedString>>> = Rc::new(RefCell::new(Some("apple".into())));
    let opened = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let (value, opened) = (value.clone(), opened.clone());
        move || {
            let (on_pick, on_clear, on_open) = (value.clone(), value.clone(), opened.clone());
            Selector::new("fruit", "Fruit")
                .width(px(220.0))
                .when_some(value.borrow().clone(), Selector::value)
                .has_clear(true)
                .options([
                    SelectorEntry::Option(SelectorOption::new("apple", "Apple")),
                    SelectorEntry::Option(SelectorOption::new("pear", "Pear").disabled(true)),
                    SelectorEntry::Option(SelectorOption::new("banana", "Banana")),
                    SelectorEntry::Option(SelectorOption::new("orange", "Orange")),
                ])
                .on_change(move |next, _, _| *on_pick.borrow_mut() = Some(next.clone()))
                .on_clear(move |_, _, _| *on_clear.borrow_mut() = None)
                .on_open_change(move |open, _, _| on_open.borrow_mut().push(*open))
                .into_any_element()
        }
    });
    activate(cx);
    press(cx, "tab");
    // Down opens on the selected option (Apple); another Down skips disabled Pear to Banana.
    press_settled(cx, "down");
    assert_eq!(*opened.borrow(), [true]);
    press_settled(cx, "down");
    press_settled(cx, "enter");
    assert_eq!(value.borrow().as_deref(), Some("banana"));
    assert_eq!(*opened.borrow(), [true, false]);

    // Escape closes without changing the selection.
    press_settled(cx, "down");
    press_settled(cx, "down");
    press_settled(cx, "escape");
    assert_eq!(value.borrow().as_deref(), Some("banana"));
    assert_eq!(opened.borrow().last(), Some(&false));

    // Typeahead on a closed trigger picks directly.
    press_settled(cx, "o");
    assert_eq!(value.borrow().as_deref(), Some("orange"));

    // Backspace on a closed clearable trigger clears the value.
    press_settled(cx, "backspace");
    assert_eq!(*value.borrow(), None);

    // Up on an empty selection opens on the last enabled option (Orange).
    press_settled(cx, "up");
    press_settled(cx, "enter");
    assert_eq!(value.borrow().as_deref(), Some("orange"));
}

#[gpui::test]
fn selectors_draw_options_with_content_of_your_own(cx: &mut TestAppContext) {
    let value: Rc<RefCell<SharedString>> = Rc::new(RefCell::new("apple".into()));
    let width = |option: &SelectorOption| match option.value().as_ref() {
        "apple" => 41.0,
        _ => 42.0,
    };
    let cx = mount_in_root(cx, {
        let value = value.clone();
        move || {
            let on_pick = value.clone();
            let options = || {
                [
                    SelectorOption::new("apple", "Apple"),
                    SelectorOption::new("pear", "Pear").disabled(true),
                    SelectorOption::new("banana", "Banana"),
                ]
            };
            div()
                .child(
                    Selector::new("fruit", "Fruit")
                        .width(px(220.0))
                        .value(value.borrow().clone())
                        .options(options())
                        .render_option(move |option, _, _| marker(width(option)))
                        .render_value(move |option, _, _| marker(width(option) + 10.0))
                        .on_change(move |next, _, _| *on_pick.borrow_mut() = next.clone()),
                )
                .child(
                    MultiSelector::new("basket", "Basket")
                        .width(px(220.0))
                        .value(["apple"])
                        .options(options())
                        .render_option(move |option, _, _| marker(width(option) + 20.0)),
                )
                .into_any_element()
        }
    });
    activate(cx);
    assert!(shows_block(cx, 51.0), "the trigger draws the selected one");
    assert!(!shows_block(cx, 41.0), "the list is closed");
    press(cx, "tab");
    press_settled(cx, "down");
    settle(cx);
    wait(cx, 500);
    assert!(shows_block(cx, 41.0) && shows_block(cx, 42.0));
    // Rows keep the option's name and state for screen readers and letters.
    let row = |cx: &mut VisualTestContext, label: &str| {
        let rows = nodes_with_role(cx, "ListBoxOption");
        let row = rows.iter().find(|row| row["label"] == label).unwrap();
        row["selected"].as_bool()
    };
    assert_eq!(row(cx, "Apple"), Some(true));
    assert_eq!(row(cx, "Banana"), Some(false));
    assert!(written_node(cx, "Pear").is_disabled());
    press_settled(cx, "b");
    press_settled(cx, "enter");
    assert_eq!(value.borrow().as_ref(), "banana");
    assert!(shows_block(cx, 52.0) && !shows_block(cx, 51.0));

    press_settled(cx, "tab");
    press_settled(cx, "down");
    settle(cx);
    wait(cx, 500);
    assert!(shows_block(cx, 61.0) && shows_block(cx, 62.0));
}

#[gpui::test]
fn selector_search_filters_and_disabled_or_readonly_stay_closed(cx: &mut TestAppContext) {
    let value: Rc<RefCell<Option<SharedString>>> = Rc::new(RefCell::new(None));
    let opened = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let (value, opened) = (value.clone(), opened.clone());
        move || {
            let (on_pick, on_open) = (value.clone(), opened.clone());
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(
                    Selector::new("searchable", "Fruit")
                        .width(px(260.0))
                        .has_search(true)
                        .when_some(value.borrow().clone(), Selector::value)
                        .options(["Apple", "Banana", "Blueberry", "Cherry"])
                        .on_change(move |next, _, _| *on_pick.borrow_mut() = Some(next.clone()))
                        .on_open_change(move |open, _, _| on_open.borrow_mut().push(*open)),
                )
                .child(
                    Selector::new("readonly", "Plan")
                        .width(px(260.0))
                        .read_only(true)
                        .value("Team")
                        .options(["Starter", "Team"])
                        .on_open_change({
                            let on_open = opened.clone();
                            move |open, _, _| on_open.borrow_mut().push(*open)
                        }),
                )
                .into_any_element()
        }
    });
    activate(cx);
    press(cx, "tab");
    // Typing while closed seeds search and opens the popup.
    press_settled(cx, "c");
    assert_eq!(*opened.borrow(), [true]);
    // ArrowDown highlights the only filtered match ("Cherry") and Enter picks it.
    press_settled(cx, "down");
    press_settled(cx, "enter");
    assert_eq!(value.borrow().as_deref(), Some("Cherry"));
    assert_eq!(*opened.borrow(), [true, false]);

    // Move to the read-only selector: neither Down nor Enter opens it.
    press(cx, "tab");
    press_settled(cx, "down");
    press_settled(cx, "enter");
    assert_eq!(*opened.borrow(), [true, false]);
}

#[gpui::test]
fn tab_reaches_the_clear_button_of_a_selectors_search(cx: &mut TestAppContext) {
    let picked = Rc::new(Cell::new(0));
    let opened = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let (picked, opened) = (picked.clone(), opened.clone());
        move || {
            let (picked, opened) = (picked.clone(), opened.clone());
            Selector::new("fruit", "Fruit")
                .width(px(260.0))
                .has_search(true)
                .options(["Apple", "Banana", "Blueberry"])
                .on_change(move |_, _, _| picked.set(picked.get() + 1))
                .on_open_change(move |open, _, _| opened.borrow_mut().push(*open))
                .into_any_element()
        }
    });
    let clear = Some("Clear Search options");
    activate(cx);
    press(cx, "tab");
    press_settled(cx, "b");
    press_settled(cx, "down");
    press_settled(cx, "tab");
    assert_eq!(focused_button(cx).as_deref(), clear);
    press_settled(cx, "shift-tab");
    assert_eq!(focused_button(cx), None, "back in the search");
    press_settled(cx, "tab");
    assert_eq!(focused_button(cx).as_deref(), clear);
    assert_eq!(*opened.borrow(), [true], "all without closing the list");
    // Enter empties the search, not picking the option the keys were on.
    press_settled(cx, "enter");
    assert_eq!((picked.get(), focused_button(cx)), (0, None));
    assert_eq!(*opened.borrow(), [true]);
    // With no search to clear, and from the clear button, Tab closes.
    press_settled(cx, "tab");
    assert_eq!(*opened.borrow(), [true, false]);
    press_settled(cx, "b");
    press_settled(cx, "tab");
    assert_eq!(focused_button(cx).as_deref(), clear);
    press_settled(cx, "tab");
    assert_eq!(*opened.borrow(), [true, false, true, false]);
}

#[gpui::test]
fn closed_selectors_tell_screen_readers_their_value(cx: &mut TestAppContext) {
    use gpui_asterism::{ComplexSelector, MultiSelectorTriggerDisplay};
    let cx = mount(cx, || {
        let teams = |id: &'static str, display| {
            MultiSelector::new(id, id)
                .value(["design", "web"])
                .options([
                    SelectorOption::new("design", "Design"),
                    SelectorOption::new("web", "Web"),
                ])
                .trigger_display(display)
        };
        div()
            .child(
                Selector::new("fruit", "Fruit")
                    .option(SelectorOption::new("apple", "Apple"))
                    .value("apple"),
            )
            .child(Selector::new("plan", "Plan").options(["Team"]))
            .child(teams("Count", MultiSelectorTriggerDisplay::Count))
            .child(teams("Badges", MultiSelectorTriggerDisplay::Badges).max_badges(1))
            .child(
                teams("Format", MultiSelectorTriggerDisplay::Labels)
                    .format_value(|items| format!("{} teams", items.len()).into()),
            )
            .child(ComplexSelector::new("berth", "Berth").trigger_label("B12"))
            .into_any_element()
    });
    let mut value = |label| written_node(cx, label).value().map(str::to_owned);
    assert_eq!(value("Fruit").as_deref(), Some("Apple"));
    assert_eq!(value("Plan"), None, "a placeholder is no value");
    assert_eq!(value("Count").as_deref(), Some("2 selected"));
    assert_eq!(value("Badges").as_deref(), Some("Design, Web"));
    assert_eq!(value("Format").as_deref(), Some("2 teams"));
    assert_eq!(value("Berth").as_deref(), Some("B12"));
}

type Picked = Rc<RefCell<Vec<SharedString>>>;

/// A controlled MultiSelector over Design, Web (disabled), Sales and Legal,
/// configured by `with`.
fn mount_multi_selector<'a>(
    cx: &'a mut TestAppContext,
    value: &[&'static str],
    with: impl Fn(MultiSelector) -> MultiSelector + 'static,
) -> (&'a mut VisualTestContext, Picked, Rc<RefCell<Vec<bool>>>) {
    let picked: Picked = Rc::new(RefCell::new(
        value.iter().map(|v| SharedString::from(*v)).collect(),
    ));
    let opened = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let (picked, opened) = (picked.clone(), opened.clone());
        move || {
            let (on_change, on_open) = (picked.clone(), opened.clone());
            with(
                MultiSelector::new("teams", "Teams")
                    .width(px(260.0))
                    .value(picked.borrow().clone())
                    .options([
                        SelectorOption::new("design", "Design"),
                        SelectorOption::new("web", "Web").disabled(true),
                        SelectorOption::new("sales", "Sales"),
                        SelectorOption::new("legal", "Legal"),
                    ])
                    .on_change(move |next, _, _| *on_change.borrow_mut() = next.to_vec())
                    .on_open_change(move |open, _, _| on_open.borrow_mut().push(*open)),
            )
            .into_any_element()
        }
    });
    activate(cx);
    press(cx, "tab");
    (cx, picked, opened)
}

#[gpui::test]
fn multi_selector_toggles_by_keyboard_and_stays_open(cx: &mut TestAppContext) {
    let (cx, picked, opened) = mount_multi_selector(cx, &[], |s| s.has_clear(true));
    press_settled(cx, "down");
    assert_eq!(*opened.borrow(), [true]);
    press_settled(cx, "space");
    assert_eq!(*picked.borrow(), ["design"]);
    // Down skips Web, which is disabled.
    press_settled(cx, "down");
    press_settled(cx, "enter");
    assert_eq!(*picked.borrow(), ["design", "sales"]);
    press_settled(cx, "enter");
    assert_eq!(*picked.borrow(), ["design"]);
    // A letter moves to the row it starts.
    press_settled(cx, "l");
    press_settled(cx, "space");
    assert_eq!(*picked.borrow(), ["design", "legal"]);
    assert_eq!(*opened.borrow(), [true], "a choice leaves the list open");
    press_settled(cx, "escape");
    assert_eq!(*opened.borrow(), [true, false]);
    // Focus is back on the trigger, where Backspace clears.
    press_settled(cx, "backspace");
    assert!(picked.borrow().is_empty());
}

#[gpui::test]
fn multi_selector_lists_the_selection_first_from_the_next_opening(cx: &mut TestAppContext) {
    let (cx, picked, _) = mount_multi_selector(cx, &["legal"], |s| s);
    // Legal is selected, so it opens as the first row.
    press_settled(cx, "down");
    press_settled(cx, "enter");
    assert!(picked.borrow().is_empty());
    // It keeps its place until the list closes.
    press_settled(cx, "down");
    press_settled(cx, "home");
    press_settled(cx, "enter");
    assert_eq!(*picked.borrow(), ["legal"]);
    press_settled(cx, "enter");
    press_settled(cx, "escape");
    press_settled(cx, "down");
    press_settled(cx, "enter");
    assert_eq!(*picked.borrow(), ["design"]);
}

#[gpui::test]
fn multi_selector_select_all_leaves_disabled_options(cx: &mut TestAppContext) {
    let (cx, picked, _) = mount_multi_selector(cx, &["web", "sales"], |s| s.has_select_all(true));
    press_settled(cx, "down");
    press_settled(cx, "enter");
    assert_eq!(*picked.borrow(), ["web", "sales", "design", "legal"]);
    press_settled(cx, "enter");
    assert_eq!(*picked.borrow(), ["web"]);
}

#[gpui::test]
fn multi_selector_searches_and_creates(cx: &mut TestAppContext) {
    let created: Picked = Rc::default();
    let on_create = created.clone();
    let (cx, picked, opened) = mount_multi_selector(cx, &[], move |s| {
        let on_create = on_create.clone();
        s.has_search(true)
            .has_create(true)
            .on_create(move |text, _, _| on_create.borrow_mut().push(text.clone()))
    });
    press_settled(cx, "enter");
    assert_eq!(*opened.borrow(), [true]);
    // "sa" leaves Sales, after the row that offers to create "sa".
    cx.simulate_input("sa");
    settle(cx);
    press_settled(cx, "down");
    press_settled(cx, "down");
    press_settled(cx, "enter");
    assert_eq!(*picked.borrow(), ["sales"]);
    // With no row highlighted, Enter creates what was typed and clears it.
    cx.simulate_input("les team");
    settle(cx);
    press_settled(cx, "enter");
    assert_eq!(*created.borrow(), ["sales team"]);
    assert_eq!(*picked.borrow(), ["sales", "sales team"]);
    // With the search empty again, Design is the first enabled row.
    press_settled(cx, "down");
    press_settled(cx, "enter");
    assert_eq!(*picked.borrow(), ["sales", "sales team", "design"]);
    assert_eq!(*opened.borrow(), [true]);
}

#[gpui::test]
fn multi_selector_keeps_typing_in_the_search_after_a_press_between_rows(cx: &mut TestAppContext) {
    let (cx, picked, opened) = mount_multi_selector(cx, &[], |s| s.has_search(true));
    press_settled(cx, "enter");
    // The entrance paints nothing until the clock moves.
    wait(cx, 300);
    let (left, top) = cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        window
            .rendered_scene()
            .quads
            .iter()
            .map(|q| q.bounds)
            .find(|b| b.size.width.0 / scale == 260.0 && b.size.height.0 / scale > 100.0)
            .map(|b| (b.origin.x.0 / scale, b.origin.y.0 / scale))
            .expect("the popup's surface")
    });
    // The padding above the search input, then the padding above the first
    // row, under the 40px search row and its divider.
    for offset in [2.0, 43.0] {
        click(cx, left + 130.0, top + offset);
        settle(cx);
        cx.simulate_input("l");
        settle(cx);
    }
    // "ll" matches nothing, so both letters reached the search field.
    press_settled(cx, "down");
    press_settled(cx, "enter");
    assert!(picked.borrow().is_empty());
    press_settled(cx, "backspace");
    press_settled(cx, "backspace");
    cx.simulate_input("legal");
    settle(cx);
    press_settled(cx, "down");
    press_settled(cx, "enter");
    assert_eq!(*picked.borrow(), ["legal"]);
    assert_eq!(*opened.borrow(), [true]);
}

/// The app's own control opens the list, which takes the keys meanwhile and
/// gives focus back to that control.
#[gpui::test]
fn multi_selector_opens_from_the_apps_own_control(cx: &mut TestAppContext) {
    for has_search in [false, true] {
        let mut cx = cx.clone();
        let drawn_open = Rc::new(Cell::new(false));
        let seen = drawn_open.clone();
        let (cx, picked, opened) = mount_multi_selector(&mut cx, &[], move |s| {
            let seen = seen.clone();
            s.has_search(has_search).render_trigger(move |open, _, _| {
                seen.set(open);
                Button::new("own", "Labels")
            })
        });
        press_settled(cx, "enter");
        assert_eq!(*opened.borrow(), [true]);
        assert!(drawn_open.get());
        if has_search {
            cx.simulate_input("leg");
            settle(cx);
            press_settled(cx, "down");
            press_settled(cx, "enter");
            assert_eq!(*picked.borrow(), ["legal"]);
        } else {
            // Down skips Web, which is disabled; a letter moves too.
            press_settled(cx, "down");
            press_settled(cx, "enter");
            press_settled(cx, "l");
            press_settled(cx, "space");
            assert_eq!(*picked.borrow(), ["sales", "legal"]);
        }
        assert_eq!(*opened.borrow(), [true], "a choice leaves the list open");
        press_settled(cx, "escape");
        assert_eq!(*opened.borrow(), [true, false]);
        assert!(!drawn_open.get());
        // Focus is back on the control: Down opens the list from there.
        press_settled(cx, "down");
        assert_eq!(*opened.borrow(), [true, false, true]);
        press_settled(cx, "tab");
        assert_eq!(*opened.borrow(), [true, false, true, false]);
        click(cx, 20.0, 16.0);
        settle(cx);
        assert_eq!(opened.borrow().last(), Some(&true));
        click(cx, 20.0, 16.0);
        settle(cx);
        assert_eq!(opened.borrow().len(), 6);
        assert_eq!(opened.borrow().last(), Some(&false));
    }
}

#[gpui::test]
fn a_searchable_list_opened_by_the_app_takes_typing(cx: &mut TestAppContext) {
    for by_default in [false, true] {
        let mut cx = cx.clone();
        let picked: Picked = Rc::default();
        let store = picked.clone();
        let cx = mount_in_root(&mut cx, move || {
            let store = store.clone();
            MultiSelector::new("teams", "Teams")
                .options(["Design", "Sales", "Legal"])
                .has_search(true)
                .map(|s| match by_default {
                    true => s.default_open(true),
                    false => s.open(true),
                })
                .on_change(move |next, _, _| *store.borrow_mut() = next.to_vec())
                .into_any_element()
        });
        activate(cx);
        settle(cx);
        cx.simulate_input("leg");
        settle(cx);
        press_settled(cx, "down");
        press_settled(cx, "enter");
        assert_eq!(*picked.borrow(), ["Legal"], "by default: {by_default}");
    }
}

#[gpui::test]
fn a_list_closed_by_read_only_stays_closed(cx: &mut TestAppContext) {
    let read_only = Rc::new(Cell::new(false));
    let (cx, _, opened) = mount_multi_selector(cx, &[], {
        let read_only = read_only.clone();
        move |s| s.read_only(read_only.get())
    });
    press_settled(cx, "enter");
    for locked in [true, false] {
        read_only.set(locked);
        cx.update(|window, _| window.refresh());
        settle_layers(cx);
        assert_eq!(*opened.borrow(), [true, false], "read-only: {locked}");
        assert_eq!(open_layers(cx), 0);
    }
}

#[gpui::test]
fn a_press_on_a_selectors_clear_button_moves_no_focus(cx: &mut TestAppContext) {
    for multiple in [false, true] {
        let value = Rc::new(Cell::new(Some("One")));
        let store = value.clone();
        let cx = mount_in_root(cx, move || {
            let store = store.clone();
            let selector = if multiple {
                MultiSelector::new("f", "F")
                    .options(["One", "Two"])
                    .value(store.get())
                    .has_clear(true)
                    .on_change(move |_, _, _| store.set(None))
                    .into_any_element()
            } else {
                Selector::new("f", "F")
                    .options(["One", "Two"])
                    .when_some(store.get(), Selector::value)
                    .has_clear(true)
                    .on_clear(move |(), _, _| store.set(None))
                    .into_any_element()
            };
            div()
                .child(Button::new("before", "Before"))
                .child(selector)
                .into_any_element()
        });
        activate(cx);
        press(cx, "tab");
        let clear = cx.update(|window, _| {
            let found = window.find_all_by_role(Role::Button);
            let mut labels = found
                .iter()
                .filter_map(|e| e.label().map(|l| l.to_string()));
            labels.find(|l| l.contains("Clear")).unwrap()
        });
        click_label(cx, &clear);
        settle(cx);
        assert_eq!(value.get(), None);
        assert_eq!(focused_label(cx).as_deref(), Some("Before"), "{multiple}");
    }
}

#[gpui::test]
fn a_multi_selector_counts_disabled_options_too(cx: &mut TestAppContext) {
    let says = |cx: &mut VisualTestContext| -> Vec<String> {
        announced(cx).into_iter().map(|(text, _)| text).collect()
    };
    let (cx, _, _) = mount_multi_selector(cx, &["design", "sales"], |s| {
        s.has_search(true).has_create(true)
    });
    press_settled(cx, "enter");
    cx.simulate_input("legal");
    settle(cx);
    press_settled(cx, "down");
    press_settled(cx, "enter");
    let said = says(cx);
    assert!(said.iter().any(|s| s == "3 of 4 selected"), "{said:?}");
    for _ in 0..5 {
        press_settled(cx, "backspace");
    }
    cx.simulate_input("web");
    settle(cx);
    let said = says(cx);
    assert!(said.iter().any(|s| s.starts_with("1 ")), "{said:?}");
    cx.simulate_input("x");
    settle(cx);
    let said = says(cx);
    assert!(said.iter().any(|s| s.contains("webx")), "{said:?}");
}

/// A press on a selector that can't open leaves focus on what was pressed.
#[gpui::test]
fn a_press_on_a_multi_selector_that_stays_closed_keeps_focus(cx: &mut TestAppContext) {
    for own in [false, true] {
        for has_search in [false, true] {
            let mut cx = cx.clone();
            let (cx, _, opened) = mount_multi_selector(&mut cx, &[], move |s| {
                s.read_only(true)
                    .label_hidden(true)
                    .has_search(has_search)
                    .when(own, |s| {
                        s.render_trigger(|_, _, _| Button::new("own", "Labels"))
                    })
            });
            let focused = cx.update(|window, cx| window.focused(cx));
            assert!(focused.is_some());
            click(cx, 20.0, 16.0);
            settle(cx);
            assert_eq!(cx.update(|window, cx| window.focused(cx)), focused);
            press_settled(cx, "enter");
            assert_eq!(cx.update(|window, cx| window.focused(cx)), focused);
            assert!(opened.borrow().is_empty());
        }
    }
}

/// As above, for the selectors it shares its trigger with.
#[gpui::test]
fn a_press_on_a_selector_that_stays_closed_keeps_focus(cx: &mut TestAppContext) {
    for complex in [false, true] {
        let mut cx = cx.clone();
        let cx = mount_in_root(&mut cx, move || {
            if complex {
                gpui_asterism::ComplexSelector::new("berth", "Berth")
                    .label_hidden(true)
                    .disabled(true)
                    .into_any_element()
            } else {
                Selector::new("fruit", "Fruit")
                    .label_hidden(true)
                    .read_only(true)
                    .has_search(true)
                    .options(["Apple"])
                    .into_any_element()
            }
        });
        activate(cx);
        press(cx, "tab");
        let focused = cx.update(|window, cx| window.focused(cx));
        assert!(focused.is_some());
        click(cx, 20.0, 16.0);
        settle(cx);
        assert_eq!(cx.update(|window, cx| window.focused(cx)), focused);
    }
}

#[gpui::test]
fn multi_selector_disabled_and_readonly_stay_closed(cx: &mut TestAppContext) {
    for read_only in [false, true] {
        let mut cx = cx.clone();
        let (cx, picked, opened) = mount_multi_selector(&mut cx, &["design"], move |s| {
            s.has_clear(true).disabled(!read_only).read_only(read_only)
        });
        for key in ["down", "enter", "space", "d", "backspace"] {
            press_settled(cx, key);
        }
        assert!(opened.borrow().is_empty());
        assert_eq!(*picked.borrow(), ["design"]);
    }
}

#[gpui::test]
fn keys_on_a_selectors_clear_button_are_its_own(cx: &mut TestAppContext) {
    for multiple in [false, true] {
        for key in ["enter", "space", "down"] {
            let cleared = Rc::new(Cell::new(0));
            let counted = cleared.clone();
            let cx = mount_in_root(cx, move || {
                let counted = counted.clone();
                let clear = move || counted.set(counted.get() + 1);
                if multiple {
                    MultiSelector::new("f", "F")
                        .options(["One", "Two"])
                        .value(["One"])
                        .has_clear(true)
                        .on_change(move |_, _, _| clear())
                        .into_any_element()
                } else {
                    Selector::new("f", "F")
                        .options(["One", "Two"])
                        .value("One")
                        .has_clear(true)
                        .on_clear(move |(), _, _| clear())
                        .into_any_element()
                }
            });
            activate(cx);
            press(cx, "tab");
            press(cx, "tab");
            press(cx, key);
            settle_layers(cx);
            assert_eq!(open_layers(cx), 0, "{key} opens no list ({multiple})");
            let clears = usize::from(key != "down");
            assert_eq!(cleared.get(), clears, "{key} ({multiple})");
        }
    }
}

/// A row of a list without a search field takes focus from the trigger as it
/// is clicked, which is no reason to close.
#[gpui::test]
fn a_multi_selector_stays_open_as_rows_are_clicked(cx: &mut TestAppContext) {
    let picked = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let picked = picked.clone();
        move || {
            let picked = picked.clone();
            gpui_asterism::MultiSelector::new("field", "Field")
                .options(["Apple", "Pear"])
                .on_change(move |next, _, _| picked.borrow_mut().extend(next.to_vec()))
                .into_any_element()
        }
    });
    activate(cx);
    click(cx, 60.0, 45.0);
    wait(cx, 500);
    settle(cx);
    for y in [85.0, 115.0] {
        click(cx, 60.0, y);
        wait(cx, 500);
        settle(cx);
        assert_eq!(nodes_with_role(cx, "ListBox").len(), 1);
    }
    assert_eq!(*picked.borrow(), ["Apple", "Pear"]);
}
