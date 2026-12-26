//! `Banner` and toasts.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui_asterism::{
    ActiveTheme as _, Banner, BannerStatus, Button, ColorExt as _, Context, IntoElement,
    ParentElement as _, Render, Styled as _, TestAppContext, Text, ToastCollisionBehavior,
    ToastDismissReason, ToastOptions, ToastType, ToastViewport, VisualTestContext, Window, div,
    show_toast, test::TestQueryExt as _,
};

use crate::common::*;

/// The toasts a viewport shows: one close button each.
fn shown_toasts(cx: &mut VisualTestContext) -> usize {
    cx.update(|window, _| window.find_all_by_label("Dismiss notification").len())
}

#[gpui::test]
fn a_shown_toast_hides_itself_unless_held_and_its_close_button_dismisses_it(
    cx: &mut TestAppContext,
) {
    let cx = mount(cx, || div().child(ToastViewport::new()).into_any_element());
    activate(cx);
    let hidden = Rc::new(RefCell::new(Vec::new()));
    let on_hide = |hidden: &Rc<RefCell<Vec<ToastDismissReason>>>| {
        let hidden = hidden.clone();
        move |reason: &ToastDismissReason, _: &mut Window, _: &mut gpui_asterism::App| {
            hidden.borrow_mut().push(*reason);
        }
    };

    // An info toast hides itself after its five seconds.
    let options = ToastOptions::new("Draft saved").on_hide(on_hide(&hidden));
    cx.update(|_, cx| show_toast(options, cx));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(shown_toasts(cx), 1);
    wait(cx, 4_000);
    assert!(hidden.borrow().is_empty(), "still showing at four seconds");
    wait(cx, 1_500);
    assert_eq!(*hidden.borrow(), [ToastDismissReason::Auto]);
    settle_toasts(cx);
    assert_eq!(shown_toasts(cx), 0, "gone once it has faded out");

    // The pointer over it holds the timer; leaving resumes it.
    let options = ToastOptions::new("Message sent").on_hide(on_hide(&hidden));
    cx.update(|_, cx| show_toast(options, cx));
    settle_toasts(cx);
    let close = cx.update(|window, _| window.find_by_label("Dismiss notification").bounds());
    let card = (
        f32::from(close.origin.x) - 100.0,
        f32::from(close.center().y),
    );
    hover(cx, card.0, card.1);
    wait(cx, 10_000);
    assert_eq!(hidden.borrow().len(), 1, "held under the pointer");
    hover(cx, 1.0, 1.0);
    wait(cx, 6_000);
    assert_eq!(hidden.borrow().len(), 2, "resumed once the pointer left");
    settle_toasts(cx);

    // An error toast stays until its close button dismisses it.
    let options = ToastOptions::new("Couldn't send the message")
        .kind(ToastType::Error)
        .on_hide(on_hide(&hidden));
    cx.update(|_, cx| show_toast(options, cx));
    settle_toasts(cx);
    wait(cx, 30_000);
    assert_eq!(shown_toasts(cx), 1, "an error toast stays");
    let close = center_of_label(cx, "Dismiss notification");
    click(cx, close.0, close.1);
    assert_eq!(hidden.borrow().last(), Some(&ToastDismissReason::Manual));
    settle_toasts(cx);
    assert_eq!(shown_toasts(cx), 0);
}

/// A view that hears its toasts leave with `cx.listener`.
struct Notifying {
    left: Vec<(ToastDismissReason, gpui::WindowId)>,
}

impl Render for Notifying {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        div().child(ToastViewport::new())
    }
}

#[gpui::test]
fn a_view_hears_its_toast_leave_in_the_window_that_shows_it(cx: &mut TestAppContext) {
    cx.update(gpui_asterism::init);
    // Another window, without toasts, opened before and one after.
    cx.add_window(|_, _| Listening { heard: Vec::new() });
    let (view, cx) = cx.add_window_view(|_, _| Notifying { left: Vec::new() });
    cx.cx.add_window(|_, _| Listening { heard: Vec::new() });
    let show = |cx: &mut VisualTestContext| {
        let toast = view.update_in(cx, |_, _, cx| {
            let options = ToastOptions::new("Saved").on_hide(cx.listener(
                |this: &mut Notifying, reason: &ToastDismissReason, window, _| {
                    this.left
                        .push((*reason, window.window_handle().window_id()));
                },
            ));
            show_toast(options, cx)
        });
        settle_toasts(cx);
        toast
    };
    let here = cx.update(|window, _| window.window_handle().window_id());

    // From outside a window, from inside the one it is in, and by itself.
    let toast = show(cx);
    cx.cx.update(|cx| toast.dismiss(cx));
    settle_toasts(cx);
    let toast = show(cx);
    view.update_in(cx, |_, _, cx| toast.dismiss(cx));
    settle_toasts(cx);
    activate(cx);
    show(cx);
    wait(cx, 6_000);
    let left = view.read_with(cx, |view, _| view.left.clone());
    assert_eq!(
        left,
        [
            (ToastDismissReason::Manual, here),
            (ToastDismissReason::Manual, here),
            (ToastDismissReason::Auto, here),
        ]
    );
}

#[gpui::test]
fn toasts_with_one_id_share_a_place_and_f6_reaches_the_newest(cx: &mut TestAppContext) {
    let cx = mount(cx, || div().child(ToastViewport::new()).into_any_element());
    cx.update(|_, cx| {
        show_toast(ToastOptions::new("Syncing 1 file").unique_id("sync"), cx);
        show_toast(ToastOptions::new("Syncing 2 files").unique_id("sync"), cx);
        show_toast(
            ToastOptions::new("Syncing 3 files")
                .unique_id("sync")
                .collision_behavior(ToastCollisionBehavior::Ignore),
            cx,
        );
    });
    settle_toasts(cx);
    assert_eq!(
        shown_toasts(cx),
        1,
        "an overwrite replaces, an ignore drops"
    );

    let handle = cx.update(|_, cx| show_toast(ToastOptions::new("Copied"), cx));
    settle_toasts(cx);
    assert_eq!(shown_toasts(cx), 2);

    cx.update(|_, cx| handle.dismiss(cx));
    settle_toasts(cx);
    assert_eq!(shown_toasts(cx), 1, "a handle dismisses its toast");

    // F6 moves focus to the newest toast's first control, its close button
    // here, which Space presses.
    cx.update(|_, cx| show_toast(ToastOptions::new("Copied"), cx));
    settle_toasts(cx);
    assert!(cx.update(|window, cx| window.focused(cx).is_none()));
    press(cx, "f6");
    assert!(cx.update(|window, cx| window.focused(cx).is_some()));
    press(cx, "space");
    settle_toasts(cx);
    assert_eq!(shown_toasts(cx), 1, "Space on the focused close button");
}

#[gpui::test]
fn banner_reports_toggle_and_dismiss(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(false));
    let dismissed = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, {
        let (open, dismissed) = (open.clone(), dismissed.clone());
        move || {
            let (on_open, on_dismiss) = (open.clone(), dismissed.clone());
            Banner::new("banner", BannerStatus::Error, "Failed")
                .dismissable(true)
                .open(open.get())
                .on_open_change(move |next, _, _| on_open.set(*next))
                .on_dismiss(move |_, _, _| on_dismiss.set(on_dismiss.get() + 1))
                .child(Text::new("Details"))
                .into_any_element()
        }
    });

    // The toggle comes before the dismiss button.
    press(cx, "tab");
    press(cx, "enter");
    assert!(open.get());
    press(cx, "enter");
    assert!(!open.get());

    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(dismissed.get(), 1);
    assert!(!open.get());
}

#[gpui::test]
fn banner_opens_its_content_itself_unless_controlled(cx: &mut TestAppContext) {
    let reports = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let reports = reports.clone();
        move || {
            let reports = reports.clone();
            Banner::new("banner", BannerStatus::Info, "Notes")
                .on_open_change(move |next, _, _| reports.borrow_mut().push(*next))
                .child(Text::new("Details"))
                .into_any_element()
        }
    });
    let card = cx.update(|_, cx| cx.tokens().color.background_card.hsla());
    let expanded = |cx: &mut VisualTestContext, label: &str| {
        cx.update(|window, _| window.find_by_label(label).expanded())
    };
    assert!(!paints(cx, card), "it starts closed");
    assert_eq!(expanded(cx, "Expand"), Some(false));
    press(cx, "tab");
    press(cx, "enter");
    assert!(paints(cx, card), "the toggle opens it");
    assert_eq!(expanded(cx, "Collapse"), Some(true));
    press(cx, "enter");
    assert!(!paints(cx, card));
    assert_eq!(*reports.borrow(), [true, false]);
}

#[gpui::test]
fn a_dismissed_banner_hides_and_hands_focus_back(cx: &mut TestAppContext) {
    let before = Rc::new(Cell::new(0));
    let dismissed = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, {
        let (before, dismissed) = (before.clone(), dismissed.clone());
        move || {
            let (before, dismissed) = (before.clone(), dismissed.clone());
            div()
                .flex()
                .flex_col()
                .child(
                    Button::new("before", "Before")
                        .on_click(move |_, _, _| before.set(before.get() + 1)),
                )
                .child(
                    Banner::new("banner", BannerStatus::Error, "Failed")
                        .dismissable(true)
                        .on_dismiss(move |_, _, _| dismissed.set(dismissed.get() + 1)),
                )
                .into_any_element()
        }
    });
    activate(cx);
    let fill = cx.update(|_, cx| cx.tokens().color.error_muted.hsla());
    assert!(paints(cx, fill));

    press(cx, "tab");
    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(dismissed.get(), 1);
    assert!(!paints(cx, fill), "it hides itself");
    press(cx, "enter");
    assert_eq!(before.get(), 1, "focus is back on the button it came from");
}

#[gpui::test]
fn banner_controls_show_their_tooltips_on_focus(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        Banner::new("banner", BannerStatus::Error, "Failed")
            .dismissable(true)
            .child(Text::new("Details"))
            .into_any_element()
    });
    activate(cx);
    let fast_max = cx.update(|_, cx| cx.tokens().motion.duration.fast_max.as_millis() as u64);
    let settle = |cx: &mut VisualTestContext| {
        wait(cx, fast_max);
        tooltip_surface(cx)
    };
    assert!(settle(cx).is_none());

    press(cx, "tab");
    assert!(settle(cx).is_some(), "the toggle's tooltip shows");
    press(cx, "escape");
    assert!(settle(cx).is_none());
    press(cx, "tab");
    assert!(settle(cx).is_some(), "the dismiss button's tooltip shows");
}

#[gpui::test]
fn dismissing_toasts_hands_focus_on_and_then_back(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        div()
            .size_full()
            .child(Button::new("page", "Page"))
            .child(ToastViewport::new())
            .into_any_element()
    });
    activate(cx);
    press(cx, "tab");
    for name in ["One", "Two", "Three"] {
        let toast = ToastOptions::new(name).kind(ToastType::Error);
        cx.update(|_, cx| show_toast(toast, cx));
        settle_toasts(cx);
    }
    assert_eq!(focused_button(cx).as_deref(), Some("Page"));
    // A click rather than F6 moves focus in.
    let closes = |cx: &mut VisualTestContext| {
        cx.update(|window, _| {
            let mut closes: Vec<_> = window
                .find_all_by_label("Dismiss notification")
                .iter()
                .map(|close| (f32::from(close.bounds().center().y), close.focused()))
                .collect();
            closes.sort_by(|a, b| a.0.total_cmp(&b.0));
            closes
        })
    };
    let x = cx.update(|window, _| {
        let close = window.find_all_by_label("Dismiss notification")[0].bounds();
        f32::from(close.center().x)
    });
    let y = closes(cx)[1].0;
    click(cx, x, y);
    settle_toasts(cx);
    let focused = |cx: &mut VisualTestContext| {
        let closes = closes(cx).into_iter();
        closes
            .map(|(_, focused)| focused == Some(true))
            .collect::<Vec<_>>()
    };
    assert_eq!(focused(cx), [false, true], "the newer neighbor");
    press(cx, "enter");
    settle_toasts(cx);
    assert_eq!(focused(cx), [true], "the older one, with no newer left");
    press(cx, "enter");
    settle_toasts(cx);
    assert_eq!(shown_toasts(cx), 0);
    assert_eq!(focused_button(cx).as_deref(), Some("Page"));
}
