//! What the components tell assistive technology.

use std::{
    cell::{Cell, RefCell},
    collections::BTreeSet,
    rc::Rc,
};

use gpui_asterism::{
    Avatar, Banner, BannerStatus, BreadcrumbItem, Breadcrumbs, Button, Checkbox, CheckboxList,
    CheckboxListItem, ClickableCard, DateInput, DateTimeInput, EmptyState, FieldStatus, Heading,
    InputStatus, InputStatusType, IntoElement, Link, List, ListItem, MetadataList,
    MetadataListItem, NumberInput, Pagination, ParentElement as _, ProgressBar, RadioList,
    RadioListItem, SelectableCard, Selector, Slider, SpacingStep, Spinner, Step, Stepper,
    Styled as _, Switch, TestAppContext, Text, TextArea, TextInput, TextRole, TimeInput,
    ToastOptions, ToastType, ToastViewport, Token, VStack, VisualTestContext, div,
    prelude::FluentBuilder as _, px, show_toast, test::TestQueryExt as _,
};

use crate::common::*;

#[gpui::test]
fn status_messages_are_read_out_and_errors_at_once(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        div()
            .child(TextInput::new("name", "Name").status(InputStatus::error("Name is taken")))
            .child(Switch::new("wifi", "Wi-Fi").status(InputStatus::warning("Weak signal")))
            .child(
                CheckboxList::new("days", "Days")
                    .item(CheckboxListItem::new("mon", "Monday"))
                    .status(InputStatus::error("Pick a day")),
            )
            .child(FieldStatus::new(InputStatusType::Success, "Saved").id("saved"))
            .child(FieldStatus::new(InputStatusType::Success, "Not told"))
            .child(
                Banner::new("quota", BannerStatus::Error, "Storage is full")
                    .description("Delete some files"),
            )
            .child(Spinner::new("working"))
            .into_any_element()
    });
    let mut said = announced(cx);
    said.sort();
    let expected = [
        ("Loading", false),
        ("Name is taken", true),
        ("Pick a day", true),
        ("Saved", false),
        ("Weak signal", false),
    ];
    assert_eq!(said, expected.map(|(text, now)| (text.to_owned(), now)));
}

#[gpui::test]
fn controls_say_that_they_are_disabled_required_or_wrong(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        div()
            .child(ClickableCard::new("card", "Open card").disabled(true))
            .child(SelectableCard::new("plan", "Plan").disabled(true))
            .child(
                Slider::new("volume", "Volume")
                    .disabled(true)
                    .status(InputStatus::error("Too loud")),
            )
            .child(
                Token::new("tag", "Tag")
                    .disabled(true)
                    .on_click(|_, _, _| {}),
            )
            .child(
                RadioList::new("size", "Size")
                    .item(RadioListItem::new("s", "Small"))
                    .required(true)
                    .status(InputStatus::error("Pick a size")),
            )
            .into_any_element()
    });
    for name in ["Open card", "Plan", "Volume", "Tag"] {
        assert!(written_node(cx, name).is_disabled(), "{name}");
    }
    assert!(written_node(cx, "Volume").invalid().is_some());
    let sizes = written_node(cx, "Size");
    assert!(sizes.is_required() && sizes.invalid().is_some() && !sizes.is_disabled());
}

#[gpui::test]
fn the_current_page_is_marked_and_a_page_change_is_read_out(cx: &mut TestAppContext) {
    use gpui::accesskit::AriaCurrent;
    let page = Rc::new(Cell::new(2));
    let cx = mount(cx, {
        let page = page.clone();
        move || {
            let next = page.clone();
            div()
                .w(px(600.0))
                .child(
                    Breadcrumbs::new("trail")
                        .child(BreadcrumbItem::new("home", "Home").href("https://example.com"))
                        .child(BreadcrumbItem::new("team", "Team")),
                )
                .child(
                    Pagination::new("pages", page.get())
                        .total_pages(5)
                        .on_change(move |page, window, _| {
                            next.set(*page);
                            window.refresh();
                        }),
                )
                .into_any_element()
        }
    });
    activate(cx);
    let current = |cx: &mut VisualTestContext| -> Vec<String> {
        written_nodes(cx)
            .iter()
            .filter(|node| node.aria_current() == Some(AriaCurrent::Page))
            .filter_map(|node| node.label().map(str::to_owned))
            .collect()
    };
    assert_eq!(current(cx), ["Team", "Go to page 2"]);
    assert_eq!(announced(cx), [], "nothing changed yet");
    click_label(cx, "Go to page 4");
    assert_eq!(page.get(), 4);
    assert_eq!(current(cx), ["Team", "Go to page 4"]);
    assert_eq!(announced(cx), [("Page 4 of 5".to_owned(), false)]);
}

#[gpui::test]
fn a_conversation_reads_new_messages_and_waits_while_one_is_written(cx: &mut TestAppContext) {
    use gpui::accesskit::{Live, Role};
    let streaming = Rc::new(Cell::new(true));
    let cx = mount(cx, {
        let streaming = streaming.clone();
        move || {
            gpui_asterism::ChatMessageList::new("log")
                .streaming(streaming.get())
                .child("Hello")
                .into_any_element()
        }
    });
    let log = |cx: &mut VisualTestContext| {
        let nodes = written_nodes(cx);
        nodes
            .iter()
            .find(|node| node.role() == Role::Log)
            .map(|log| (log.live(), log.is_busy()))
    };
    assert_eq!(log(cx), Some((Some(Live::Polite), true)));
    streaming.set(false);
    assert_eq!(log(cx), Some((Some(Live::Polite), false)));
}

#[gpui::test]
fn texts_and_headings_are_read_once_each(cx: &mut TestAppContext) {
    let first = Rc::new(Cell::new(false));
    let cx = mount(cx, {
        let first = first.clone();
        move || {
            div()
                .when(first.get(), |this| this.child(Text::new("New")))
                .child(Heading::new(2, "Billing"))
                .child(Text::new("Paid monthly"))
                .child(Text::new("Same"))
                .child(Text::new("Same").selectable("same"))
                .child(Text::new(" "))
                .child(Link::new("terms", "Terms").href("https://example.com"))
                .child(
                    gpui_asterism::ChatMessage::new(
                        "hi",
                        gpui_asterism::ChatMessageSender::Assistant,
                    )
                    .child(gpui_asterism::ChatMessageBubble::new().child("Hello there")),
                )
                .into_any_element()
        }
    });
    let values = |cx: &mut VisualTestContext| {
        let texts = nodes_with_role(cx, "Label");
        let mut values: Vec<_> = texts
            .iter()
            .map(|text| text["value"].as_str().unwrap_or_default().to_owned())
            .collect();
        values.sort();
        values
    };
    let expected = ["Hello there", "Paid monthly", "Same", "Same"];
    assert_eq!(values(cx), expected);
    let headings = nodes_with_role(cx, "Heading");
    assert_eq!(headings.len(), 1);
    assert_eq!(headings[0]["label"], "Billing");

    // The others keep their nodes when a text comes before them.
    let ids = |cx: &mut VisualTestContext| -> BTreeSet<String> {
        let nodes = accessibility_tree(cx);
        nodes.as_object().unwrap().keys().cloned().collect()
    };
    let before = ids(cx);
    first.set(true);
    let after = ids(cx);
    assert!(before.is_subset(&after));
    assert_eq!(after.len(), before.len() + 1);
}

#[gpui::test]
fn moving_a_list_row_reads_its_place(cx: &mut TestAppContext) {
    let order = Rc::new(RefCell::new(vec!["milk", "eggs", "bread"]));
    let cx = mount_groceries(cx, &order);
    activate(cx);
    cx.update(|window, cx| window.focus_next(cx));
    press_settled(cx, "enter");
    assert_eq!(announced(cx), []);
    press_settled(cx, "down");
    let place = announced(cx);
    assert_eq!(place.len(), 1, "{place:?}");
    assert!(place[0].0.contains("milk") && place[0].0.contains('2'));
    press_settled(cx, "enter");
    let done = announced(cx);
    assert_eq!(done.len(), 1, "{done:?}");
    assert_ne!(done, place);
}

#[gpui::test]
fn a_typeahead_reads_its_results_and_the_highlighted_one(cx: &mut TestAppContext) {
    let log = TypeaheadLog::default();
    let cx = mount_typeahead(cx, &log, team(), |field| field);
    press_settled(cx, "tab");
    search_for(cx, "a");
    let results = announced(cx);
    assert!(
        results.iter().any(|(said, _)| said.contains('4')),
        "{results:?}"
    );
    press_settled(cx, "down");
    let option = announced(cx);
    assert!(
        option
            .iter()
            .any(|(said, _)| said == "Alan" || said == "Ada"),
        "{option:?}"
    );
}

#[gpui::test]
fn a_character_counter_speaks_near_its_limit_and_at_once_over_it(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new("abc"));
    let cx = mount(cx, {
        let value = value.clone();
        move || {
            TextArea::new("bio", "Bio")
                .value(*value.borrow())
                .max_length(10)
                .into_any_element()
        }
    });
    assert_eq!(announced(cx), []);
    *value.borrow_mut() = "abcdefghi";
    let near = announced(cx);
    assert!(near.len() == 1 && !near[0].1, "{near:?}");
    *value.borrow_mut() = "abcdefghijkl";
    let over = announced(cx);
    assert!(over.len() == 1 && over[0].1, "{over:?}");
}

#[gpui::test]
fn a_shown_toast_is_read_out(cx: &mut TestAppContext) {
    let cx = mount(cx, || div().child(ToastViewport::new()).into_any_element());
    activate(cx);
    cx.update(|_, cx| {
        show_toast(ToastOptions::new("Saved"), cx);
        show_toast(ToastOptions::new("Failed").kind(ToastType::Error), cx);
    });
    settle(cx);
    let mut said = announced(cx);
    said.sort();
    let expected = [("Failed".to_owned(), true), ("Saved".to_owned(), false)];
    assert_eq!(said, expected);
}

#[gpui::test]
fn controls_are_described_by_their_help_status_and_disabled_reason(cx: &mut TestAppContext) {
    let status = || InputStatus::error("Pick one");
    let cx = mount_in_root(cx, move || {
        div()
            .child(
                Switch::new("switch", "Wi-Fi")
                    .description("Nearby networks")
                    .status(status())
                    .disabled(true)
                    .disabled_message("Managed"),
            )
            .child(
                Checkbox::new("checkbox", "Terms")
                    .description("Read them")
                    // Shown, and said, only while disabled.
                    .disabled_message("Managed"),
            )
            .child(
                RadioList::new("radios", "Contact")
                    .description("How we reach you")
                    .item(RadioListItem::new("email", "Email").description("Daily"))
                    .item(RadioListItem::new("sms", "SMS"))
                    .disabled(true)
                    .disabled_message("Managed"),
            )
            .child(
                CheckboxList::new("checks", "Alerts")
                    .status(status())
                    .item(CheckboxListItem::new("push", "Push").description("At once")),
            )
            .child(
                Selector::new("selector", "Fruit")
                    .description("Your favorite")
                    .status(status()),
            )
            .child(
                Slider::new("slider", "Volume")
                    .description("Output level")
                    .required(true),
            )
            .child(Button::new("save", "Save").tooltip("Saves the draft"))
            .child(Button::new("copy", "Copy").tooltip("Copy"))
            .child(Avatar::new("jane").name("Jane").tooltip("Engineer"))
            .child(
                Avatar::new("ada")
                    .name("Ada")
                    .tooltip("Designer")
                    .href("https://example.com"),
            )
            .child(Avatar::new("tom").name("Tom"))
            .into_any_element()
    });
    let nodes = accessibility_nodes(cx);
    for (label, expected) in [
        ("Wi-Fi", Some("Nearby networks Pick one Managed")),
        ("Terms", Some("Read them")),
        ("Contact", Some("How we reach you Managed")),
        ("Email", Some("Daily Managed")),
        ("SMS", Some("Managed")),
        ("Alerts", Some("Pick one")),
        ("Push", Some("At once")),
        ("Fruit", Some("Your favorite Pick one")),
        ("Volume", Some("Output level Required")),
        ("Save", Some("Saves the draft")),
        ("Copy", None),
        ("Jane", Some("Engineer")),
        ("Ada", Some("Designer")),
        ("Tom", None),
    ] {
        let said: Vec<_> = nodes.iter().filter(|(name, _)| name == label).collect();
        assert!(!said.is_empty(), "{label} is missing");
        assert!(
            said.iter().any(|(_, said)| said.as_deref() == expected),
            "{label}: {said:?}"
        );
    }
}

/// Whether `inner` is somewhere under `outer`, both by name.
fn is_within(tree: &serde_json::Value, outer: &str, inner: &str) -> bool {
    let named = |name: &str| {
        let nodes = tree.as_object().unwrap().iter();
        let mut ids = nodes.filter(|(_, node)| node["aria"]["label"] == name);
        ids.next().unwrap_or_else(|| panic!("no {name}")).0.clone()
    };
    let (outer, mut at) = (named(outer), named(inner));
    while at != outer {
        let nodes = tree.as_object().unwrap().iter();
        let holds = |node: &serde_json::Value| {
            let children = node["children"].as_array();
            children.is_some_and(|ids| {
                ids.iter()
                    .any(|id| id.as_str().map_or(id.to_string(), str::to_owned) == at)
            })
        };
        match nodes.into_iter().find(|(_, node)| holds(node)) {
            Some((parent, _)) => at.clone_from(parent),
            None => return false,
        }
    }
    true
}

#[gpui::test]
fn text_fields_sit_in_a_group_that_says_their_help_and_states(cx: &mut TestAppContext) {
    let error = || InputStatus::error("Fix it");
    let cx = mount_in_root(cx, move || {
        div()
            .child(
                TextInput::new("name", "Name")
                    .description("As on your card")
                    .required(true)
                    .status(error())
                    .loading(true),
            )
            .child(TextArea::new("bio", "Bio").description("A few words"))
            .child(
                NumberInput::new("age", "Age")
                    .disabled(true)
                    .disabled_message("Managed"),
            )
            .child(DateInput::new("day", "Day").description("Any weekday"))
            .child(TimeInput::new("time", "Time").description("Local time"))
            .child(DateTimeInput::new("start", "Start").description("When it opens"))
            .child(TextInput::new("plain", "Plain"))
            .child(TextInput::new("off", "Off").disabled(true))
            .into_any_element()
    });
    let tree = accessibility_tree(cx);
    for (group, field) in [
        ("Required As on your card Fix it", "Name"),
        ("A few words", "Bio"),
        ("Managed", "Age"),
        ("Any weekday", "Day"),
        ("Local time", "Time"),
    ] {
        assert!(is_within(&tree, group, field), "{field} is not in {group}");
    }
    let groups: Vec<_> = nodes_with_role(cx, "Group")
        .iter()
        .map(|node| node["label"].as_str().unwrap_or_default().to_owned())
        .collect();
    assert!(groups.iter().any(|name| name == "When it opens"));
    assert!(groups.iter().all(|name| name != "Plain"), "{groups:?}");

    let name = written_node(cx, "Required As on your card Fix it");
    assert!(name.is_required() && name.is_busy() && !name.is_disabled());
    assert!(name.invalid().is_some());
    assert!(written_node(cx, "Managed").is_disabled());
    // With nothing to say but its state, the group takes the field's name.
    assert!(written_node(cx, "Off").is_disabled());
}

#[gpui::test]
fn a_text_field_keeps_its_text_and_focus_as_its_group_gets_something_to_say(
    cx: &mut TestAppContext,
) {
    let wrong = Rc::new(Cell::new(false));
    let shown = wrong.clone();
    let cx = mount_in_root(cx, move || {
        TextInput::new("name", "Name")
            .value("Ada")
            .when(shown.get(), |this| this.status(InputStatus::error("Taken")))
            .into_any_element()
    });
    cx.simulate_accessibility_activation();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    press(cx, "tab");
    let editor = |cx: &mut VisualTestContext| {
        let tree = accessibility_tree(cx);
        let nodes = tree.as_object().unwrap().iter();
        let mut fields = nodes.filter(|(_, node)| node["aria"]["role"] == "TextInput");
        fields.next().expect("a field").0.clone()
    };
    let before = editor(cx);
    let focus = cx.update(|window, cx| window.focused(cx));
    assert!(focus.is_some());
    wrong.set(true);
    assert_eq!(editor(cx), before);
    assert_eq!(cx.update(|window, cx| window.focused(cx)), focus);
    assert!(is_within(&accessibility_tree(cx), "Taken", "Name"));
}

#[gpui::test]
fn rows_steps_and_times_name_themselves(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        div()
            .child(
                List::new("files")
                    .item(ListItem::new("a", "Notes").description("Edited today"))
                    .item(
                        ListItem::new("b", "Photos")
                            .description("12 items")
                            .on_click(|_, _, _| {}),
                    ),
            )
            .child(
                Stepper::new("steps", 1)
                    .step(Step::new("Cart"))
                    .step(Step::new("Payment").description("Card details"))
                    .step(Step::new("Gift").optional(true)),
            )
            .child(
                Stepper::new("buttons", 0)
                    .step(Step::new("Address"))
                    .step(Step::new("Delivery").description("Where to").optional(true))
                    .on_step_click(|_, _, _| {}),
            )
            .child(
                MetadataList::new("details")
                    .max_items(1)
                    .item(MetadataListItem::new("Size").child("2 MB"))
                    .item(MetadataListItem::new("Kind").child("Image")),
            )
            .into_any_element()
    });
    let nodes = accessibility_nodes(cx);
    let said = |name: &str| {
        let node = nodes.iter().find(|(label, _)| label == name);
        node.unwrap_or_else(|| panic!("no {name}: {nodes:?}"))
            .1
            .clone()
            .unwrap_or_default()
    };
    assert_eq!(said("Notes"), "Edited today");
    assert_eq!(said("Photos"), "12 items");
    assert_eq!(said("Cart"), "completed");
    assert_eq!(said("Payment"), "Card details");
    assert_eq!(said("Gift"), "Optional");
    assert_eq!(said("Go to step 2: Delivery"), "Optional, Where to");
    assert_eq!(said("Show more"), "");
}

#[gpui::test]
fn a_progress_bar_tells_how_far_it_is(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        div()
            .child(ProgressBar::new("upload", "Upload").value(30.0).max(120.0))
            .child(ProgressBar::new("sync", "Sync").indeterminate(true))
            .into_any_element()
    });
    let mut bars = nodes_with_role(cx, "ProgressIndicator");
    bars.sort_by_key(|bar| bar["label"].to_string());
    let [sync, upload] = bars.as_slice() else {
        panic!("{bars:?}");
    };
    assert_eq!(upload["label"], "Upload");
    assert_eq!(upload["value"], "25%");
    assert_eq!(upload["numeric_value"], 30.0);
    assert_eq!(upload["max_numeric_value"], 120.0);
    assert_eq!(sync["label"], "Sync");
    assert!(sync["value"].is_null() && sync["numeric_value"].is_null());
}

#[gpui::test]
fn an_empty_state_is_a_heading_and_its_text(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        div()
            .child(EmptyState::new("No messages").description("They show up here."))
            .child(EmptyState::new("No files").heading_level(2))
            .into_any_element()
    });
    let headings: Vec<_> = nodes_with_role(cx, "Heading")
        .iter()
        .map(|node| (node["label"].to_string(), node["level"].clone()))
        .collect();
    assert_eq!(headings.len(), 2);
    assert!(headings.contains(&("\"No messages\"".into(), 3.into())));
    assert!(headings.contains(&("\"No files\"".into(), 2.into())));
    let texts = nodes_with_role(cx, "Label");
    assert!(
        texts
            .iter()
            .any(|text| text["value"] == "They show up here.")
    );
}

#[gpui::test]
fn an_empty_selector_tells_its_placeholder(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        div()
            .child(
                Selector::new("fruit", "Fruit")
                    .options(["Apple", "Pear"])
                    .placeholder("Pick a fruit"),
            )
            .child(
                Selector::new("tree", "Tree")
                    .options(["Oak", "Elm"])
                    .placeholder("Pick a tree")
                    .value("Oak"),
            )
            .into_any_element()
    });
    let boxes = nodes_with_role(cx, "ComboBox");
    let of = |name: &str| boxes.iter().find(|node| node["label"] == name).unwrap();
    assert_eq!(of("Fruit")["placeholder"], "Pick a fruit");
    assert!(of("Tree")["placeholder"].is_null());
    assert_eq!(of("Tree")["value"], "Oak");
}

#[gpui::test]
fn a_heading_is_announced_at_the_level_the_page_gives_it(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        div()
            .child(Heading::new(4, "Files"))
            .child(Heading::new(4, "Done").accessibility_level(2))
            .child(Text::new("Welcome").role(TextRole::Display1).heading(1))
            .into_any_element()
    });
    let mut levels: Vec<_> = nodes_with_role(cx, "Heading")
        .iter()
        .map(|node| (node["label"].to_string(), node["level"].to_string()))
        .collect();
    levels.sort();
    assert_eq!(
        levels,
        [("\"Done\"", "2"), ("\"Files\"", "4"), ("\"Welcome\"", "1")]
            .map(|(a, b)| (a.to_owned(), b.to_owned()))
    );
}

#[gpui::test]
fn visually_hidden_text_is_announced_and_takes_no_room(cx: &mut TestAppContext) {
    use gpui_asterism::VisuallyHidden;

    let cx = mount(cx, || {
        VStack::new()
            .gap(SpacingStep::S4)
            .child(VisuallyHidden::new("Files").heading(1))
            .child(VisuallyHidden::new("3 unread"))
            .child(Button::new("first", "First"))
            .into_any_element()
    });
    let heading = &nodes_with_role(cx, "Heading")[0];
    assert_eq!(
        (&heading["label"], &heading["level"]),
        (&"Files".into(), &1.into())
    );
    let read = nodes_with_role(cx, "Label");
    assert!(
        read.iter().any(|node| node["value"] == "3 unread"),
        "{read:?}"
    );
    let top = cx.update(|window, _| window.find_by_label("First").bounds().top());
    assert_eq!(top, px(0.0), "no gap is left for what is hidden");
}

#[gpui::test]
fn only_a_labeled_icon_is_read_out(cx: &mut TestAppContext) {
    use gpui_asterism::{Icon, IconName};

    let cx = mount(cx, || {
        div()
            .child(Icon::new(IconName::Search))
            .child(Icon::new(IconName::Success).label("done", "Completed"))
            .child(Icon::svg(b"<svg/>").label("logo", "Acme"))
            .into_any_element()
    });
    let names: Vec<_> = nodes_with_role(cx, "Image")
        .iter()
        .map(|aria| aria["label"].as_str().unwrap_or_default().to_owned())
        .collect();
    assert_eq!(names.len(), 2, "{names:?}");
    for name in ["Completed", "Acme"] {
        assert!(names.iter().any(|n| n == name), "{names:?}");
    }
}
