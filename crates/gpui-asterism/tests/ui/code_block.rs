//! `CodeBlock`.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui_asterism::{
    ActiveTheme as _, CodeBlock, IntoElement, Markdown, Modifiers, MouseButton, ParentElement as _,
    ScrollDelta, TestAppContext, VisualTestContext, div, point, prelude::FluentBuilder as _, px,
    test::TestQueryExt as _,
};

use crate::common::*;

/// Lines of code, ending in a line break as a file does.
const CODE: &str = "[\n  1,\n  2,\n  3,\n  4,\n  5,\n  6,\n  7\n]\n";

/// A language of the app's, written where the view draws, reads each code
/// once, and a Markdown's fence picks the last listed that answers to it.
#[gpui::test]
fn an_apps_language_reads_code_once_until_it_changes(cx: &mut TestAppContext) {
    let read = Rc::new(RefCell::new(Vec::new()));
    let code = Rc::new(Cell::new("a=1"));
    let cx = mount_in_root(cx, {
        let (read, code) = (read.clone(), code.clone());
        move || {
            let language = |name: &'static str| {
                let read = read.clone();
                gpui_asterism::CodeLanguage::new(name, move |code| {
                    read.borrow_mut().push(format!("{name}: {code}"));
                    [(0..1, gpui_asterism::CodeTokenKind::Property)]
                })
            };
            div()
                .child(CodeBlock::new("config", code.get()).language(language("ini")))
                .child(
                    Markdown::new("doc", "```rust\nfn\n```\n\n```cfg\nb=2\n```").code_languages([
                        language("first").identifiers(["cfg"]),
                        language("last").identifiers(["cfg"]),
                    ]),
                )
                .into_any_element()
        }
    });
    settle(cx);
    cx.update(|window, _| window.refresh());
    settle(cx);
    assert_eq!(*read.borrow(), ["ini: a=1", "last: b=2"]);
    code.set("a=2");
    cx.update(|window, _| window.refresh());
    settle(cx);
    assert_eq!(read.borrow()[2..], ["ini: a=2"]);
}

#[gpui::test]
fn a_code_block_copies_its_code_and_shows_it_was_copied(cx: &mut TestAppContext) {
    let copies = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, {
        let copies = copies.clone();
        move || {
            let copies = copies.clone();
            CodeBlock::new("config", CODE)
                .language("json")
                .line_numbers(true)
                .on_copy(move |code, _, _| {
                    assert_eq!(code, CODE);
                    copies.set(copies.get() + 1);
                })
                .into_any_element()
        }
    });
    let labelled = |cx: &mut VisualTestContext, label: &str| {
        cx.update(|window, _| window.find_all_by_label(label).len())
    };
    assert_eq!(labelled(cx, "Copied"), 0);
    let (x, y) = center_of_label(cx, "Copy code");
    click(cx, x, y);
    let copied = cx.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(copied.as_deref(), Some(CODE), "all of it, as given");
    assert_eq!(copies.get(), 1);
    assert!(labelled(cx, "Copied") > 0, "the button says it copied");
    wait(cx, 1600);
    assert_eq!(labelled(cx, "Copied"), 0, "and turns back");
}

#[gpui::test]
fn selected_code_leaves_out_its_line_numbers(cx: &mut TestAppContext) {
    for wrapped in [false, true] {
        let cx = mount_in_root(cx, move || {
            CodeBlock::new("config", "{\n  \"a\": 1\n}")
                .line_numbers(true)
                .copy_button(false)
                .wrapped(wrapped)
                .width(px(280.0))
                .into_any_element()
        });
        // From the first line's number to past the end of the last line.
        drag(cx, (4.0, 16.0), (250.0, 70.0));
        assert_eq!(selected(cx), "{\n  \"a\": 1\n}", "wrapped: {wrapped}");
    }
}

#[gpui::test]
fn a_diff_is_selected_without_its_markers_and_copied_with_them(cx: &mut TestAppContext) {
    const DIFF: &str = "@@ -1 +1 @@\n-\"a\": 1\n+\"a\": 2\n";
    let cx = mount_in_root(cx, || {
        CodeBlock::new("config", DIFF)
            .language("json")
            .diff(true)
            .collapsible(true)
            .collapsible_threshold(1)
            .width(px(280.0))
            .into_any_element()
    });
    activate(cx);
    cx.run_until_parked();
    // From the first line's marker to the end of the last line, and to below
    // the text.
    for end in [(80.0, 90.0), (250.0, 98.0)] {
        drag(cx, (20.0, 60.0), end);
        assert_eq!(selected(cx), "@@ -1 +1 @@\n\"a\": 1\n\"a\": 2");
    }
    let named = nodes_with_role(cx, "Button");
    assert!(named.iter().any(|aria| aria["label"] == "json diff"));
    let (x, y) = center_of_label(cx, "Copy code");
    click(cx, x, y);
    let copied = cx.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(copied.as_deref(), Some(DIFF));
}

/// Only the lines in view are laid out; what is selected can start and end
/// at others.
#[gpui::test]
fn long_code_is_selected_across_lines_out_of_view(cx: &mut TestAppContext) {
    use gpui::{MouseDownEvent, ScrollEvent};

    let code: String = (1..=500).map(|n| format!("line_{n:03} end\n")).collect();
    let cx = mount_in_root(cx, {
        let code = code.clone();
        move || {
            CodeBlock::new("long", code.clone())
                .copy_button(false)
                .line_numbers(true)
                .max_height(px(100.0))
                .width(px(280.0))
                .into_any_element()
        }
    });
    activate(cx);
    cx.run_until_parked();
    let (from, to) = (point(px(4.0), px(20.0)), point(px(270.0), px(60.0)));
    let wheel = |cx: &mut VisualTestContext, y: f32| {
        cx.simulate_event(ScrollEvent {
            position: to,
            delta: ScrollDelta::Pixels(point(px(0.0), px(y))),
            ..ScrollEvent::default()
        });
        settle(cx);
    };
    let left = MouseButton::Left;
    cx.simulate_mouse_down(from, left, Modifiers::default());
    cx.simulate_mouse_move(from + point(px(0.0), px(20.0)), left, Modifiers::default());
    wheel(cx, -4000.0);
    cx.simulate_mouse_move(to, left, Modifiers::default());
    cx.simulate_mouse_up(to, left, Modifiers::default());
    settle(cx);
    let far = selected(cx);
    assert!(far.starts_with("line_001 end\nline_002"), "{far}");
    assert!(far.lines().count() > 150 && far.ends_with(" end"), "{far}");
    assert!(code.contains(&far));
    wheel(cx, 9000.0);
    assert_eq!(selected(cx), far, "with its end out of view");

    let click = |click_count| MouseDownEvent {
        position: point(px(75.0), px(20.0)),
        button: left,
        click_count,
        ..MouseDownEvent::default()
    };
    cx.simulate_event(click(2));
    settle(cx);
    assert_eq!(selected(cx), "line_001");
    cx.simulate_event(click(3));
    settle(cx);
    assert_eq!(selected(cx).trim_end(), "line_001 end");
}

#[gpui::test]
fn a_code_block_takes_focus_only_while_it_scrolls(cx: &mut TestAppContext) {
    let max_height = Rc::new(Cell::new(None));
    let cx = mount_in_root(cx, {
        let max_height = max_height.clone();
        move || {
            CodeBlock::new("config", CODE)
                .copy_button(false)
                .when_some(max_height.get(), CodeBlock::max_height)
                .into_any_element()
        }
    });
    let ring = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let width = cx.tokens().focus.outline_width * window.scale_factor();
            window
                .rendered_scene()
                .quads
                .iter()
                .any(|quad| quad.border_widths.top.0 == width)
        })
    };
    activate(cx);
    press(cx, "tab");
    assert!(!ring(cx), "all of the code shows");
    max_height.set(Some(px(90.0)));
    // It becomes a tab stop in the frame after the one that overflows.
    for _ in 0..2 {
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
    }
    press(cx, "tab");
    assert!(ring(cx), "the code scrolls");
}

#[gpui::test]
fn a_collapsible_code_block_hides_its_code_and_keeps_its_copy_button(cx: &mut TestAppContext) {
    let code = Rc::new(RefCell::new("[\n1,\n2,\n3\n]".to_owned()));
    let cx = mount_in_root(cx, {
        let code = code.clone();
        move || {
            CodeBlock::new("config", code.borrow().clone())
                .language("json")
                .collapsible(true)
                .collapsible_threshold(4)
                .width(px(280.0))
                .into_any_element()
        }
    });
    // Whether the code is there to select, which it is not while hidden.
    let shows = |cx: &mut VisualTestContext| {
        drag(cx, (20.0, 60.0), (270.0, 135.0));
        let shows = !selected(cx).is_empty();
        click(cx, 290.0, 290.0);
        shows
    };
    let expanded = |cx: &mut VisualTestContext| {
        nodes_with_role(cx, "Button")
            .into_iter()
            .find(|aria| aria["label"] == "json")
            .map(|aria| aria["expanded"].clone())
    };
    activate(cx);
    // The window hears it became active only once parked, which would end a
    // selection being dragged.
    cx.run_until_parked();
    assert!(shows(cx));
    assert_eq!(expanded(cx), Some(true.into()));

    click(cx, 60.0, 20.0);
    wait(cx, 1000);
    assert!(!shows(cx), "a click on the header hides it");
    assert_eq!(expanded(cx), Some(false.into()));

    let (x, y) = center_of_label(cx, "Copy code");
    click(cx, x, y);
    let copied = cx.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(copied.as_deref(), Some("[\n1,\n2,\n3\n]"));
    wait(cx, 1000);
    assert!(!shows(cx), "copying leaves it closed");

    press(cx, "shift-tab");
    press(cx, "enter");
    wait(cx, 1000);
    assert!(shows(cx), "Enter on the header opens it");

    click(cx, 60.0, 20.0);
    wait(cx, 1000);
    *code.borrow_mut() = "[\n1\n]".to_owned();
    cx.update(|window, _| window.refresh());
    wait(cx, 1000);
    assert!(shows(cx), "code too short to collapse always shows");
    assert_eq!(expanded(cx), None, "and has no button to open it");
}
