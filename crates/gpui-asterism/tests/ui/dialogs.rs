//! `Dialog` and `AlertDialog`.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui_asterism::{
    ActiveTheme as _, AlertDialog, AnyElement, Button, ColorExt as _, Dialog, DialogHeader,
    DialogPosition, DialogPurpose, InteractiveElement as _, IntoElement, Layout, LayoutContent,
    LayoutPanel, List, ListItem, Modifiers, MouseButton, ParentElement as _, Popover, ScrollDelta,
    ScrollEvent, StatefulInteractiveElement as _, Styled as _, TestAppContext, Text, ToastOptions,
    ToastType, ToastViewport, VisualTestContext, div, point, prelude::FluentBuilder as _, px,
    show_toast, test::TestQueryExt as _,
};

use crate::common::*;

#[gpui::test]
fn dialog_dismissal_follows_its_purpose(cx: &mut TestAppContext) {
    for (purpose, escape, backdrop) in [
        (DialogPurpose::Info, true, true),
        (DialogPurpose::Form, true, false),
        (DialogPurpose::Required, false, false),
    ] {
        let open = Rc::new(Cell::new(true));
        let requests = Rc::new(RefCell::new(Vec::new()));
        let cx = mount_in_root(cx, dialog(&open, &requests, purpose, false));
        activate(cx);
        cx.update(|window, cx| window.draw(cx).clear(cx));
        press(cx, "escape");
        assert_eq!(open.get(), !escape, "{purpose:?}: Escape");
        open.set(true);
        cx.update(|window, cx| window.draw(cx).clear(cx));
        click(cx, 2.0, 299.0);
        assert_eq!(
            open.get(),
            !backdrop,
            "{purpose:?}: a click on the backdrop"
        );
        open.set(true);
        cx.update(|window, cx| window.draw(cx).clear(cx));
        press(cx, "enter");
        assert!(open.get(), "{purpose:?}: Enter does not close a dialog");
        let expected: Vec<bool> = [escape, backdrop]
            .into_iter()
            .filter(|&closed| closed)
            .map(|_| false)
            .collect();
        assert_eq!(*requests.borrow(), expected, "{purpose:?}");
    }
}

#[gpui::test]
fn enter_presses_the_focused_button_in_a_dialog(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(true));
    let requests = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, dialog(&open, &requests, DialogPurpose::Info, true));
    activate(cx);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    // The header's close button is the dialog's one tab stop.
    press(cx, "tab");
    press(cx, "enter");
    assert!(!open.get(), "Enter on the close button closes it");
    assert_eq!(*requests.borrow(), [false]);
}

#[gpui::test]
fn a_dialog_traps_focus_and_gives_it_back(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(false));
    let requests = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, dialog(&open, &requests, DialogPurpose::Info, true));
    activate(cx);
    press(cx, "tab");
    press(cx, "enter");
    assert!(open.get(), "the focused opener opens it");
    cx.update(|window, cx| window.draw(cx).clear(cx));
    // Focus moved into the dialog; Tab stays inside, on its close button.
    press(cx, "tab");
    press(cx, "tab");
    press(cx, "space");
    assert!(!open.get(), "the header's close button closes it");
    assert_eq!(*requests.borrow(), [false]);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    press(cx, "enter");
    assert!(open.get(), "focus went back to the opener");
}

/// A dialog that the page removes to close it, holding a popover and a
/// button that goes away when pressed.
fn removable_dialog(open: &Rc<Cell<bool>>) -> impl Fn() -> AnyElement + 'static {
    let open = open.clone();
    let has_button = Rc::new(Cell::new(true));
    move || {
        let (opens, closes) = (open.clone(), open.clone());
        let goes = has_button.clone();
        div()
            .size_full()
            .child(Button::new("opener", "Open").on_click(move |_, _, _| opens.set(true)))
            .when(open.get(), |this| {
                this.child(
                    Dialog::new("dialog")
                        .open(true)
                        .width(px(200.0))
                        .on_open_change(move |open, _, _| closes.set(*open))
                        .child(
                            Popover::new("popover", Button::new("more", "More"))
                                .content(Button::new("details", "Details")),
                        )
                        .when(has_button.get(), |this| {
                            this.child(Button::new("once", "Once").on_click(move |_, _, _| {
                                goes.set(false);
                            }))
                        }),
                )
            })
            .child(ToastViewport::new())
            .into_any_element()
    }
}

#[gpui::test]
fn a_backdrop_press_begins_and_ends_there_and_closes_one_layer(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(true));
    let cx = mount_in_root(cx, removable_dialog(&open));
    activate(cx);
    settle(cx);
    let (outside, inside) = (point(px(4.0), px(290.0)), center_of_label(cx, "Once"));
    let inside = point(px(inside.0), px(inside.1 + 24.0));
    for (from, to) in [(inside, outside), (outside, inside)] {
        cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
        settle(cx);
        assert!(open.get(), "a press from {from:?} to {to:?}");
    }
    let (x, y) = center_of_label(cx, "More");
    click(cx, x, y);
    settle(cx);
    let popovers = |cx: &mut VisualTestContext| {
        cx.update(|window, _| window.find_all_by_label("Details").len())
    };
    assert_eq!(popovers(cx), 1);
    click(cx, 4.0, 290.0);
    settle(cx);
    assert_eq!(popovers(cx), 0, "the first press closes the popover");
    assert!(open.get(), "and leaves the dialog");
    click(cx, 4.0, 290.0);
    assert!(!open.get(), "the next one closes it");
}

#[gpui::test]
fn a_dialog_takes_escape_and_returns_focus_wherever_it_went(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(false));
    let cx = mount_in_root(cx, removable_dialog(&open));
    activate(cx);
    press(cx, "tab");
    for tabs in 0..3 {
        press(cx, "enter");
        settle(cx);
        assert!(open.get());
        for _ in 0..tabs {
            press(cx, "tab");
        }
        press(cx, "escape");
        settle(cx);
        assert!(!open.get());
        let focused = focused_button(cx);
        assert_eq!(focused.as_deref(), Some("Open"), "after {tabs} tabs");
    }

    press(cx, "enter");
    settle(cx);
    let (x, y) = center_of_label(cx, "Once");
    click(cx, x, y);
    settle(cx);
    assert_eq!(focused_button(cx), None, "the focused button is gone");
    press(cx, "escape");
    assert!(!open.get(), "Escape still closes the dialog");
    settle(cx);
    assert_eq!(focused_button(cx).as_deref(), Some("Open"));

    press(cx, "enter");
    settle(cx);
    let error = ToastOptions::new("Offline").kind(ToastType::Error);
    cx.update(|_, cx| show_toast(error, cx));
    settle_toasts(cx);
    press(cx, "f6");
    let dismiss = Some("Dismiss notification");
    assert_eq!(focused_button(cx).as_deref(), dismiss);
    press(cx, "escape");
    assert!(!open.get(), "from a toast too");
}

/// An alert dialog whose open state is `open`, reporting each request to
/// close it into `requests` and counting its actions in `actions`, after a
/// button that opens it.
fn alert_dialog(
    open: &Rc<Cell<bool>>,
    requests: &Rc<RefCell<Vec<bool>>>,
    actions: &Rc<Cell<usize>>,
) -> impl Fn() -> AnyElement + 'static {
    let (open, requests, actions) = (open.clone(), requests.clone(), actions.clone());
    move || {
        let (store, requests, actions) = (open.clone(), requests.clone(), actions.clone());
        let opener = Button::new("opener", "Open").on_click({
            let open = open.clone();
            move |_, _, _| open.set(true)
        });
        div()
            .child(opener)
            .child(
                AlertDialog::new("alert", "Delete file?", "This cannot be undone.", "Delete")
                    .open(open.get())
                    .on_open_change(move |next, _, _| {
                        requests.borrow_mut().push(*next);
                        store.set(*next);
                    })
                    .on_action(move |_, _, _| actions.set(actions.get() + 1)),
            )
            .into_any_element()
    }
}

#[gpui::test]
fn an_alert_dialog_focuses_cancel_and_closes_only_when_asked(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(false));
    let requests = Rc::new(RefCell::new(Vec::new()));
    let actions = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, alert_dialog(&open, &requests, &actions));
    activate(cx);
    press(cx, "tab");
    press(cx, "enter");
    assert!(open.get());
    cx.update(|window, cx| window.draw(cx).clear(cx));
    // Cancel, the least destructive choice, has focus.
    press(cx, "space");
    assert_eq!((open.get(), actions.get()), (false, 0), "Space on Cancel");
    assert_eq!(*requests.borrow(), [false]);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    press(cx, "enter");
    assert!(open.get(), "focus went back to the opener");
    cx.update(|window, cx| window.draw(cx).clear(cx));

    // The action reports, and leaves closing to its handler.
    press(cx, "tab");
    press(cx, "space");
    assert_eq!((open.get(), actions.get()), (true, 1));
    // Neither Enter nor a click on the backdrop closes it; Escape does.
    press(cx, "enter");
    assert_eq!(actions.get(), 2, "Enter presses the focused action");
    click(cx, 2.0, 299.0);
    assert!(open.get(), "a click on the backdrop");
    press(cx, "escape");
    assert!(!open.get());
    assert_eq!(*requests.borrow(), [false, false]);
}

#[gpui::test]
fn a_narrow_alert_dialog_stacks_its_action_above_cancel(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(true));
    let requests = Rc::new(RefCell::new(Vec::new()));
    let actions = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, alert_dialog(&open, &requests, &actions));
    cx.simulate_resize(gpui_asterism::size(px(500.0), px(600.0)));
    activate(cx);
    // The action button's fill spans the dialog's content width.
    let fill = cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        let error = cx.tokens().color.error.hsla();
        window
            .rendered_scene()
            .quads
            .iter()
            .find(|q| q.background.as_solid() == Some(error))
            .map(|q| q.bounds.map(|v| v.0 / scale))
    });
    let fill = fill.expect("the action button paints its fill");
    assert_eq!(fill.size.width, 400.0 - 32.0, "it fills the row");
    let (x, y) = (fill.center().x, fill.center().y);
    click(cx, x, y);
    assert_eq!(actions.get(), 1, "the action is first");
    // Cancel is a gap below it.
    click(cx, x, y + 40.0);
    assert_eq!(*requests.borrow(), [false]);
}

/// Where the dialog's surface is painted, at whatever opacity: the last quad
/// in its color, since the dialog paints above the page.
fn dialog_surface(cx: &mut VisualTestContext) -> Option<(f32, f32)> {
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let surface = cx.tokens().color.background_surface.hsla();
        let scale = window.scale_factor();
        window.rendered_scene().quads.iter().rev().find_map(|q| {
            let color = q.background.as_solid()?;
            let same = (color.h - surface.h).abs() < 1e-4
                && (color.s - surface.s).abs() < 1e-4
                && (color.l - surface.l).abs() < 1e-4;
            same.then(|| (q.bounds.origin.x.0 / scale, q.bounds.origin.y.0 / scale))
        })
    })
}

/// The dialog's surface a moment after it opens and once it settles.
fn dialog_entrance(cx: &mut VisualTestContext) -> ((f32, f32), (f32, f32)) {
    let medium_max = cx.update(|_, cx| cx.tokens().motion.duration.medium_max.as_millis() as u64);
    wait(cx, 10);
    let start = dialog_surface(cx).expect("open");
    wait(cx, medium_max);
    let end = dialog_surface(cx).expect("open");
    (start, end)
}

#[gpui::test]
fn a_dialog_slides_in_from_the_control_that_opened_it(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(false));
    let requests = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, dialog(&open, &requests, DialogPurpose::Info, false));
    activate(cx);
    press(cx, "tab");
    press(cx, "enter");
    assert!(open.get());
    // The opener sits at the window's top-left corner, so the dialog comes
    // from up and left of its place, at most 16px away (`getDialogDirection`).
    let ((x0, y0), (x1, y1)) = dialog_entrance(cx);
    assert!(
        x0 < x1 && y0 < y1,
        "from the opener: ({x0}, {y0}) to ({x1}, {y1})"
    );
    assert!(((x1 - x0).powi(2) + (y1 - y0).powi(2)).sqrt() <= 16.5);
}

#[gpui::test]
fn a_dialog_without_an_opener_rises_from_below(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(false));
    let requests = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, dialog(&open, &requests, DialogPurpose::Info, false));
    activate(cx);
    // Keyboard input with nothing focused: no control and no pointer opened it.
    press(cx, "escape");
    open.set(true);
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
    let ((x0, y0), (x1, y1)) = dialog_entrance(cx);
    assert_eq!(x0, x1);
    assert!(y0 > y1 && y0 - y1 <= 16.5, "from below: {y0} to {y1}");
}

#[gpui::test]
fn a_positioned_dialog_rests_at_its_offsets(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        Dialog::new("dialog")
            .open(true)
            .width(px(200.0))
            .position(DialogPosition {
                top: Some(px(40.0)),
                end: Some(px(32.0)),
                ..DialogPosition::default()
            })
            .child(Text::new("Saved."))
            .into_any_element()
    });
    let (_, end) = dialog_entrance(cx);
    let width = cx.update(|window, _| f32::from(window.viewport_size().width));
    assert_eq!(end, (width - 32.0 - 200.0, 40.0));
}

#[gpui::test]
fn an_inline_dialog_draws_in_place_and_is_no_modal(cx: &mut TestAppContext) {
    let requests = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let requests = requests.clone();
        move || {
            let requests = requests.clone();
            div()
                .pt(px(50.0))
                .child(
                    Dialog::new("dialog")
                        .open(true)
                        .inline(true)
                        .on_open_change(move |open, _, _| requests.borrow_mut().push(*open))
                        .child(Text::new("A preview.")),
                )
                .into_any_element()
        }
    });
    activate(cx);
    // No entrance: it is in place on the first frame.
    assert_eq!(dialog_surface(cx), Some((0.0, 50.0)));
    let focused = cx.update(|window, cx| window.focused(cx).is_some());
    assert!(!focused, "it takes no focus");
    press(cx, "escape");
    click(cx, 600.0, 400.0);
    assert!(requests.borrow().is_empty(), "nothing dismisses it");
}

#[gpui::test]
fn a_dialog_opened_by_the_pointer_comes_from_it(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(false));
    let cx = mount(cx, {
        let open = open.clone();
        move || {
            let on_click = open.clone();
            div()
                .id("page")
                .size_full()
                .on_click(move |_, _, _| on_click.set(true))
                .child(
                    Dialog::new("dialog")
                        .open(open.get())
                        .child(Text::new("Saved.")),
                )
                .into_any_element()
        }
    });
    // The page is the window's top-left 300px, so a click at its far
    // corner is still up and left of the window's center.
    click(cx, 290.0, 290.0);
    assert!(open.get());
    let ((x0, y0), (x1, y1)) = dialog_entrance(cx);
    assert!(
        x0 < x1 && y0 < y1,
        "from the pointer: ({x0}, {y0}) to ({x1}, {y1})"
    );
    // Along the line from the pointer to the window's center (the start is
    // a frame into the entrance, and the offset is rounded to pixels).
    let viewport = cx.update(|window, _| window.viewport_size());
    let (dx, dy) = (
        f32::from(viewport.width) / 2.0 - 290.0,
        f32::from(viewport.height) / 2.0 - 290.0,
    );
    let (along, expected) = ((x1 - x0) / (y1 - y0), dx / dy);
    assert!(
        (along / expected - 1.0).abs() < 0.1,
        "along the line from the pointer to the center: {along} for {expected}"
    );
}

/// A settings dialog: a Layout with a header, a navigation panel and a list
/// of pages, taller than the window.
fn settings_dialog(
    open: &Rc<Cell<bool>>,
    max_height: Option<f32>,
) -> impl Fn() -> AnyElement + 'static {
    let open = open.clone();
    move || {
        let store = open.clone();
        let dismiss = open.clone();
        let mut dialog = Dialog::new("settings-dialog")
            .open(open.get())
            .aria_label("Settings dialog")
            .on_open_change(move |next, _, _| store.set(*next));
        if let Some(height) = max_height {
            dialog = dialog.max_height(px(height));
        }
        dialog
            .child(
                Layout::new()
                    .header(
                        DialogHeader::new("settings-header", "Preferences")
                            .has_divider(true)
                            .on_open_change(move |_, _, _| dismiss.set(false)),
                    )
                    .start(
                        LayoutPanel::new().width(px(140.0)).has_divider(true).child(
                            List::new("settings-nav").items([
                                ListItem::new("general", "General")
                                    .selected(true)
                                    .on_click(|_, _, _| {}),
                                ListItem::new("account", "Account").on_click(|_, _, _| {}),
                            ]),
                        ),
                    )
                    .content(LayoutContent::new().label("Pages").child(
                        List::new("settings-pages").items((1..=30usize).map(|i| {
                            ListItem::new(("page", i), format!("Row {i}")).on_click(|_, _, _| {})
                        })),
                    )),
            )
            .into_any_element()
    }
}

/// The dialog's surface: its background box.
fn settings_surface(cx: &mut VisualTestContext) -> gpui_asterism::Bounds<f32> {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        let surface = cx.tokens().color.background_surface.hsla();
        window
            .rendered_scene()
            .quads
            .iter()
            .rev()
            .find_map(|q| {
                let fill = q.background.as_solid()?;
                let same = (fill.h - surface.h).abs() < 1e-4
                    && (fill.s - surface.s).abs() < 1e-4
                    && (fill.l - surface.l).abs() < 1e-4;
                same.then(|| q.bounds.map(|v| v.0 / scale))
            })
            .expect("the dialog's surface paints")
    })
}

#[gpui::test]
fn a_settings_dialog_scrolls_its_content_under_a_fixed_header(cx: &mut TestAppContext) {
    for max_height in [None, Some(240.0)] {
        let open = Rc::new(Cell::new(true));
        let cx = mount_in_root(cx, settings_dialog(&open, max_height));
        cx.simulate_resize(gpui_asterism::size(px(800.0), px(600.0)));
        activate(cx);
        wait(cx, 500);
        settle(cx);
        let max = max_height.unwrap_or(600.0 * 0.75);
        let surface = settings_surface(cx);
        assert!(
            (surface.size.height - max).abs() <= 1.0,
            "max height {max_height:?}: surface is {surface:?}"
        );
        let close = cx.update(|window, _| window.find_by_label("Close").bounds());
        let general = cx.update(|window, _| window.find_by_label("General").bounds());
        let first = cx.update(|window, _| window.find_by_label("Row 1").bounds());
        let last = cx.update(|window, _| window.find_by_label("Row 30").bounds());
        assert!(
            f32::from(first.top()) >= surface.top() && f32::from(first.top()) < surface.bottom(),
            "the first row starts inside the dialog: {first:?} in {surface:?}"
        );
        assert!(
            f32::from(last.bottom()) > surface.bottom(),
            "the last row starts below the dialog: {last:?} in {surface:?}"
        );

        // Scroll the content to its end from a point inside it.
        let at = point(
            px(surface.origin.x + surface.size.width / 2.0),
            px(surface.origin.y + surface.size.height - 40.0),
        );
        for _ in 0..40 {
            cx.simulate_event(ScrollEvent {
                position: at,
                delta: ScrollDelta::Pixels(point(px(0.0), px(-200.0))),
                ..Default::default()
            });
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }
        settle(cx);

        let after = settings_surface(cx);
        assert_eq!(after, surface, "the dialog keeps its place and height");
        assert_eq!(
            cx.update(|window, _| window.find_by_label("Close").bounds()),
            close,
            "the header stays put"
        );
        assert_eq!(
            cx.update(|window, _| window.find_by_label("General").bounds()),
            general,
            "the navigation panel stays put"
        );
        let last = cx.update(|window, _| window.find_by_label("Row 30").bounds());
        assert!(
            last.top() < last.bottom()
                && f32::from(last.top()) >= surface.top()
                && f32::from(last.bottom()) <= surface.bottom(),
            "the last row scrolled fully into the dialog: {last:?} in {surface:?}"
        );
        assert!(
            cx.update(|window, _| window.find_by_label("Row 30").visible()),
            "the last row shows"
        );
        let first = cx.update(|window, _| window.find_by_label("Row 1").bounds());
        assert!(
            first.bottom() <= last.top(),
            "the content scrolled: the first row moved above the last"
        );
        assert!(open.get(), "nothing asked to close it");
    }
}
