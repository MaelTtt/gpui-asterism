//! `TextInput` and `TextArea`.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui_asterism::{
    AnyElement, Button, ClipboardItem, EnterKeyHint, IntoElement, Modifiers, MouseButton,
    ParentElement as _, Role, SharedString, Styled as _, TestAppContext, TextArea, TextInput,
    VisualTestContext, Window, div, point, px, relative, test::TestQueryExt as _,
};

use crate::common::*;

#[gpui::test]
fn text_input_reports_typed_text(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("Ad")));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(cx, text_input(&value, &reported, true, |input| input));

    click(cx, FIELD.0, FIELD.1);
    press(cx, "end");
    cx.simulate_input("a");
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(&*value.borrow(), "Ada");
    press(cx, "backspace");
    assert_eq!(&*value.borrow(), "Ad");
    assert_eq!(*reported.borrow(), ["Ada", "Ad"]);
}

/// As in a browser, where the next letter replaces what was there; a text
/// area keeps its caret.
#[gpui::test]
fn tab_selects_the_text_of_the_field_it_enters(cx: &mut TestAppContext) {
    let values = Rc::new(RefCell::new([
        SharedString::from("Ada"),
        "Grace".into(),
        "Notes".into(),
    ]));
    let cx = mount_in_root(cx, {
        let values = values.clone();
        move || {
            let keep = |index: usize| {
                let values = values.clone();
                move |text: &SharedString, window: &mut Window, _: &mut gpui_asterism::App| {
                    values.borrow_mut()[index] = text.clone();
                    window.refresh();
                }
            };
            let [first, last, notes] = values.borrow().clone();
            gpui_asterism::VStack::new()
                .child(
                    TextInput::new("first", "First")
                        .value(first)
                        .on_change(keep(0)),
                )
                .child(
                    TextInput::new("last", "Last")
                        .value(last)
                        .on_change(keep(1)),
                )
                .child(
                    TextArea::new("notes", "Notes")
                        .value(notes)
                        .on_change(keep(2)),
                )
                .into_any_element()
        }
    });
    let value = |index: usize| values.borrow()[index].to_string();
    activate(cx);
    press_settled(cx, "tab");
    type_text(cx, "Eve");
    assert_eq!(value(0), "Eve");
    press_settled(cx, "tab");
    type_text(cx, "H");
    assert_eq!(value(1), "H");
    press_settled(cx, "tab");
    type_text(cx, "!");
    assert!(value(2).contains("Notes"), "{}", value(2));

    // Back with Shift+Tab, too; a click only places the caret.
    press_settled(cx, "shift-tab");
    type_text(cx, "Hopper");
    assert_eq!(value(1), "Hopper");
    let at = cx.update(|window, _| {
        let fields = window.find_all_by_role(Role::TextInput);
        fields[0].bounds().center()
    });
    click(cx, f32::from(at.x), f32::from(at.y));
    settle(cx);
    type_text(cx, "!");
    assert_eq!(value(0), "Eve!");
}

#[gpui::test]
fn text_input_is_controlled(cx: &mut TestAppContext) {
    // The owner keeps "Ad": each edit is reported, then undone on the next
    // render, so the second edit starts from "Ad" again.
    let value = Rc::new(RefCell::new(SharedString::from("Ad")));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(cx, text_input(&value, &reported, false, |input| input));

    click(cx, FIELD.0, FIELD.1);
    press(cx, "end");
    cx.simulate_input("a");
    cx.update(|window, cx| window.draw(cx).clear(cx));
    press(cx, "end");
    cx.simulate_input("m");
    assert_eq!(*reported.borrow(), ["Ada", "Adm"]);

    // A new value from the owner replaces the text without a report.
    *value.borrow_mut() = "Grace".into();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    press(cx, "end");
    cx.simulate_input("s");
    assert_eq!(*reported.borrow(), ["Ada", "Adm", "Graces"]);
}

#[gpui::test]
fn disabled_and_read_only_text_inputs_do_not_change(cx: &mut TestAppContext) {
    for read_only in [false, true] {
        let value = Rc::new(RefCell::new(SharedString::from("Ada")));
        let reported = Rc::new(RefCell::new(Vec::new()));
        let cx = mount(
            cx,
            text_input(&value, &reported, true, move |input| {
                input.disabled(!read_only).read_only(read_only)
            }),
        );

        click(cx, FIELD.0, FIELD.1);
        press(cx, "end");
        cx.simulate_input("x");
        press(cx, "backspace");
        assert_eq!(&*value.borrow(), "Ada", "read only: {read_only}");
        assert!(reported.borrow().is_empty(), "read only: {read_only}");
    }
}

#[gpui::test]
fn text_input_reports_enter_unless_disabled(cx: &mut TestAppContext) {
    for (disabled, read_only, expected) in [(false, false, 1), (false, true, 1), (true, false, 0)] {
        let enters = Rc::new(Cell::new(0));
        let cx = mount(cx, {
            let enters = enters.clone();
            move || {
                let enters = enters.clone();
                TextInput::new("name", "Name")
                    .value("Ada")
                    .disabled(disabled)
                    .read_only(read_only)
                    .on_enter(move |value, _, _| {
                        assert_eq!(value, "Ada");
                        enters.set(enters.get() + 1);
                    })
                    .into_any_element()
            }
        });

        click(cx, FIELD.0, FIELD.1);
        // A disabled field keeps its tab stop, so reach it by keyboard too.
        cx.update(|window, cx| {
            window.blur(cx);
            window.focus_next(cx);
        });
        press(cx, "enter");
        assert_eq!(
            enters.get(),
            expected,
            "disabled: {disabled}, read only: {read_only}"
        );
    }
}

#[gpui::test]
fn the_clear_button_empties_a_text_input_and_focuses_it(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("Ada")));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(
        cx,
        text_input(&value, &reported, true, |input| {
            input.width(px(320.0)).has_clear(true)
        }),
    );

    // The 20px button ends at the field's inline padding.
    click(cx, 297.0, FIELD.1);
    assert_eq!(*reported.borrow(), [""]);
    assert_eq!(&*value.borrow(), "");
    // The field took focus, so typing goes into it.
    cx.simulate_input("G");
    assert_eq!(&*value.borrow(), "G");
}

#[gpui::test]
fn a_press_on_a_clear_button_leaves_focus_where_it_is(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("Ada")));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(
        cx,
        text_input(&value, &reported, true, |input| {
            input.width(px(320.0)).has_clear(true)
        }),
    );
    let clear = point(px(297.0), px(FIELD.1));
    cx.simulate_mouse_move(clear, None, Modifiers::default());
    cx.simulate_mouse_down(clear, MouseButton::Left, Modifiers::default());
    assert!(cx.update(|window, cx| window.focused(cx).is_none()));
    cx.simulate_mouse_up(clear, MouseButton::Left, Modifiers::default());
    assert_eq!(*reported.borrow(), [""]);
}

#[gpui::test]
fn a_read_only_text_input_has_no_clear_button(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("Ada")));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(
        cx,
        text_input(&value, &reported, true, |input| {
            input.width(px(320.0)).has_clear(true).read_only(true)
        }),
    );
    click(cx, 297.0, FIELD.1);
    assert!(reported.borrow().is_empty());
}

#[gpui::test]
fn a_disabled_text_input_shows_its_message_on_hover(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        TextInput::new("name", "Name")
            .value("Ada")
            .disabled(true)
            .disabled_message("Only editors can rename")
            .into_any_element()
    });
    hover(cx, FIELD.0, FIELD.1);
    wait(cx, 250);
    assert!(tooltip_surface(cx).is_some(), "the message shows on hover");
}

/// The width of the one bordered field frame painted.
fn frame_width(cx: &mut VisualTestContext) -> f32 {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        window
            .rendered_scene()
            .quads
            .iter()
            .find(|q| q.border_widths.left.0 > 0.0)
            .map(|q| q.bounds.size.width.0 / scale)
            .expect("the field's frame")
    })
}

#[gpui::test]
fn a_fields_width_follows_its_box_and_relative_fills_a_row(cx: &mut TestAppContext) {
    let in_a_column = {
        let cx = mount(cx, || {
            div()
                .flex()
                .flex_col()
                .w(px(400.0))
                .child(TextInput::new("name", "Name"))
                .into_any_element()
        });
        frame_width(cx)
    };
    assert_eq!(in_a_column, 400.0, "an unsized field fills a column");

    let in_a_block = {
        let cx = mount(cx, || {
            div()
                .w(px(400.0))
                .child(TextInput::new("name", "Name"))
                .into_any_element()
        });
        frame_width(cx)
    };
    assert_eq!(in_a_block, 400.0, "an unsized field fills a block");

    let in_a_row = {
        let cx = mount(cx, || {
            div()
                .flex()
                .w(px(400.0))
                .child(TextInput::new("name", "Name"))
                .into_any_element()
        });
        frame_width(cx)
    };
    assert!(
        in_a_row > 0.0 && in_a_row < 400.0,
        "an unsized field in a row takes a text field's usual width: {in_a_row}"
    );

    let relative_in_a_row = {
        let cx = mount(cx, || {
            div()
                .flex()
                .w(px(400.0))
                .child(TextInput::new("name", "Name").width(relative(1.0)))
                .into_any_element()
        });
        frame_width(cx)
    };
    assert_eq!(
        relative_in_a_row, 400.0,
        "relative(1.0) fills the row it is in"
    );

    let fills_its_row = {
        let cx = mount(cx, || {
            div()
                .flex()
                .w(px(400.0))
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .min_w_0()
                        .child(TextInput::new("name", "Name").width(relative(1.0))),
                )
                .into_any_element()
        });
        frame_width(cx)
    };
    assert_eq!(
        fills_its_row, 400.0,
        "relative(1.0) fills a flex row inside a flex_1 cell"
    );
}

/// Moves the caret to the end of a multi-line field.
const TO_END: &str = if cfg!(target_os = "macos") {
    "cmd-down"
} else {
    "ctrl-end"
};

/// A text area whose value lives in `value`; `accept` decides whether an
/// edit is stored. Reports every edit to `reported`.
fn text_area(
    value: &Rc<RefCell<SharedString>>,
    reported: &Rc<RefCell<Vec<SharedString>>>,
    accept: bool,
    configure: impl Fn(TextArea) -> TextArea + 'static,
) -> impl Fn() -> AnyElement + 'static {
    let (value, reported) = (value.clone(), reported.clone());
    move || {
        let (store, reported) = (value.clone(), reported.clone());
        configure(
            TextArea::new("bio", "Bio")
                .value(value.borrow().clone())
                .on_change(move |next, _, _| {
                    reported.borrow_mut().push(next.clone());
                    if accept {
                        *store.borrow_mut() = next.clone();
                    }
                }),
        )
        .into_any_element()
    }
}

#[gpui::test]
fn a_new_keyboard_trait_keeps_the_text_and_focus(cx: &mut TestAppContext) {
    // gpui-base fixes the traits when it builds an engine, so the field
    // builds a new one for them.
    let hint = Rc::new(Cell::new(EnterKeyHint::Search));
    let value = Rc::new(RefCell::new(SharedString::from("Ad")));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(
        cx,
        text_input(&value, &reported, true, {
            let hint = hint.clone();
            move |input| input.enter_key_hint(hint.get())
        }),
    );
    click(cx, FIELD.0, FIELD.1);
    hint.set(EnterKeyHint::Send);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    press(cx, "end");
    cx.simulate_input("a");
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(&*value.borrow(), "Ada");
}

#[gpui::test]
fn an_autofocused_field_takes_focus_once(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("Ad")));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(
        cx,
        text_input(&value, &reported, true, |input| input.autofocus(true)),
    );
    cx.update(|window, cx| window.draw(cx).clear(cx));
    press(cx, "end");
    cx.simulate_input("a");
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(&*value.borrow(), "Ada", "typing reaches the field");

    cx.update(|window, cx| window.blur(cx));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.simulate_input("m");
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(&*value.borrow(), "Ada", "it does not take focus back");
}

#[gpui::test]
fn text_area_reports_focus_blur_and_paste(cx: &mut TestAppContext) {
    let events = Rc::new(RefCell::new(Vec::<String>::new()));
    let value = Rc::new(RefCell::new(SharedString::from("Ad")));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(
        cx,
        text_area(&value, &reported, true, {
            let events = events.clone();
            move |area| {
                let (focus, blur, paste) = (events.clone(), events.clone(), events.clone());
                area.on_focus(move |_, _, _| focus.borrow_mut().push("focus".into()))
                    .on_blur(move |_, _, _| blur.borrow_mut().push("blur".into()))
                    .on_paste(move |text, _, _| paste.borrow_mut().push(format!("paste {text}")))
            }
        }),
    );
    activate(cx);
    click(cx, FIELD.0, FIELD.1);
    press(cx, "end");
    cx.update(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string("a".into())));
    press(
        cx,
        if cfg!(target_os = "macos") {
            "cmd-v"
        } else {
            "ctrl-v"
        },
    );
    assert_eq!(&*value.borrow(), "Ada", "the paste goes ahead");
    cx.update(|window, cx| {
        window.blur(cx);
        window.draw(cx).clear(cx);
    });
    assert_eq!(*events.borrow(), ["focus", "paste a", "blur"]);
}

#[gpui::test]
fn text_area_reports_typed_lines(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("Ad")));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(cx, text_area(&value, &reported, true, |area| area));

    click(cx, FIELD.0, FIELD.1);
    press(cx, "end");
    cx.simulate_input("a");
    cx.update(|window, cx| window.draw(cx).clear(cx));
    // Enter starts a new line rather than submitting.
    press(cx, "enter");
    cx.simulate_input("b");
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(&*value.borrow(), "Ada\nb");
    press(cx, "backspace");
    assert_eq!(*reported.borrow(), ["Ada", "Ada\n", "Ada\nb", "Ada\n"]);
}

#[gpui::test]
fn text_area_is_controlled(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("Ad")));
    let reported = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(cx, text_area(&value, &reported, false, |area| area));

    click(cx, FIELD.0, FIELD.1);
    press(cx, "end");
    cx.simulate_input("a");
    cx.update(|window, cx| window.draw(cx).clear(cx));
    press(cx, "end");
    cx.simulate_input("m");
    assert_eq!(*reported.borrow(), ["Ada", "Adm"]);

    *value.borrow_mut() = "Grace\nHopper".into();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    press(cx, TO_END);
    cx.simulate_input("s");
    assert_eq!(*reported.borrow(), ["Ada", "Adm", "Grace\nHoppers"]);
}

#[gpui::test]
fn disabled_and_read_only_text_areas_do_not_change(cx: &mut TestAppContext) {
    for read_only in [false, true] {
        let value = Rc::new(RefCell::new(SharedString::from("Ada")));
        let reported = Rc::new(RefCell::new(Vec::new()));
        let cx = mount(
            cx,
            text_area(&value, &reported, true, move |area| {
                area.disabled(!read_only).read_only(read_only)
            }),
        );

        click(cx, FIELD.0, FIELD.1);
        press(cx, "end");
        cx.simulate_input("x");
        press(cx, "enter");
        press(cx, "backspace");
        assert_eq!(&*value.borrow(), "Ada", "read only: {read_only}");
        assert!(reported.borrow().is_empty(), "read only: {read_only}");
    }
}

#[gpui::test]
fn tab_moves_focus_out_of_a_text_area(cx: &mut TestAppContext) {
    // As a <textarea>: Tab moves focus on instead of indenting, through the
    // window root that `open_window` adds, or on its own without one.
    for in_root in [false, true] {
        let value = Rc::new(RefCell::new(SharedString::from("Ada")));
        let reported = Rc::new(RefCell::new(Vec::new()));
        let clicks = Rc::new(Cell::new(0));
        let area = text_area(&value, &reported, true, |area| area);
        let build = {
            let clicks = clicks.clone();
            move || {
                let clicks = clicks.clone();
                div()
                    .flex()
                    .flex_col()
                    .child(area())
                    .child(
                        Button::new("save", "Save")
                            .on_click(move |_, _, _| clicks.set(clicks.get() + 1)),
                    )
                    .into_any_element()
            }
        };
        let cx = if in_root {
            mount_in_root(cx, build)
        } else {
            mount(cx, build)
        };

        click(cx, FIELD.0, FIELD.1);
        press(cx, "tab");
        press(cx, "space");
        assert_eq!(clicks.get(), 1, "in root: {in_root}");
        // Without a root nothing in the window handles Shift-Tab on the
        // button, so only the root brings focus back.
        if in_root {
            press(cx, "shift-tab");
            press(cx, TO_END);
            cx.simulate_input("!");
            assert_eq!(*reported.borrow(), ["Ada!"]);
        }
    }
}
