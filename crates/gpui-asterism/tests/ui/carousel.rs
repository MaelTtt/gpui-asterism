//! `Carousel`.

use gpui_asterism::{
    IntoElement, Modifiers, ParentElement as _, ScrollDelta, ScrollEvent, Styled as _,
    TestAppContext, VisualTestContext, div, point, px, test::TestQueryExt as _,
};

use crate::common::*;

use gpui_asterism::{Carousel, CarouselHandle};

const NEXT: &str = "Scroll right";
const PREVIOUS: &str = "Scroll left";

/// Five items 100 wide and 4 apart in a row 240 wide: it scrolls 276.
fn open(
    cx: &mut TestAppContext,
    configure: impl Fn(Carousel) -> Carousel + 'static,
) -> &mut VisualTestContext {
    let cx = mount_in_root(cx, move || {
        let items = (0..5).map(|_| div().w(px(100.0)).h(px(60.0)));
        div()
            .w(px(240.0))
            .child(configure(Carousel::new("ports").label("Ports")).children(items))
            .into_any_element()
    });
    cx.update(|_, cx| cx.set_reduce_motion(true));
    activate(cx);
    settle(cx);
    cx
}

fn scrolled(cx: &mut VisualTestContext) -> f32 {
    settle(cx);
    cx.update(|window, _| -f32::from(window.find_by_label("Slide 1 of 5").bounds().left()))
}

fn wheel(cx: &mut VisualTestContext, delta: (f32, f32), modifiers: Modifiers) {
    cx.simulate_event(ScrollEvent {
        position: point(px(120.0), px(10.0)),
        delta: ScrollDelta::Pixels(point(px(delta.0), px(delta.1))),
        modifiers,
        ..Default::default()
    });
    settle(cx);
}

/// Whether the scroll area, not a button in it, has the focus.
fn row_focused(cx: &mut VisualTestContext) -> bool {
    cx.update(|window, _| window.find_by_label("Ports").focused() == Some(true))
}

#[gpui::test]
fn its_buttons_page_and_go_at_an_edge(cx: &mut TestAppContext) {
    let cx = open(cx, |carousel| carousel);
    assert_eq!(shown_buttons(cx), [NEXT]);
    // The row's width less half an item.
    click_label(cx, NEXT);
    assert_eq!(scrolled(cx), 190.0);
    assert_eq!(shown_buttons(cx).len(), 2);
    click_label(cx, NEXT);
    assert_eq!(scrolled(cx), 276.0);
    assert_eq!(shown_buttons(cx), [PREVIOUS]);
    click_label(cx, PREVIOUS);
    assert_eq!(scrolled(cx), 86.0);
}

#[gpui::test]
fn one_that_fits_has_no_buttons_and_no_tab_stop(cx: &mut TestAppContext) {
    let cx = open(cx, |carousel| carousel.w(px(600.0)).max_w(px(600.0)));
    assert!(shown_buttons(cx).is_empty());
    press_settled(cx, "tab");
    assert!(!row_focused(cx));
}

#[gpui::test]
fn a_looping_one_goes_around(cx: &mut TestAppContext) {
    let cx = open(cx, |carousel| carousel.has_loop(true));
    click_label(cx, PREVIOUS);
    assert_eq!(scrolled(cx), 276.0);
    click_label(cx, NEXT);
    assert_eq!(scrolled(cx), 0.0);
}

#[gpui::test]
fn a_snapping_one_rests_on_an_item(cx: &mut TestAppContext) {
    let cx = open(cx, |carousel| carousel.has_snap(true));
    click_label(cx, NEXT);
    assert_eq!(scrolled(cx), 208.0);
    click_label(cx, PREVIOUS);
    assert_eq!(scrolled(cx), 0.0);
    wheel(cx, (-80.0, 0.0), Modifiers::default());
    assert_eq!(scrolled(cx), 80.0, "it follows the wheel");
    wait(cx, 200);
    assert_eq!(scrolled(cx), 104.0, "then rests on the nearest item");
}

#[gpui::test]
fn its_handle_scrolls_it(cx: &mut TestAppContext) {
    let handle = CarouselHandle::new();
    let kept = handle.clone();
    let cx = open(cx, move |carousel| carousel.handle(&kept));
    let can = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| (handle.can_scroll_prev(cx), handle.can_scroll_next(cx)))
    };
    assert_eq!(can(cx), (false, true));
    cx.update(|window, cx| handle.scroll_to(1, window, cx));
    assert_eq!(scrolled(cx), 104.0);
    assert_eq!(can(cx), (true, true));
    cx.update(|window, cx| handle.scroll_to(99, window, cx));
    assert_eq!(scrolled(cx), 276.0);
    assert_eq!(can(cx), (true, false));
    cx.update(|window, cx| handle.scroll_prev(window, cx));
    assert_eq!(scrolled(cx), 86.0);
    cx.update(|window, cx| handle.scroll_next(window, cx));
    assert_eq!(scrolled(cx), 276.0);
}

#[gpui::test]
fn an_upright_wheel_scrolls_it_with_shift_only(cx: &mut TestAppContext) {
    let cx = open(cx, |carousel| carousel);
    wheel(cx, (0.0, -50.0), Modifiers::default());
    assert_eq!(scrolled(cx), 0.0);
    wheel(cx, (0.0, -50.0), Modifiers::shift());
    assert_eq!(scrolled(cx), 50.0);
    wheel(cx, (-30.0, 0.0), Modifiers::default());
    assert_eq!(scrolled(cx), 80.0);
}

#[gpui::test]
fn keys_scroll_the_focused_row(cx: &mut TestAppContext) {
    let cx = open(cx, |carousel| carousel.has_snap(true));
    press_settled(cx, "tab");
    assert!(row_focused(cx));
    press_settled(cx, "right");
    assert_eq!(scrolled(cx), 104.0);
    press_settled(cx, "end");
    assert_eq!(scrolled(cx), 276.0);
    press_settled(cx, "home");
    assert_eq!(scrolled(cx), 0.0);
}

#[gpui::test]
fn the_row_takes_the_focus_of_a_button_that_goes(cx: &mut TestAppContext) {
    let cx = open(cx, |carousel| carousel);
    press_settled(cx, "tab");
    press_settled(cx, "tab");
    assert_eq!(focused_button(cx).as_deref(), Some(NEXT));
    press_settled(cx, "enter");
    assert_eq!(focused_button(cx).as_deref(), Some(NEXT));
    press_settled(cx, "enter");
    assert_eq!(scrolled(cx), 276.0);
    assert!(row_focused(cx));
}

#[gpui::test]
fn right_to_left_it_starts_at_the_right(cx: &mut TestAppContext) {
    let cx = open(cx, |carousel| carousel);
    cx.update(|window, cx| {
        gpui_asterism::base::LayoutDirection::Rtl.set_global(cx);
        window.refresh();
    });
    settle(cx);
    let right = |cx: &mut VisualTestContext| {
        settle(cx);
        cx.update(|window, _| {
            let row = window.find_by_label("Ports").bounds().right();
            f32::from(window.find_by_label("Slide 1 of 5").bounds().right() - row)
        })
    };
    assert_eq!(right(cx), 0.0);
    let buttons = shown_buttons(cx);
    assert_eq!(buttons.len(), 1);
    let (x, _) = center_of(cx, &buttons[0]);
    wheel(cx, (50.0, 0.0), Modifiers::default());
    assert_eq!(right(cx), 50.0);
    let row = cx.update(|window, _| window.find_by_label("Ports").bounds().center().x);
    assert!(x < f32::from(row), "the button to the rest is on the left");
}

#[gpui::test]
fn screen_readers_hear_a_carousel_and_its_slides(cx: &mut TestAppContext) {
    let cx = open(cx, |carousel| carousel);
    let nodes = written_nodes(cx);
    let described = |label: &str| {
        nodes
            .iter()
            .filter(|node| node.label() == Some(label))
            .find_map(|node| node.role_description().map(str::to_owned))
    };
    assert_eq!(described("Ports").as_deref(), Some("carousel"));
    assert_eq!(described("Slide 2 of 5").as_deref(), Some("slide"));
}
