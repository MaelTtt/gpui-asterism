//! `ContextMenu`, and the menus of fields and links.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui_asterism::{
    ActiveTheme as _, AnyElement, Button, ClipboardItem, ContextMenu, ContextMenuItem, DateInput,
    DateTimeInput, InteractiveElement as _, IntoElement, Link, Markdown, MouseButton, NumberInput,
    ParentElement as _, Role, SearchableItem, SharedString, Styled as _, TestAppContext, TextArea,
    TextInput, TimeInput, Tokenizer, Typeahead, VisualTestContext, Window, div, point, px,
};

use crate::common::*;

#[gpui::test]
fn a_right_press_picks_the_context_menu_row_it_is_let_go_on(cx: &mut TestAppContext) {
    let chosen = Rc::new(RefCell::new(Vec::new()));
    let opened = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, context_menu(&chosen, &opened, false));
    activate(cx);
    hold(cx, point(px(120.0), px(60.0)), MouseButton::Right);
    let at = slide_to(cx, "Delete", MouseButton::Right);
    let_go(cx, at, MouseButton::Right);
    assert_eq!(*chosen.borrow(), ["Delete"]);
    assert_eq!(*opened.borrow(), [true, false]);
}

/// A context menu filling the harness, holding a button, logging each
/// chosen row into `chosen` and each open change into `opened`; with
/// `disabled`, right-clicks on it reach the harness, logged as "page".
fn context_menu(
    chosen: &Rc<RefCell<Vec<String>>>,
    opened: &Rc<RefCell<Vec<bool>>>,
    disabled: bool,
) -> impl Fn() -> AnyElement + 'static {
    let (chosen, opened) = (chosen.clone(), opened.clone());
    move || {
        let item = |label: &'static str| {
            let chosen = chosen.clone();
            ContextMenuItem::new(label)
                .on_click(move |_, _, _| chosen.borrow_mut().push(label.into()))
        };
        let (opened, page, inside) = (opened.clone(), chosen.clone(), chosen.clone());
        div()
            .id("page")
            .size_full()
            .on_mouse_down(MouseButton::Right, move |_, _, _| {
                page.borrow_mut().push("page".into())
            })
            .child(
                ContextMenu::new("file")
                    .size_full()
                    .disabled(disabled)
                    .on_open_change(move |open, _, _| opened.borrow_mut().push(*open))
                    .item(item("Rename"))
                    .item(item("Delete"))
                    .child(
                        Button::new("file-button", "report.pdf")
                            .on_click(move |_, _, _| inside.borrow_mut().push("button".into())),
                    ),
            )
            .into_any_element()
    }
}

#[gpui::test]
fn a_context_menu_opens_at_the_pointer_on_its_first_row(cx: &mut TestAppContext) {
    let chosen = Rc::new(RefCell::new(Vec::new()));
    let opened = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, context_menu(&chosen, &opened, false));
    activate(cx);
    assert!(menu_surface(cx).is_none());
    right_click(cx, 120.0, 60.0);
    assert_eq!(*opened.borrow(), [true]);
    let menu = menu_surface(cx).expect("a right-click opens the menu");
    // Below and after the 1px anchor at the pointer.
    assert_eq!((menu.origin.x, menu.origin.y), (120.0, 61.0), "{menu:?}");
    assert_eq!(menu.size.width, 160.0, "the least width");
    // The first row has focus: Enter chooses it and closes the menu.
    press_settled(cx, "enter");
    assert_eq!(*chosen.borrow(), ["Rename"]);
    assert_eq!(*opened.borrow(), [true, false]);
    assert!(menu_surface(cx).is_none());
    // A right-click while open opens it anew at the new pointer.
    right_click(cx, 20.0, 20.0);
    right_click(cx, 60.0, 100.0);
    let menu = menu_surface(cx).expect("open again");
    assert_eq!((menu.origin.x, menu.origin.y), (60.0, 101.0), "{menu:?}");
    press_settled(cx, "down");
    press_settled(cx, "enter");
    assert_eq!(chosen.borrow().last().unwrap(), "Delete");
    assert_eq!(opened.borrow().last(), Some(&false));
    assert!(
        !chosen.borrow().iter().any(|c| c == "page"),
        "the menu takes the right-clicks"
    );
}

#[gpui::test]
fn a_context_menu_closes_on_escape_or_a_click_outside(cx: &mut TestAppContext) {
    let chosen = Rc::new(RefCell::new(Vec::new()));
    let opened = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, context_menu(&chosen, &opened, false));
    activate(cx);
    right_click(cx, 120.0, 60.0);
    press_settled(cx, "escape");
    assert_eq!(*opened.borrow(), [true, false], "Escape closes it");
    assert!(menu_surface(cx).is_none());
    right_click(cx, 120.0, 60.0);
    click(cx, 20.0, 250.0);
    settle(cx);
    assert_eq!(
        *opened.borrow(),
        [true, false, true, false],
        "so does a click outside"
    );
    assert!(menu_surface(cx).is_none());
    assert!(chosen.borrow().is_empty(), "{:?}", chosen.borrow());
}

#[gpui::test]
fn shift_f10_opens_a_context_menu_below_its_trigger_and_escape_gives_focus_back(
    cx: &mut TestAppContext,
) {
    let chosen = Rc::new(RefCell::new(Vec::new()));
    let opened = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, context_menu(&chosen, &opened, false));
    activate(cx);
    press(cx, "tab");
    let button = cx
        .update(|window, cx| window.focused(cx))
        .expect("the button has focus");
    press_settled(cx, "shift-f10");
    wait(cx, 500);
    settle(cx);
    assert_eq!(*opened.borrow(), [true]);
    let menu = menu_surface(cx).expect("Shift-F10 opens the menu");
    // At the bottom-start corner of the trigger, which fills the 300px
    // harness: the anchor steps back into the trigger's last pixel row, and
    // the menu keeps the layer's gutter from the window's left edge.
    let gutter = cx.update(|_, cx| cx.tokens().space.s4);
    assert_eq!((menu.origin.x, menu.origin.y), (gutter, 300.0), "{menu:?}");
    press_settled(cx, "escape");
    assert_eq!(*opened.borrow(), [true, false]);
    assert_eq!(
        cx.update(|window, cx| window.focused(cx)),
        Some(button),
        "focus goes back"
    );
    press(cx, "menu");
    settle(cx);
    assert_eq!(
        *opened.borrow(),
        [true, false, true],
        "the Menu key opens it too"
    );
}

#[gpui::test]
fn a_disabled_context_menu_leaves_right_clicks_alone(cx: &mut TestAppContext) {
    let chosen = Rc::new(RefCell::new(Vec::new()));
    let opened = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, context_menu(&chosen, &opened, true));
    activate(cx);
    right_click(cx, 120.0, 60.0);
    assert!(opened.borrow().is_empty());
    assert!(menu_surface(cx).is_none());
    assert_eq!(
        *chosen.borrow(),
        ["page"],
        "the right-click reaches the page"
    );
    press(cx, "tab");
    press_settled(cx, "shift-f10");
    assert!(opened.borrow().is_empty(), "nor does Shift-F10 open it");
}

/// Each kind of field, by its label.
fn fields_with_text(value: &Rc<RefCell<SharedString>>) -> Vec<(&'static str, AnyElement)> {
    let people = || vec![SearchableItem::new("ada", "Ada")];
    let text = value.borrow().clone();
    let keep = || {
        let value = value.clone();
        move |next: &SharedString, _: &mut Window, _: &mut gpui_asterism::App| {
            *value.borrow_mut() = next.clone();
        }
    };
    vec![
        (
            "text",
            TextInput::new("a", "Name")
                .value(text.clone())
                .on_change(keep())
                .into_any_element(),
        ),
        ("number", NumberInput::new("b", "Count").into_any_element()),
        (
            "area",
            TextArea::new("c", "Notes")
                .value(text)
                .on_change(keep())
                .into_any_element(),
        ),
        ("date", DateInput::new("d", "Day").into_any_element()),
        ("time", TimeInput::new("e", "Time").into_any_element()),
        ("both", DateTimeInput::new("f", "Start").into_any_element()),
        (
            "composer",
            gpui_asterism::ChatComposerInput::new("g").into_any_element(),
        ),
        (
            "typeahead",
            Typeahead::new("h", "Person", people()).into_any_element(),
        ),
        (
            "tokenizer",
            Tokenizer::new("i", "People", people()).into_any_element(),
        ),
    ]
}

#[gpui::test]
fn every_field_has_a_menu_for_its_text(cx: &mut TestAppContext) {
    let shown = Rc::new(Cell::new(0));
    let value = Rc::new(RefCell::new(SharedString::default()));
    let names = fields_with_text(&value).into_iter().map(|field| field.0);
    let cx = mount_in_root(cx, {
        let (shown, value) = (shown.clone(), value.clone());
        move || {
            div()
                .w(px(280.0))
                .child(fields_with_text(&value).swap_remove(shown.get()).1)
                .into_any_element()
        }
    });
    activate(cx);
    for (index, name) in names.enumerate() {
        shown.set(index);
        *value.borrow_mut() = SharedString::default();
        cx.update(|window, cx| {
            window.blur(cx);
            cx.write_to_clipboard(ClipboardItem::new_string("before".into()));
            window.refresh();
        });
        settle(cx);
        press_settled(cx, "tab");
        if focused_of(cx, Role::Button).is_some() {
            // The calendar's button comes before the text.
            press_settled(cx, "tab");
        }
        type_text(cx, "12");
        press_settled(cx, "shift-f10");
        wait(cx, 500);
        settle(cx);
        // With nothing selected, Cut and Copy are off.
        let rows = nodes_with_role(cx, "MenuItem");
        assert_eq!(rows.len(), 4, "{name}: {rows:?}");
        press_settled(cx, "end");
        press_settled(cx, "enter");
        press_settled(cx, "shift-f10");
        wait(cx, 500);
        settle(cx);
        press_settled(cx, "home");
        press_settled(cx, "enter");
        assert_eq!(clipboard(cx).as_deref(), Some("12"), "{name}: cut");
        type_text(cx, "3");
        press_settled(cx, "secondary-a");
        press_settled(cx, "secondary-c");
        assert_eq!(clipboard(cx).as_deref(), Some("3"), "{name}: focus is back");
    }
}

/// As in a browser, a right-click on a field that does not have focus gives
/// it to the field, where Escape leaves it.
#[gpui::test]
fn a_right_click_on_a_field_gives_it_focus(cx: &mut TestAppContext) {
    let shown = Rc::new(Cell::new(0));
    let value = Rc::new(RefCell::new(SharedString::default()));
    let names = fields_with_text(&value).into_iter().map(|field| field.0);
    let cx = mount_in_root(cx, {
        let (shown, value) = (shown.clone(), value.clone());
        move || {
            div()
                .w(px(280.0))
                .child(fields_with_text(&value).swap_remove(shown.get()).1)
                .into_any_element()
        }
    });
    activate(cx);
    for (index, name) in names.enumerate() {
        shown.set(index);
        *value.borrow_mut() = SharedString::default();
        cx.update(|window, cx| {
            window.blur(cx);
            cx.write_to_clipboard(ClipboardItem::new_string("before".into()));
            window.refresh();
        });
        settle(cx);
        // The composer has no label above its text.
        right_click(cx, 60.0, if name == "composer" { 20.0 } else { 40.0 });
        let rows = nodes_with_role(cx, "MenuItem");
        assert_eq!(rows.len(), 4, "{name}: {rows:?}");
        // The key that opens the menu does nothing in it.
        press_settled(cx, "shift-f10");
        press_settled(cx, "escape");
        type_text(cx, "7");
        press_settled(cx, "secondary-a");
        press_settled(cx, "secondary-c");
        assert_eq!(clipboard(cx).as_deref(), Some("7"), "{name}");
    }
}

#[gpui::test]
fn the_menu_of_a_fields_text_is_no_blur(cx: &mut TestAppContext) {
    let value = Rc::new(Cell::new(Some(5.0)));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let log = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(
        cx,
        number_input(&value, &reported, {
            let log = log.clone();
            move |input| {
                let (focus, blur) = (log.clone(), log.clone());
                input
                    .on_focus(move |_, _, _| focus.borrow_mut().push("focus"))
                    .on_blur(move |_, _, _| blur.borrow_mut().push("blur"))
            }
        }),
    );
    activate(cx);
    press_settled(cx, "tab");
    type_text(cx, "12");
    right_click(cx, FIELD.0, FIELD.1);
    assert_eq!(nodes_with_role(cx, "MenuItem").len(), 4);
    press_settled(cx, "escape");
    assert!(nodes_with_role(cx, "MenuItem").is_empty());
    assert_eq!(*log.borrow(), ["focus"]);
    assert!(reported.borrow().is_empty(), "the draft stays one");

    right_click(cx, FIELD.0, FIELD.1);
    cx.update(|window, cx| window.blur(cx));
    settle(cx);
    settle(cx);
    assert_eq!(*log.borrow(), ["focus", "blur"], "leaving from the menu");
    assert_eq!(*reported.borrow(), [Some(12.0)]);
}

/// Right-clicked while its calendar is open, a field shows the menu over the
/// calendar, which stays.
#[gpui::test]
fn the_menu_of_a_fields_text_is_over_its_popup(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || DateInput::new("day", "Day").into_any_element());
    activate(cx);
    click(cx, 60.0, FIELD.1);
    settle(cx);
    wait(cx, 500);
    settle(cx);
    let days = |cx: &mut VisualTestContext| nodes_with_role(cx, "GridCell").len();
    let shown = days(cx);
    assert!(shown > 0, "a click opens the calendar");
    right_click(cx, 60.0, FIELD.1);
    let (x, y) = center_of_label(cx, "Paste");
    hover(cx, x, y);
    click(cx, x, y);
    settle(cx);
    wait(cx, 500);
    settle(cx);
    assert!(
        nodes_with_role(cx, "MenuItem").is_empty(),
        "the click chose the row, not the day under it"
    );
    assert_eq!(days(cx), shown, "the calendar stays");
}

#[gpui::test]
fn a_masked_or_disabled_field_does_not_give_its_text_away(cx: &mut TestAppContext) {
    let disabled = Rc::new(Cell::new(false));
    let cx = mount_in_root(cx, {
        let disabled = disabled.clone();
        move || {
            TextInput::new("secret", "Password")
                .value("hunter2")
                .masked(true)
                .disabled(disabled.get())
                .width(px(240.0))
                .into_any_element()
        }
    });
    activate(cx);
    press_settled(cx, "tab");
    right_click(cx, FIELD.0, FIELD.1);
    press_settled(cx, "home");
    press_settled(cx, "enter");
    let copied = clipboard(cx);
    assert_ne!(copied.as_deref(), Some("hunter2"));
    disabled.set(true);
    cx.update(|window, cx| {
        window.blur(cx);
        window.refresh();
    });
    settle(cx);
    wait(cx, 500);
    right_click(cx, FIELD.0, FIELD.1);
    assert!(menu_surface(cx).is_none(), "a disabled field has no menu");
}

fn menu_rows(cx: &mut VisualTestContext) -> Vec<String> {
    let mut rows: Vec<_> = nodes_with_role(cx, "MenuItem")
        .iter()
        .map(|row| row["label"].as_str().unwrap().to_owned())
        .collect();
    rows.sort();
    rows
}

#[gpui::test]
fn a_links_menu_copies_its_address(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        div()
            .child(
                div()
                    .h(px(40.0))
                    .child(Link::new("docs", "Docs").href("https://a.example")),
            )
            .child(
                div()
                    .h(px(40.0))
                    .child(Link::new("undo", "Undo").on_click(|_, _, _| {})),
            )
            .child(Markdown::new("reply", "[Guide](https://b.example) here"))
            .into_any_element()
    });
    activate(cx);
    for (y, address) in [(10.0, "https://a.example"), (90.0, "https://b.example")] {
        right_click(cx, 10.0, y);
        assert_eq!(menu_rows(cx), ["Copy link"]);
        click_label(cx, "Copy link");
        settle(cx);
        assert_eq!(clipboard(cx).as_deref(), Some(address));
        assert_eq!(menu_rows(cx), [""; 0]);
    }
    right_click(cx, 10.0, 50.0);
    assert_eq!(menu_rows(cx), [""; 0], "a link that is a button has none");

    drag(cx, (1.0, 90.0), (290.0, 90.0));
    right_click(cx, 10.0, 90.0);
    assert_eq!(menu_rows(cx), ["Copy", "Copy link"]);
    click_label(cx, "Copy");
    settle(cx);
    assert_eq!(clipboard(cx).as_deref(), Some("Guide here"));
    assert_eq!(cx.opened_url(), None);
}

#[gpui::test]
fn a_focused_links_menu_opens_from_the_keyboard(cx: &mut TestAppContext) {
    let in_menu = Rc::new(Cell::new(false));
    let cx = mount_in_root(cx, {
        let in_menu = in_menu.clone();
        move || {
            let link = Link::new("docs", "Docs").href("https://a.example");
            if in_menu.get() {
                gpui_asterism::ContextMenu::new("page")
                    .item(gpui_asterism::ContextMenuItem::new("Reload"))
                    .child(link)
                    .into_any_element()
            } else {
                link.into_any_element()
            }
        }
    });
    activate(cx);
    press_settled(cx, "tab");
    press_settled(cx, "shift-f10");
    assert_eq!(menu_rows(cx), ["Copy link"]);
    press_settled(cx, "enter");
    assert_eq!(clipboard(cx).as_deref(), Some("https://a.example"));
    assert_eq!(menu_rows(cx), [""; 0]);
    assert_eq!(cx.opened_url(), None);
    press_settled(cx, "enter");
    assert_eq!(cx.opened_url().as_deref(), Some("https://a.example"));

    in_menu.set(true);
    cx.update(|window, _| window.refresh());
    settle(cx);
    press_settled(cx, "tab");
    for _ in 0..2 {
        press_settled(cx, "shift-f10");
        assert_eq!(menu_rows(cx), ["Reload"], "the app's is ahead");
        press_settled(cx, "escape");
        wait(cx, 500);
        settle(cx);
    }
    right_click(cx, 10.0, 10.0);
    assert_eq!(menu_rows(cx), ["Reload"]);
}
