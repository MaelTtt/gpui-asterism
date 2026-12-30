//! `CommandPalette`.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui_asterism::{
    Button, CommandPalette, CommandPaletteEmpty, IntoElement, ParentElement as _, SearchSource,
    SearchableItem, Styled as _, TestAppContext, VisualTestContext, div, px,
    test::TestQueryExt as _,
};

use crate::common::*;

/// A command palette behind a button, and what it reported.
#[derive(Clone, Default)]
struct PaletteLog {
    open: Rc<Cell<bool>>,
    /// Each pick and each request to close, in order.
    events: Rc<RefCell<Vec<String>>>,
}

fn mount_palette<'a>(
    cx: &'a mut TestAppContext,
    log: &PaletteLog,
    build: impl Fn() -> CommandPalette + 'static,
) -> &'a mut VisualTestContext {
    let log = log.clone();
    let cx = mount_in_root(cx, move || {
        let (open, picks, closes) = (log.open.clone(), log.clone(), log.clone());
        div()
            .child(Button::new("opener", "Open").on_click(move |_, _, _| open.set(true)))
            .child(
                build()
                    .open(log.open.get())
                    .on_value_change(move |value, _, _| {
                        picks.events.borrow_mut().push(value.to_string());
                    })
                    .on_open_change(move |open, _, _| {
                        closes.events.borrow_mut().push(format!("open: {open}"));
                        closes.open.set(*open);
                    }),
            )
            .into_any_element()
    });
    activate(cx);
    settle_palette(cx);
    cx
}

fn places() -> CommandPalette {
    CommandPalette::new(
        "palette",
        [
            SearchableItem::new("help", "Help"),
            SearchableItem::new("new", "New file").group("File"),
            SearchableItem::new("home", "Home").group("Go to"),
            SearchableItem::new("open", "Open file")
                .group("File")
                .keywords(["document"]),
        ],
    )
}

#[gpui::test]
fn a_command_palette_opens_filters_and_picks_by_keyboard(cx: &mut TestAppContext) {
    let log = PaletteLog::default();
    let cx = mount_palette(cx, &log, places);
    assert!(commands(cx).is_empty());
    press(cx, "tab");
    press(cx, "enter");
    settle_palette(cx);
    // By group as each first appears, then the commands without one.
    assert_eq!(commands(cx), ["New file", "Open file", "Home", "Help"]);

    press(cx, "enter");
    assert!(log.events.borrow().is_empty(), "nothing is highlighted yet");

    type_text(cx, "docu");
    assert_eq!(commands(cx), ["Open file"]);
    assert!(announces(cx, "1 result"));
    for _ in 0..4 {
        press(cx, "backspace");
    }
    settle_palette(cx);
    assert_eq!(commands(cx).len(), 4);
    type_text(cx, "h");
    assert_eq!(commands(cx), ["Home", "Help"]);
    press(cx, "down");
    press(cx, "down");
    press(cx, "enter");
    settle_palette(cx);
    assert_eq!(*log.events.borrow(), ["help", "open: false"]);
    assert!(commands(cx).is_empty());

    press(cx, "enter");
    settle_palette(cx);
    assert!(log.open.get(), "focus went back to the button");
    assert_eq!(commands(cx).len(), 4, "it opens with nothing typed");
}

#[gpui::test]
fn command_palette_keys_stop_at_the_ends(cx: &mut TestAppContext) {
    for (keys, picked) in [
        (&["up"][..], "new"),
        (&["down"], "new"),
        (&["down", "up"], "new"),
        (&["down", "down", "down"], "home"),
        (&["pagedown", "down"], "help"),
        (&["pagedown", "up"], "home"),
        (&["pagedown", "pageup"], "new"),
        // Home and End move the caret.
        (&["down", "end"], "new"),
    ] {
        let log = PaletteLog::default();
        log.open.set(true);
        let cx = mount_palette(cx, &log, places);
        for key in keys {
            press(cx, key);
        }
        press(cx, "enter");
        assert_eq!(log.events.borrow().first().unwrap(), picked, "{keys:?}");
    }
}

#[gpui::test]
fn typing_clears_the_highlighted_command(cx: &mut TestAppContext) {
    let log = PaletteLog::default();
    log.open.set(true);
    let cx = mount_palette(cx, &log, places);
    press(cx, "down");
    type_text(cx, "file");
    press(cx, "enter");
    assert!(log.events.borrow().is_empty());
    // Space is typed, not a pick.
    type_text(cx, " ");
    assert_eq!(commands(cx), ["New file", "Open file"]);
    assert!(log.events.borrow().is_empty());
}

#[gpui::test]
fn highlight_first_picks_the_first_listed_on_opening(cx: &mut TestAppContext) {
    let log = PaletteLog::default();
    log.open.set(true);
    let cx = mount_palette(cx, &log, || places().highlight_first(true));
    assert_eq!(commands(cx), ["New file", "Open file", "Home", "Help"]);
    press(cx, "enter");
    settle_palette(cx);
    assert_eq!(*log.events.borrow(), ["new", "open: false"]);
}

#[gpui::test]
fn highlight_first_picks_the_first_match_after_typing(cx: &mut TestAppContext) {
    let log = PaletteLog::default();
    log.open.set(true);
    let cx = mount_palette(cx, &log, || places().highlight_first(true));
    type_text(cx, "h");
    assert_eq!(commands(cx), ["Home", "Help"]);
    press(cx, "enter");
    settle_palette(cx);
    assert_eq!(*log.events.borrow(), ["home", "open: false"]);
}

#[gpui::test]
fn highlight_first_steps_on_from_the_first_result(cx: &mut TestAppContext) {
    let log = PaletteLog::default();
    log.open.set(true);
    let cx = mount_palette(cx, &log, || places().highlight_first(true));
    press(cx, "down");
    press(cx, "enter");
    settle_palette(cx);
    assert_eq!(*log.events.borrow(), ["open", "open: false"]);
}

#[gpui::test]
fn highlight_first_keeps_the_value(cx: &mut TestAppContext) {
    let log = PaletteLog::default();
    log.open.set(true);
    let cx = mount_palette(cx, &log, || places().value("home").highlight_first(true));
    press(cx, "enter");
    settle_palette(cx);
    assert_eq!(*log.events.borrow(), ["home", "open: false"]);
}

#[gpui::test]
fn highlight_first_picks_nothing_without_results(cx: &mut TestAppContext) {
    let log = PaletteLog::default();
    log.open.set(true);
    let cx = mount_palette(cx, &log, || places().highlight_first(true));
    type_text(cx, "nothing");
    assert!(commands(cx).is_empty());
    press(cx, "enter");
    assert!(log.events.borrow().is_empty());
}

#[gpui::test]
fn highlight_first_waits_for_a_search_to_answer(cx: &mut TestAppContext) {
    let log = PaletteLog::default();
    log.open.set(true);
    let cx = mount_palette(cx, &log, || {
        CommandPalette::new("palette", slow_search(600)).highlight_first(true)
    });
    assert_eq!(commands(cx), ["Alpha", "Beta"]);
    type_text(cx, "b");
    assert_eq!(commands(cx), ["Beta"], "the older results narrow meanwhile");
    press(cx, "enter");
    settle_palette(cx);
    assert!(
        log.events.borrow().is_empty(),
        "a stale result is not picked"
    );
    wait(cx, 700);
    settle_palette(cx);
    assert_eq!(commands(cx), ["Found b"]);
    press(cx, "enter");
    settle_palette(cx);
    assert_eq!(*log.events.borrow(), ["b", "open: false"]);
}

#[gpui::test]
fn highlight_first_scrolls_the_first_result_into_view(cx: &mut TestAppContext) {
    let log = PaletteLog::default();
    log.open.set(true);
    let cx = mount_palette(cx, &log, || {
        let items = (1..=30).map(|n| SearchableItem::new(format!("c{n}"), format!("Command {n}")));
        CommandPalette::new("palette", items)
            .max_height(px(260.0))
            .highlight_first(true)
    });
    let top = |cx: &mut VisualTestContext, label: &str| {
        cx.update(|window, _| f32::from(window.find_by_label(label).bounds().top()))
    };
    let first = top(cx, "Command 1");
    press(cx, "pagedown");
    settle_palette(cx);
    assert!(top(cx, "Command 1") < first, "the last one pushed it out");
    type_text(cx, "c");
    assert_eq!(commands(cx).len(), 30);
    // Its top meets the view's, past the list's own padding.
    assert_eq!(first - top(cx, "Command 1"), 4.0);
}

#[gpui::test]
fn a_command_palette_picks_by_pointer(cx: &mut TestAppContext) {
    let log = PaletteLog::default();
    log.open.set(true);
    let cx = mount_palette(cx, &log, places);
    let row = |cx: &mut VisualTestContext, label: &str| {
        cx.update(|window, _| window.find_by_label(label).bounds().center())
    };
    // The keys go on from the row under the pointer.
    let home = row(cx, "Home");
    hover(cx, home.x.into(), home.y.into());
    press(cx, "down");
    press(cx, "enter");
    settle_palette(cx);
    assert_eq!(*log.events.borrow(), ["help", "open: false"]);

    log.open.set(true);
    settle_palette(cx);
    let open = row(cx, "Open file");
    click(cx, open.x.into(), open.y.into());
    assert_eq!(log.events.borrow()[2..], ["open", "open: false"]);
}

#[gpui::test]
fn a_command_palette_closes_without_a_pick(cx: &mut TestAppContext) {
    let log = PaletteLog::default();
    log.open.set(true);
    let cx = mount_palette(cx, &log, places);
    type_text(cx, "home");
    press(cx, "escape");
    settle_palette(cx);
    assert_eq!(*log.events.borrow(), ["open: false"]);
    log.open.set(true);
    settle_palette(cx);
    assert_eq!(commands(cx).len(), 4, "what was typed is gone");
    click(cx, 2.0, 299.0);
    settle_palette(cx);
    assert_eq!(*log.events.borrow(), ["open: false", "open: false"]);
    assert!(commands(cx).is_empty());
}

#[gpui::test]
fn a_command_palette_opens_on_its_value(cx: &mut TestAppContext) {
    let log = PaletteLog::default();
    log.open.set(true);
    let cx = mount_palette(cx, &log, || places().value("home"));
    press(cx, "down");
    press(cx, "enter");
    assert_eq!(log.events.borrow().first().unwrap(), "help");
}

#[gpui::test]
fn command_palette_keys_scroll_to_the_highlighted_command(cx: &mut TestAppContext) {
    let log = PaletteLog::default();
    log.open.set(true);
    let cx = mount_palette(cx, &log, || {
        let items = (1..=30).map(|n| SearchableItem::new(format!("c{n}"), format!("Command {n}")));
        CommandPalette::new("palette", items).max_height(px(260.0))
    });
    let top = |cx: &mut VisualTestContext, label: &str| {
        cx.update(|window, _| f32::from(window.find_by_label(label).bounds().top()))
    };
    let (first, last) = (top(cx, "Command 1"), top(cx, "Command 30"));
    assert!(last - first > 260.0, "they do not all fit");
    press(cx, "pagedown");
    settle_palette(cx);
    assert!(top(cx, "Command 30") < first + 200.0, "the last one shows");
    press(cx, "pageup");
    settle_palette(cx);
    // Its top meets the view's, past the list's own padding.
    assert_eq!(first - top(cx, "Command 1"), 4.0);
}

#[gpui::test]
fn a_command_palette_shows_the_newest_search(cx: &mut TestAppContext) {
    let log = PaletteLog::default();
    log.open.set(true);
    let cx = mount_palette(cx, &log, || {
        CommandPalette::new("palette", slow_search(600))
    });
    assert_eq!(
        commands(cx),
        ["Alpha", "Beta"],
        "a ready answer shows at once"
    );
    type_text(cx, "b");
    assert_eq!(commands(cx), ["Beta"], "the last results narrow meanwhile");
    assert!(!announces(cx, "Loading"), "a quick search says nothing");
    wait(cx, 200);
    assert!(announces(cx, "Loading"));
    // "be" answers before "b" would have.
    type_text(cx, "e");
    wait(cx, 300);
    settle_palette(cx);
    assert_eq!(commands(cx), ["Found be"]);
    assert!(!announces(cx, "Loading"));
    wait(cx, 1000);
    settle_palette(cx);
    assert_eq!(commands(cx), ["Found be"], "the older answer is dropped");
}

#[gpui::test]
fn closing_a_command_palette_drops_its_search(cx: &mut TestAppContext) {
    let log = PaletteLog::default();
    log.open.set(true);
    let cx = mount_palette(cx, &log, || {
        CommandPalette::new("palette", slow_search(600))
    });
    type_text(cx, "b");
    press(cx, "escape");
    settle_palette(cx);
    log.open.set(true);
    settle_palette(cx);
    wait(cx, 1000);
    settle_palette(cx);
    assert_eq!(commands(cx), ["Alpha", "Beta"]);
}

#[gpui::test]
fn a_new_version_searches_again(cx: &mut TestAppContext) {
    let log = PaletteLog::default();
    log.open.set(true);
    let (version, searches) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    let cx = mount_palette(cx, &log, {
        let (version, searches) = (version.clone(), searches.clone());
        move || {
            let searches = searches.clone();
            let source = SearchSource::search(move |_, _, _| {
                searches.set(searches.get() + 1);
                gpui_asterism::Task::ready(vec![SearchableItem::new("n", "Item")])
            });
            CommandPalette::new("palette", source.version(version.get()))
        }
    });
    settle_palette(cx);
    assert_eq!(searches.get(), 1, "a frame does not search again");
    version.set(1);
    settle_palette(cx);
    assert_eq!(searches.get(), 2);
}

#[gpui::test]
fn an_inline_command_palette_leaves_focus_alone(cx: &mut TestAppContext) {
    let log = PaletteLog::default();
    log.open.set(true);
    let cx = mount_palette(cx, &log, || places().inline(true).width(px(280.0)));
    assert_eq!(commands(cx).len(), 4);
    press(cx, "down");
    press(cx, "enter");
    assert!(log.events.borrow().is_empty(), "the keys are not its own");
    let home = cx.update(|window, _| window.find_by_label("Home").bounds().center());
    click(cx, home.x.into(), home.y.into());
    assert_eq!(*log.events.borrow(), ["home", "open: false"]);
}

#[gpui::test]
fn a_long_palette_message_wraps_and_grows(cx: &mut TestAppContext) {
    let height = |cx: &mut TestAppContext, text: &'static str| {
        let measured = Rc::new(Cell::new(0.0));
        let store = measured.clone();
        mount(cx, move || {
            let store = store.clone();
            div()
                .flex()
                .flex_col()
                .w(px(240.0))
                .on_children_prepainted(move |bounds, _, _| {
                    store.set(f32::from(bounds[0].size.height));
                })
                .child(CommandPaletteEmpty::new().child(text))
                .into_any_element()
        });
        measured.get()
    };
    let one = height(cx, "Nothing");
    let two = height(cx, "Nothing matches the words you typed, so try fewer");
    assert!(two > one, "{two} > {one}");
}
