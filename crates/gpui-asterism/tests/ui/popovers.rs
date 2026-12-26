//! `Popover`.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui_asterism::{
    ActiveTheme as _, BreadcrumbItem, Breadcrumbs, Button, ColorExt as _, DropdownMenu,
    DropdownMenuItem, IntoElement, Modifiers, MouseButton, ParentElement as _, Popover, Selector,
    Styled as _, TestAppContext, TopNav, TopNavMenu, VisualTestContext, div, point, px,
};

use crate::common::*;

/// Whether the popover's content shows. A popup shows its content from the
/// frame after it opens, so this draws twice.
fn popover_shown(cx: &mut VisualTestContext, painted: &Cell<bool>) -> bool {
    cx.update(|window, cx| window.draw(cx).clear(cx));
    painted.set(false);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    painted.get()
}

#[gpui::test]
fn popover_opens_from_its_trigger_and_dismisses(cx: &mut TestAppContext) {
    let painted = Rc::new(Cell::new(false));
    let cx = mount(cx, popover(&painted, |popover| popover));
    assert!(!popover_shown(cx, &painted));

    click(cx, 10.0, 10.0);
    assert!(
        popover_shown(cx, &painted),
        "a click on the trigger opens it"
    );
    press(cx, "escape");
    assert!(!popover_shown(cx, &painted), "Escape closes it");

    click(cx, 10.0, 10.0);
    assert!(popover_shown(cx, &painted));
    click(cx, 290.0, 290.0);
    assert!(!popover_shown(cx, &painted), "a click outside closes it");
}

#[gpui::test]
fn a_popover_opens_on_a_whole_click(cx: &mut TestAppContext) {
    let painted = Rc::new(Cell::new(false));
    let cx = mount(cx, popover(&painted, |popover| popover));
    let on = point(px(10.0), px(10.0));
    let off = point(px(290.0), px(290.0));
    let none = Modifiers::default();
    // Let go elsewhere, the press opens nothing.
    cx.simulate_mouse_down(on, MouseButton::Left, none);
    assert!(!popover_shown(cx, &painted));
    cx.simulate_mouse_move(off, Some(MouseButton::Left), none);
    cx.simulate_mouse_up(off, MouseButton::Left, none);
    assert!(!popover_shown(cx, &painted));
    cx.simulate_mouse_down(on, MouseButton::Left, none);
    cx.simulate_mouse_up(on, MouseButton::Left, none);
    assert!(popover_shown(cx, &painted));
    // The press on the trigger dismisses it, and its click leaves it so,
    // however long the press lasts.
    cx.simulate_mouse_down(on, MouseButton::Left, none);
    assert!(!popover_shown(cx, &painted));
    cx.simulate_mouse_up(on, MouseButton::Left, none);
    assert!(!popover_shown(cx, &painted));
    click(cx, 10.0, 10.0);
    assert!(popover_shown(cx, &painted));
}

#[gpui::test]
fn what_opens_a_popup_says_it_can_be_clicked(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        div()
            .child(DropdownMenu::new("menu").button(Button::new("menu-button", "Actions")))
            .child(Popover::new("popover", Button::new("more", "More")))
            .child(Popover::new(
                "busy",
                Button::new("busy-button", "Busy").loading(true),
            ))
            .child(Selector::new("fruit", "Fruit").options(["Apple"]))
            .child(
                Selector::new("off", "Off")
                    .options(["Apple"])
                    .disabled(true),
            )
            .child(Breadcrumbs::new("path").child(
                BreadcrumbItem::new("projects", "Projects").menu([DropdownMenuItem::new("Alpha")]),
            ))
            .child(TopNav::new("nav").child(TopNavMenu::new("products", "Products")))
            .into_any_element()
    });
    for (label, clickable) in [
        ("Actions", true),
        ("More", true),
        ("Busy", false),
        ("Fruit", true),
        ("Off", false),
        ("Projects", true),
        ("Products", true),
    ] {
        let node = written_node(cx, label);
        let says = node.supports_action(gpui::accesskit::Action::Click);
        assert_eq!(says, clickable, "{label}");
    }
}

#[gpui::test]
fn a_popover_that_ignores_outside_clicks_closes_on_its_trigger(cx: &mut TestAppContext) {
    let painted = Rc::new(Cell::new(false));
    let cx = mount(
        cx,
        popover(&painted, |popover| popover.light_dismiss(false)),
    );
    for shown in [true, false, true] {
        click(cx, 10.0, 10.0);
        assert_eq!(popover_shown(cx, &painted), shown);
    }
}

#[gpui::test]
fn popover_without_light_dismiss_stays_open_on_outside_clicks(cx: &mut TestAppContext) {
    let painted = Rc::new(Cell::new(false));
    let cx = mount(
        cx,
        popover(&painted, |popover| popover.light_dismiss(false)),
    );

    click(cx, 10.0, 10.0);
    assert!(popover_shown(cx, &painted));
    click(cx, 290.0, 290.0);
    assert!(popover_shown(cx, &painted));
    press(cx, "escape");
    assert!(!popover_shown(cx, &painted));
}

/// The tops of an open popover's surface and of a secondary Button below
/// the trigger (the close button; the trigger is one too).
fn popover_and_close_button_tops(cx: &mut VisualTestContext) -> (Option<f32>, Option<f32>) {
    let surface = layer_surface(cx, |t| t.color.background_popover).map(|(_, y)| y);
    let button = cx.update(|window, cx| {
        let fill = cx.tokens().color.neutral.hsla();
        window.rendered_scene().quads.iter().find_map(|q| {
            let y = q.bounds.origin.y.0 / window.scale_factor();
            (q.background.as_solid() == Some(fill) && y > 0.0).then_some(y)
        })
    });
    (surface, button)
}

/// Opens a popover by pointer and presses Tab once, returning the tops of
/// its surface and of the close button by then.
fn tab_into_popover<'a>(
    cx: &'a mut TestAppContext,
    painted: &Rc<Cell<bool>>,
    close_button: bool,
) -> (&'a mut VisualTestContext, Option<f32>, Option<f32>) {
    let cx = mount_in_root(
        cx,
        popover(painted, move |popover| {
            popover.has_close_button(close_button)
        }),
    );
    activate(cx);
    click(cx, 10.0, 10.0);
    let fast_max = cx.update(|_, cx| cx.tokens().motion.duration.fast_max.as_millis() as u64);
    wait(cx, fast_max);
    let (surface, button) = popover_and_close_button_tops(cx);
    assert!(surface.is_some(), "it opens");
    assert_eq!(button, None, "the close button hides until focused");
    press(cx, "tab");
    let (surface, button) = popover_and_close_button_tops(cx);
    (cx, surface, button)
}

#[gpui::test]
fn tab_past_the_popover_content_reaches_a_close_button(cx: &mut TestAppContext) {
    let painted = Rc::new(Cell::new(false));
    let (cx, surface, button) = tab_into_popover(cx, &painted, true);
    let (Some(surface), Some(button)) = (surface, button) else {
        panic!("Tab shows the close button");
    };
    assert!(button > surface, "it shows below the surface");
    press(cx, "enter");
    assert!(!popover_shown(cx, &painted), "it closes the popover");
}

#[gpui::test]
fn a_popover_can_leave_out_its_close_button(cx: &mut TestAppContext) {
    let painted = Rc::new(Cell::new(false));
    let (_, _, button) = tab_into_popover(cx, &painted, false);
    assert_eq!(button, None);
}

#[gpui::test]
fn controlled_popover_reports_requests(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(false));
    let requests = Rc::new(RefCell::new(Vec::new()));
    let painted = Rc::new(Cell::new(false));
    let cx = mount(
        cx,
        popover(&painted, {
            let (open, requests) = (open.clone(), requests.clone());
            move |popover| {
                let requests = requests.clone();
                popover
                    .open(open.get())
                    .on_open_change(move |next, _, _| requests.borrow_mut().push(*next))
            }
        }),
    );

    click(cx, 10.0, 10.0);
    assert_eq!(*requests.borrow(), [true]);
    assert!(!popover_shown(cx, &painted), "it shows what `open` says");

    open.set(true);
    assert!(popover_shown(cx, &painted));
    press(cx, "escape");
    assert_eq!(*requests.borrow(), [true, false]);
    assert!(popover_shown(cx, &painted));
}

#[gpui::test]
fn popover_fades_and_slides_in_each_time_it_opens(cx: &mut TestAppContext) {
    let painted = Rc::new(Cell::new(false));
    let cx = mount(cx, popover(&painted, |popover| popover));
    let fast_max = cx.update(|_, cx| cx.tokens().motion.duration.fast_max.as_millis() as u64);
    let step = cx.update(|_, cx| cx.tokens().space.s1);
    let surface = |cx: &mut VisualTestContext| layer_surface(cx, |t| t.color.background_popover);
    for _ in 0..2 {
        click(cx, 10.0, 10.0);
        wait(cx, 10);
        let (opacity, start) = surface(cx).expect("open");
        assert!(opacity > 0.0 && opacity < 0.5, "it starts faded: {opacity}");
        wait(cx, fast_max);
        let (opacity, end) = surface(cx).expect("open");
        assert_eq!(opacity, 1.0);
        assert!(
            end > start && end - start <= step + 0.01,
            "below its trigger, it slides down: {start} to {end}"
        );
        press(cx, "escape");
        assert!(surface(cx).is_none());
    }
}

#[gpui::test]
fn a_popover_flips_above_a_trigger_near_the_window_bottom(cx: &mut TestAppContext) {
    let painted = Rc::new(Cell::new(false));
    let build = popover(&painted, |popover| popover);
    let cx = mount(cx, move || {
        div().pt(px(250.0)).child(build()).into_any_element()
    });
    cx.simulate_resize(gpui_asterism::size(px(300.0), px(300.0)));
    click(cx, 10.0, 260.0);
    let fast_max = cx.update(|_, cx| cx.tokens().motion.duration.fast_max.as_millis() as u64);
    wait(cx, fast_max);
    let (_, top) = layer_surface(cx, |t| t.color.background_popover).expect("open");
    // Its 40px content and padding fit above the trigger, not below it.
    assert!(top + 40.0 < 250.0, "it opens above its trigger: {top}");
}
