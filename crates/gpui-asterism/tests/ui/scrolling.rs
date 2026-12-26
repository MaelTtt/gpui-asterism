//! Scroll areas, the wheel and scrollbars.

use std::{cell::Cell, rc::Rc, time::Duration};

use gpui_asterism::{
    ActiveTheme as _, AnyElement, Button, ColorExt as _, ColumnWidth, ContainScroll as _, Drawer,
    DropdownMenu, DropdownMenuItem, InteractiveElement as _, IntoElement, Layout, LayoutContent,
    MobileNav, ParentElement as _, Popover, Role, ScrollDelta, ScrollEvent, ScrollableArea,
    Selector, SelectorOption, SharedString, SideNav, StatefulInteractiveElement as _, Styled as _,
    Table, TableCell, TableColumn, TableRow, TestAppContext, VStack, VisualTestContext, div, point,
    px, test::TestQueryExt as _,
};

use crate::common::*;

#[gpui::test]
fn a_scrollable_area_fills_the_room_a_flex_column_leaves(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        div()
            .flex()
            .flex_col()
            .h(px(120.0))
            .child(div().flex_none().h(px(30.0)))
            .child(
                ScrollableArea::new("area", "Area")
                    .flex_1()
                    .min_h_0()
                    .child(div().h(px(300.0))),
            )
            .into_any_element()
    });
    settle(cx);
    let bounds = cx.update(|window, _| window.find_by_label("Area").bounds());
    assert_eq!(
        (bounds.top(), bounds.size.height),
        (px(30.0), px(90.0)),
        "not as tall as its content"
    );
}

#[gpui::test]
fn a_scrollable_area_takes_focus_and_keys_only_while_it_overflows(cx: &mut TestAppContext) {
    // Rows 30 pixels high, each its own color: `base` plus its index.
    let rows = |n: u32, base: u32| {
        (0..n).map(move |k| div().h(px(30.0)).bg(gpui::rgb(base + k)).into_any_element())
    };
    let cx = mount_in_root(cx, move || {
        div()
            .flex()
            .flex_col()
            .child(
                ScrollableArea::new("fits", "Fits")
                    .height(px(90.0))
                    .children(rows(2, 0x00FF00)),
            )
            .child(
                ScrollableArea::new("overflows", "Overflows")
                    .height(px(90.0))
                    .children(rows(10, 0xFF0000)),
            )
            .into_any_element()
    });
    // How far the overflowing area has scrolled, from a row it shows.
    let scrolled = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let scale = window.scale_factor();
            let scene = window.rendered_scene();
            (0..10)
                .find_map(|k| {
                    let color = gpui::Background::from(gpui::Hsla::from(gpui::rgb(0xFF0000 + k)));
                    scene
                        .quads
                        .iter()
                        .find(|q| q.background == color)
                        .map(|q| 90.0 + 30.0 * k as f32 - q.bounds.origin.y.0 / scale)
                })
                .expect("a row shows")
        })
    };
    assert_eq!(scrolled(cx), 0.0);
    activate(cx);
    // The fitting area is no tab stop, so Tab lands on the overflowing one.
    press(cx, "tab");
    press(cx, "down");
    assert_eq!(scrolled(cx), 40.0, "an arrow scrolls a line");
    press(cx, "end");
    assert_eq!(scrolled(cx), 210.0, "End scrolls to the end");
    press(cx, "home");
    assert_eq!(scrolled(cx), 0.0);
}

#[gpui::test]
fn tab_scrolls_the_control_it_reaches_into_view(cx: &mut TestAppContext) {
    let buttons = || (0..12usize).map(|i| Button::new(("button", i), format!("Button {i}")));
    type Container = Box<dyn Fn() -> AnyElement>;
    let containers: [(&str, Container); 4] = [
        (
            "ScrollableArea",
            Box::new(move || {
                ScrollableArea::new("area", "Area")
                    .height(px(90.0))
                    .children(buttons().map(IntoElement::into_any_element))
                    .into_any_element()
            }),
        ),
        (
            "Drawer",
            Box::new(move || {
                Drawer::new("drawer", "Drawer")
                    .open(true)
                    .children(buttons())
                    .into_any_element()
            }),
        ),
        (
            "Drawer without a scrim",
            Box::new(move || {
                Drawer::new("drawer", "Drawer")
                    .open(true)
                    .has_scrim(false)
                    .children(buttons())
                    .into_any_element()
            }),
        ),
        (
            "Popover",
            Box::new(move || {
                Popover::new("popover", Button::new("go", "Go"))
                    .open(true)
                    .content(div().flex().flex_col().gap(px(20.0)).children(buttons()))
                    .into_any_element()
            }),
        ),
    ];
    for (name, container) in containers {
        let cx = mount_in_root(cx, container);
        cx.simulate_resize(gpui::size(px(300.0), px(200.0)));
        activate(cx);
        for _ in 0..3 {
            wait(cx, 1_000);
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }
        // The area itself may take focus first.
        for _ in 0..14 {
            press(cx, "tab");
            cx.update(|window, cx| window.draw(cx).clear(cx));
            let last = cx.update(|window, _| {
                let last = window.find_by_label("Button 11");
                (last.focused() == Some(true)).then(|| (last.visible(), last.bounds()))
            });
            if let Some((visible, bounds)) = last {
                let limit = if name == "ScrollableArea" {
                    90.0
                } else {
                    200.0
                };
                assert!(
                    visible && bounds.bottom() <= px(limit),
                    "{name}: {bounds:?}"
                );
                break;
            }
        }
        let focused = cx.update(|window, _| window.find_by_label("Button 11").focused());
        assert_eq!(focused, Some(true), "{name}: Tab reaches the last button");
    }
}

/// The scrollbar thumbs shown, as their bounds in pixels and their color:
/// quads as thick as a resting thumb and at least as long as the shortest.
fn scroll_thumbs(cx: &mut VisualTestContext) -> Vec<([f32; 4], gpui::Hsla)> {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        let mut thumbs: Vec<_> = window
            .rendered_scene()
            .quads
            .iter()
            .filter_map(|q| {
                let (at, size) = (q.bounds.origin, q.bounds.size);
                let bounds = [at.x.0, at.y.0, size.width.0, size.height.0].map(|v| v / scale);
                let [_, _, w, h] = bounds;
                let thumb = (w - 6.0).abs() < 0.01 && h >= 40.0 - 0.01
                    || (h - 6.0).abs() < 0.01 && w >= 40.0 - 0.01;
                let color = q.background.as_solid()?;
                (thumb && color.a > 0.0).then_some((bounds, color))
            })
            .collect();
        // GPUI draws a rounded quad in several clipped pieces.
        thumbs.dedup();
        thumbs
    })
}

fn always_show_scrollbars(cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let base = gpui_asterism::base::Theme::global_mut(cx);
        base.scrollbar = base
            .scrollbar
            .clone()
            .with_mode(gpui_asterism::base::ScrollbarMode::Always);
        window.refresh();
    });
}

#[gpui::test]
fn a_scrollable_area_shows_a_draggable_scrollbar_once_it_scrolls(cx: &mut TestAppContext) {
    let rows = |n: usize| (0..n).map(|_| div().h(px(30.0)).into_any_element());
    let cx = mount_in_root(cx, move || {
        div()
            .child(
                ScrollableArea::new("fits", "Fits")
                    .width(px(200.0))
                    .height(px(90.0))
                    .children(rows(3)),
            )
            .child(
                ScrollableArea::new("overflows", "Overflows")
                    .width(px(200.0))
                    .height(px(90.0))
                    .children(rows(10)),
            )
            .into_any_element()
    });
    cx.update(|_, cx| cx.set_reduce_motion(true));
    if cfg!(target_os = "linux") {
        assert_eq!(scroll_thumbs(cx), [], "at rest it is hidden");
    }
    cx.simulate_event(ScrollEvent {
        position: point(px(20.0), px(135.0)),
        delta: ScrollDelta::Pixels(point(px(0.0), px(-105.0))),
        ..Default::default()
    });
    let neutral = cx.update(|_, cx| cx.tokens().color.neutral.hsla());
    // The shortest thumb is 48px with 4px at each end, so it travels 42px:
    // half of them at half of the 210px of overflow.
    assert_eq!(
        scroll_thumbs(cx),
        [([190.0, 90.0 + 21.0 + 4.0, 6.0, 40.0], neutral)],
        "scrolling shows it, in Astryx's color"
    );
    drag(cx, (193.0, 130.0), (193.0, 300.0));
    assert_eq!(
        scroll_thumbs(cx),
        [([190.0, 90.0 + 42.0 + 4.0, 6.0, 40.0], neutral)],
        "a drag takes it to the end"
    );
}

#[gpui::test]
fn every_scrolling_component_shows_a_scrollbar(cx: &mut TestAppContext) {
    let blocks = || (0..12).map(|_| div().flex_none().h(px(40.0)).w(px(60.0)).into_any_element());
    let names = || (0..30).map(|i| SharedString::from(format!("Item {i}")));
    type Build = Box<dyn Fn() -> AnyElement>;
    let cases: [(&str, usize, Build); 11] = [
        (
            "VStack",
            1,
            Box::new(move || {
                VStack::new()
                    .h(px(120.0))
                    .scrollable("stack")
                    .children(blocks())
                    .into_any_element()
            }),
        ),
        (
            "Layout, with a landmark's role",
            1,
            Box::new(move || {
                div()
                    .size(px(200.0))
                    .child(
                        Layout::new().content(
                            LayoutContent::new()
                                .id("content")
                                .role(Role::Main)
                                .children(blocks()),
                        ),
                    )
                    .into_any_element()
            }),
        ),
        (
            "BottomSheet",
            1,
            Box::new(move || {
                gpui_asterism::BottomSheet::new("sheet", "Sheet")
                    .open(true)
                    .children(blocks())
                    .into_any_element()
            }),
        ),
        (
            "Drawer",
            1,
            Box::new(move || {
                Drawer::new("drawer", "Drawer")
                    .open(true)
                    .children(blocks())
                    .into_any_element()
            }),
        ),
        (
            "SideNav",
            1,
            Box::new(move || {
                div()
                    .h(px(200.0))
                    .child(SideNav::new("nav").children(blocks()))
                    .into_any_element()
            }),
        ),
        (
            "MobileNav",
            1,
            Box::new(move || {
                MobileNav::new("nav")
                    .open(true)
                    .children(blocks())
                    .into_any_element()
            }),
        ),
        (
            "Popover",
            1,
            Box::new(move || {
                Popover::new("popover", Button::new("go", "Go"))
                    .open(true)
                    .content(div().flex().flex_col().children(blocks()))
                    .into_any_element()
            }),
        ),
        (
            "Selector",
            1,
            Box::new(move || {
                Selector::new("fruit", "Fruit")
                    .open(true)
                    .options(names().map(|name| SelectorOption::new(name.clone(), name)))
                    .into_any_element()
            }),
        ),
        (
            "DropdownMenu",
            1,
            Box::new(move || {
                DropdownMenu::new("menu")
                    .open(true)
                    .children(names().map(DropdownMenuItem::new))
                    .into_any_element()
            }),
        ),
        (
            "Table",
            1,
            Box::new(|| {
                div()
                    .w(px(200.0))
                    .child(
                        Table::new("table")
                            .columns([
                                TableColumn::new("a", "A").width(ColumnWidth::Pixel(150.0)),
                                TableColumn::new("b", "B").width(ColumnWidth::Pixel(150.0)),
                            ])
                            .rows([TableRow::new("1")
                                .cells([TableCell::text("One"), TableCell::text("Two")])]),
                    )
                    .into_any_element()
            }),
        ),
        // Astryx hides this one (`scrollbarWidth: 'none'`).
        ("TabList", 0, Box::new(scrolling_tab_list("overview"))),
    ];
    for (name, count, build) in cases {
        let cx = mount_in_root(cx, build);
        cx.simulate_resize(gpui::size(px(300.0), px(300.0)));
        always_show_scrollbars(cx);
        for _ in 0..3 {
            wait(cx, 1_000);
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }
        assert_eq!(scroll_thumbs(cx).len(), count, "{name}");
    }
}

#[gpui::test]
fn right_to_left_an_area_scrolls_the_way_the_wheel_the_keys_and_the_focus_go(
    cx: &mut TestAppContext,
) {
    const RED: u32 = 0xFF0000;
    let cx = mount_in_root(cx, || {
        ScrollableArea::new("inline", "Inline")
            .axis(gpui_asterism::ScrollAxis::Inline)
            .width(px(200.0))
            .height(px(90.0))
            .child(
                gpui_asterism::HStack::new()
                    .w(px(500.0))
                    .child(Button::new("first", "First").on_click(|_, _, _| {}))
                    .child(div().flex_none().size(px(300.0)).bg(gpui::rgb(RED)))
                    .child(Button::new("last", "Last").on_click(|_, _, _| {})),
            )
            .into_any_element()
    });
    cx.update(|window, cx| {
        gpui_asterism::base::LayoutDirection::Rtl.set_global(cx);
        window.refresh();
    });
    always_show_scrollbars(cx);
    settle(cx);
    let red = |cx: &mut VisualTestContext| {
        settle(cx);
        cx.update(|window, _| {
            let scale = window.scale_factor();
            let color = gpui::Background::from(gpui::Hsla::from(gpui::rgb(RED)));
            let scene = window.rendered_scene();
            let quad = scene.quads.iter().find(|q| q.background == color);
            quad.expect("the red box shows").bounds.origin.x.0 / scale
        })
    };
    let thumb = |cx: &mut VisualTestContext| scroll_thumbs(cx)[0].0;
    let wheel = |cx: &mut VisualTestContext, dx: f32| {
        cx.simulate_event(ScrollEvent {
            position: point(px(100.0), px(45.0)),
            delta: ScrollDelta::Pixels(point(px(dx), px(0.0))),
            ..Default::default()
        });
    };

    let start = red(cx);
    let [x, _, width, _] = thumb(cx);
    assert!(x + width > 190.0, "the thumb starts at the right: {x}");
    wheel(cx, -50.0);
    assert_eq!(red(cx), start, "nothing lies to the right");
    wheel(cx, 50.0);
    assert_eq!(red(cx), start + 50.0, "the content follows the wheel");
    assert!(thumb(cx)[0] < x, "the thumb moves left");
    wheel(cx, -50.0);
    assert_eq!(red(cx), start);

    press(cx, "tab");
    press(cx, "left");
    assert!(red(cx) > start, "the left arrow shows what lies left");
    press(cx, "right");
    assert_eq!(red(cx), start);

    press(cx, "tab");
    press(cx, "tab");
    let button = focused_button(cx);
    assert_eq!(button.as_deref(), Some("Last"));
    let last = center_of(cx, "Last");
    assert!(last.0 > 0.0, "Tab reveals the last button: {last:?}");
}

#[gpui::test]
fn a_wheel_scrolls_only_the_innermost_area_until_its_end(cx: &mut TestAppContext) {
    let page = gpui::ScrollHandle::new();
    let cx = mount(cx, {
        let page = page.clone();
        move || {
            div()
                .id("page")
                .size_full()
                .overflow_y_scroll()
                .track_scroll(&page)
                .child(
                    ScrollableArea::new("inner", "Inner")
                        .height(px(90.0))
                        .children((0..10).map(|k| {
                            div()
                                .h(px(30.0))
                                .bg(gpui::rgb(0xFF0000 + k))
                                .into_any_element()
                        })),
                )
                .child(div().h(px(2000.0)))
                .into_any_element()
        }
    });
    let wheel = |cx: &mut VisualTestContext, dy: f32| {
        cx.simulate_event(ScrollEvent {
            position: point(px(20.0), px(45.0)),
            delta: ScrollDelta::Pixels(point(px(0.0), px(dy))),
            ..Default::default()
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
    };
    // How far the page and the area inside it have scrolled.
    let scrolled = |cx: &mut VisualTestContext| {
        let page = -f32::from(page.offset().y);
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let scale = window.scale_factor();
            let scene = window.rendered_scene();
            let inner = (0..10)
                .find_map(|k| {
                    let color = gpui::Background::from(gpui::Hsla::from(gpui::rgb(0xFF0000 + k)));
                    scene
                        .quads
                        .iter()
                        .find(|q| q.background == color)
                        .map(|q| 30.0 * k as f32 - (q.bounds.origin.y.0 / scale + page))
                })
                .expect("a row shows");
            (page, inner)
        })
    };
    assert_eq!(scrolled(cx), (0.0, 0.0));
    wheel(cx, -100.0);
    assert_eq!(
        scrolled(cx),
        (0.0, 100.0),
        "the area scrolls, the page stays"
    );
    wheel(cx, -100.0);
    wheel(cx, -100.0);
    assert_eq!(scrolled(cx).1, 210.0, "the area stops at its end");
    assert_eq!(
        scrolled(cx).0,
        0.0,
        "the wheel that reached it is still the area's"
    );
    wheel(cx, -50.0);
    assert_eq!(scrolled(cx), (50.0, 210.0), "past its end the page scrolls");
}

#[gpui::test]
fn the_wheel_scrolls_the_page_through_a_control_over_content(cx: &mut TestAppContext) {
    let page = gpui::ScrollHandle::new();
    let cx = mount(cx, {
        let page = page.clone();
        move || {
            div()
                .id("page")
                .size_full()
                .overflow_y_scroll()
                .track_scroll(&page)
                .child(
                    gpui_asterism::ChatComposer::new("composer")
                        .disabled(true)
                        .on_submit(|_, _, _| {}),
                )
                .child(gpui_asterism::Carousel::new("row").label("Row").children(
                    (0..5).map(|_| div().flex_none().w(px(100.0)).h(px(80.0)).child("x")),
                ))
                .child(div().h(px(2000.0)))
                .into_any_element()
        }
    });
    settle(cx);
    let next = cx.update(|window, _| window.find_by_label("Scroll right").bounds().center());
    for at in [point(px(60.0), px(20.0)), next] {
        page.set_offset(point(px(0.0), px(0.0)));
        settle(cx);
        cx.simulate_event(ScrollEvent {
            position: at,
            delta: ScrollDelta::Pixels(point(px(0.0), px(-30.0))),
            ..Default::default()
        });
        settle(cx);
        assert_eq!(page.offset().y, px(-30.0), "at {at:?}");
    }
}

#[gpui::test]
fn an_upright_wheel_over_what_scrolls_sideways_scrolls_the_page(cx: &mut TestAppContext) {
    let page = gpui::ScrollHandle::new();
    let cx = mount(cx, {
        let page = page.clone();
        move || {
            div()
                .id("page")
                .size_full()
                .overflow_y_scroll()
                .track_scroll(&page)
                .contain_scroll(&page)
                .child(
                    ScrollableArea::new("inner", "Inner")
                        .axis(gpui_asterism::ScrollAxis::Inline)
                        .height(px(90.0))
                        .child(div().w(px(900.0)).h(px(60.0)).bg(gpui::rgb(0xFF0000))),
                )
                .child(div().h(px(2000.0)))
                .into_any_element()
        }
    });
    cx.update(|_, cx| cx.set_reduce_motion(true));
    settle(cx);
    let mut wheel = |dx: f32, dy: f32| {
        cx.simulate_event(ScrollEvent {
            position: point(px(20.0), px(20.0)),
            delta: ScrollDelta::Lines(point(dx, dy)),
            ..Default::default()
        });
        settle(cx);
        cx.update(|window, _| {
            let color = gpui::Background::from(gpui::Hsla::from(gpui::rgb(0xFF0000)));
            let scale = window.scale_factor();
            let scene = window.rendered_scene();
            let quad = scene.quads.iter().find(|q| q.background == color);
            let origin = quad.expect("the content shows").bounds.origin;
            (origin.x.0 / scale, -f32::from(page.offset().y))
        })
    };
    let (start, _) = wheel(0.0, 0.0);
    let (x, down) = wheel(0.0, -1.0);
    assert_eq!(x, start, "an upright wheel leaves the content");
    assert!(down > 0.0, "and scrolls the page");
    let (x, y) = wheel(-1.0, 0.0);
    assert!(x < start, "a sideways one moves the content");
    assert_eq!(y, down, "and not the page");
}

#[gpui::test]
fn a_mouse_wheel_step_glides_where_a_touchpad_follows_at_once(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        ScrollableArea::new("area", "Area")
            .height(px(90.0))
            .children((0..10).map(|k| {
                div()
                    .h(px(30.0))
                    .bg(gpui::rgb(0xFF0000 + k))
                    .into_any_element()
            }))
            .into_any_element()
    });
    let scrolled = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let scale = window.scale_factor();
            let scene = window.rendered_scene();
            (0..10)
                .find_map(|k| {
                    let color = gpui::Background::from(gpui::Hsla::from(gpui::rgb(0xFF0000 + k)));
                    scene
                        .quads
                        .iter()
                        .find(|q| q.background == color)
                        .map(|q| 30.0 * k as f32 - q.bounds.origin.y.0 / scale)
                })
                .expect("a row shows")
        })
    };
    let wheel = |cx: &mut VisualTestContext, delta: ScrollDelta| {
        cx.simulate_event(ScrollEvent {
            position: point(px(20.0), px(45.0)),
            delta,
            ..Default::default()
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
    };
    let frame_after = |cx: &mut VisualTestContext, ms: u64| {
        cx.executor().advance_clock(Duration::from_millis(ms));
        cx.update(|window, cx| {
            window.simulate_next_frame(cx);
            window.draw(cx).clear(cx);
        });
    };
    cx.update(|_, cx| cx.set_reduce_motion(true));
    wheel(cx, ScrollDelta::Lines(point(0.0, -1.0)));
    let step = scrolled(cx);
    assert!(step > 0.0, "under reduced motion a step jumps");
    cx.update(|_, cx| cx.set_reduce_motion(false));

    wheel(cx, ScrollDelta::Lines(point(0.0, -1.0)));
    assert_eq!(scrolled(cx), step, "a wheel step does not jump");
    frame_after(cx, 50);
    let partway = scrolled(cx);
    assert!(
        partway > step && partway < 2.0 * step,
        "it glides: {partway} between {step} and {}",
        2.0 * step
    );
    // A second step adds to where the first was going.
    wheel(cx, ScrollDelta::Lines(point(0.0, -1.0)));
    for _ in 0..10 {
        frame_after(cx, 20);
    }
    assert_eq!(
        scrolled(cx),
        3.0 * step,
        "it lands where both steps sent it"
    );

    wheel(cx, ScrollDelta::Pixels(point(px(0.0), px(-10.0))));
    assert_eq!(
        scrolled(cx),
        3.0 * step + 10.0,
        "a touchpad moves it at once"
    );
    for _ in 0..10 {
        frame_after(cx, 20);
    }
    assert_eq!(scrolled(cx), 3.0 * step + 10.0, "one move does not coast");

    // macOS and Windows send a touchpad's momentum themselves.
    if cfg!(not(target_os = "linux")) {
        return;
    }
    let swipe = |cx: &mut VisualTestContext, by: f32| {
        for _ in 0..4 {
            wheel(cx, ScrollDelta::Pixels(point(px(0.0), px(by))));
            frame_after(cx, 8);
        }
        scrolled(cx)
    };
    let coast = |cx: &mut VisualTestContext| {
        for _ in 0..150 {
            frame_after(cx, 20);
        }
        scrolled(cx)
    };
    let top = |cx: &mut VisualTestContext| {
        wheel(cx, ScrollDelta::Pixels(point(px(0.0), px(1000.0))));
        coast(cx);
        assert_eq!(scrolled(cx), 0.0);
    };
    top(cx);
    let lifted = swipe(cx, -2.0);
    assert!(
        (8.0..9.0).contains(&lifted),
        "the content follows the fingers: {lifted}"
    );
    let ended = coast(cx);
    assert!(
        ended > lifted + 20.0 && ended < 200.0,
        "a lifted swipe coasts: {ended}"
    );

    top(cx);
    swipe(cx, -0.25);
    assert_eq!(coast(cx), 1.0, "a slow swipe ends where the fingers do");

    top(cx);
    swipe(cx, -2.0);
    frame_after(cx, 30);
    frame_after(cx, 30);
    let moving = scrolled(cx);
    assert!(moving > 8.0);
    cx.simulate_mouse_down(
        point(px(20.0), px(45.0)),
        gpui::MouseButton::Left,
        gpui::Modifiers::default(),
    );
    assert_eq!(coast(cx), moving, "a press ends the coast");

    top(cx);
    swipe(cx, -20.0);
    assert_eq!(coast(cx), 210.0, "a coast ends where the content does");

    top(cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    let lifted = swipe(cx, -2.0);
    assert_eq!(coast(cx), lifted, "reduced motion takes the coast away");
}

#[gpui::test]
fn panels_of_one_helper_scroll_on_their_own(cx: &mut TestAppContext) {
    use gpui_asterism::{LayoutPanel, Resizable, ResizableState};
    let resizable = Rc::new(Cell::new(false));
    let cx = mount_in_root(cx, {
        let resizable = resizable.clone();
        move || {
            let panel = |name: &'static str| {
                let panel = LayoutPanel::new()
                    .width(px(100.0))
                    .child(div().h(px(900.0)).child(Button::new(name, name)));
                if resizable.get() {
                    panel.resizable(&Resizable::new(name, ResizableState::new(100.0)))
                } else {
                    panel
                }
            };
            div()
                .h(px(200.0))
                .flex()
                .flex_col()
                .child(
                    gpui_asterism::Layout::new()
                        .start(panel("Start"))
                        .content("Content")
                        .end(panel("End")),
                )
                .into_any_element()
        }
    });
    // A screen reader finds an element each: two of one id panic.
    accessibility_tree(cx);
    for with_regions in [false, true] {
        resizable.set(with_regions);
        cx.update(|window, _| window.refresh());
        settle(cx);
        let before = center_of_label(cx, "Start");
        let end = center_of_label(cx, "End");
        cx.simulate_event(gpui::ScrollEvent {
            position: point(px(50.0), px(100.0)),
            delta: gpui::ScrollDelta::Pixels(point(px(0.0), px(-60.0))),
            ..Default::default()
        });
        settle(cx);
        assert_eq!(center_of_label(cx, "Start").1, before.1 - 60.0);
        assert_eq!(center_of_label(cx, "End"), end, "the other stays");
    }
}
