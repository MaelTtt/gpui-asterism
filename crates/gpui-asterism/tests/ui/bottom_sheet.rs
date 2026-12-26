//! `BottomSheet`.

use std::{cell::Cell, rc::Rc};

use gpui_asterism::{
    ActiveTheme as _, Button, ColorExt as _, DialogPurpose, Drawer, InteractiveElement as _,
    IntoElement, MouseButton, ParentElement as _, Role, ScrollDelta, ScrollEvent, Styled as _,
    TestAppContext, VisualTestContext, Window, div, point, px, test::TestQueryExt as _,
};

use crate::common::*;

use gpui_asterism::{BottomSheet, BottomSheetHeight, MouseDownEvent, MouseMoveEvent, MouseUpEvent};

/// What the page and its sheets hold, and what was asked of them.
#[derive(Clone, Default)]
struct Page {
    first: Rc<Cell<bool>>,
    second: Rc<Cell<bool>>,
    /// How often the page's button, and the first sheet's, was pressed.
    opened: Rc<Cell<usize>>,
    copied: Rc<Cell<usize>>,
}

fn set(open: &Rc<Cell<bool>>) -> impl Fn(&bool, &mut Window, &mut gpui_asterism::App) + 'static {
    let open = open.clone();
    move |next, _, _| open.set(*next)
}

/// A window of 1000 by 600: a sheet is 372 tall by default, its top at
/// 228 and its content 25 below that.
fn open<'a>(
    cx: &'a mut TestAppContext,
    page: &Page,
    configure: impl Fn(BottomSheet) -> BottomSheet + 'static,
) -> &'a mut VisualTestContext {
    let page = page.clone();
    let cx = mount_in_root(cx, move || {
        let Page {
            first,
            second,
            opened,
            copied,
        } = page.clone();
        div()
            .child(Button::new("open", "Open").on_click({
                let first = first.clone();
                move |_, _, _| {
                    opened.set(opened.get() + 1);
                    first.set(true);
                }
            }))
            .child(configure(
                BottomSheet::new("first", "Share")
                    .open(first.get())
                    .on_open_change(set(&first))
                    .child(Button::new("copy", "Copy").on_click(move |_, _, _| {
                        copied.set(copied.get() + 1);
                    })),
            ))
            .child(
                BottomSheet::new("second", "Confirm")
                    .open(second.get())
                    .on_open_change(set(&second))
                    .child(Button::new("done", "Done")),
            )
            .into_any_element()
    });
    cx.simulate_resize(gpui_asterism::size(px(1000.0), px(600.0)));
    cx.update(|_, cx| cx.set_reduce_motion(true));
    activate(cx);
    redraw(cx);
    cx
}

fn redraw(cx: &mut VisualTestContext) {
    for _ in 0..3 {
        cx.update(|window, _| window.refresh());
        settle(cx);
    }
}

/// Where the sheet holding this button starts.
fn top_of(cx: &mut VisualTestContext, button: &str) -> f32 {
    cx.update(|window, _| f32::from(window.find_by_label(button).bounds().top())) - 25.0
}

fn down(cx: &mut VisualTestContext, y: f32) {
    cx.simulate_event(MouseMoveEvent {
        position: point(px(500.0), px(y)),
        ..Default::default()
    });
    cx.simulate_event(MouseDownEvent {
        position: point(px(500.0), px(y)),
        button: MouseButton::Left,
        click_count: 1,
        ..Default::default()
    });
}

fn move_to(cx: &mut VisualTestContext, y: f32) {
    cx.simulate_event(MouseMoveEvent {
        position: point(px(500.0), px(y)),
        pressed_button: Some(MouseButton::Left),
        ..Default::default()
    });
    settle(cx);
}

fn up(cx: &mut VisualTestContext, y: f32) {
    cx.simulate_event(MouseUpEvent {
        position: point(px(500.0), px(y)),
        button: MouseButton::Left,
        click_count: 1,
        ..Default::default()
    });
    redraw(cx);
}

/// Pulls from one height to another and holds still before letting go.
fn pull(cx: &mut VisualTestContext, from: f32, to: f32) {
    down(cx, from);
    move_to(cx, f32::midpoint(from, to));
    move_to(cx, to);
    wait(cx, 100);
    up(cx, to);
}

/// The opacity of each scrim drawn over the whole window.
fn scrims(cx: &mut VisualTestContext) -> Vec<f32> {
    cx.update(|window, cx| {
        let scale = window.scale_factor();
        let overlay = cx.tokens().color.overlay.hsla();
        window
            .rendered_scene()
            .quads
            .iter()
            .filter(|q| (q.bounds.size.width.0 / scale - 1000.0).abs() < 0.5)
            .filter_map(|q| q.background.as_solid())
            .filter(|color| color.a > 0.0 && color.a <= overlay.a && color.a < 1.0)
            .map(|color| color.a / overlay.a)
            .collect()
    })
}

#[gpui::test]
fn its_purpose_says_what_closes_it(cx: &mut TestAppContext) {
    for (purpose, escape, others) in [
        (DialogPurpose::Info, true, true),
        (DialogPurpose::Form, true, false),
        (DialogPurpose::Required, false, false),
    ] {
        let page = Page::default();
        page.first.set(true);
        let cx = open(cx, &page, move |sheet| sheet.purpose(purpose));
        press(cx, "escape");
        assert_eq!(page.first.get(), !escape, "{purpose:?}: Escape");
        page.first.set(true);
        redraw(cx);
        click(cx, 20.0, 100.0);
        assert_eq!(page.first.get(), !others, "{purpose:?}: the scrim");
        page.first.set(true);
        redraw(cx);
        pull(cx, 240.0, 560.0);
        assert_eq!(page.first.get(), !others, "{purpose:?}: a pull down");
        if !others {
            assert_eq!(top_of(cx, "Copy"), 228.0, "{purpose:?}: back at its height");
        }
        assert_eq!(page.opened.get(), 0);
    }
}

#[gpui::test]
fn it_takes_focus_and_gives_it_back(cx: &mut TestAppContext) {
    let page = Page::default();
    let cx = open(cx, &page, |sheet| sheet);
    press_settled(cx, "tab");
    press_settled(cx, "enter");
    assert!(page.first.get());
    redraw(cx);
    assert_eq!(scrims(cx), [1.0]);
    press_settled(cx, "tab");
    press_settled(cx, "enter");
    assert_eq!(page.copied.get(), 1, "Tab goes to the sheet's own button");
    press_settled(cx, "escape");
    redraw(cx);
    assert!(!page.first.get());
    assert!(scrims(cx).is_empty());
    press_settled(cx, "enter");
    assert_eq!(page.opened.get(), 2);
}

#[gpui::test]
fn a_short_pull_goes_back_and_a_throw_closes(cx: &mut TestAppContext) {
    let page = Page::default();
    page.first.set(true);
    let cx = open(cx, &page, |sheet| sheet);
    assert_eq!(top_of(cx, "Copy"), 228.0);
    down(cx, 240.0);
    move_to(cx, 300.0);
    assert_eq!(top_of(cx, "Copy"), 288.0, "it follows the pointer");
    assert!(scrims(cx)[0] < 1.0, "and the scrim lightens");
    move_to(cx, 140.0);
    assert_eq!(top_of(cx, "Copy"), 193.0, "it resists above its height");
    move_to(cx, 300.0);
    wait(cx, 100);
    up(cx, 300.0);
    assert!(page.first.get());
    assert_eq!(top_of(cx, "Copy"), 228.0);

    down(cx, 240.0);
    for y in [260.0, 280.0, 300.0] {
        wait(cx, 10);
        move_to(cx, y);
    }
    up(cx, 300.0);
    assert!(!page.first.get(), "the same pull, thrown");
}

#[gpui::test]
fn it_rests_at_its_snap_points(cx: &mut TestAppContext) {
    let page = Page::default();
    page.first.set(true);
    let cx = open(cx, &page, |sheet| {
        sheet.height(BottomSheetHeight::Tall).snap_points([0.5])
    });
    assert_eq!(top_of(cx, "Copy"), 48.0, "it opens at its full height");
    pull(cx, 60.0, 280.0);
    assert_eq!(top_of(cx, "Copy"), 300.0);
    let body = cx.update(|window, _| {
        window
            .find_all_by_role(Role::Group)
            .iter()
            .map(|group| f32::from(group.bounds().bottom()))
            .fold(0.0, f32::max)
    });
    assert_eq!(body, 600.0, "its content ends at the window's edge there");
    // Most of the way to the next.
    pull(cx, 310.0, 150.0);
    assert_eq!(top_of(cx, "Copy"), 48.0);
    pull(cx, 60.0, 280.0);
    pull(cx, 310.0, 500.0);
    assert!(!page.first.get(), "past its shortest height it closes");
    page.first.set(true);
    redraw(cx);
    assert_eq!(top_of(cx, "Copy"), 48.0, "and opens at its full height");
}

#[gpui::test]
fn its_content_pulls_it_from_the_top(cx: &mut TestAppContext) {
    let page = Page::default();
    page.first.set(true);
    let cx = open(cx, &page, |sheet| {
        sheet.child(div().id("filler").h(px(900.0)).flex_none())
    });
    // From the empty space under the button.
    down(cx, 400.0);
    move_to(cx, 406.0);
    assert_eq!(top_of(cx, "Copy"), 228.0, "a small move is no pull");
    move_to(cx, 460.0);
    assert_eq!(top_of(cx, "Copy"), 288.0);
    wait(cx, 100);
    up(cx, 460.0);
    assert_eq!(top_of(cx, "Copy"), 228.0);
    // Scrolled, it no longer pulls the sheet.
    cx.simulate_event(ScrollEvent {
        position: point(px(500.0), px(400.0)),
        delta: ScrollDelta::Pixels(point(px(0.0), px(-50.0))),
        ..Default::default()
    });
    wait(cx, 500);
    redraw(cx);
    let scrolled = top_of(cx, "Copy");
    assert!(scrolled < 228.0);
    pull(cx, 400.0, 560.0);
    assert!(page.first.get());
    assert_eq!(top_of(cx, "Copy"), scrolled);
}

#[gpui::test]
fn a_pull_from_a_button_does_not_press_it(cx: &mut TestAppContext) {
    let page = Page::default();
    page.first.set(true);
    let cx = open(cx, &page, |sheet| sheet);
    let (_, y) = center_of_label(cx, "Copy");
    down(cx, y);
    move_to(cx, y + 60.0);
    assert_eq!(top_of(cx, "Copy"), 288.0);
    wait(cx, 100);
    up(cx, y + 60.0);
    assert_eq!(page.copied.get(), 0);
    click_label(cx, "Copy");
    assert_eq!(page.copied.get(), 1, "a click still does");
}

#[gpui::test]
fn a_hugging_one_is_as_tall_as_its_content(cx: &mut TestAppContext) {
    let tall = Rc::new(Cell::new(100.0));
    let page = Page::default();
    page.first.set(true);
    let cx = open(cx, &page, {
        let tall = tall.clone();
        move |sheet| {
            sheet
                .height(BottomSheetHeight::Hug)
                .child(div().id("filler").h(px(tall.get())).flex_none())
        }
    });
    let button =
        cx.update(|window, _| f32::from(window.find_by_label("Copy").bounds().size.height));
    // The border, the bar's room, the padding below.
    let height = |filler: f32| 1.0 + 24.0 + button + filler + 16.0;
    assert_eq!(top_of(cx, "Copy"), 600.0 - height(100.0));
    tall.set(200.0);
    redraw(cx);
    assert_eq!(top_of(cx, "Copy"), 600.0 - height(200.0));
    tall.set(2000.0);
    redraw(cx);
    assert_eq!(top_of(cx, "Copy"), 48.0, "up to 92% of the window");
}

#[gpui::test]
fn one_over_another_closes_first(cx: &mut TestAppContext) {
    let page = Page::default();
    let cx = open(cx, &page, |sheet| sheet);
    press_settled(cx, "tab");
    press_settled(cx, "enter");
    redraw(cx);
    press_settled(cx, "tab");
    page.second.set(true);
    redraw(cx);
    assert_eq!(scrims(cx), [1.0], "one scrim for both");
    assert_eq!(top_of(cx, "Copy"), 220.0, "the first one sets back");
    assert_eq!(top_of(cx, "Done"), 228.0);
    press_settled(cx, "tab");
    assert_eq!(focused_button(cx).as_deref(), Some("Done"));
    press_settled(cx, "escape");
    redraw(cx);
    assert!(page.first.get() && !page.second.get());
    assert_eq!(top_of(cx, "Copy"), 228.0);
    assert_eq!(focused_button(cx).as_deref(), Some("Copy"));
    press_settled(cx, "escape");
    assert!(!page.first.get());
}

#[gpui::test]
fn one_takes_the_place_of_another(cx: &mut TestAppContext) {
    let page = Page::default();
    let cx = open(cx, &page, |sheet| sheet);
    press_settled(cx, "tab");
    press_settled(cx, "enter");
    redraw(cx);
    press_settled(cx, "tab");
    cx.update(|_, cx| cx.set_reduce_motion(false));
    page.first.set(false);
    page.second.set(true);
    for _ in 0..4 {
        cx.update(|window, _| window.refresh());
        settle(cx);
        assert_eq!(scrims(cx), [1.0], "the scrim holds");
        wait(cx, 60);
    }
    wait(cx, 1000);
    redraw(cx);
    press_settled(cx, "tab");
    assert_eq!(focused_button(cx).as_deref(), Some("Done"));
    press_settled(cx, "escape");
    wait(cx, 1000);
    redraw(cx);
    assert_eq!(
        focused_button(cx).as_deref(),
        Some("Open"),
        "focus goes back to what opened the first"
    );
}

#[gpui::test]
fn without_a_scrim_the_page_stays_usable(cx: &mut TestAppContext) {
    let page = Page::default();
    let cx = open(cx, &page, |sheet| sheet.has_scrim(false));
    click(cx, 20.0, 16.0);
    redraw(cx);
    assert!(page.first.get() && scrims(cx).is_empty());
    click(cx, 20.0, 16.0);
    assert_eq!(page.opened.get(), 2);
    pull(cx, 240.0, 300.0);
    assert_eq!(top_of(cx, "Copy"), 228.0, "it pulls too");
    press(cx, "escape");
    assert!(!page.first.get(), "Escape from the page");
    page.first.set(true);
    redraw(cx);
    pull(cx, 240.0, 560.0);
    assert!(!page.first.get());
}

#[gpui::test]
fn its_neighbors_stay_put_as_it_opens(cx: &mut TestAppContext) {
    let shown = Rc::new(Cell::new(false));
    let cx = mount_in_root(cx, {
        let shown = shown.clone();
        move || {
            div()
                .flex()
                .gap(px(10.0))
                .child(BottomSheet::new("sheet", "Share").open(shown.get()))
                .child(Drawer::new("drawer", "Details").open(shown.get()))
                .child(Button::new("open", "Open"))
                .into_any_element()
        }
    });
    for open in [false, true] {
        shown.set(open);
        redraw(cx);
        let left = cx.update(|window, _| window.find_by_label("Open").bounds().left());
        assert_eq!(left, px(0.0), "open: {open}");
    }
}

#[gpui::test]
fn focus_goes_where_it_is_told(cx: &mut TestAppContext) {
    let target = cx.update(|cx| cx.focus_handle());
    let page = Page::default();
    page.first.set(true);
    let kept = target.clone();
    let cx = open(cx, &page, move |sheet| sheet.final_focus(&kept));
    press_settled(cx, "escape");
    redraw(cx);
    assert!(cx.update(|window, _| target.is_focused(window)));
}
