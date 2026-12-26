//! `SegmentedControl`.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui_asterism::{
    ActiveTheme as _, ColorExt as _, InteractiveElement as _, IntoElement, Modifiers, MouseButton,
    ParentElement as _, SharedString, TestAppContext, VisualTestContext, div, point, px,
};

use crate::common::*;

#[gpui::test]
fn segmented_control_reports_the_picked_value(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("week")));
    let changes = Rc::new(Cell::new(0));
    let cx = mount(cx, segmented(&value, &changes, false));

    click(cx, 50.0, 16.0);
    assert_eq!(&*value.borrow(), "day");
    // Picking the selected segment, or a disabled one, reports nothing.
    click(cx, 50.0, 16.0);
    click(cx, 250.0, 16.0);
    assert_eq!(changes.get(), 1);

    // The group is one tab stop, entered on the selected segment; the arrow
    // keys move and pick, skipping the disabled segment and wrapping.
    cx.update(|window, cx| {
        window.blur(cx);
        window.focus_next(cx);
    });
    press(cx, "right");
    assert_eq!(&*value.borrow(), "week");
    press(cx, "right");
    assert_eq!(&*value.borrow(), "day");
    press(cx, "left");
    assert_eq!(&*value.borrow(), "week");
    assert_eq!(changes.get(), 4);
}

#[gpui::test]
fn home_and_end_pick_a_segment_and_vertical_arrows_do_not(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("week")));
    let changes = Rc::new(Cell::new(0));
    let passed = Rc::new(Cell::new(0));
    let cx = mount(cx, {
        let (control, passed) = (segmented(&value, &changes, false), passed.clone());
        move || {
            let passed = passed.clone();
            div()
                .on_key_down(move |_, _, _| passed.set(passed.get() + 1))
                .child(control())
                .into_any_element()
        }
    });
    cx.update(|window, cx| window.focus_next(cx));
    press(cx, "down");
    press(cx, "up");
    assert_eq!((changes.get(), passed.get()), (0, 2), "left to the parents");
    press(cx, "home");
    assert_eq!(&*value.borrow(), "day");
    press(cx, "home");
    assert_eq!(changes.get(), 1);
    press(cx, "end");
    assert_eq!(&*value.borrow(), "week", "the last one is disabled");
    press(cx, "right");
    assert_eq!(&*value.borrow(), "day", "focus moved along");
    assert_eq!(passed.get(), 2);
}

#[gpui::test]
fn a_press_picks_the_segment_it_ends_on(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("week")));
    let changes = Rc::new(Cell::new(0));
    let cx = mount(cx, segmented(&value, &changes, false));
    let mut slide = |from: f32, to: (f32, f32)| {
        let (from, to) = (point(px(from), px(16.0)), point(px(to.0), px(to.1)));
        cx.simulate_mouse_move(from, None, Modifiers::default());
        cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
        (value.borrow().to_string(), changes.get())
    };
    assert_eq!(slide(150.0, (50.0, 16.0)), ("day".into(), 1));
    assert_eq!(slide(50.0, (250.0, 16.0)), ("day".into(), 1), "disabled");
    assert_eq!(slide(150.0, (150.0, 200.0)), ("day".into(), 1), "outside");
    assert_eq!(slide(250.0, (150.0, 16.0)), ("week".into(), 2));
    assert_eq!(slide(50.0, (50.0, 16.0)), ("day".into(), 3), "a click");
}

#[gpui::test]
fn disabled_segmented_control_does_not_change(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("week")));
    let changes = Rc::new(Cell::new(0));
    let cx = mount(cx, segmented(&value, &changes, true));

    click(cx, 50.0, 16.0);
    cx.update(|window, cx| {
        window.blur(cx);
        window.focus_next(cx);
    });
    press(cx, "space");
    assert_eq!(changes.get(), 0);
    assert_eq!(&*value.borrow(), "week");
}

#[gpui::test]
fn segmented_selection_slides_and_respects_reduced_motion(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("week")));
    let changes = Rc::new(Cell::new(0));
    let cx = mount(cx, segmented(&value, &changes, false));
    // The left edges of the selected surface: quads in the surface color as
    // tall as a segment. The scene splits a rounded quad into clipped tiles
    // that share its bounds.
    let surface_x = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let t = cx.tokens();
            let surface = gpui::Background::from(t.color.background_surface.hsla());
            let height = (t.size.element_md - 4.0) * window.scale_factor();
            window
                .rendered_scene()
                .quads
                .iter()
                .filter(|q| {
                    q.background == surface && (q.bounds.size.height.0 - height).abs() < 0.5
                })
                .map(|q| q.bounds.origin.x.0 / window.scale_factor())
                .fold(Vec::<f32>::new(), |mut xs, x| {
                    if !xs.contains(&x) {
                        xs.push(x);
                    }
                    xs
                })
        })
    };
    let at_rest = surface_x(cx);
    assert_eq!(at_rest.len(), 1, "{at_rest:?}");
    let week = at_rest[0];

    click(cx, 50.0, 16.0);
    let start = surface_x(cx);
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(40));
    let moving = surface_x(cx);
    assert_eq!(moving.len(), 1, "one lens while sliding: {moving:?}");
    assert!(
        moving[0] < start[0] + 0.01 && moving[0] < week && moving[0] > 2.5,
        "the lens should be between Week and Day: {start:?} {moving:?}"
    );
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(400));
    let day = surface_x(cx);
    assert!((day[0] - 2.0).abs() < 0.01, "at rest on Day: {day:?}");

    cx.update(|_, cx| cx.set_reduce_motion(true));
    click(cx, 150.0, 16.0);
    let jumped = surface_x(cx);
    assert!((jumped[0] - week).abs() < 0.01, "moved at once: {jumped:?}");
}
