//! `Tooltip`, `HoverCard`, `InfoTip` and keyboard hints.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui_asterism::{
    ActiveTheme as _, AnyElement, Button, ColorExt as _, HoverCard, InfoTip,
    InteractiveElement as _, IntoElement, ParentElement as _, SegmentedControl,
    SegmentedControlItem, SharedString, StatefulInteractiveElement as _, Styled as _,
    TestAppContext, Text, Toolbar, Tooltip, VisualTestContext, div, px,
};

use crate::common::*;

fn button_tooltip() -> Tooltip {
    Tooltip::new("hint", Button::new("trigger", "Save"))
}

/// Where the tooltip's content shows, if it does. Like a popover, it shows
/// from the frame after it opens, so this draws twice.
fn tooltip_shown(cx: &mut VisualTestContext, shown: &Shown) -> Option<(f32, f32)> {
    cx.update(|window, cx| window.draw(cx).clear(cx));
    shown.set(None);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    shown.get().map(|p| (f32::from(p.x), f32::from(p.y)))
}

/// Two texts with the same words, 40px apart, and one that fits.
#[gpui::test]
fn a_cut_text_shows_all_of_it_in_a_tooltip(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        let cut = || {
            let text = Text::new("Quarterly revenue report").max_lines(1);
            div().h(px(40.0)).child(text)
        };
        div()
            .pt(px(60.0))
            .w(px(100.0))
            .child(cut())
            .child(cut())
            .child(Text::new("Fits").max_lines(1))
            .into_any_element()
    });
    activate(cx);
    // The top of the highest one.
    let shown = |cx: &mut VisualTestContext| tooltip_surface(cx).map(|(_, top)| top);
    hover(cx, 20.0, 70.0);
    wait(cx, 150);
    assert_eq!(shown(cx), None, "after 200 ms");
    wait(cx, 100);
    let first = shown(cx).expect("the text is cut");
    assert!(first < 60.0, "above it: {first}");

    hover(cx, 20.0, 110.0);
    assert_eq!(shown(cx), None);
    wait(cx, 250);
    let second = shown(cx).expect("the other text is cut");
    assert!(
        (second - first - 40.0).abs() < 1.0,
        "on the hovered one alone: {second}"
    );
    press(cx, "escape");
    assert_eq!(shown(cx), None, "Escape hides it");
    hover(cx, 22.0, 110.0);
    wait(cx, 250);
    assert_eq!(shown(cx), None, "until the pointer comes again");
    hover(cx, 20.0, 145.0);
    wait(cx, 250);
    assert_eq!(shown(cx), None, "all of this one shows");

    hover(cx, 20.0, 110.0);
    wait(cx, 250);
    let (x, y) = (20.0, shown(cx).unwrap() + 4.0);
    hover(cx, x, y);
    wait(cx, 250);
    assert!(shown(cx).is_some(), "the pointer is over the tooltip");
    hover(cx, 200.0, 200.0);
    assert!(shown(cx).is_some());
    wait(cx, 150);
    assert_eq!(shown(cx), None, "the pointer left");
}

#[gpui::test]
fn a_tooltip_can_ignore_focus(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        Tooltip::new("tip", Button::new("go", "Go"))
            .content("Helpful tooltip text")
            .focus_trigger(gpui_asterism::TooltipFocusTrigger::Never)
            .into_any_element()
    });
    activate(cx);
    press(cx, "tab");
    wait(cx, 250);
    assert!(
        tooltip_surface(cx).is_none(),
        "keyboard focus does not open it"
    );
    hover(cx, 10.0, 10.0);
    wait(cx, 250);
    assert!(tooltip_surface(cx).is_some(), "hover still does");
}

#[gpui::test]
fn tooltip_shows_after_the_pointer_rests_and_hides_when_it_leaves(cx: &mut TestAppContext) {
    let shown = Shown::default();
    let cx = mount(cx, tooltip(&shown, button_tooltip, |tooltip| tooltip));
    assert!(tooltip_shown(cx, &shown).is_none());

    hover(cx, 10.0, 10.0);
    wait(cx, 100);
    assert!(
        tooltip_shown(cx, &shown).is_none(),
        "it waits for the delay"
    );
    wait(cx, 150);
    assert!(tooltip_shown(cx, &shown).is_some(), "200 ms on, it shows");

    hover(cx, 290.0, 290.0);
    wait(cx, 50);
    assert!(
        tooltip_shown(cx, &shown).is_some(),
        "the pointer has a moment to reach the tooltip"
    );
    wait(cx, 100);
    assert!(tooltip_shown(cx, &shown).is_none(), "then it hides");
}

#[gpui::test]
fn tooltip_stays_while_the_pointer_is_over_it(cx: &mut TestAppContext) {
    let shown = Shown::default();
    let cx = mount(cx, tooltip(&shown, button_tooltip, |tooltip| tooltip));
    hover(cx, 10.0, 10.0);
    wait(cx, 250);
    let (x, y) = tooltip_shown(cx, &shown).expect("shown");

    hover(cx, x, y);
    wait(cx, 500);
    assert!(tooltip_shown(cx, &shown).is_some());

    hover(cx, 290.0, 290.0);
    wait(cx, 150);
    assert!(tooltip_shown(cx, &shown).is_none());
}

#[gpui::test]
fn a_hover_card_waits_longer_stays_for_the_pointer_and_survives_a_press(cx: &mut TestAppContext) {
    let shown = Shown::default();
    let cx = mount(cx, {
        let shown = shown.clone();
        move || {
            let shown = shown.clone();
            HoverCard::new("card", Button::new("trigger", "Profile"))
                .content(
                    div().size(px(40.0)).child(
                        gpui_asterism::canvas(
                            move |bounds, _, _| shown.set(Some(bounds.center())),
                            |_, _, _, _| {},
                        )
                        .size_full(),
                    ),
                )
                .into_any_element()
        }
    });
    hover(cx, 10.0, 10.0);
    wait(cx, 250);
    assert!(
        tooltip_shown(cx, &shown).is_none(),
        "a card waits 300 ms, longer than a tooltip"
    );
    wait(cx, 100);
    let (x, y) = tooltip_shown(cx, &shown).expect("shown after the delay");

    click(cx, 10.0, 10.0);
    assert!(
        tooltip_shown(cx, &shown).is_some(),
        "pressing the trigger leaves it open"
    );

    hover(cx, x, y);
    wait(cx, 500);
    assert!(
        tooltip_shown(cx, &shown).is_some(),
        "it stays while the pointer is on the card"
    );

    hover(cx, 290.0, 290.0);
    wait(cx, 150);
    assert!(
        tooltip_shown(cx, &shown).is_some(),
        "the pointer has 200 ms to come back"
    );
    wait(cx, 100);
    assert!(tooltip_shown(cx, &shown).is_none(), "then it hides");

    // Escape while the pointer is on the card, which then hears nothing of
    // the pointer leaving it.
    hover(cx, 10.0, 10.0);
    wait(cx, 350);
    let (x, y) = tooltip_shown(cx, &shown).expect("shown again");
    hover(cx, x, y);
    press(cx, "escape");
    assert!(tooltip_shown(cx, &shown).is_none(), "Escape hides it");
    hover(cx, 10.0, 10.0);
    wait(cx, 350);
    assert!(tooltip_shown(cx, &shown).is_some());
    hover(cx, 290.0, 290.0);
    wait(cx, 250);
    assert!(tooltip_shown(cx, &shown).is_none(), "and it hides again");
}

#[gpui::test]
fn pressing_the_trigger_hides_its_tooltip(cx: &mut TestAppContext) {
    let shown = Shown::default();
    let clicks = Rc::new(Cell::new(0));
    let cx = mount(
        cx,
        tooltip(
            &shown,
            {
                let clicks = clicks.clone();
                move || {
                    let clicks = clicks.clone();
                    Tooltip::new(
                        "hint",
                        Button::new("trigger", "Save")
                            .on_click(move |_, _, _| clicks.set(clicks.get() + 1)),
                    )
                }
            },
            |tooltip| tooltip,
        ),
    );
    hover(cx, 10.0, 10.0);
    wait(cx, 250);
    assert!(tooltip_shown(cx, &shown).is_some());

    click(cx, 10.0, 10.0);
    assert_eq!(clicks.get(), 1, "the trigger still takes the click");
    assert!(tooltip_shown(cx, &shown).is_none());
}

#[gpui::test]
fn text_tooltip_shows_on_keyboard_focus_and_takes_escape(cx: &mut TestAppContext) {
    let shown = Shown::default();
    let escapes = Rc::new(Cell::new(0));
    let changes = Rc::new(RefCell::new(Vec::new()));
    let build = tooltip(&shown, || Tooltip::text("hint", "Latency"), {
        let changes = changes.clone();
        move |tooltip| {
            let changes = changes.clone();
            tooltip.on_open_change(move |open, _, _| changes.borrow_mut().push(*open))
        }
    });
    let cx = mount_in_root(cx, {
        let escapes = escapes.clone();
        move || {
            let escapes = escapes.clone();
            div()
                .on_key_down(move |event, _, _| {
                    if event.keystroke.key == "escape" {
                        escapes.set(escapes.get() + 1);
                    }
                })
                .child(build())
                .into_any_element()
        }
    });

    activate(cx);
    press(cx, "tab");
    assert!(
        tooltip_shown(cx, &shown).is_some(),
        "Tab focuses the text and shows its tooltip at once"
    );
    press(cx, "escape");
    assert!(tooltip_shown(cx, &shown).is_none(), "Escape hides it");
    assert_eq!(escapes.get(), 0, "and goes no further");
    press(cx, "escape");
    assert_eq!(escapes.get(), 1, "a hidden tooltip lets Escape through");
    assert_eq!(*changes.borrow(), [true, false]);
}

#[gpui::test]
fn tooltip_ignores_focus_from_a_click(cx: &mut TestAppContext) {
    let shown = Shown::default();
    let cx = mount(
        cx,
        tooltip(
            &shown,
            || Tooltip::text("hint", "Latency"),
            |tooltip| tooltip,
        ),
    );
    activate(cx);
    click(cx, 10.0, 10.0);
    assert!(cx.update(|window, cx| window.focused(cx).is_some()));
    assert!(
        tooltip_shown(cx, &shown).is_none(),
        "focus that is not visible shows nothing"
    );
}

#[gpui::test]
fn controlled_tooltip_reports_requests(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(false));
    let requests = Rc::new(RefCell::new(Vec::new()));
    let shown = Shown::default();
    let cx = mount_in_root(
        cx,
        tooltip(&shown, || Tooltip::text("hint", "Latency"), {
            let (open, requests) = (open.clone(), requests.clone());
            move |tooltip| {
                let requests = requests.clone();
                tooltip
                    .open(open.get())
                    .on_open_change(move |next, _, _| requests.borrow_mut().push(*next))
            }
        }),
    );

    activate(cx);
    press(cx, "tab");
    assert_eq!(*requests.borrow(), [true]);
    assert!(
        tooltip_shown(cx, &shown).is_none(),
        "it shows what `open` says"
    );

    open.set(true);
    assert!(tooltip_shown(cx, &shown).is_some());
    press(cx, "escape");
    assert_eq!(*requests.borrow(), [true, false]);
    assert!(tooltip_shown(cx, &shown).is_some());

    hover(cx, 290.0, 290.0);
    wait(cx, 500);
    assert!(
        tooltip_shown(cx, &shown).is_some(),
        "leaving changes nothing"
    );
}

#[gpui::test]
fn disabled_tooltip_does_not_open(cx: &mut TestAppContext) {
    let shown = Shown::default();
    let cx = mount(
        cx,
        tooltip(&shown, button_tooltip, |tooltip| tooltip.enabled(false)),
    );
    hover(cx, 10.0, 10.0);
    wait(cx, 500);
    assert!(tooltip_shown(cx, &shown).is_none());
}

/// The keyboard hint's surface below a control at the window's top: its
/// opacity and its top, once it shows. The page and a selected segment
/// share the popover's color, so only a quad below the control counts.
fn keyboard_hint(cx: &mut VisualTestContext) -> Option<(f32, f32)> {
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let surface = cx.tokens().color.background_popover.hsla();
        let scale = window.scale_factor();
        // The scene may split a rounded quad into tiles; the topmost is the
        // surface's edge.
        window
            .rendered_scene()
            .quads
            .iter()
            .filter_map(|q| {
                let color = q.background.as_solid()?;
                let top = q.bounds.origin.y.0 / scale;
                let same = (color.h - surface.h).abs() < 1e-4
                    && (color.s - surface.s).abs() < 1e-4
                    && (color.l - surface.l).abs() < 1e-4;
                (same && top > 34.0 && q.bounds.size.height.0 / scale < 60.0)
                    .then(|| (color.a / surface.a, top))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
    })
}

#[gpui::test]
fn a_segmented_control_shows_its_keyboard_hint_once(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("week")));
    let changes = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, segmented(&value, &changes, false));
    activate(cx);
    assert!(keyboard_hint(cx).is_none());

    // Tab into the group: the hint fades in below the focused segment.
    press(cx, "tab");
    wait(cx, 200);
    let (opacity, top) = keyboard_hint(cx).expect("the hint shows on keyboard entry");
    // The segment is the control's height less the track's 2px padding.
    let below = cx.update(|_, cx| cx.tokens().size.element_md - 2.0 + cx.tokens().space.s2);
    assert_eq!(opacity, 1.0);
    assert!((top - below).abs() < 0.01, "below the segment: {top}");

    // The first arrow key moves on as ever and dismisses the hint.
    press(cx, "left");
    assert_eq!(&*value.borrow(), "day");
    wait(cx, 200);
    assert!(keyboard_hint(cx).is_none(), "an arrow key dismisses it");

    // Once dismissed, it does not come back for this control.
    cx.update(|window, cx| window.blur(cx));
    press(cx, "tab");
    wait(cx, 200);
    assert!(keyboard_hint(cx).is_none());
}

#[gpui::test]
fn a_toolbar_shows_its_keyboard_hint_once(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        div()
            .child(
                Toolbar::new("tools", "Tools")
                    .start(Button::new("cut", "Cut"))
                    .start(Button::new("copy", "Copy")),
            )
            .child(Button::new("after", "After"))
            .into_any_element()
    });
    activate(cx);
    press(cx, "tab");
    settle(cx);
    wait(cx, 200);
    let (opacity, top) = keyboard_hint(cx).expect("the hint shows on keyboard entry");
    let (_, center) = center_of(cx, "Cut");
    let below = cx.update(|_, cx| cx.tokens().size.element_md / 2.0 + cx.tokens().space.s2);
    assert_eq!(opacity, 1.0);
    assert!((top - center - below).abs() < 0.01, "below Cut: {top}");

    press(cx, "right");
    settle(cx);
    wait(cx, 200);
    assert_eq!(focused_label(cx).as_deref(), Some("Copy"));
    assert!(keyboard_hint(cx).is_none(), "an arrow key dismisses it");
    for key in ["tab", "shift-tab"] {
        press_settled(cx, key);
    }
    wait(cx, 200);
    assert_eq!(focused_label(cx).as_deref(), Some("Copy"));
    assert!(keyboard_hint(cx).is_none(), "it does not come back");
}

#[gpui::test]
fn escape_dismisses_the_keyboard_hint_and_leaves_focus(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("week")));
    let changes = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, segmented(&value, &changes, false));
    activate(cx);
    press(cx, "tab");
    wait(cx, 200);
    assert!(keyboard_hint(cx).is_some());
    press(cx, "escape");
    wait(cx, 200);
    assert!(keyboard_hint(cx).is_none());
    press(cx, "right");
    assert_eq!(&*value.borrow(), "day", "focus stayed in the group");
}

#[gpui::test]
fn a_disabled_segmented_control_shows_its_message_on_hover(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        SegmentedControl::new("view", "View")
            .value("day")
            .disabled(true)
            .disabled_message("Views load after sign-in")
            .item(SegmentedControlItem::new("day", "Day"))
            .item(SegmentedControlItem::new("week", "Week"))
            .into_any_element()
    });
    hover(cx, 20.0, 16.0);
    wait(cx, 250);
    assert!(tooltip_surface(cx).is_some(), "the message shows on hover");
}

#[gpui::test]
fn an_enabled_segmented_control_shows_no_disabled_message(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        SegmentedControl::new("view", "View")
            .value("day")
            .disabled_message("Views load after sign-in")
            .item(SegmentedControlItem::new("day", "Day"))
            .item(SegmentedControlItem::new("week", "Week"))
            .into_any_element()
    });
    hover(cx, 20.0, 16.0);
    wait(cx, 250);
    assert!(tooltip_surface(cx).is_none());
}

#[gpui::test]
fn a_pointer_focus_shows_no_keyboard_hint(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("week")));
    let changes = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, segmented(&value, &changes, false));
    activate(cx);
    click(cx, 50.0, 16.0);
    wait(cx, 200);
    assert!(keyboard_hint(cx).is_none());
}

#[gpui::test]
fn a_tab_list_shows_its_keyboard_hint_on_keyboard_entry(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("activity")));
    let picks = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, tab_list(&value, &picks));
    activate(cx);
    press(cx, "tab");
    wait(cx, 200);
    assert!(
        keyboard_hint(cx).is_some(),
        "the hint shows on keyboard entry"
    );
    // Leaving the list dismisses it.
    cx.update(|window, cx| window.blur(cx));
    wait(cx, 200);
    assert!(keyboard_hint(cx).is_none());
}

#[gpui::test]
fn tooltip_fades_and_slides_in_unless_motion_is_reduced(cx: &mut TestAppContext) {
    let shown = Shown::default();
    let cx = mount(cx, tooltip(&shown, button_tooltip, |tooltip| tooltip));
    let fast_max = cx.update(|_, cx| cx.tokens().motion.duration.fast_max.as_millis() as u64);
    hover(cx, 10.0, 10.0);
    wait(cx, 200);
    // It shows fully transparent, which paints nothing, so look a moment on.
    assert!(tooltip_surface(cx).is_none());
    wait(cx, 10);
    let (opacity, start) = tooltip_surface(cx).expect("shown");
    assert!(opacity > 0.0 && opacity < 0.5, "it starts faded: {opacity}");
    wait(cx, fast_max);
    let (opacity, end) = tooltip_surface(cx).expect("shown");
    assert_eq!(opacity, 1.0);
    // The button sits at the window's top, so the tooltip flips below it
    // and slides down, away from it, by the room to the trigger
    // (`--spacing-1`, less than a `--spacing-2` step).
    let step = cx.update(|_, cx| cx.tokens().space.s1);
    assert!(
        end > start && end - start <= step + 0.01,
        "it slides away from the trigger: {start} to {end}"
    );

    hover(cx, 290.0, 290.0);
    wait(cx, 500);
    assert!(tooltip_surface(cx).is_none());
    cx.update(|_, cx| cx.set_reduce_motion(true));
    hover(cx, 10.0, 10.0);
    wait(cx, 200);
    assert_eq!(
        tooltip_surface(cx),
        Some((1.0, end)),
        "under reduced motion it appears in place at once"
    );
}

fn info_tip() -> AnyElement {
    InfoTip::new("help", "Editors can change this field")
        .label("About editing")
        .into_any_element()
}

#[gpui::test]
fn info_tip_previews_on_hover_and_a_click_pins_it(cx: &mut TestAppContext) {
    let cx = mount(cx, info_tip);
    hover(cx, 10.0, 10.0);
    wait(cx, 250);
    assert!(tooltip_surface(cx).is_some(), "hover previews the help");

    click(cx, 10.0, 10.0);
    hover(cx, 250.0, 250.0);
    wait(cx, 500);
    assert!(
        tooltip_surface(cx).is_some(),
        "a click pins it: it stays after the pointer leaves"
    );

    hover(cx, 10.0, 10.0);
    click(cx, 10.0, 10.0);
    assert!(tooltip_surface(cx).is_none(), "a second press closes it");
    wait(cx, 500);
    assert!(
        tooltip_surface(cx).is_none(),
        "and the resting pointer does not bring the preview back"
    );
}

#[gpui::test]
fn info_tip_pins_from_a_click_without_a_preview(cx: &mut TestAppContext) {
    let cx = mount(cx, info_tip);
    click(cx, 10.0, 10.0);
    hover(cx, 250.0, 250.0);
    wait(cx, 300);
    assert!(tooltip_surface(cx).is_some(), "the click alone pins it");

    click(cx, 250.0, 250.0);
    assert!(tooltip_surface(cx).is_none(), "a press outside closes it");
}

#[gpui::test]
fn info_tip_pins_from_the_keyboard_and_escape_stops_at_it(cx: &mut TestAppContext) {
    let escapes = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, {
        let escapes = escapes.clone();
        move || {
            let escapes = escapes.clone();
            div()
                .on_key_down(move |event, _, _| {
                    if event.keystroke.key == "escape" {
                        escapes.set(escapes.get() + 1);
                    }
                })
                .child(info_tip())
                .into_any_element()
        }
    });
    activate(cx);
    press(cx, "tab");
    assert!(settled_tooltip(cx).is_some(), "keyboard focus previews it");

    press(cx, "enter");
    assert!(settled_tooltip(cx).is_some(), "Enter pins it");
    press(cx, "escape");
    assert!(
        settled_tooltip(cx).is_none(),
        "Escape closes the pinned help"
    );
    assert_eq!(escapes.get(), 0, "and goes no further");

    press(cx, "space");
    assert!(settled_tooltip(cx).is_some(), "Space pins it again");
    press(cx, "space");
    assert!(
        settled_tooltip(cx).is_none(),
        "a second press closes it, preview included"
    );
}

#[gpui::test]
fn info_tip_closes_when_focus_leaves(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        div()
            .flex()
            .gap(px(40.0))
            .child(info_tip())
            .child(Button::new("next", "Next"))
            .into_any_element()
    });
    activate(cx);
    press(cx, "tab");
    press(cx, "enter");
    assert!(settled_tooltip(cx).is_some());
    press(cx, "tab");
    wait(cx, 200);
    assert!(settled_tooltip(cx).is_none(), "Tab away ends the pin");
}

#[gpui::test]
fn info_tip_click_does_not_reach_a_clickable_parent(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    let cx = mount(cx, {
        let clicks = clicks.clone();
        move || {
            let clicks = clicks.clone();
            div()
                .id("row")
                .size_full()
                .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                .child(info_tip())
                .into_any_element()
        }
    });
    click(cx, 10.0, 10.0);
    assert_eq!(clicks.get(), 0, "the press stops at the button");
    click(cx, 200.0, 200.0);
    assert_eq!(clicks.get(), 1);
}
