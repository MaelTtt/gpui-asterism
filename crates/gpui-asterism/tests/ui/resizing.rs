//! `Resizable` panes and the side navigation's edge.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui_asterism::{
    Button, IntoElement, LayoutPanel, Modifiers, MouseButton, ParentElement as _, Resizable,
    ResizableState, ResizeHandle, Role, SideNav, Styled as _, TestAppContext, VisualTestContext,
    Window, div, point, px, test::TestQueryExt as _,
};

use crate::common::*;

/// A resizable start panel holding a button, its handle (with a divider)
/// and the rest of a 300px window. The panel starts 100px wide.
/// Whether every resize handle offers assistive technology its two steps.
fn handles_step(cx: &mut VisualTestContext) -> bool {
    let tree = accessibility_tree(cx);
    let nodes = tree.as_object().unwrap().values();
    let handles: Vec<_> = nodes
        .filter(|node| node["aria"]["role"] == "Splitter")
        .map(|node| node["aria"]["on_action"].to_string())
        .collect();
    assert!(!handles.is_empty());
    handles
        .iter()
        .all(|actions| actions.contains("Increment") && actions.contains("Decrement"))
}

#[gpui::test]
fn a_column_resize_handle_steps_for_assistive_technology(cx: &mut TestAppContext) {
    let cx = mount(cx, || resize_table(&Rc::default(), &Rc::default()));
    assert!(handles_step(cx));
}

#[gpui::test]
fn a_resize_handle_steps_for_assistive_technology(cx: &mut TestAppContext) {
    let state = Rc::new(Cell::new(ResizableState::new(100.0)));
    let cx = mount_resizable(cx, &state, true);
    assert!(handles_step(cx));
}

fn mount_resizable<'a>(
    cx: &'a mut TestAppContext,
    state: &Rc<Cell<ResizableState>>,
    collapsible: bool,
) -> &'a mut VisualTestContext {
    let state = state.clone();
    mount_in_root(cx, move || {
        let kept = state.clone();
        let region = Resizable::new("side", state.get())
            .min_size(60.0)
            .max_size(200.0)
            .collapsible(collapsible)
            .on_change(move |next, window, _| {
                kept.set(*next);
                window.refresh();
            });
        div()
            .flex()
            .size_full()
            .child(
                LayoutPanel::new()
                    .resizable(&region)
                    .child(Button::new("inside", "Inside")),
            )
            .child(ResizeHandle::new(&region).has_divider(true))
            .child(div().flex_1())
            .into_any_element()
    })
}

#[gpui::test]
fn resize_handle_steps_with_keyboard_and_collapses(cx: &mut TestAppContext) {
    let state = Rc::new(Cell::new(ResizableState::new(100.0)));
    let cx = mount_resizable(cx, &state, true);
    let size = |state: &Rc<Cell<ResizableState>>| state.get().size;

    // The button inside the panel, then the handle.
    press(cx, "tab");
    press(cx, "tab");
    press(cx, "right");
    assert_eq!(size(&state), 110.0);
    press(cx, "shift-right");
    assert_eq!(size(&state), 160.0);
    press(cx, "left");
    assert_eq!(size(&state), 150.0);
    press(cx, "end");
    assert_eq!(size(&state), 200.0);
    press(cx, "home");
    assert_eq!(size(&state), 60.0);

    // Enter collapses and keeps the size; Enter again opens it.
    press(cx, "enter");
    assert_eq!(state.get(), ResizableState::new(60.0).collapsed(true));
    press(cx, "enter");
    assert_eq!(state.get(), ResizableState::new(60.0));

    // Below the collapsed size, a step down collapses; the growing arrow
    // opens it one step past the minimum.
    press(cx, "shift-left");
    assert!(state.get().collapsed);
    press(cx, "left");
    assert!(state.get().collapsed);
    press(cx, "right");
    assert_eq!(state.get(), ResizableState::new(70.0));
}

#[gpui::test]
fn a_collapsing_panel_slides_shut_and_open(cx: &mut TestAppContext) {
    let state = Rc::new(Cell::new(ResizableState::new(100.0)));
    let cx = mount_resizable(cx, &state, true);
    let handle = |cx: &mut VisualTestContext| {
        let splitter = |window: &mut Window| window.find_all_by_role(Role::Splitter);
        cx.update(|window, _| f32::from(splitter(window)[0].bounds().left()))
    };
    let inside = |cx: &mut VisualTestContext| {
        cx.update(|window, _| {
            let button = window.try_find_by_label("Inside")?;
            Some(f32::from(button.bounds().left()))
        })
    };
    let at_rest = inside(cx);
    assert_eq!(handle(cx), 100.0);
    press(cx, "tab");
    press(cx, "tab");

    let later = |cx: &mut VisualTestContext, ms: u64| {
        wait(cx, ms);
        settle(cx);
    };

    press_settled(cx, "enter");
    later(cx, 60);
    let midway = handle(cx);
    assert!(midway > 0.0 && midway < 100.0, "{midway}");
    // Its content stays where it is behind the edge.
    assert_eq!(inside(cx), at_rest);
    later(cx, 1000);
    assert_eq!((handle(cx), inside(cx)), (0.0, None));

    press_settled(cx, "enter");
    later(cx, 60);
    let midway = handle(cx);
    assert!(midway > 0.0 && midway < 100.0, "{midway}");
    later(cx, 1000);
    assert_eq!((handle(cx), inside(cx)), (100.0, at_rest));

    cx.update(|_, cx| cx.set_reduce_motion(true));
    press(cx, "enter");
    settle(cx);
    assert_eq!(handle(cx), 0.0);
}

#[gpui::test]
fn a_side_nav_slides_to_its_rail_and_back(cx: &mut TestAppContext) {
    let collapsed = Rc::new(Cell::new(false));
    let cx = mount_in_root(cx, {
        let collapsed = collapsed.clone();
        move || {
            gpui_asterism::HStack::new()
                .w(px(600.0))
                .h(px(200.0))
                .child(
                    SideNav::new("nav")
                        .collapsible(true)
                        .collapsed(collapsed.get()),
                )
                .child(Button::new("beside", "Beside"))
                .into_any_element()
        }
    });
    let beside = |cx: &mut VisualTestContext| {
        cx.update(|window, _| f32::from(window.find_by_label("Beside").bounds().left()))
    };
    let turn = |cx: &mut VisualTestContext, to: bool| {
        collapsed.set(to);
        cx.update(|window, _| window.refresh());
        settle(cx);
        wait(cx, 60);
        settle(cx);
        let midway = beside(cx);
        wait(cx, 1000);
        settle(cx);
        (midway, beside(cx))
    };
    let open = beside(cx);
    let (midway, rail) = turn(cx, true);
    assert!(rail < midway && midway < open, "{rail} {midway} {open}");
    let (midway, back) = turn(cx, false);
    assert!(rail < midway && midway < open, "{rail} {midway} {open}");
    assert_eq!(back, open);
}

#[gpui::test]
fn a_side_nav_follows_its_dragged_edge_in_both_directions(cx: &mut TestAppContext) {
    let width = Rc::new(Cell::new(0.0));
    let cx = mount_in_root(cx, {
        let width = width.clone();
        move || {
            let width = width.clone();
            gpui_asterism::HStack::new()
                .w(px(600.0))
                .h(px(200.0))
                .child(
                    SideNav::new("nav")
                        .resizable(true)
                        .default_width(px(260.0))
                        .on_width_change(move |to, _, _| width.set(f32::from(*to))),
                )
                .into_any_element()
        }
    });
    let drag = |cx: &mut VisualTestContext, from: f32, to: f32| {
        let at = |x: f32| point(px(x), px(100.0));
        let (left, none) = (MouseButton::Left, Modifiers::default());
        cx.simulate_mouse_down(at(from), left, none);
        // The first move starts the drag.
        cx.simulate_mouse_move(at(f32::midpoint(from, to)), left, none);
        cx.simulate_mouse_move(at(to), left, none);
        cx.simulate_mouse_up(at(to), left, none);
        settle(cx);
    };
    // Further than the edge follows in a frame, over the page beside it.
    drag(cx, 258.0, 358.0);
    assert_eq!(width.get(), 360.0);
    drag(cx, 358.0, 298.0);
    assert_eq!(width.get(), 300.0);

    cx.update(|window, cx| {
        gpui_asterism::base::LayoutDirection::Rtl.set_global(cx);
        window.refresh();
    });
    settle(cx);
    drag(cx, 302.0, 202.0);
    assert_eq!(width.get(), 400.0);
    drag(cx, 202.0, 252.0);
    assert_eq!(width.get(), 350.0);
}

#[gpui::test]
fn right_to_left_a_resize_handle_grows_its_pane_leftward(cx: &mut TestAppContext) {
    let state = Rc::new(Cell::new(ResizableState::new(100.0)));
    let cx = mount_resizable(cx, &state, true);
    cx.update(|_, cx| gpui_asterism::base::LayoutDirection::Rtl.set_global(cx));
    settle(cx);
    press(cx, "tab");
    press(cx, "tab");
    press(cx, "left");
    assert_eq!(state.get().size, 110.0);
    press(cx, "right");
    press(cx, "right");
    assert_eq!(state.get().size, 90.0);
}

#[gpui::test]
fn resize_handle_ignores_keys_it_does_not_own(cx: &mut TestAppContext) {
    let state = Rc::new(Cell::new(ResizableState::new(100.0)));
    let cx = mount_resizable(cx, &state, false);
    press(cx, "tab");
    press(cx, "tab");
    press(cx, "ctrl-right");
    press(cx, "enter");
    press(cx, "shift-left");
    press(cx, "shift-left");
    // Not collapsible: Enter does nothing and the pane stops at its minimum.
    assert_eq!(state.get(), ResizableState::new(60.0));
}

#[gpui::test]
fn resize_handle_drags_and_collapses_on_release(cx: &mut TestAppContext) {
    let state = Rc::new(Cell::new(ResizableState::new(100.0)));
    let cx = mount_resizable(cx, &state, true);
    let left = Some(MouseButton::Left);
    let draw = |cx: &mut VisualTestContext| cx.update(|window, cx| window.draw(cx).clear(cx));

    // Grabbed a few pixels off the line, inside the grab zone.
    cx.simulate_mouse_down(
        point(px(104.0), px(50.0)),
        MouseButton::Left,
        Modifiers::default(),
    );
    draw(cx);
    cx.simulate_mouse_move(point(px(144.0), px(50.0)), left, Modifiers::default());
    draw(cx);
    assert_eq!(state.get(), ResizableState::new(140.0));
    // Mid-drag, an open pane stops at its minimum instead of collapsing.
    cx.simulate_mouse_move(point(px(24.0), px(50.0)), left, Modifiers::default());
    draw(cx);
    assert_eq!(state.get(), ResizableState::new(60.0));
    // Released short of the collapsed size, it collapses and keeps the size
    // it had when the drag began.
    cx.simulate_mouse_up(
        point(px(24.0), px(50.0)),
        MouseButton::Left,
        Modifiers::default(),
    );
    draw(cx);
    assert_eq!(state.get(), ResizableState::new(100.0).collapsed(true));

    // Moving after the release changes nothing.
    cx.simulate_mouse_move(point(px(150.0), px(50.0)), None, Modifiers::default());
    draw(cx);
    assert!(state.get().collapsed);
}

#[gpui::test]
fn side_nav_resizes_by_keys_and_drag(cx: &mut TestAppContext) {
    let widths = Rc::new(RefCell::new(Vec::new()));
    let collapsed = Rc::new(Cell::new(false));
    let (seen, folded) = (widths.clone(), collapsed.clone());
    let cx = mount_in_root(cx, move || {
        let (seen, folded) = (seen.clone(), folded.clone());
        SideNav::new("nav")
            .collapsible(true)
            .resizable(true)
            .default_width(px(200.0))
            .on_width_change(move |width, _, _| seen.borrow_mut().push(f32::from(*width)))
            .on_collapsed_change(move |next, _, _| folded.set(*next))
            .into_any_element()
    });
    let left = Some(MouseButton::Left);
    let draw = |cx: &mut VisualTestContext| cx.update(|window, cx| window.draw(cx).clear(cx));

    // The collapse button, then the handle.
    press(cx, "tab");
    press(cx, "tab");
    press(cx, "right");
    press(cx, "home");
    assert_eq!(*widths.borrow(), [210.0, 180.0]);

    let drag = |cx: &mut VisualTestContext, from: f32, to: f32| {
        cx.simulate_mouse_down(
            point(px(from), px(50.0)),
            MouseButton::Left,
            Modifiers::default(),
        );
        draw(cx);
        cx.simulate_mouse_move(point(px(to), px(50.0)), left, Modifiers::default());
        draw(cx);
    };
    drag(cx, 172.0, 202.0);
    assert_eq!(widths.borrow().last(), Some(&210.0));
    // Under the threshold it stops at its minimum, and collapses once let
    // go, keeping the width the drag began with.
    cx.simulate_mouse_move(point(px(100.0), px(50.0)), left, Modifiers::default());
    draw(cx);
    assert_eq!(widths.borrow().last(), Some(&180.0));
    assert!(!collapsed.get());
    cx.simulate_mouse_up(
        point(px(100.0), px(50.0)),
        MouseButton::Left,
        Modifiers::default(),
    );
    assert!(collapsed.get());
}

#[gpui::test]
fn resize_handle_toggles_on_double_click(cx: &mut TestAppContext) {
    let state = Rc::new(Cell::new(ResizableState::new(100.0)));
    let cx = mount_resizable(cx, &state, true);
    cx.simulate_click(point(px(100.0), px(50.0)), Modifiers::default());
    cx.simulate_event(gpui_asterism::MouseDownEvent {
        button: MouseButton::Left,
        position: point(px(100.0), px(50.0)),
        modifiers: Modifiers::default(),
        click_count: 2,
        first_mouse: false,
    });
    cx.simulate_mouse_up(
        point(px(100.0), px(50.0)),
        MouseButton::Left,
        Modifiers::default(),
    );
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(state.get(), ResizableState::new(100.0).collapsed(true));
}

#[gpui::test]
fn a_collapsing_panel_hands_focus_to_its_handle(cx: &mut TestAppContext) {
    let state = Rc::new(Cell::new(ResizableState::new(100.0)));
    let cx = mount_resizable(cx, &state, true);
    // Focus on the button inside the panel, then the app collapses it.
    press(cx, "tab");
    state.set(ResizableState::new(100.0).collapsed(true));
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    // The handle has focus: Enter opens the panel again.
    press(cx, "enter");
    assert_eq!(state.get(), ResizableState::new(100.0));
}
