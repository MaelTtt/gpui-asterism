//! `Avatar` and `AvatarGroup`.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui_asterism::{
    ActiveTheme as _, Avatar, AvatarGroup, AvatarGroupOverflow, AvatarSize, ColorExt as _,
    IntoElement, TestAppContext, Window,
};

use crate::common::*;

#[gpui::test]
fn avatar_clicks_by_pointer_and_keyboard(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    let cx = mount(cx, {
        let clicks = clicks.clone();
        move || {
            let clicks = clicks.clone();
            Avatar::new("jane")
                .name("Jane Doe")
                .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                .into_any_element()
        }
    });

    click(cx, 10.0, 10.0);
    assert_eq!(clicks.get(), 1);
    press(cx, "space");
    press(cx, "enter");
    assert_eq!(clicks.get(), 3);
}

#[gpui::test]
fn a_link_avatar_opens_its_href(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        Avatar::new("jane")
            .name("Jane Doe")
            .href("https://example.com/jane")
            .into_any_element()
    });

    click(cx, 10.0, 10.0);
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com/jane"));
}

#[gpui::test]
fn an_avatar_shows_its_name_on_hover_and_keyboard_focus(cx: &mut TestAppContext) {
    let tooltip = Rc::new(Cell::new(true));
    let cx = mount_in_root(cx, {
        let tooltip = tooltip.clone();
        move || {
            Avatar::new("jane")
                .name("Jane Doe")
                .has_tooltip(tooltip.get())
                .into_any_element()
        }
    });
    hover(cx, 10.0, 10.0);
    wait(cx, 250);
    assert!(tooltip_surface(cx).is_some(), "the pointer rested on it");
    hover(cx, 290.0, 290.0);
    wait(cx, 150);
    assert!(tooltip_surface(cx).is_none(), "the pointer left");

    activate(cx);
    press(cx, "tab");
    wait(cx, 50);
    assert!(tooltip_surface(cx).is_some(), "keyboard focus shows it");
    assert!(!focus_ring_quads(cx).is_empty(), "with a focus ring");

    tooltip.set(false);
    press(cx, "escape");
    hover(cx, 10.0, 10.0);
    wait(cx, 250);
    assert!(tooltip_surface(cx).is_none(), "without a tooltip");
}

#[gpui::test]
fn an_avatar_group_sizes_and_overlaps_its_faces(cx: &mut TestAppContext) {
    let clicked = Rc::new(Cell::new(false));
    let cx = mount(cx, {
        let clicked = clicked.clone();
        move || {
            let clicked = clicked.clone();
            AvatarGroup::new("team")
                .size(AvatarSize::Lg)
                .child(Avatar::new("ada").name("Ada Lovelace").size(AvatarSize::Xl))
                .child(Avatar::new("grace").name("Grace Hopper"))
                .overflow(
                    AvatarGroupOverflow::new("more", 4912)
                        .on_click(move |_, _, _| clicked.set(true)),
                )
                .into_any_element()
        }
    });
    let rings = cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let surface = cx.tokens().color.background_surface.hsla();
        let scale = window.scale_factor();
        let mut rings: Vec<(f32, f32, f32)> = window
            .rendered_scene()
            .quads
            .iter()
            .filter(|q| q.border_color == surface && q.border_widths.left.0 > 0.0)
            .map(|q| {
                (
                    q.bounds.origin.x.0 / scale,
                    q.bounds.size.width.0 / scale,
                    q.bounds.size.height.0 / scale,
                )
            })
            .collect();
        rings.sort_by(|a, b| a.0.total_cmp(&b.0));
        // A bordered quad may be painted in pieces with the same bounds.
        rings.dedup();
        rings
    });
    // Two 48px faces and the overflow, each in a 2px ring, overlapping by 12.
    assert_eq!(rings.len(), 3, "{rings:?}");
    for (_, _, height) in &rings {
        assert_eq!(*height, 52.0, "the group's size wins: {rings:?}");
    }
    assert_eq!(rings[0].1, 52.0);
    assert_eq!(rings[1].0 - rings[0].0, 40.0, "faces overlap by a quarter");
    assert_eq!(rings[2].0 - rings[1].0, 40.0);
    assert!(
        rings[2].1 > 52.0,
        "a long count grows into a pill: {rings:?}"
    );

    let x = rings[2].0 + rings[2].1 / 2.0;
    click(cx, x, 26.0);
    assert!(clicked.get(), "the overflow is a button");
}

#[gpui::test]
fn an_interactive_avatar_group_moves_focus_with_the_arrow_keys(cx: &mut TestAppContext) {
    let clicks = Rc::new(RefCell::new(Vec::<&str>::new()));
    let cx = mount_in_root(cx, {
        let clicks = clicks.clone();
        move || {
            let click = |name: &'static str| {
                let clicks = clicks.clone();
                move |_: &gpui::ClickEvent, _: &mut Window, _: &mut gpui::App| {
                    clicks.borrow_mut().push(name)
                }
            };
            AvatarGroup::new("team")
                .child(
                    Avatar::new("ada")
                        .name("Ada Lovelace")
                        .on_click(click("ada")),
                )
                .child(
                    Avatar::new("grace")
                        .name("Grace Hopper")
                        .on_click(click("grace")),
                )
                .overflow(AvatarGroupOverflow::new("more", 3).on_click(click("more")))
                .into_any_element()
        }
    });
    activate(cx);
    press(cx, "tab");
    wait(cx, 50);
    assert!(
        tooltip_surface(cx).is_some(),
        "keyboard focus shows the name"
    );
    press(cx, "enter");
    press(cx, "right");
    press(cx, "enter");
    press(cx, "right");
    press(cx, "enter");
    press(cx, "right");
    press(cx, "enter");
    assert_eq!(
        *clicks.borrow(),
        ["ada", "grace", "more", "ada"],
        "arrows wrap"
    );
}
