//! `Collapsible` and `CollapsibleGroup`.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui_asterism::{
    AnyElement, Button, Collapsible, CollapsibleGroup, CollapsibleGroupType, IntoElement,
    ParentElement as _, SharedString, TestAppContext, VisualTestContext, div,
};

use crate::common::*;

#[gpui::test]
fn collapsible_toggles_its_content_unless_disabled(cx: &mut TestAppContext) {
    let reports = Rc::new(RefCell::new(Vec::new()));
    let disabled = Rc::new(Cell::new(false));
    let cx = mount_in_root(cx, {
        let (reports, disabled) = (reports.clone(), disabled.clone());
        move || {
            let reports = reports.clone();
            Collapsible::new("shipping", "Shipping")
                .disabled(disabled.get())
                .on_open_change(move |open, _, _| reports.borrow_mut().push(*open))
                .child(marker(41.0))
                .into_any_element()
        }
    });
    assert!(shows_block(cx, 41.0), "it starts open");
    click(cx, 10.0, 10.0);
    assert!(!shows_block(cx, 41.0), "a click on the trigger closes it");
    press(cx, "tab");
    press(cx, "enter");
    assert!(
        shows_block(cx, 41.0),
        "Enter on the focused trigger opens it"
    );
    assert_eq!(*reports.borrow(), [false, true]);

    disabled.set(true);
    click(cx, 10.0, 10.0);
    assert!(shows_block(cx, 41.0), "a disabled trigger does nothing");
    assert_eq!(reports.borrow().len(), 2);
}

#[gpui::test]
fn closing_a_collapsible_brings_focus_back_from_its_content(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(true));
    let cx = mount_in_root(cx, {
        let open = open.clone();
        move || {
            div()
                .child(
                    Collapsible::new("shipping", "Shipping")
                        .open(open.get())
                        .child(Button::new("track", "Track")),
                )
                .child(Button::new("after", "After"))
                .into_any_element()
        }
    });
    activate(cx);
    let set = |cx: &mut VisualTestContext, to: bool| {
        open.set(to);
        cx.update(|window, _| window.refresh());
        settle(cx);
        focused_label(cx)
    };
    press_settled(cx, "tab");
    press_settled(cx, "tab");
    assert_eq!(focused_label(cx).as_deref(), Some("Track"));
    assert_eq!(set(cx, false).as_deref(), Some("Shipping"));
    // Focus elsewhere stays there.
    assert_eq!(set(cx, true).as_deref(), Some("Shipping"));
    press_settled(cx, "tab");
    press_settled(cx, "tab");
    assert_eq!(set(cx, false).as_deref(), Some("After"));
}

#[gpui::test]
fn a_disabled_collapsible_brings_focus_back_too(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(true));
    let cx = mount_in_root(cx, {
        let open = open.clone();
        move || {
            Collapsible::new("shipping", "Shipping")
                .disabled(true)
                .open(open.get())
                .child(Button::new("track", "Track"))
                .into_any_element()
        }
    });
    activate(cx);
    press_settled(cx, "tab");
    assert_eq!(focused_label(cx).as_deref(), Some("Track"));
    open.set(false);
    cx.update(|window, _| window.refresh());
    settle(cx);
    assert_eq!(focused_label(cx).as_deref(), Some("Shipping"));
}

#[gpui::test]
fn controlled_collapsible_only_reports(cx: &mut TestAppContext) {
    let reports = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(cx, {
        let reports = reports.clone();
        move || {
            let reports = reports.clone();
            Collapsible::new("shipping", "Shipping")
                .open(false)
                .on_open_change(move |open, _, _| reports.borrow_mut().push(*open))
                .child(marker(41.0))
                .into_any_element()
        }
    });
    assert!(!shows_block(cx, 41.0));
    click(cx, 10.0, 10.0);
    assert!(!shows_block(cx, 41.0), "the caller keeps it closed");
    assert_eq!(*reports.borrow(), [true]);
}

fn faq(
    kind: CollapsibleGroupType,
    reports: &Rc<RefCell<Vec<Vec<SharedString>>>>,
) -> impl Fn() -> AnyElement + 'static {
    let reports = reports.clone();
    move || {
        let reports = reports.clone();
        CollapsibleGroup::new("faq")
            .kind(kind)
            .default_value([SharedString::from("a")])
            .on_change(move |open, _, _| reports.borrow_mut().push(open.to_vec()))
            .child(
                Collapsible::new("a", "Shipping")
                    .value("a")
                    .child(marker(41.0)),
            )
            .child(
                Collapsible::new("b", "Returns")
                    .value("b")
                    .child(marker(42.0)),
            )
            .child(Collapsible::new("c", "Warranty").child(marker(43.0)))
            .into_any_element()
    }
}

#[gpui::test]
fn a_single_collapsible_group_keeps_one_item_open(cx: &mut TestAppContext) {
    let reports = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, faq(CollapsibleGroupType::Single, &reports));
    assert!(shows_block(cx, 41.0) && !shows_block(cx, 42.0));
    assert!(shows_block(cx, 43.0), "an unvalued item opens on its own");
    press(cx, "tab");
    press(cx, "tab");
    press(cx, "enter");
    assert!(!shows_block(cx, 41.0), "opening one closes the other");
    assert!(shows_block(cx, 42.0) && shows_block(cx, 43.0));
    press(cx, "enter");
    assert!(!shows_block(cx, 42.0), "the open one closes again");
    assert_eq!(
        *reports.borrow(),
        [vec![SharedString::from("b")], Vec::new()]
    );
}

#[gpui::test]
fn a_multiple_collapsible_group_opens_items_together(cx: &mut TestAppContext) {
    let reports = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, faq(CollapsibleGroupType::Multiple, &reports));
    press(cx, "tab");
    press(cx, "tab");
    press(cx, "enter");
    assert!(shows_block(cx, 41.0) && shows_block(cx, 42.0));
    press(cx, "tab");
    press(cx, "enter");
    assert!(!shows_block(cx, 43.0), "the unvalued item toggles alone");
    assert!(shows_block(cx, 41.0) && shows_block(cx, 42.0));
    assert_eq!(
        *reports.borrow(),
        [vec![SharedString::from("a"), SharedString::from("b")]]
    );
}
