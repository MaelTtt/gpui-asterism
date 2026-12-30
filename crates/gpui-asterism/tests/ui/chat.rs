//! Chat messages, conversations and the composer.

use std::{
    cell::{Cell, RefCell},
    collections::BTreeSet,
    rc::Rc,
    time::Duration,
};

use gpui_asterism::{
    ActiveTheme as _, Button, ClipboardItem, ColorExt as _, DropdownMenu, DropdownMenuItem,
    InteractiveElement as _, IntoElement, Modifiers, ParentElement as _, ScrollDelta, ScrollEvent,
    ScrollHandle, ScrollableArea, SharedString, SpacingStep, StatefulInteractiveElement as _,
    Styled as _, TestAppContext, TextInput, VisualTestContext, div, point,
    prelude::FluentBuilder as _, px,
};

use crate::common::*;

#[gpui::test]
fn chat_messages_say_who_sent_them_and_how_far_they_got(cx: &mut TestAppContext) {
    use gpui_asterism::{
        ChatMessage, ChatMessageBubble, ChatMessageList, ChatMessageMetadata, ChatMessageSender,
        ChatMessageStatus,
    };
    let cx = mount(cx, || {
        ChatMessageList::new("log")
            .child(
                ChatMessage::new("question", ChatMessageSender::User).child(
                    ChatMessageBubble::new()
                        .metadata(
                            ChatMessageMetadata::new("question-meta")
                                .status(ChatMessageStatus::Delivered),
                        )
                        .child("Hello?"),
                ),
            )
            .child(
                ChatMessage::new("answer", ChatMessageSender::Assistant)
                    .name("Navi")
                    .child("Hello!"),
            )
            .child(
                ChatMessage::new("notice", ChatMessageSender::System)
                    .name("Not shown")
                    .child("Navi left"),
            )
            .into_any_element()
    });
    let tree = accessibility_tree(cx).to_string();
    assert!(tree.contains("Log"), "{tree}");
    let names: BTreeSet<String> = accessibility_nodes(cx)
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    for expected in [
        "Message from user",
        "Message delivered",
        "Navi",
        "Message from system",
    ] {
        assert!(names.contains(expected), "{expected}: {names:?}");
    }
    assert!(!names.contains("Not shown"), "{names:?}");
}

#[gpui::test]
fn a_message_list_loads_older_messages_each_time_its_top_comes_into_view(cx: &mut TestAppContext) {
    use gpui_asterism::{ChatMessage, ChatMessageBubble, ChatMessageList, ChatMessageSender};
    let loads = Rc::new(Cell::new(0));
    let scroll = ScrollHandle::new();
    let cx = mount(cx, {
        let (loads, scroll) = (loads.clone(), scroll.clone());
        move || {
            let loads = loads.clone();
            div()
                .id("view")
                .h(px(100.0))
                .overflow_y_scroll()
                .track_scroll(&scroll)
                .child(
                    ChatMessageList::new("log")
                        .on_scroll_to_top(move |(), _, cx| {
                            loads.set(loads.get() + 1);
                            cx.background_executor().timer(Duration::from_millis(100))
                        })
                        .children((0..8usize).map(|i| {
                            ChatMessage::new(i, ChatMessageSender::Assistant)
                                .child(ChatMessageBubble::new().child("Hello"))
                        })),
                )
                .into_any_element()
        }
    });
    let draw = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    };
    draw(cx);
    assert_eq!(loads.get(), 1, "the top is in view to begin with");
    assert!(
        cx.update(|window, _| turning_arcs(window)) > 0,
        "a spinner shows meanwhile"
    );
    wait(cx, 150);
    draw(cx);
    assert_eq!(cx.update(|window, _| turning_arcs(window)), 0);
    assert_eq!(loads.get(), 1, "it does not load again while it stays");

    scroll.set_offset(point(px(0.0), px(-200.0)));
    cx.update(|window, _| window.refresh());
    draw(cx);
    assert_eq!(loads.get(), 1);
    scroll.set_offset(point(px(0.0), px(0.0)));
    cx.update(|window, _| window.refresh());
    draw(cx);
    draw(cx);
    assert_eq!(loads.get(), 2, "coming back loads again");
}

#[gpui::test]
fn tool_calls_open_from_the_keyboard_and_keep_closed_rows_out_of_reach(cx: &mut TestAppContext) {
    use gpui_asterism::{ChatToolCall, ChatToolCallStatus, ChatToolCalls};
    const READ: &str = "Complete read_file Button.tsx 120ms";
    const LATEST: &str = "Error: Exit code 1 run_tests cargo test 2";
    let after = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, {
        let after = after.clone();
        move || {
            let after = after.clone();
            div()
                .flex()
                .flex_col()
                .items_start()
                .child(ChatToolCalls::new(
                    "calls",
                    [
                        ChatToolCall::new("read_file")
                            .target("Button.tsx")
                            .duration("120ms")
                            .result_detail(Button::new("copy", "Copy output")),
                        ChatToolCall::new("run_tests")
                            .target("cargo test")
                            .status(ChatToolCallStatus::Error)
                            .duration("9s")
                            .error_message("Exit code 1"),
                    ],
                ))
                .child(
                    Button::new("after", "After")
                        .on_click(move |_, _, _| after.set(after.get() + 1)),
                )
                .into_any_element()
        }
    });
    let settle = |cx: &mut VisualTestContext| {
        for _ in 0..3 {
            wait(cx, 1_000);
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }
    };
    let names = |cx: &mut VisualTestContext| -> BTreeSet<String> {
        accessibility_nodes(cx)
            .into_iter()
            .map(|(name, _)| name)
            .collect()
    };
    let closed = names(cx);
    assert!(closed.contains(LATEST), "{closed:?}");
    assert!(!closed.contains(READ), "{closed:?}");
    let closed_at = center_of_label(cx, "After").1;

    press(cx, "tab");
    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(after.get(), 1, "Tab passes over the closed rows");

    press(cx, "shift-tab");
    press(cx, "enter");
    wait(cx, 60);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let opening_at = center_of_label(cx, "After").1;
    settle(cx);
    let open_at = center_of_label(cx, "After").1;
    assert!(
        closed_at < opening_at && opening_at < open_at,
        "the list unfolds: {closed_at}, {opening_at}, {open_at}"
    );
    let open = names(cx);
    for expected in [
        "2 tool calls",
        READ,
        "Error: Exit code 1 run_tests cargo test",
    ] {
        assert!(open.contains(expected), "{expected}: {open:?}");
    }
    assert!(!open.contains("Copy output"), "{open:?}");

    press(cx, "tab");
    press(cx, "space");
    settle(cx);
    assert!(
        names(cx).contains("Copy output"),
        "Space shows a row's detail"
    );
    press(cx, "enter");
    settle(cx);
    assert!(!names(cx).contains("Copy output"), "Enter hides it again");

    press(cx, "shift-tab");
    press(cx, "space");
    settle(cx);
    assert!(!names(cx).contains(READ), "the list closes again");
    let closed_again = center_of_label(cx, "After").1;
    assert!((closed_again - closed_at).abs() < 0.01);
}

#[gpui::test]
fn controlled_tool_calls_report_and_a_failed_one_explains_itself(cx: &mut TestAppContext) {
    use gpui_asterism::{ChatToolCall, ChatToolCallStatus, ChatToolCalls};
    let asked = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let asked = asked.clone();
        move || {
            let asked = asked.clone();
            div()
                .pt(px(100.0))
                .pl(px(100.0))
                .child(
                    ChatToolCalls::new(
                        "group",
                        [ChatToolCall::new("read"), ChatToolCall::new("edit")],
                    )
                    .open(true)
                    .label("Two steps")
                    .on_open_change(move |open, _, _| asked.borrow_mut().push(*open)),
                )
                .child(ChatToolCalls::new(
                    "single",
                    [ChatToolCall::new("run")
                        .status(ChatToolCallStatus::Error)
                        .error_message("Exit code 1")],
                ))
                .child(ChatToolCalls::new("none", []))
                .into_any_element()
        }
    });
    let heading = center_of_label(cx, "Two steps");
    click(cx, heading.0, heading.1);
    wait(cx, 1_000);
    assert_eq!(*asked.borrow(), [false]);
    assert!(
        accessibility_nodes(cx)
            .iter()
            .any(|(n, _)| n == "Two steps"),
        "it stays open until told otherwise"
    );

    assert!(
        accessibility_nodes(cx)
            .iter()
            .any(|(n, _)| n.starts_with("Error: Exit code 1 "))
    );
    // The 16px icon starts the failed call's 24px row, spacing-2 under the
    // heading's and two others.
    let icon = (108.0, heading.1 + 3.0 * 24.0 + 8.0);
    assert!(tooltip_surface(cx).is_none());
    hover(cx, icon.0, icon.1);
    wait(cx, 250);
    assert!(
        tooltip_surface(cx).is_some(),
        "its message shows in a tooltip"
    );
}

#[gpui::test]
fn a_composer_drawer_folds_and_keeps_its_items_out_of_reach(cx: &mut TestAppContext) {
    use gpui_asterism::ChatComposerDrawer;
    let (item, after) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    let changes = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let (item, after, changes) = (item.clone(), after.clone(), changes.clone());
        move || {
            let (item, after, changes) = (item.clone(), after.clone(), changes.clone());
            div()
                .flex()
                .flex_col()
                .child(
                    ChatComposerDrawer::new("drawer")
                        .count(1)
                        .label("Files")
                        .on_collapsed_change(move |collapsed, _, _| {
                            changes.borrow_mut().push(*collapsed);
                        })
                        .child(
                            Button::new("item", "Item")
                                .on_click(move |_, _, _| item.set(item.get() + 1)),
                        ),
                )
                .child(
                    Button::new("after", "After")
                        .on_click(move |_, _, _| after.set(after.get() + 1)),
                )
                .into_any_element()
        }
    });
    let settle = |cx: &mut VisualTestContext| {
        for _ in 0..3 {
            wait(cx, 1_000);
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }
    };
    let shows = |cx: &mut VisualTestContext, label: &str| {
        accessibility_nodes(cx)
            .iter()
            .any(|(name, _)| name == label)
    };
    assert!(shows(cx, "Collapse Files") && shows(cx, "Item"));
    let open_at = center_of_label(cx, "After").1;

    press(cx, "tab");
    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(item.get(), 1, "Tab reaches the items");

    press(cx, "shift-tab");
    press(cx, "space");
    settle(cx);
    assert_eq!(*changes.borrow(), [true]);
    assert!(shows(cx, "Expand Files") && !shows(cx, "Item"));
    let folded_at = center_of_label(cx, "After").1;
    assert!(folded_at < open_at, "{folded_at} < {open_at}");
    press(cx, "tab");
    press(cx, "enter");
    assert_eq!((item.get(), after.get()), (1, 1), "Tab passes over them");

    let handle = center_of_label(cx, "Expand Files");
    click(cx, handle.0, handle.1);
    settle(cx);
    assert_eq!(*changes.borrow(), [true, false]);
    assert!(shows(cx, "Item"));
    assert!((center_of_label(cx, "After").1 - open_at).abs() < 0.01);
}

#[gpui::test]
fn a_controlled_composer_drawer_waits_and_one_without_a_count_stays_open(cx: &mut TestAppContext) {
    use gpui_asterism::ChatComposerDrawer;
    let asked = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let asked = asked.clone();
        move || {
            let asked = asked.clone();
            div()
                .child(
                    ChatComposerDrawer::new("controlled")
                        .count(1)
                        .collapsed(true)
                        .on_collapsed_change(move |next, _, _| asked.borrow_mut().push(*next))
                        .child(Button::new("held", "Held")),
                )
                .child(
                    ChatComposerDrawer::new("plain")
                        .collapsed(true)
                        .child(Button::new("shown", "Shown")),
                )
                .into_any_element()
        }
    });
    let names = |cx: &mut VisualTestContext| -> BTreeSet<String> {
        accessibility_nodes(cx)
            .into_iter()
            .map(|(name, _)| name)
            .collect()
    };
    let handle = center_of_label(cx, "Expand Items");
    click(cx, handle.0, handle.1);
    wait(cx, 1_000);
    assert_eq!(*asked.borrow(), [false]);
    let names = names(cx);
    assert!(
        names.contains("Expand Items") && !names.contains("Held"),
        "{names:?}"
    );
    assert!(names.contains("Shown"), "{names:?}");
}

/// What a mounted composer input reports, and the value it is given: none
/// leaves it to itself.
#[derive(Clone, Default)]
struct ComposerLog {
    value: Rc<RefCell<Option<SharedString>>>,
    changes: Rc<RefCell<Vec<String>>>,
    sent: Rc<RefCell<Vec<String>>>,
    handle: gpui_asterism::ChatComposerInputHandle,
}

impl ComposerLog {
    fn last(&self) -> String {
        self.changes.borrow().last().cloned().unwrap_or_default()
    }
}

/// A composer input under room for its menu, focused.
fn mount_composer<'a>(
    cx: &'a mut TestAppContext,
    log: &ComposerLog,
    configure: impl Fn(gpui_asterism::ChatComposerInput) -> gpui_asterism::ChatComposerInput + 'static,
) -> &'a mut VisualTestContext {
    let shared = log.clone();
    let cx = mount_in_root(cx, move || {
        let (changes, sent) = (shared.changes.clone(), shared.sent.clone());
        let input = gpui_asterism::ChatComposerInput::new("message")
            .handle(&shared.handle)
            .on_change(move |value, _, _| changes.borrow_mut().push(value.to_string()))
            .on_submit(move |value, _, _| sent.borrow_mut().push(value.to_string()))
            .when_some(shared.value.borrow().clone(), |input, value| {
                input.value(value)
            });
        div()
            .pt(px(200.0))
            .child(configure(input))
            .into_any_element()
    });
    activate(cx);
    let handle = log.handle.clone();
    cx.update(|window, cx| handle.focus(window, cx));
    settle(cx);
    cx
}

/// A whole composer, 300px wide at the window's origin. `log.value` controls
/// it, unless it is `None`.
fn mount_whole_composer<'a>(
    cx: &'a mut TestAppContext,
    log: &ComposerLog,
    configure: impl Fn(gpui_asterism::ChatComposer) -> gpui_asterism::ChatComposer + 'static,
) -> &'a mut VisualTestContext {
    let shared = log.clone();
    let cx = mount_in_root(cx, move || {
        let (changes, sent) = (shared.changes.clone(), shared.sent.clone());
        let composer = gpui_asterism::ChatComposer::new("composer")
            .input(gpui_asterism::ChatComposerInput::new("message").handle(&shared.handle))
            .on_change(move |value, _, _| changes.borrow_mut().push(value.to_string()))
            .on_submit(move |value, _, _| sent.borrow_mut().push(value.to_string()))
            .when_some(shared.value.borrow().clone(), |composer, value| {
                composer.value(value)
            });
        div()
            .w(px(300.0))
            .child(configure(composer))
            .into_any_element()
    });
    activate(cx);
    settle(cx);
    cx
}

#[gpui::test]
fn a_composer_keeps_its_message_and_sends_it(cx: &mut TestAppContext) {
    let log = ComposerLog::default();
    let cx = mount_whole_composer(cx, &log, |composer| composer);
    let value = |cx: &mut VisualTestContext| cx.update(|_, cx| log.handle.value(cx));
    // The room between the text and the footer's button.
    cx.simulate_click(point(px(100.0), px(60.0)), Modifiers::none());
    settle(cx);
    write(cx, " one ");
    assert_eq!(value(cx), " one ", "a press beside the input focuses it");
    press_settled(cx, "enter");
    assert_eq!(*log.sent.borrow(), ["one"]);
    assert_eq!(value(cx), "");

    write(cx, "two");
    let (x, y) = center_of_label(cx, "Send");
    let send = point(px(x), px(y));
    cx.simulate_click(send, Modifiers::none());
    settle(cx);
    assert_eq!(*log.sent.borrow(), ["one", "two"]);
    assert_eq!(value(cx), "", "the button empties it too");
    assert_eq!(log.last(), "");
    cx.simulate_click(send, Modifiers::none());
    settle(cx);
    assert_eq!(log.sent.borrow().len(), 2, "nothing to send");
}

#[gpui::test]
fn a_press_beside_the_text_puts_the_caret_after_it(cx: &mut TestAppContext) {
    let log = ComposerLog::default();
    let cx = mount_whole_composer(cx, &log, |composer| composer);
    let beside = point(px(100.0), px(60.0));
    cx.simulate_click(beside, Modifiers::none());
    settle(cx);
    write(cx, "one");
    press_settled(cx, "left");
    press_settled(cx, "left");
    cx.simulate_click(beside, Modifiers::none());
    settle(cx);
    write(cx, " two");
    assert_eq!(cx.update(|_, cx| log.handle.value(cx)), "one two");
}

#[gpui::test]
fn an_input_with_its_own_value_still_sends_through_its_composer(cx: &mut TestAppContext) {
    let sent = Rc::new(RefCell::new(Vec::new()));
    let changes = Rc::new(RefCell::new(Vec::new()));
    let handle = gpui_asterism::ChatComposerInputHandle::default();
    let cx = mount_in_root(cx, {
        let (sent, changes, handle) = (sent.clone(), changes.clone(), handle.clone());
        move || {
            let (sent, changes) = (sent.clone(), changes.clone());
            let value = changes.borrow().last().cloned().unwrap_or_default();
            gpui_asterism::ChatComposer::new("composer")
                .input(
                    gpui_asterism::ChatComposerInput::new("message")
                        .handle(&handle)
                        .value(value)
                        .on_change(move |value, _, _| changes.borrow_mut().push(value.clone())),
                )
                .on_change(|value, _, _| assert!(value.is_empty()))
                .on_submit(move |value, _, _| sent.borrow_mut().push(value.clone()))
                .into_any_element()
        }
    });
    activate(cx);
    cx.update(|window, cx| handle.focus(window, cx));
    settle(cx);
    write(cx, "hello");
    press_settled(cx, "enter");
    assert_eq!(*sent.borrow(), ["hello"]);
    assert_eq!(changes.borrow().last().unwrap(), "");
}

#[gpui::test]
fn a_controlled_composer_leaves_its_message_to_its_caller(cx: &mut TestAppContext) {
    let log = ComposerLog::default();
    *log.value.borrow_mut() = Some("Hello".into());
    let cx = mount_whole_composer(cx, &log, |composer| composer);
    let (x, y) = center_of_label(cx, "Send");
    cx.simulate_click(point(px(x), px(y)), Modifiers::none());
    settle(cx);
    assert_eq!(*log.sent.borrow(), ["Hello"]);
    assert_eq!(*log.changes.borrow(), [""], "it asks to be emptied");
    assert_eq!(cx.update(|_, cx| log.handle.value(cx)), "Hello");
}

#[gpui::test]
fn a_disabled_composer_can_still_be_stopped(cx: &mut TestAppContext) {
    let log = ComposerLog::default();
    let (stops, presses) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    let (stopped, pressed) = (stops.clone(), presses.clone());
    let cx = mount_whole_composer(cx, &log, move |composer| {
        let (stopped, pressed) = (stopped.clone(), pressed.clone());
        composer
            .disabled(true)
            .stop_shown(true)
            .footer_action(
                Button::new("attach", "Attach")
                    .on_click(move |_, _, _| pressed.set(pressed.get() + 1)),
            )
            .on_stop(move |_, _, _| stopped.set(stopped.get() + 1))
    });
    for label in ["Attach", "Stop"] {
        let (x, y) = center_of_label(cx, label);
        cx.simulate_click(point(px(x), px(y)), Modifiers::none());
        settle(cx);
    }
    assert_eq!((presses.get(), stops.get()), (0, 1));
    write(cx, "text");
    assert!(log.changes.borrow().is_empty());
}

/// A conversation 300px high of 50px messages, as many as `count` says, each
/// painted in a color of its own.
fn mount_conversation<'a>(
    cx: &'a mut TestAppContext,
    count: &Rc<Cell<u32>>,
) -> &'a mut VisualTestContext {
    use gpui_asterism::{ChatLayout, ChatMessage, ChatMessageSender};
    let count = count.clone();
    mount(cx, move || {
        ChatLayout::new("chat", div().h(px(40.0)))
            .children((0..count.get()).map(|k| {
                ChatMessage::new(("message", k as usize), ChatMessageSender::Assistant)
                    .child(div().w(px(100.0)).h(px(50.0)).bg(message_color(k)))
            }))
            .into_any_element()
    })
}

/// A conversation whose options a test changes between frames.
struct ChatSetup {
    count: Rc<Cell<u32>>,
    auto_follow: Rc<Cell<bool>>,
    id: Rc<Cell<&'static str>>,
    handle: gpui_asterism::ChatScrollHandle,
}

impl ChatSetup {
    fn new(count: u32) -> Self {
        Self {
            count: Rc::new(Cell::new(count)),
            auto_follow: Rc::new(Cell::new(true)),
            id: Rc::new(Cell::new("chat")),
            handle: gpui_asterism::ChatScrollHandle::new(),
        }
    }
}

fn mount_chat<'a>(cx: &'a mut TestAppContext, setup: &ChatSetup) -> &'a mut VisualTestContext {
    use gpui_asterism::{ChatLayout, ChatMessage, ChatMessageSender};
    let (count, auto_follow, id, handle) = (
        setup.count.clone(),
        setup.auto_follow.clone(),
        setup.id.clone(),
        setup.handle.clone(),
    );
    mount(cx, move || {
        ChatLayout::new(id.get(), div().h(px(40.0)))
            .auto_follow(auto_follow.get())
            .scroll_handle(&handle)
            .children((0..count.get()).map(|k| {
                ChatMessage::new(("message", k as usize), ChatMessageSender::Assistant)
                    .child(div().w(px(100.0)).h(px(50.0)).bg(message_color(k)))
            }))
            .into_any_element()
    })
}

fn message_color(k: u32) -> gpui::Rgba {
    gpui::rgb(0x00FF_0000 + k)
}

/// How far down the window message `k` starts.
fn message_top(cx: &mut VisualTestContext, k: u32) -> f32 {
    cx.update(|window, _| {
        let color = gpui::Background::from(gpui::Hsla::from(message_color(k)));
        let scale = window.scale_factor();
        window
            .rendered_scene()
            .quads
            .iter()
            .find(|quad| quad.background == color)
            .map(|quad| quad.bounds.origin.y.0 / scale)
            .unwrap_or_else(|| panic!("message {k} is out of view"))
    })
}

fn chat_frame(cx: &mut VisualTestContext) {
    wait(cx, 16);
    cx.update(|window, cx| {
        window.simulate_next_frame(cx);
        window.draw(cx).clear(cx);
    });
}

/// Frames enough for the conversation to come to rest.
fn chat_rests(cx: &mut VisualTestContext) {
    for _ in 0..150 {
        chat_frame(cx);
    }
}

fn add_message(cx: &mut VisualTestContext, count: &Cell<u32>) {
    count.set(count.get() + 1);
    cx.update(|window, _| window.refresh());
    chat_frame(cx);
}

fn scroll_chat(cx: &mut VisualTestContext, dy: f32) {
    cx.simulate_event(ScrollEvent {
        position: point(px(50.0), px(50.0)),
        delta: ScrollDelta::Pixels(point(px(0.0), px(dy))),
        ..Default::default()
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

#[gpui::test]
fn a_conversation_opens_at_its_newest_message_and_follows(cx: &mut TestAppContext) {
    let count = Rc::new(Cell::new(10));
    let cx = mount_conversation(cx, &count);
    let rest = message_top(cx, 9);
    chat_rests(cx);
    assert_eq!(message_top(cx, 9), rest, "the first frame shows the end");

    add_message(cx, &count);
    assert!(
        message_top(cx, 9) > rest - 40.0,
        "it glides rather than jumps"
    );
    chat_rests(cx);
    assert_eq!(message_top(cx, 10), rest);

    cx.update(|_, cx| cx.set_reduce_motion(true));
    count.set(12);
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
    assert_eq!(message_top(cx, 11), rest, "at once under reduced motion");
    assert!(!listed(cx, "Scroll to bottom"));
}

/// What `docs/guides.md` says of ids: accessibility panics on two alike.
#[gpui::test]
fn ids_only_differ_among_the_parts_of_one_parent(cx: &mut TestAppContext) {
    use gpui_asterism::{
        Avatar, ChatMessage, ChatMessageBubble, ChatMessageMetadata, ChatMessageSender,
        ChatMessageStatus, Timestamp,
    };
    let chosen = Rc::new(Cell::new(0));
    let choose = chosen.clone();
    let cx = mount_in_root(cx, move || {
        let message = |id: &'static str| {
            ChatMessage::new(id, ChatMessageSender::Assistant)
                .avatar(Avatar::new("avatar").name("Ada"))
                .child(
                    ChatMessageBubble::new()
                        .metadata(
                            ChatMessageMetadata::new("meta")
                                .timestamp(Timestamp::new("time", std::time::UNIX_EPOCH))
                                .status(ChatMessageStatus::Read),
                        )
                        .child("Hello"),
                )
        };
        let choose = choose.clone();
        div()
            .child(message("first"))
            .child(message("second"))
            .child(
                DropdownMenu::new("version")
                    .button(Button::new("version", "v2"))
                    .child(
                        DropdownMenuItem::new("v1")
                            .on_click(move |_, _, _| choose.set(choose.get() + 1)),
                    ),
            )
            .into_any_element()
    });
    activate(cx);
    click_label(cx, "v2");
    for _ in 0..3 {
        settle(cx);
    }
    click_label(cx, "v1");
    assert_eq!(chosen.get(), 1);
}

/// Message `k` of a long conversation, of a height and color of its own.
fn long_message(k: u32) -> gpui_asterism::ChatMessage {
    use gpui_asterism::{ChatMessage, ChatMessageSender};
    ChatMessage::new(k as usize, ChatMessageSender::Assistant).child(
        div()
            .w(px(100.0))
            .h(px(20.0 + (k * 7 % 50) as f32))
            .bg(message_color(k)),
    )
}

#[gpui::test]
fn virtual_messages_look_like_the_others(cx: &mut TestAppContext) {
    use gpui_asterism::{ChatDensity, ChatMessageList};
    let build: [fn(ChatMessageList) -> ChatMessageList; 3] = [
        |list| list,
        |list| list.density(ChatDensity::Compact).align_top(true),
        |list| list.gap(SpacingStep::S6).child("Earlier"),
    ];
    let handle = ScrollHandle::new();
    let (style, is_virtual) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(false)));
    let cx = mount(cx, {
        let (handle, style, is_virtual) = (handle.clone(), style.clone(), is_virtual.clone());
        move || {
            let list = build[style.get()](ChatMessageList::new("messages"));
            let message = |k| long_message(k).child(div().size(px(8.0)).bg(gpui::green()));
            let list = if is_virtual.get() {
                list.virtual_messages(0..60_usize, move |k, _, _| message(k as u32))
            } else {
                list.children((0..60).map(message))
            };
            scrolled(&handle, list)
        }
    });
    for i in 0..build.len() {
        style.set(i);
        assert_virtual_rows_match(&format!("style {i}"), cx, &handle, &is_virtual);
    }
}

#[gpui::test]
fn a_virtual_conversation_follows_its_newest_message(cx: &mut TestAppContext) {
    use gpui_asterism::{ChatLayout, ChatMessageList};
    let (count, is_virtual) = (Rc::new(Cell::new(40_u32)), Rc::new(Cell::new(false)));
    let cx = mount(cx, {
        let (count, is_virtual) = (count.clone(), is_virtual.clone());
        move || {
            let list = ChatMessageList::new("messages");
            let count = count.get();
            ChatLayout::new("chat", div().h(px(40.0)))
                .child(if is_virtual.get() {
                    list.virtual_messages(0..count as usize, |k, _, _| long_message(k as u32))
                } else {
                    list.children((0..count).map(long_message))
                })
                .into_any_element()
        }
    });
    chat_rests(cx);
    let rest = message_top(cx, 39);
    is_virtual.set(true);
    chat_rests(cx);
    assert_eq!(message_top(cx, 39), rest);

    // One of the same height, seven sevens later.
    count.set(89);
    chat_frame(cx);
    chat_rests(cx);
    let height = |k: u32| 20.0 + (k * 7 % 50) as f32;
    assert_eq!(message_top(cx, 88) + height(88), rest + height(39));

    // Read further up, new messages are told of and move nothing.
    scroll_chat(cx, 400.0);
    chat_rests(cx);
    let seen = |cx: &mut VisualTestContext| {
        let painted = shown(cx);
        let is_shown = |k: &u32| {
            let color = gpui::Background::from(gpui::Hsla::from(message_color(*k)));
            let color = format!("{color:?}");
            painted.iter().any(|paint| paint.contains(&color))
        };
        let messages: Vec<_> = (0..90).filter(is_shown).collect();
        let tops: Vec<_> = messages.iter().map(|k| message_top(cx, *k)).collect();
        (messages, tops)
    };
    let before = seen(cx);
    assert!(before.0.len() > 2 && !before.0.contains(&88), "{before:?}");
    count.set(90);
    chat_rests(cx);
    assert!(listed(cx, "New messages"));
    assert_eq!(seen(cx), before);
}

#[gpui::test]
fn a_virtual_conversation_builds_the_messages_needed(cx: &mut TestAppContext) {
    use gpui_asterism::{ChatMessage, ChatMessageList, ChatMessageSender};
    let handle = ScrollHandle::new();
    let built = Rc::new(RefCell::new(BTreeSet::new()));
    let oldest = Rc::new(Cell::new(100_usize));
    let picks = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let (handle, built) = (handle.clone(), built.clone());
        let (oldest, picks) = (oldest.clone(), picks.clone());
        move || {
            let (built, picks, oldest) = (built.clone(), picks.clone(), oldest.get());
            let list = ChatMessageList::new("messages").virtual_messages(
                oldest..200,
                move |index, _, _| {
                    let (k, picks) = (oldest + index, picks.clone());
                    built.borrow_mut().insert(k);
                    ChatMessage::new(k, ChatMessageSender::Assistant).child(
                        div().h(px(40.0 + (k % 3) as f32 * 20.0)).child(
                            Button::new("pick", format!("Pick {k}"))
                                .on_click(move |_, _, _| picks.borrow_mut().push(k)),
                        ),
                    )
                },
            );
            scrolled(&handle, list)
        }
    });
    let frame = |cx: &mut VisualTestContext| {
        built.borrow_mut().clear();
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
        built.borrow().iter().copied().collect::<Vec<_>>()
    };
    frame(cx);
    let first = frame(cx);
    assert_eq!((first[0], first[first.len() - 1]), (100, 199));
    assert!(first.len() < 10, "{first:?}");

    // The focused message stays, and works, however far it is scrolled.
    click_label(cx, "Pick 101");
    handle.set_offset(point(px(0.0), px(-3000.0)));
    frame(cx);
    let far = frame(cx);
    assert!(far[0] == 101 && far[1] > 120 && far.len() < 12, "{far:?}");
    press(cx, "enter");
    assert_eq!(*picks.borrow(), [101, 101]);

    // Older ones are measured once, and the others keep their heights.
    let height = handle.max_offset().y;
    oldest.set(90);
    let added = frame(cx);
    assert!((90..100).all(|k| added.contains(&k)), "{added:?}");
    let again = frame(cx);
    assert!(again.len() < 12, "{again:?}");
    let (gap, each) = (16.0, [40.0, 60.0, 80.0]);
    let more: f32 = (90..100).map(|k| each[k % 3] + gap).sum();
    assert_eq!(handle.max_offset().y - height, px(more));

    // A screen reader gets all of them.
    let pickable = nodes_with_role(cx, "Button");
    assert_eq!(pickable.len(), 110);
}

#[gpui::test]
fn messages_fade_out_under_the_composer_only_while_they_pass_behind_it(cx: &mut TestAppContext) {
    let count = Rc::new(Cell::new(10));
    let cx = mount_conversation(cx, &count);
    settle(cx);
    // Whether the page's color covers the 64px at the bottom, under the 36px
    // it fades in over.
    let veiled = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            let page = gpui::Background::from(cx.tokens().color.background_body.hsla());
            let scale = window.scale_factor();
            window
                .rendered_scene()
                .quads
                .iter()
                .filter(|quad| quad.background == page)
                .map(|quad| quad.bounds.size.height.0 / scale)
                .any(|height| height == 64.0)
        })
    };
    assert!(!veiled(cx), "nothing is behind it at the bottom");
    cx.simulate_event(gpui::ScrollEvent {
        position: point(px(100.0), px(100.0)),
        delta: gpui::ScrollDelta::Pixels(point(px(0.0), px(120.0))),
        ..Default::default()
    });
    settle(cx);
    assert!(veiled(cx), "100px, the first 36 of them fading in");
}

#[gpui::test]
fn scrolling_up_leaves_a_conversation_where_it_is_until_its_button_is_pressed(
    cx: &mut TestAppContext,
) {
    let count = Rc::new(Cell::new(10));
    let cx = mount_conversation(cx, &count);
    chat_rests(cx);
    let rest = message_top(cx, 9);
    assert!(
        !listed(cx, "Scroll to bottom"),
        "hidden, it is out of reach"
    );

    scroll_chat(cx, 150.0);
    chat_rests(cx);
    assert!(listed(cx, "Scroll to bottom"));
    let held = message_top(cx, 5);
    add_message(cx, &count);
    chat_rests(cx);
    assert_eq!(message_top(cx, 5), held, "the reader keeps their place");
    assert!(listed(cx, "New messages") && !listed(cx, "Scroll to bottom"));

    let (x, y) = center_of_label(cx, "New messages");
    click(cx, x, y);
    chat_rests(cx);
    assert_eq!(message_top(cx, 10), rest);
    assert!(!listed(cx, "New messages") && !listed(cx, "Scroll to bottom"));
    add_message(cx, &count);
    chat_rests(cx);
    assert_eq!(message_top(cx, 11), rest, "it follows again");
}

#[gpui::test]
fn a_scroll_handle_takes_a_conversation_to_its_bottom_and_follows(cx: &mut TestAppContext) {
    let setup = ChatSetup::new(10);
    let count = setup.count.clone();
    let handle = setup.handle.clone();
    let cx = mount_chat(cx, &setup);
    chat_rests(cx);
    let rest = message_top(cx, 9);

    // A handle no layout has drawn with does nothing.
    cx.update(|window, cx| {
        gpui_asterism::ChatScrollHandle::new().scroll_to_bottom(window, cx);
    });

    scroll_chat(cx, 400.0);
    chat_rests(cx);
    assert!(listed(cx, "Scroll to bottom"));
    add_message(cx, &count);
    chat_rests(cx);
    assert!(listed(cx, "New messages"));

    cx.update(|window, cx| handle.scroll_to_bottom(window, cx));
    chat_rests(cx);
    assert_eq!(message_top(cx, 10), rest, "the handle goes to the end");
    assert!(!listed(cx, "New messages") && !listed(cx, "Scroll to bottom"));
    add_message(cx, &count);
    chat_rests(cx);
    assert_eq!(message_top(cx, 11), rest, "and it follows from there");
}

#[gpui::test]
fn auto_follow_off_opens_at_the_bottom_then_only_moves_when_taken(cx: &mut TestAppContext) {
    let setup = ChatSetup::new(10);
    setup.auto_follow.set(false);
    let count = setup.count.clone();
    let cx = mount_chat(cx, &setup);
    let rest = message_top(cx, 9);
    chat_rests(cx);
    assert_eq!(message_top(cx, 9), rest, "it still opens at the end");

    add_message(cx, &count);
    chat_rests(cx);
    assert_eq!(message_top(cx, 9), rest, "an added message moves nothing");
    assert!(listed(cx, "New messages"));

    let (x, y) = center_of_label(cx, "New messages");
    click(cx, x, y);
    chat_rests(cx);
    assert_eq!(message_top(cx, 10), rest, "the button goes to the end");
    assert!(!listed(cx, "New messages") && !listed(cx, "Scroll to bottom"));

    add_message(cx, &count);
    chat_rests(cx);
    assert_eq!(
        message_top(cx, 10),
        rest,
        "it does not follow after landing"
    );
    assert!(listed(cx, "New messages"));
}

#[gpui::test]
fn auto_follow_off_opens_at_the_bottom_and_holds_still_under_reduced_motion(
    cx: &mut TestAppContext,
) {
    let setup = ChatSetup::new(10);
    setup.auto_follow.set(false);
    let count = setup.count.clone();
    cx.update(|cx| cx.set_reduce_motion(true));
    let cx = mount_chat(cx, &setup);
    let rest = message_top(cx, 9);
    chat_rests(cx);
    assert_eq!(message_top(cx, 9), rest, "it still opens at the end");

    add_message(cx, &count);
    chat_rests(cx);
    assert_eq!(message_top(cx, 9), rest, "an added message moves nothing");
    assert!(listed(cx, "New messages"));

    let (x, y) = center_of_label(cx, "New messages");
    click(cx, x, y);
    chat_rests(cx);
    assert_eq!(message_top(cx, 10), rest, "the button jumps to the end");
    assert!(!listed(cx, "New messages") && !listed(cx, "Scroll to bottom"));

    add_message(cx, &count);
    chat_rests(cx);
    assert_eq!(
        message_top(cx, 10),
        rest,
        "it does not follow after landing"
    );
    assert!(listed(cx, "New messages"));
}

#[gpui::test]
fn auto_follow_off_still_shows_a_message_sent_from_the_bottom(cx: &mut TestAppContext) {
    let setup = ChatSetup::new(10);
    setup.auto_follow.set(false);
    let cx = mount_chat(cx, &setup);
    chat_rests(cx);
    let rest = message_top(cx, 9);
    for (last, reduce_motion) in [(10, false), (11, true)] {
        cx.update(|_, cx| cx.set_reduce_motion(reduce_motion));
        // The message and the call come together, before the next layout.
        setup.count.set(last + 1);
        cx.update(|window, cx| {
            setup.handle.scroll_to_bottom(window, cx);
            window.refresh();
        });
        for _ in 0..150 {
            chat_frame(cx);
            assert!(!listed(cx, "New messages") && !listed(cx, "Scroll to bottom"));
        }
        assert_eq!(
            message_top(cx, last),
            rest,
            "reduced motion: {reduce_motion}"
        );
    }
}

#[gpui::test]
fn auto_follow_off_hides_the_button_on_the_way_to_the_bottom(cx: &mut TestAppContext) {
    let setup = ChatSetup::new(30);
    setup.auto_follow.set(false);
    let cx = mount_chat(cx, &setup);
    chat_rests(cx);
    let rest = message_top(cx, 29);
    scroll_chat(cx, 900.0);
    chat_rests(cx);
    assert!(listed(cx, "Scroll to bottom"));
    cx.update(|window, cx| setup.handle.scroll_to_bottom(window, cx));
    // Time for the button to fade out, still far enough up for it to show.
    for _ in 0..15 {
        chat_frame(cx);
    }
    let seen = messages_in_view(cx);
    assert!(seen.iter().all(|(message, _)| *message < 28), "{seen:?}");
    assert!(!listed(cx, "Scroll to bottom"));
    chat_rests(cx);
    assert_eq!(message_top(cx, 29), rest);
}

#[gpui::test]
fn auto_follow_off_keeps_the_place_at_the_bottom_as_older_messages_load(cx: &mut TestAppContext) {
    use gpui_asterism::{ChatLayout, ChatMessageList};
    let first = Rc::new(Cell::new(20));
    let shown = first.clone();
    let cx = mount(cx, move || {
        ChatLayout::new("chat", div().h(px(40.0)))
            .auto_follow(false)
            .child(ChatMessageList::new("messages").children((shown.get()..40).map(long_message)))
            .into_any_element()
    });
    chat_rests(cx);
    let before = messages_in_view(cx);
    assert!(before.len() > 2, "{before:?}");
    first.set(10);
    chat_rests(cx);
    assert_eq!(messages_in_view(cx), before);
}

#[gpui::test]
fn auto_follow_off_does_not_follow_after_scrolling_back_to_the_bottom(cx: &mut TestAppContext) {
    let setup = ChatSetup::new(10);
    setup.auto_follow.set(false);
    let count = setup.count.clone();
    let cx = mount_chat(cx, &setup);
    chat_rests(cx);
    let rest = message_top(cx, 9);

    scroll_chat(cx, 150.0);
    chat_rests(cx);
    assert!(listed(cx, "Scroll to bottom"));
    scroll_chat(cx, -150.0);
    chat_rests(cx);
    assert_eq!(message_top(cx, 9), rest, "the reader is back at the end");
    add_message(cx, &count);
    chat_rests(cx);
    assert_eq!(message_top(cx, 9), rest, "it still does not follow");
    assert!(listed(cx, "New messages"));
}

#[gpui::test]
fn toggling_auto_follow_follows_at_the_bottom_and_keeps_a_reader_above(cx: &mut TestAppContext) {
    let setup = ChatSetup::new(10);
    setup.auto_follow.set(false);
    let (count, auto_follow) = (setup.count.clone(), setup.auto_follow.clone());
    let cx = mount_chat(cx, &setup);
    chat_rests(cx);
    let rest = message_top(cx, 9);

    auto_follow.set(true);
    cx.update(|window, _| window.refresh());
    chat_frame(cx);
    add_message(cx, &count);
    chat_rests(cx);
    assert_eq!(message_top(cx, 10), rest, "at the bottom it follows again");

    auto_follow.set(false);
    cx.update(|window, _| window.refresh());
    chat_frame(cx);
    scroll_chat(cx, 150.0);
    chat_rests(cx);
    assert!(listed(cx, "Scroll to bottom"));
    let held = message_top(cx, 5);
    auto_follow.set(true);
    cx.update(|window, _| window.refresh());
    chat_frame(cx);
    add_message(cx, &count);
    chat_rests(cx);
    assert_eq!(message_top(cx, 5), held, "scrolled up, it is not yanked");
    assert!(listed(cx, "New messages"));
}

#[gpui::test]
fn another_id_opens_the_conversation_at_its_bottom(cx: &mut TestAppContext) {
    let setup = ChatSetup::new(10);
    let count = setup.count.clone();
    let cx = mount_chat(cx, &setup);
    chat_rests(cx);
    let rest = message_top(cx, 9);

    scroll_chat(cx, 150.0);
    chat_rests(cx);
    assert_ne!(message_top(cx, 9), rest);
    assert!(listed(cx, "Scroll to bottom"));

    setup.id.set("other");
    cx.update(|window, _| window.refresh());
    chat_frame(cx);
    assert_eq!(message_top(cx, 9), rest, "the other id opens at its end");
    assert!(!listed(cx, "Scroll to bottom") && !listed(cx, "New messages"));
    add_message(cx, &count);
    chat_rests(cx);
    assert_eq!(message_top(cx, 10), rest, "and follows there");
}

/// A conversation 300px high of the messages from `first` to 40.
fn mount_history<'a>(
    cx: &'a mut TestAppContext,
    first: &Rc<Cell<u32>>,
    is_virtual: bool,
) -> &'a mut VisualTestContext {
    use gpui_asterism::{ChatLayout, ChatMessageList};
    let first = first.clone();
    let cx = mount(cx, move || {
        let first = first.get();
        let list = ChatMessageList::new("messages");
        let list = if is_virtual {
            list.virtual_messages(first as usize..40, move |k, _, _| {
                long_message(first + k as u32)
            })
        } else {
            list.children((first..40).map(long_message))
        };
        ChatLayout::new("chat", div().h(px(40.0)))
            .child(list)
            .into_any_element()
    });
    chat_rests(cx);
    cx
}

/// The messages in view and where each starts.
fn messages_in_view(cx: &mut VisualTestContext) -> Vec<(u32, f32)> {
    let colors: Vec<_> = (0..90).map(|k| (k, message_color(k))).collect();
    cx.update(|window, _| {
        let scale = window.scale_factor();
        let quads = &window.rendered_scene().quads;
        let top = |color: gpui::Rgba| {
            let color = gpui::Background::from(gpui::Hsla::from(color));
            let quad = quads.iter().find(|quad| quad.background == color)?;
            Some(quad.bounds.origin.y.0 / scale)
        };
        colors
            .into_iter()
            .filter_map(|(k, color)| Some((k, top(color)?)))
            .collect()
    })
}

#[gpui::test]
fn older_messages_leave_the_ones_being_read_in_place(cx: &mut TestAppContext) {
    for is_virtual in [false, true] {
        let first = Rc::new(Cell::new(20));
        let cx = mount_history(cx, &first, is_virtual);
        scroll_chat(cx, 200.0);
        chat_rests(cx);
        let before = messages_in_view(cx);
        assert!(before.len() > 2, "{before:?}");

        // In the very frame that adds them, and after.
        first.set(10);
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
        assert_eq!(messages_in_view(cx), before, "virtual: {is_virtual}");
        chat_rests(cx);
        assert_eq!(messages_in_view(cx), before);
        first.set(15);
        chat_rests(cx);
        assert_eq!(messages_in_view(cx), before, "and as some go");
    }
}

#[gpui::test]
fn older_messages_leave_a_wheel_step_on_its_way(cx: &mut TestAppContext) {
    let step = |cx: &mut VisualTestContext| {
        cx.simulate_event(ScrollEvent {
            position: point(px(50.0), px(50.0)),
            delta: ScrollDelta::Lines(point(0.0, 6.0)),
            ..Default::default()
        });
        chat_frame(cx);
        chat_frame(cx);
    };
    let first = Rc::new(Cell::new(10));
    let cx = mount_history(cx, &first, false);
    step(cx);
    chat_rests(cx);
    let landed = messages_in_view(cx);

    let first = Rc::new(Cell::new(20));
    let cx = mount_history(cx, &first, false);
    step(cx);
    assert_ne!(messages_in_view(cx), landed, "it is still gliding");
    first.set(10);
    chat_rests(cx);
    assert_eq!(messages_in_view(cx), landed);
}

#[gpui::test]
fn space_in_a_message_is_for_the_control_in_it(cx: &mut TestAppContext) {
    use gpui_asterism::{ChatLayout, ChatMessage, ChatMessageList, ChatMessageSender};
    let (text, presses) = (
        Rc::new(RefCell::new(SharedString::default())),
        Rc::new(Cell::new(0)),
    );
    let cx = mount_in_root(cx, {
        let (text, presses) = (text.clone(), presses.clone());
        move || {
            let (typed, presses) = (text.clone(), presses.clone());
            let last = ChatMessage::new("last", ChatMessageSender::Assistant)
                .child(Button::new("copy", "Copy").on_click(move |_, _, _| {
                    presses.set(presses.get() + 1);
                }))
                .child(
                    TextInput::new("edit", "Edit")
                        .value(text.borrow().clone())
                        .on_change(move |value, _, _| *typed.borrow_mut() = value.clone()),
                );
            div()
                .h(px(300.0))
                .child(
                    ChatLayout::new("chat", div().h(px(40.0))).child(
                        ChatMessageList::new("messages")
                            .children((0..20).map(long_message))
                            .child(last),
                    ),
                )
                .into_any_element()
        }
    });
    activate(cx);
    chat_rests(cx);
    let rest = messages_in_view(cx);
    let (x, y) = center_of_label(cx, "Edit");
    click(cx, x, y);
    cx.simulate_keystrokes("a space b");
    assert_eq!(text.borrow().as_ref(), "a b");
    press(cx, "shift-tab");
    press(cx, "space");
    chat_rests(cx);
    assert_eq!(presses.get(), 1);
    assert_eq!(messages_in_view(cx), rest);
    // From the list itself it scrolls.
    press(cx, "shift-tab");
    press(cx, "shift-space");
    chat_rests(cx);
    assert_ne!(messages_in_view(cx), rest);
}

#[gpui::test]
fn space_in_a_scrolling_sheet_or_area_is_typed(cx: &mut TestAppContext) {
    let text = Rc::new(RefCell::new(SharedString::default()));
    let in_sheet = Rc::new(Cell::new(false));
    let cx = mount_in_root(cx, {
        let (text, in_sheet) = (text.clone(), in_sheet.clone());
        move || {
            let typed = text.clone();
            let input = TextInput::new("note", "Note")
                .value(text.borrow().clone())
                .on_change(move |value, _, _| *typed.borrow_mut() = value.clone());
            let tall = div().flex_none().h(px(3000.0));
            if in_sheet.get() {
                gpui_asterism::BottomSheet::new("sheet", "Sheet")
                    .open(true)
                    .child(input)
                    .child(tall)
                    .into_any_element()
            } else {
                div()
                    .h(px(200.0))
                    .child(ScrollableArea::new("area", "Area").child(input).child(tall))
                    .into_any_element()
            }
        }
    });
    activate(cx);
    for sheet in [false, true] {
        in_sheet.set(sheet);
        *text.borrow_mut() = SharedString::default();
        cx.update(|window, _| window.refresh());
        settle_layers(cx);
        let (x, y) = center_of_label(cx, "Note");
        click(cx, x, y);
        cx.simulate_keystrokes("a space b");
        assert_eq!(text.borrow().as_ref(), "a b", "in a sheet: {sheet}");
    }
}

#[gpui::test]
fn scrolling_back_to_the_end_follows_a_conversation_again(cx: &mut TestAppContext) {
    let count = Rc::new(Cell::new(10));
    let cx = mount_conversation(cx, &count);
    chat_rests(cx);
    let rest = message_top(cx, 9);

    scroll_chat(cx, 60.0);
    chat_rests(cx);
    assert_eq!(message_top(cx, 9), rest + 60.0);
    assert!(!listed(cx, "Scroll to bottom"), "the end is still close");
    scroll_chat(cx, -60.0);
    chat_rests(cx);
    add_message(cx, &count);
    chat_rests(cx);
    assert_eq!(message_top(cx, 10), rest);
}

fn paste_text(cx: &mut VisualTestContext, text: &str) {
    let item = ClipboardItem::new_string(text.to_owned());
    cx.update(|_, cx| cx.write_to_clipboard(item));
    press_settled(
        cx,
        if cfg!(target_os = "macos") {
            "cmd-v"
        } else {
            "ctrl-v"
        },
    );
}

#[gpui::test]
fn a_composer_input_sends_on_enter_and_recalls_what_it_sent(cx: &mut TestAppContext) {
    let log = ComposerLog::default();
    let cx = mount_composer(cx, &log, |input| input);
    press_settled(cx, "enter");
    write(cx, "  ");
    press_settled(cx, "enter");
    assert!(log.sent.borrow().is_empty(), "nothing but space to send");

    write(cx, "one");
    press_settled(cx, "shift-enter");
    write(cx, "two ");
    assert_eq!(log.last(), "  one\ntwo ");
    press_settled(cx, "enter");
    assert_eq!(*log.sent.borrow(), ["one\ntwo"]);
    assert_eq!(log.last(), "", "it empties");

    write(cx, "three");
    press_settled(cx, "enter");
    write(cx, "draft");
    press_settled(cx, "up");
    assert_eq!(log.last(), "draft", "the caret is not at the start");
    press_settled(cx, "home");
    press_settled(cx, "up");
    assert_eq!(log.last(), "three");
    press_settled(cx, "up");
    assert_eq!(log.last(), "one\ntwo", "selected whole, so it goes on");
    press_settled(cx, "up");
    assert_eq!(log.last(), "one\ntwo", "the first stays");
    press_settled(cx, "down");
    press_settled(cx, "down");
    assert_eq!(log.last(), "draft", "and back to the draft");
    write(cx, "x");
    assert_eq!(log.last(), "x", "a recalled text is selected");
}

#[gpui::test]
fn a_composer_input_shows_the_value_it_is_given(cx: &mut TestAppContext) {
    let log = ComposerLog::default();
    *log.value.borrow_mut() = Some("Hi @ada there".into());
    let cx = mount_composer(cx, &log, |input| input.trigger(people()));
    assert!(log.changes.borrow().is_empty(), "showing it is no edit");
    let value = |cx: &mut VisualTestContext| cx.update(|_, cx| log.handle.value(cx));
    assert_eq!(value(cx), "Hi @ada there");
    write(cx, "!");
    assert_eq!(*log.changes.borrow(), ["Hi @ada there!"]);
    assert_eq!(value(cx), "Hi @ada there", "the edit was refused");

    *log.value.borrow_mut() = Some("@ada".into());
    settle(cx);
    assert_eq!(value(cx), "@ada");
    press_settled(cx, "backspace");
    assert_eq!(log.last(), "", "a chip goes in one piece");

    *log.value.borrow_mut() = Some("  ".into());
    settle(cx);
    write(cx, "a");
    assert_eq!(log.last(), "  a");
}

#[gpui::test]
fn a_composer_menu_filters_and_inserts_a_chip(cx: &mut TestAppContext) {
    let log = ComposerLog::default();
    let cx = mount_composer(cx, &log, |input| input.trigger(people()));
    write(cx, "me@");
    assert!(!listed(cx, "People"), "a trigger starts a word");
    write(cx, " @");
    assert!(listed(cx, "People") && listed(cx, "Grace Hopper"));
    write(cx, "a");
    press_settled(cx, "down");
    write(cx, "l");
    assert!(listed(cx, "Alan Turing") && !listed(cx, "Grace Hopper"));
    press_settled(cx, "enter");
    assert!(!listed(cx, "People"));
    assert!(log.sent.borrow().is_empty(), "Enter chose and did not send");
    assert_eq!(log.last(), "me@ @alan\u{a0}");
    press_settled(cx, "backspace");
    assert_eq!(log.last(), "me@ ", "the chip and its space go together");

    write(cx, "@");
    press_settled(cx, "up");
    press_settled(cx, "tab");
    assert_eq!(log.last(), "me@ @grace\u{a0}", "the highlight goes around");
}

#[gpui::test]
fn a_composer_menu_closes_on_escape_and_chooses_by_pointer(cx: &mut TestAppContext) {
    let log = ComposerLog::default();
    let cx = mount_composer(cx, &log, |input| input.trigger(people()));
    write(cx, "@");
    press_settled(cx, "escape");
    assert!(!listed(cx, "People"));
    write(cx, "a");
    assert!(!listed(cx, "People"), "closed while the word goes on");
    write(cx, " @");
    assert!(listed(cx, "People"));
    write(cx, "zzz");
    assert!(listed(cx, "People"), "it says that nothing matches");
    press_settled(cx, "backspace");
    press_settled(cx, "backspace");
    press_settled(cx, "backspace");
    assert_eq!(log.last(), "@a @");
    assert!(listed(cx, "Grace Hopper"));

    let grace = center_of_label(cx, "Grace Hopper");
    click(cx, grace.0, grace.1);
    settle(cx);
    assert_eq!(log.last(), "@a @grace\u{a0}");
    write(cx, "hi");
    assert_eq!(log.last(), "@a @grace\u{a0}hi", "the text kept the focus");

    write(cx, " @");
    assert!(listed(cx, "People"));
    click(cx, 280.0, 290.0);
    settle(cx);
    assert!(!listed(cx, "People"), "a press outside closes it");
}

#[gpui::test]
fn a_composer_menu_waits_for_a_window_that_is_left(cx: &mut TestAppContext) {
    let log = ComposerLog::default();
    let cx = mount_composer(cx, &log, |input| input.trigger(people()));
    write(cx, "@");
    cx.deactivate_window();
    settle(cx);
    activate(cx);
    settle(cx);
    assert!(listed(cx, "People"));

    // Closed by Escape, it stays closed for that word after focus returns.
    write(cx, "a");
    press_settled(cx, "escape");
    cx.update(|window, cx| window.blur(cx));
    settle(cx);
    let handle = log.handle.clone();
    cx.update(|window, cx| handle.focus(window, cx));
    settle(cx);
    write(cx, "d");
    assert_eq!(log.last(), "@ad");
    assert!(!listed(cx, "People"));
    // Without Escape, leaving the input closes it.
    write(cx, " @");
    assert!(listed(cx, "People"));
    cx.update(|window, cx| window.blur(cx));
    settle(cx);
    assert!(!listed(cx, "People"));
}

#[gpui::test]
fn a_chip_put_before_text_goes_with_its_space(cx: &mut TestAppContext) {
    let log = ComposerLog::default();
    let cx = mount_composer(cx, &log, |input| input);
    write(cx, "hello world");
    for _ in 0.."world".len() {
        press_settled(cx, "left");
    }
    let handle = log.handle.clone();
    let insert = |cx: &mut VisualTestContext| {
        let token = gpui_asterism::ChatComposerToken::new("@ada", "Ada");
        let id = cx.update(|window, cx| handle.insert_token(token, window, cx));
        settle(cx);
        assert_eq!(log.last(), "hello @ada\u{a0}world");
        id.expect("a chip")
    };
    insert(cx);
    press_settled(cx, "backspace");
    assert_eq!(log.last(), "hello world");
    let id = insert(cx);
    cx.update(|window, cx| handle.expand_token(&id, window, cx));
    settle(cx);
    assert_eq!(log.last(), "hello @adaworld");
}

#[gpui::test]
fn a_composer_search_waits_and_drops_older_answers(cx: &mut TestAppContext) {
    use gpui_asterism::ChatComposerTrigger;
    let log = ComposerLog::default();
    let cx = mount_composer(cx, &log, |input| {
        input.trigger(ChatComposerTrigger::new('/', slow_search(600), |item| {
            format!("/{} ", item.id())
        }))
    });
    write(cx, "/");
    assert!(listed(cx, "Searching\u{2026}"));
    press_settled(cx, "enter");
    assert_eq!(*log.sent.borrow(), ["/"], "nothing to choose yet");

    write(cx, "/b");
    wait(cx, 150);
    write(cx, "e");
    wait(cx, 150);
    wait(cx, 300);
    settle(cx);
    assert!(listed(cx, "Found be") && !listed(cx, "Searching\u{2026}"));
    wait(cx, 1000);
    settle(cx);
    assert!(!listed(cx, "Found b"), "the older answer is dropped");
    press_settled(cx, "enter");
    assert_eq!(log.last(), "/be ");
}

#[gpui::test]
fn a_composer_input_turns_a_long_paste_into_a_chip(cx: &mut TestAppContext) {
    let log = ComposerLog::default();
    let ids = Rc::new(RefCell::new(None));
    let cx = mount_composer(cx, &log, |input| {
        input.on_paste(|text, _, _| text.as_ref() == "mine")
    });
    paste_text(cx, "mine");
    assert_eq!(log.last(), "", "the caller dealt with it");
    paste_text(cx, "a\r\nb");
    assert_eq!(log.last(), "a\nb");

    let long = "line\n".repeat(41);
    paste_text(cx, &long);
    assert_eq!(log.last(), format!("a\nb{long}\u{a0}"));
    press_settled(cx, "backspace");
    assert_eq!(log.last(), "a\nb", "it is one chip");

    let token = gpui_asterism::ChatComposerToken::new(long.clone(), "Notes");
    let handle = log.handle.clone();
    cx.update(|window, cx| *ids.borrow_mut() = handle.insert_token(token, window, cx));
    settle(cx);
    let id = ids.borrow().clone().expect("a chip");
    cx.update(|window, cx| handle.expand_token(&id, window, cx));
    settle(cx);
    assert_eq!(
        log.last(),
        format!("a\nb{long}"),
        "as text, without its space"
    );
    press_settled(cx, "backspace");
    assert_eq!(log.last(), format!("a\nb{}", long.trim_end()));
}

#[gpui::test]
fn typing_goes_on_after_a_pasted_text_is_expanded_from_its_preview(cx: &mut TestAppContext) {
    let log = ComposerLog::default();
    let cx = mount_composer(cx, &log, |input| input);
    let long = "line ".repeat(60);
    paste_text(cx, &long);
    settle(cx);
    // The chip starts the input, 200px down.
    hover(cx, 24.0, 210.0);
    settle_layers(cx);
    let (x, y) = center_of_label(cx, "Expand");
    click(cx, x, y);
    settle_layers(cx);
    write(cx, "!");
    assert_eq!(log.last(), format!("{long}!"));
}

#[gpui::test]
fn a_disabled_composer_input_takes_no_edits(cx: &mut TestAppContext) {
    let log = ComposerLog::default();
    let cx = mount_composer(cx, &log, |input| input.disabled(true).trigger(people()));
    write(cx, "@a");
    press_settled(cx, "enter");
    paste_text(cx, "text");
    let handle = log.handle.clone();
    cx.update(|window, cx| handle.insert_text("text", window, cx));
    settle(cx);
    assert!(log.changes.borrow().is_empty() && log.sent.borrow().is_empty());
    assert!(!listed(cx, "People"));
}

#[gpui::test]
fn a_composer_input_reports_keys_and_files(cx: &mut TestAppContext) {
    use gpui_asterism::ChatComposerFile;
    let log = ComposerLog::default();
    let files = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_composer(cx, &log, {
        let files = files.clone();
        move |input| {
            let files = files.clone();
            input
                .on_key_down(|key, _, _| key.key == "enter" && !key.modifiers.control)
                .on_files(move |dropped, _, _| {
                    files
                        .borrow_mut()
                        .extend(dropped.iter().map(|file| match file {
                            ChatComposerFile::Path(path) => path.display().to_string(),
                            ChatComposerFile::Image(_) => "image".to_owned(),
                        }));
                })
        }
    });
    write(cx, "hello");
    press_settled(cx, "enter");
    assert!(log.sent.borrow().is_empty(), "the caller took the key");
    press_settled(cx, "ctrl-enter");
    assert_eq!(*log.sent.borrow(), ["hello"]);

    let at = point(px(40.0), px(212.0));
    let paths = gpui::ExternalPaths(vec![std::path::PathBuf::from("notes.txt")].into());
    cx.simulate_event(gpui::FileDropEvent::Entered {
        position: at,
        paths,
    });
    cx.simulate_event(gpui::FileDropEvent::Submit { position: at });
    settle(cx);
    let image = gpui::Image::from_bytes(gpui::ImageFormat::Png, vec![1]);
    cx.update(|_, cx| cx.write_to_clipboard(ClipboardItem::new_image(&image)));
    press_settled(
        cx,
        if cfg!(target_os = "macos") {
            "cmd-v"
        } else {
            "ctrl-v"
        },
    );
    assert_eq!(*files.borrow(), ["notes.txt", "image"]);
    assert_eq!(log.last(), "", "files leave the text as it is");
}

#[gpui::test]
fn a_send_button_sends_once_enabled_and_stops_an_answer(cx: &mut TestAppContext) {
    use gpui_asterism::ChatSendButton;
    let log = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let log = log.clone();
        move || {
            let button = |id: &'static str| {
                let (sent, stopped) = (log.clone(), log.clone());
                ChatSendButton::new(id)
                    .on_send(move |_, _, _| sent.borrow_mut().push((id, "send")))
                    .on_stop(move |_, _, _| stopped.borrow_mut().push((id, "stop")))
            };
            div()
                .flex()
                .child(button("empty"))
                .child(button("ready").disabled(false))
                .child(button("answering").stop_shown(true))
                .into_any_element()
        }
    });
    let names: Vec<_> = accessibility_nodes(cx)
        .into_iter()
        .map(|(name, _)| name)
        .filter(|name| name == "Send" || name == "Stop")
        .collect();
    assert_eq!(names, ["Send", "Send", "Stop"]);
    // Astryx's medium buttons are 32px wide.
    for x in [16.0, 48.0, 80.0] {
        click(cx, x, 16.0);
    }
    assert_eq!(*log.borrow(), [("ready", "send"), ("answering", "stop")]);
}
