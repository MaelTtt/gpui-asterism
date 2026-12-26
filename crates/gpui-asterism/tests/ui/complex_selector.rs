//! `ComplexSelector`.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui_asterism::{
    IntoElement, ParentElement as _, Role, Styled as _, TestAppContext, VisualTestContext, div, px,
    test::TestQueryExt as _,
};

use crate::common::*;

use gpui_asterism::{Button, ComplexSelector};

/// The openings and closings it reports, and the pier taken in it.
#[derive(Clone, Default)]
struct Seen {
    opened: Rc<RefCell<Vec<bool>>>,
    pier: Rc<Cell<u32>>,
}

/// A selector with two piers to take, and a button beside it.
fn berth<'a>(
    cx: &'a mut TestAppContext,
    seen: &Seen,
    configure: impl Fn(ComplexSelector) -> ComplexSelector + 'static,
) -> &'a mut VisualTestContext {
    let seen = seen.clone();
    let cx = mount_in_root(cx, move || {
        let (opened, pier) = (seen.opened.clone(), seen.pier.clone());
        let selector = ComplexSelector::new("berth", "Berth")
            .trigger_label(format!("Pier {}", pier.get()))
            .on_open_change(move |open, _, _| opened.borrow_mut().push(*open))
            .content(move |close, _, _| {
                div().children([4, 5].map(|number| {
                    let (close, pier) = (close.clone(), pier.clone());
                    Button::new(("pier", number), format!("Take pier {number}")).on_click(
                        move |_, window, cx| {
                            pier.set(number);
                            close(window, cx);
                        },
                    )
                }))
            });
        div()
            .flex()
            .flex_col()
            .gap_4()
            .w(px(240.0))
            .child(configure(selector))
            .child(Button::new("beside", "Beside"))
            .into_any_element()
    });
    activate(cx);
    cx
}

fn settle_popup(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        settle(cx);
    }
}

fn trigger_focused(cx: &mut VisualTestContext) -> bool {
    cx.update(|window, _| {
        let triggers = window.find_all_by_role(Role::ComboBox);
        triggers.iter().any(|t| t.focused() == Some(true))
    })
}

fn is_open(cx: &mut VisualTestContext) -> bool {
    shown_buttons(cx).contains(&"Take pier 4".to_owned())
}

#[gpui::test]
fn keys_open_it_and_a_choice_closes_it(cx: &mut TestAppContext) {
    let seen = Seen::default();
    let cx = berth(cx, &seen, |selector| selector);
    press_settled(cx, "tab");
    for key in ["down", "enter", "space"] {
        assert!(trigger_focused(cx) && !is_open(cx), "before {key}");
        press_settled(cx, key);
        settle_popup(cx);
        assert_eq!(focused_button(cx).as_deref(), Some("Take pier 4"), "{key}");
        press_settled(cx, "tab");
        assert_eq!(focused_button(cx).as_deref(), Some("Take pier 5"));
        press_settled(cx, "enter");
        settle_popup(cx);
        assert_eq!(seen.pier.take(), 5);
    }
    assert!(trigger_focused(cx) && !is_open(cx));
    assert_eq!(*seen.opened.borrow(), [true, false].repeat(3));
}

#[gpui::test]
fn a_press_anywhere_on_the_box_toggles_it(cx: &mut TestAppContext) {
    let seen = Seen::default();
    let cx = berth(cx, &seen, |selector| selector.label_hidden(true));
    // The padding before the text, and the chevron at the end.
    for x in [4.0, 230.0] {
        click(cx, x, 16.0);
        settle_popup(cx);
        assert!(is_open(cx), "{x}");
        click(cx, x, 16.0);
        settle_popup(cx);
        assert!(!is_open(cx), "{x}");
        assert!(trigger_focused(cx), "{x}");
    }
    assert_eq!(*seen.opened.borrow(), [true, false, true, false]);
}

#[gpui::test]
fn escape_and_a_press_outside_close_it(cx: &mut TestAppContext) {
    let seen = Seen::default();
    let cx = berth(cx, &seen, |selector| selector.label_hidden(true));
    click(cx, 4.0, 16.0);
    settle_popup(cx);
    press_settled(cx, "escape");
    settle_popup(cx);
    assert!(!is_open(cx) && trigger_focused(cx));
    click(cx, 4.0, 16.0);
    settle_popup(cx);
    click(cx, 600.0, 400.0);
    settle_popup(cx);
    assert!(!is_open(cx));
    assert_eq!(*seen.opened.borrow(), [true, false, true, false]);
}

#[gpui::test]
fn a_disabled_one_stays_closed(cx: &mut TestAppContext) {
    let seen = Seen::default();
    let cx = berth(cx, &seen, |selector| {
        selector
            .label_hidden(true)
            .disabled(true)
            .default_open(true)
    });
    settle_popup(cx);
    click(cx, 4.0, 16.0);
    settle_popup(cx);
    assert!(!is_open(cx));
    press_settled(cx, "down");
    press_settled(cx, "enter");
    settle_popup(cx);
    assert!(!is_open(cx));
    assert!(seen.opened.borrow().is_empty());
}

#[gpui::test]
fn the_app_can_hold_it_open(cx: &mut TestAppContext) {
    let seen = Seen::default();
    let cx = berth(cx, &seen, |selector| selector.open(true));
    settle_popup(cx);
    press_settled(cx, "escape");
    settle_popup(cx);
    assert!(is_open(cx));
    assert_eq!(*seen.opened.borrow(), [false]);
}

#[gpui::test]
fn the_trigger_says_what_it_opens(cx: &mut TestAppContext) {
    let cx = berth(cx, &Seen::default(), |selector| {
        selector.required(true).default_open(true)
    });
    settle_popup(cx);
    let trigger = written_node(cx, "Berth");
    assert_eq!(
        trigger.has_popup(),
        Some(gpui::accesskit::HasPopup::Dialog),
        "{trigger:?}"
    );
    assert!(trigger.is_required());
}
