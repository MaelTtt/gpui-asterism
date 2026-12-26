//! `Drawer`.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui_asterism::{
    AnyElement, Button, DialogPurpose, Drawer, DrawerHeader, IntoElement, ParentElement as _,
    TestAppContext, Text, Window, div, prelude::FluentBuilder as _, px,
};

use crate::common::*;

/// A drawer whose open state is `open`, reporting each request to close it
/// into `requests`, after a button that opens it and counts its presses in
/// `presses`. `configure` sets the drawer up.
fn drawer(
    open: &Rc<Cell<bool>>,
    requests: &Rc<RefCell<Vec<bool>>>,
    presses: &Rc<Cell<usize>>,
    configure: impl Fn(Drawer) -> Drawer + 'static,
) -> impl Fn() -> AnyElement + 'static {
    let (open, requests, presses) = (open.clone(), requests.clone(), presses.clone());
    move || {
        let (store, requests) = (open.clone(), requests.clone());
        let report = move |next: &bool, _: &mut Window, _: &mut gpui_asterism::App| {
            requests.borrow_mut().push(*next);
            store.set(*next);
        };
        let opener = Button::new("opener", "Open").on_click({
            let (open, presses) = (open.clone(), presses.clone());
            move |_, _, _| {
                presses.set(presses.get() + 1);
                open.set(true);
            }
        });
        let close = report.clone();
        div()
            .child(opener)
            .child(configure(
                Drawer::new("drawer", "Details")
                    .open(open.get())
                    .on_open_change(report)
                    .child(
                        DrawerHeader::new("header", "web-01")
                            .on_open_change(move |next, window, cx| close(next, window, cx)),
                    )
                    .child(Text::new("Healthy since this morning.")),
            ))
            .into_any_element()
    }
}

#[gpui::test]
fn drawer_dismissal_follows_its_purpose(cx: &mut TestAppContext) {
    for (purpose, escape, scrim) in [
        (DialogPurpose::Info, true, true),
        (DialogPurpose::Form, true, false),
        (DialogPurpose::Required, false, false),
    ] {
        let open = Rc::new(Cell::new(true));
        let requests = Rc::new(RefCell::new(Vec::new()));
        let presses = Rc::new(Cell::new(0));
        let cx = mount_in_root(
            cx,
            drawer(&open, &requests, &presses, move |d| d.purpose(purpose)),
        );
        cx.simulate_resize(gpui_asterism::size(px(1000.0), px(600.0)));
        activate(cx);
        press(cx, "escape");
        assert_eq!(open.get(), !escape, "{purpose:?}: Escape");
        open.set(true);
        cx.update(|window, cx| window.draw(cx).clear(cx));
        click(cx, 20.0, 300.0);
        assert_eq!(open.get(), !scrim, "{purpose:?}: a click on the scrim");
        assert_eq!(presses.get(), 0, "{purpose:?}: the scrim holds the page");
        open.set(true);
        cx.update(|window, cx| window.draw(cx).clear(cx));
        click(cx, 800.0, 300.0);
        press(cx, "enter");
        assert!(
            open.get(),
            "{purpose:?}: a click inside or Enter does not close it"
        );
        let expected: Vec<bool> = [escape, scrim]
            .into_iter()
            .filter(|&closed| closed)
            .map(|_| false)
            .collect();
        assert_eq!(*requests.borrow(), expected, "{purpose:?}");
    }
}

#[gpui::test]
fn an_open_drawer_given_its_scrim_takes_focus(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(false));
    let scrim = Rc::new(Cell::new(false));
    let cx = mount_in_root(cx, {
        let scrim = scrim.clone();
        drawer(&open, &Rc::default(), &Rc::default(), move |d| {
            d.has_scrim(scrim.get())
        })
    });
    cx.simulate_resize(gpui_asterism::size(px(1000.0), px(600.0)));
    activate(cx);
    click(cx, 20.0, 15.0);
    wait(cx, 1000);
    settle(cx);
    assert!(open.get());
    assert_eq!(focused_node(cx).as_deref(), Some("Open"));
    scrim.set(true);
    cx.update(|window, _| window.refresh());
    settle(cx);
    settle(cx);
    assert_ne!(focused_node(cx).as_deref(), Some("Open"));
    press_settled(cx, "escape");
    assert!(!open.get());
    assert_eq!(focused_node(cx).as_deref(), Some("Open"));
}

#[gpui::test]
fn a_drawer_takes_focus_slides_out_and_gives_it_back(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(false));
    let requests = Rc::new(RefCell::new(Vec::new()));
    let presses = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, drawer(&open, &requests, &presses, |d| d));
    cx.simulate_resize(gpui_asterism::size(px(1000.0), px(600.0)));
    activate(cx);
    assert_eq!(drawer_panel(cx), None, "a closed drawer draws nothing");
    press(cx, "tab");
    press(cx, "enter");
    assert!(open.get(), "the focused opener opens it");
    wait(cx, 1000);
    let panel = drawer_panel(cx).expect("the open drawer's panel");
    assert_eq!(
        (panel.origin.x + panel.size.width, panel.size.width),
        (1000.0, 400.0),
        "400 pixels wide at the end edge"
    );
    // Focus moved in; Tab stays inside, on the header's close button.
    press(cx, "tab");
    press(cx, "tab");
    press(cx, "space");
    assert!(!open.get(), "the header's close button closes it");
    assert_eq!(*requests.borrow(), [false]);
    wait(cx, 100);
    let sliding = drawer_panel(cx).expect("it slides out before it goes");
    assert!(sliding.origin.x > 600.0, "partway out: {sliding:?}");
    wait(cx, 1000);
    assert_eq!(drawer_panel(cx), None, "gone once out");
    press(cx, "enter");
    assert_eq!(presses.get(), 2, "focus went back to the opener");
}

#[gpui::test]
fn a_drawer_without_a_scrim_leaves_the_page_usable(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(false));
    let requests = Rc::new(RefCell::new(Vec::new()));
    let presses = Rc::new(Cell::new(0));
    let cx = mount_in_root(
        cx,
        drawer(&open, &requests, &presses, |d| d.has_scrim(false)),
    );
    cx.simulate_resize(gpui_asterism::size(px(1000.0), px(600.0)));
    activate(cx);
    press(cx, "tab");
    press(cx, "enter");
    assert!(open.get());
    wait(cx, 1000);
    // Focus stayed on the opener, and the page still takes clicks.
    press(cx, "enter");
    click(cx, 20.0, 16.0);
    assert_eq!(presses.get(), 3);
    assert!(open.get());
    // A click inside the panel stays there.
    click(cx, 990.0, 300.0);
    assert_eq!(presses.get(), 3);
    // Escape from the page closes it.
    press(cx, "escape");
    assert!(!open.get(), "Escape with focus on the page");
    assert_eq!(*requests.borrow(), [false]);
    // And from inside it.
    open.set(true);
    wait(cx, 1000);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    press(cx, "tab");
    // The focused close button's tooltip is the top layer: the first
    // Escape hides it.
    press(cx, "escape");
    assert!(open.get(), "Escape hides the close button's tooltip first");
    press(cx, "escape");
    assert!(!open.get(), "Escape with focus inside");
    assert_eq!(*requests.borrow(), [false, false]);
}

#[gpui::test]
fn a_required_drawer_without_a_scrim_takes_escape_without_closing(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(true));
    let requests = Rc::new(RefCell::new(Vec::new()));
    let presses = Rc::new(Cell::new(0));
    let cx = mount_in_root(
        cx,
        drawer(&open, &requests, &presses, |d| {
            d.has_scrim(false).purpose(DialogPurpose::Required)
        }),
    );
    activate(cx);
    press(cx, "escape");
    assert!(open.get());
    assert!(requests.borrow().is_empty());
}

#[gpui::test]
fn a_narrow_drawer_leaves_the_page_showing(cx: &mut TestAppContext) {
    for (width, full, expected) in [
        (None, false, 400.0),
        (Some(600.0), false, 444.0),
        (Some(600.0), true, 500.0),
    ] {
        let open = Rc::new(Cell::new(true));
        let requests = Rc::new(RefCell::new(Vec::new()));
        let presses = Rc::new(Cell::new(0));
        let cx = mount_in_root(
            cx,
            drawer(&open, &requests, &presses, move |d| {
                d.when_some(width, |d, w| d.width(px(w)))
                    .full_width_on_mobile(full)
            }),
        );
        cx.simulate_resize(gpui_asterism::size(px(500.0), px(600.0)));
        wait(cx, 1000);
        let panel = drawer_panel(cx).expect("the panel");
        assert_eq!(panel.size.width, expected, "{width:?}, full width {full}");
    }
}

#[gpui::test]
fn a_start_drawer_rests_on_the_start_edge(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(true));
    let requests = Rc::new(RefCell::new(Vec::new()));
    let presses = Rc::new(Cell::new(0));
    let cx = mount_in_root(
        cx,
        drawer(&open, &requests, &presses, |d| {
            d.side(gpui_asterism::DrawerSide::Start)
        }),
    );
    cx.simulate_resize(gpui_asterism::size(px(1000.0), px(600.0)));
    wait(cx, 1000);
    let panel = drawer_panel(cx).expect("the panel");
    assert_eq!((panel.origin.x, panel.size.width), (0.0, 400.0));
}
