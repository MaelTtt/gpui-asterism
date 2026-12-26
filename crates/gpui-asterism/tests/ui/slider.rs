//! `Slider`.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui_asterism::{
    IntoElement, Modifiers, MouseButton, ParentElement as _, Slider, SliderMark, SliderValue,
    Styled as _, TestAppContext, VisualTestContext, div, point, px,
};

use crate::common::*;

#[gpui::test]
fn slider_steps_with_keyboard_and_reports_change_and_end(cx: &mut TestAppContext) {
    let value = Rc::new(Cell::new(50.0_f32));
    let changes = Rc::new(RefCell::new(Vec::<SliderValue>::new()));
    let ends = Rc::new(RefCell::new(Vec::<SliderValue>::new()));
    let cx = mount_in_root(cx, {
        let value = value.clone();
        let changes = changes.clone();
        let ends = ends.clone();
        move || {
            let v = value.clone();
            let c = changes.clone();
            let e = ends.clone();
            Slider::new("vol", "Volume")
                .value(value.get())
                .min(0.0)
                .max(100.0)
                .step(5.0)
                .width(px(200.0))
                .on_change(move |next, _, _| {
                    v.set(next.end());
                    c.borrow_mut().push(*next);
                })
                .on_change_end(move |next, _, _| {
                    e.borrow_mut().push(*next);
                })
                .into_any_element()
        }
    });

    press(cx, "tab");
    press(cx, "right");
    assert_eq!(value.get(), 55.0);
    press(cx, "left");
    assert_eq!(value.get(), 50.0);
    press(cx, "pageup");
    assert_eq!(value.get(), 100.0);
    press(cx, "home");
    assert_eq!(value.get(), 0.0);
    press(cx, "end");
    assert_eq!(value.get(), 100.0);

    assert_eq!(
        *changes.borrow(),
        vec![
            SliderValue::Single(55.0),
            SliderValue::Single(50.0),
            SliderValue::Single(100.0),
            SliderValue::Single(0.0),
            SliderValue::Single(100.0),
        ]
    );
    assert_eq!(*ends.borrow(), *changes.borrow());
}

#[gpui::test]
fn range_slider_steps_each_thumb_and_enforces_min_steps_between_thumbs(cx: &mut TestAppContext) {
    let range = Rc::new(Cell::new((30.0_f32, 50.0_f32)));
    let cx = mount_in_root(cx, {
        let range = range.clone();
        move || {
            let r = range.clone();
            Slider::new("price", "Price")
                .value(range.get())
                .min(0.0)
                .max(100.0)
                .step(5.0)
                .min_steps_between_thumbs(2)
                .width(px(200.0))
                .on_change(move |next, _, _| {
                    r.set((next.start(), next.end()));
                })
                .into_any_element()
        }
    });

    // First Tab lands on the minimum (start) thumb.
    press(cx, "tab");
    press(cx, "right");
    assert_eq!(range.get(), (35.0, 50.0));
    press(cx, "right");
    assert_eq!(range.get(), (40.0, 50.0));
    // Further right is blocked by min_steps_between_thumbs = 2 (gap = 10).
    press(cx, "right");
    assert_eq!(range.get(), (40.0, 50.0));

    // Second Tab moves to the maximum (end) thumb.
    press(cx, "tab");
    press(cx, "left");
    assert_eq!(range.get(), (40.0, 50.0), "end thumb stops at min gap");
    press(cx, "right");
    assert_eq!(range.get(), (40.0, 55.0));
}

/// What a slider reported.
#[derive(Clone, Default)]
struct Slid {
    changes: Rc<RefCell<Vec<SliderValue>>>,
    ends: Rc<RefCell<Vec<SliderValue>>>,
}

impl Slid {
    fn changes(&self) -> Vec<SliderValue> {
        std::mem::take(&mut self.changes.borrow_mut())
    }

    fn ends(&self) -> Vec<SliderValue> {
        std::mem::take(&mut self.ends.borrow_mut())
    }
}

/// A slider from 0 to 100 whose thumb travels two pixels for each, from
/// x = 10, with its middle at y = 10.
fn mount_slider<'a>(
    cx: &'a mut TestAppContext,
    value: SliderValue,
    slid: &Slid,
    with: impl Fn(Slider) -> Slider + 'static,
) -> &'a mut VisualTestContext {
    let value = Rc::new(Cell::new(value));
    let slid = slid.clone();
    let cx = mount_in_root(cx, move || {
        let (value, changes, ends) = (value.clone(), slid.changes.clone(), slid.ends.clone());
        let slider = Slider::new("slider", "Price")
            .label_hidden(true)
            .value(value.get())
            .width(px(220.0))
            .on_change(move |next, _, _| {
                value.set(*next);
                changes.borrow_mut().push(*next);
            })
            .on_change_end(move |next, _, _| ends.borrow_mut().push(*next));
        with(slider).into_any_element()
    });
    activate(cx);
    settle(cx);
    cx
}

fn drag_to(cx: &mut VisualTestContext, at: At) {
    cx.simulate_mouse_move(at, Some(MouseButton::Left), Modifiers::default());
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn press_at(cx: &mut VisualTestContext, at: At) {
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

#[gpui::test]
fn a_press_on_a_range_track_moves_the_nearest_thumb_and_drags_it(cx: &mut TestAppContext) {
    let slid = Slid::default();
    let range = SliderValue::Range;
    let cx = mount_slider(cx, range(20.0, 80.0), &slid, |slider| slider);
    press_at(cx, on_track(60.0));
    assert_eq!(slid.changes(), [range(20.0, 60.0)]);
    assert_eq!(focused_node(cx).as_deref(), Some("Maximum value"));
    drag_to(cx, on_track(70.0));
    // Far off the track, twice at one value.
    drag_to(cx, on_track(40.0) + point(px(0.0), px(200.0)));
    drag_to(cx, on_track(40.0));
    assert_eq!(slid.changes(), [range(20.0, 70.0), range(20.0, 40.0)]);
    drag_to(cx, on_track(5.0));
    assert_eq!(
        slid.changes(),
        [range(20.0, 20.0)],
        "the thumbs do not pass"
    );
    assert_eq!(slid.ends(), []);
    let_go(cx, on_track(5.0), MouseButton::Left);
    assert_eq!(slid.ends(), [range(20.0, 20.0)]);
    drag_to(cx, on_track(50.0));
    assert_eq!(slid.changes(), [], "let go");
}

#[gpui::test]
fn a_thumb_moves_by_as_much_as_the_pointer_that_holds_it(cx: &mut TestAppContext) {
    let slid = Slid::default();
    let single = SliderValue::Single;
    let cx = mount_slider(cx, single(50.0), &slid, |slider| slider);
    let held = on_track(50.0) + point(px(8.0), px(0.0));
    press_at(cx, held);
    drag_to(cx, held + point(px(0.0), px(3.0)));
    assert_eq!(slid.changes(), [], "it stays under an off-center press");
    drag_to(cx, held + point(px(20.0), px(0.0)));
    drag_to(cx, held + point(px(20.5), px(0.0)));
    assert_eq!(slid.changes(), [single(60.0)]);
    let_go(cx, held, MouseButton::Left);
    assert_eq!(slid.ends(), [single(60.0)]);
}

#[gpui::test]
fn the_first_movement_picks_one_of_two_thumbs_at_one_value(cx: &mut TestAppContext) {
    let range = SliderValue::Range;
    for at in [0.0, 50.0, 100.0] {
        for by in [-10.0, 10.0] {
            let to = at + by;
            if !(0.0..=100.0).contains(&to) {
                continue;
            }
            let slid = Slid::default();
            let cx = mount_slider(cx, range(at, at), &slid, |slider| slider);
            press_at(cx, on_track(at));
            drag_to(cx, on_track(to));
            let moved = range(at.min(to), at.max(to));
            assert_eq!(slid.changes(), [moved], "from {at} to {to}");
            let focused = if by < 0.0 { "Minimum" } else { "Maximum" };
            assert_eq!(focused_node(cx), Some(format!("{focused} value")));
            // Back past the other thumb, which takes over.
            let back = at - by;
            if (0.0..=100.0).contains(&back) {
                drag_to(cx, on_track(back));
                assert_eq!(slid.changes(), [range(at.min(back), at.max(back))]);
            }
            let_go(cx, on_track(at), MouseButton::Left);
        }
    }
}

#[gpui::test]
fn a_press_on_a_mark_lands_on_a_step_and_drags(cx: &mut TestAppContext) {
    let slid = Slid::default();
    let single = SliderValue::Single;
    let cx = mount_slider(cx, single(50.0), &slid, |slider| {
        let mark = SliderMark::new(22.0).label("Around twenty-two");
        slider.step(10.0).marks([mark])
    });
    // On the label's far end, below the track.
    let label = on_track(22.0) + point(px(30.0), px(24.0));
    press_at(cx, label);
    drag_to(cx, label + point(px(1.0), px(0.0)));
    assert_eq!(slid.changes(), [single(20.0)]);
    drag_to(cx, on_track(71.0));
    assert_eq!(slid.changes(), [single(70.0)]);
    let_go(cx, on_track(71.0), MouseButton::Left);
    assert_eq!(slid.ends(), [single(70.0)]);
}

#[gpui::test]
fn screen_readers_find_one_slider_for_each_thumb(cx: &mut TestAppContext) {
    let slid = Slid::default();
    let cx = mount_slider(cx, SliderValue::Range(20.0, 80.0), &slid, |slider| {
        slider.format_value(|value| format!("${value}").into())
    });
    let sliders = nodes_with_role(cx, "Slider");
    assert_eq!(sliders.len(), 2, "{sliders:?}");
    let groups = nodes_with_role(cx, "Group");
    assert!(groups.iter().any(|group| group["label"] == "Price"));
    let node = written_node(cx, "Maximum value");
    assert_eq!(node.value(), Some("$80"));
    assert_eq!(node.numeric_value(), Some(80.0));
}

#[gpui::test]
fn slider_value_tooltip_opens_on_focus_and_closes_on_escape(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        div()
            .pt(px(80.0))
            .child(
                Slider::new("tip-slider", "Level")
                    .value(42.0)
                    .width(px(200.0)),
            )
            .into_any_element()
    });
    cx.update(|_, cx| cx.set_reduce_motion(true));
    assert!(tooltip_surface(cx).is_none());

    press(cx, "tab");
    // Draw once more so Tooltip paints after measuring its trigger bounds.
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(
        tooltip_surface(cx).is_some(),
        "value tooltip opens when thumb receives keyboard focus"
    );

    press(cx, "escape");
    assert!(
        tooltip_surface(cx).is_none(),
        "Escape dismisses the focused value tooltip"
    );
}

#[gpui::test]
fn disabled_slider_refuses_keys_and_shows_disabled_message_on_focus(cx: &mut TestAppContext) {
    let value = Rc::new(Cell::new(50.0_f32));
    let cx = mount_in_root(cx, {
        let value = value.clone();
        move || {
            let v = value.clone();
            div()
                .pt(px(80.0))
                .child(
                    Slider::new("locked", "Locked")
                        .value(value.get())
                        .disabled(true)
                        .disabled_message("Locked while sharing")
                        .width(px(200.0))
                        .on_change(move |next, _, _| v.set(next.end())),
                )
                .into_any_element()
        }
    });
    cx.update(|_, cx| cx.set_reduce_motion(true));

    press(cx, "tab");
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(
        tooltip_surface(cx).is_some(),
        "disabled_message tooltip opens on keyboard focus"
    );

    press(cx, "right");
    assert_eq!(value.get(), 50.0, "disabled slider ignores arrow keys");
}
