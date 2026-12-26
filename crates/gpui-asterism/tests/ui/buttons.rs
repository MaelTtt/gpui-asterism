//! `Button` and `IconButton`.

use std::{cell::Cell, rc::Rc, time::Duration};

use gpui_asterism::{
    Button, IconButton, IntoElement, ParentElement as _, Spinner, Styled as _, TestAppContext,
    VisualTestContext, Window, div, px,
};

use crate::common::*;

#[gpui::test]
fn button_clicks_by_pointer_and_keyboard(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    let cx = mount(cx, {
        let clicks = clicks.clone();
        move || {
            let clicks = clicks.clone();
            Button::new("save", "Save")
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
fn disabled_button_ignores_clicks(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    let cx = mount(cx, {
        let clicks = clicks.clone();
        move || {
            let clicks = clicks.clone();
            Button::new("save", "Save")
                .disabled(true)
                .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                .into_any_element()
        }
    });

    click(cx, 10.0, 10.0);
    press(cx, "space");
    assert_eq!(clicks.get(), 0);
}

#[gpui::test]
fn a_loading_button_ignores_activation_and_shows_a_spinner(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    let loading = Rc::new(Cell::new(true));
    let cx = mount(cx, {
        let (clicks, loading) = (clicks.clone(), loading.clone());
        move || {
            let clicks = clicks.clone();
            Button::new("save", "Save")
                .loading(loading.get())
                .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                .into_any_element()
        }
    });
    let rings = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            (window.rendered_scene().paths.len(), turning_arcs(window))
        })
    };
    // The spinner's track and arc.
    assert_eq!(rings(cx), (1, 1));

    click(cx, 10.0, 10.0);
    press(cx, "space");
    assert_eq!(clicks.get(), 0, "a busy button does not activate");

    loading.set(false);
    assert_eq!(rings(cx), (0, 0));
    click(cx, 10.0, 10.0);
    assert_eq!(clicks.get(), 1);
}

/// The bounds of each path the window last drew.
fn path_bounds(window: &Window) -> Vec<gpui::Bounds<gpui::ScaledPixels>> {
    let paths = &window.rendered_scene().paths;
    paths
        .iter()
        .filter_map(|path| {
            let (mut paints, mut curves, mut tiles) = (Vec::new(), Vec::new(), Vec::new());
            path.append_to(&mut paints, &mut curves, &mut tiles);
            paints.first().map(|paint| paint.bounds)
        })
        .collect()
}

#[gpui::test]
fn a_spinner_turns_without_redrawing_its_view(cx: &mut TestAppContext) {
    let renders = Rc::new(Cell::new(0));
    let cx = mount(cx, {
        let renders = renders.clone();
        move || {
            renders.set(renders.get() + 1);
            Spinner::new("loading").into_any_element()
        }
    });
    let frame = |cx: &mut VisualTestContext| {
        cx.executor().advance_clock(Duration::from_millis(100));
        cx.update(|window, cx| window.simulate_next_frame(cx));
        cx.run_until_parked();
    };
    assert_eq!(cx.update(|window, _| turning_arcs(window)), 1);
    let before = renders.get();
    for _ in 0..5 {
        frame(cx);
    }
    assert_eq!(renders.get(), before, "the window alone turns the arc");

    // Reduced motion slows the ring down but never stops it.
    cx.update(|_, cx| cx.set_reduce_motion(true));
    cx.run_until_parked();
    let arc = |cx: &mut VisualTestContext| {
        cx.update(|window, _| {
            assert_eq!(turning_arcs(window), 0);
            let paths = path_bounds(window);
            assert_eq!(paths.len(), 2);
            paths[1]
        })
    };
    let (before, still) = (renders.get(), arc(cx));
    frame(cx);
    assert!(renders.get() > before, "its view redraws it");
    assert_ne!(arc(cx), still, "the arc turned");
}

#[gpui::test]
fn a_spinner_turns_around_the_center_of_its_track(cx: &mut TestAppContext) {
    // Off whole pixels, where GPUI moves what it paints onto them.
    let cx = mount(cx, || {
        div()
            .pt(px(10.3))
            .pl(px(5.6))
            .child(Spinner::new("loading"))
            .into_any_element()
    });
    cx.update(|window, _| {
        let scene = window.rendered_scene();
        let arc = scene
            .monochrome_sprites
            .iter()
            .find(|sprite| sprite.animation != gpui::SpriteAnimationId::NONE)
            .expect("the arc");
        let (arc, track) = (arc.bounds.center(), path_bounds(window)[0].center());
        assert!((arc.x.0 - track.x.0).abs() < 0.05, "{arc:?} {track:?}");
        assert!((arc.y.0 - track.y.0).abs() < 0.05, "{arc:?} {track:?}");
    });
}

#[gpui::test]
fn a_click_action_loads_until_it_finishes(cx: &mut TestAppContext) {
    let runs = Rc::new(Cell::new(0));
    let cx = mount(cx, {
        let runs = runs.clone();
        move || {
            let runs = runs.clone();
            Button::new("save", "Save")
                .click_action(move |_, window, cx| {
                    runs.set(runs.get() + 1);
                    let timer = cx
                        .background_executor()
                        .timer(std::time::Duration::from_millis(1000));
                    window.spawn(cx, async move |_| timer.await)
                })
                .into_any_element()
        }
    });
    let spinner = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            !window.rendered_scene().paths.is_empty()
        })
    };
    click(cx, 10.0, 10.0);
    assert_eq!(runs.get(), 1);
    // The spinner waits `--duration-medium-min`, so a quick action shows none.
    wait(cx, 50);
    assert!(!spinner(cx), "the spinner is held back");
    wait(cx, 400);
    assert!(spinner(cx), "then it shows");
    // A fire-once action ignores presses while it runs.
    click(cx, 10.0, 10.0);
    press(cx, "space");
    assert_eq!(runs.get(), 1);
    wait(cx, 1000);
    assert!(!spinner(cx), "done, it stops loading");
    click(cx, 10.0, 10.0);
    assert_eq!(runs.get(), 2);
}

#[gpui::test]
fn an_interruptible_button_takes_presses_while_loading(cx: &mut TestAppContext) {
    let runs = Rc::new(Cell::new(0));
    let cx = mount(cx, {
        let runs = runs.clone();
        move || {
            let runs = runs.clone();
            Button::new("toggle", "Toggle")
                .interruptible(true)
                .click_action(move |_, window, cx| {
                    runs.set(runs.get() + 1);
                    let timer = cx
                        .background_executor()
                        .timer(std::time::Duration::from_millis(1000));
                    window.spawn(cx, async move |_| timer.await)
                })
                .into_any_element()
        }
    });
    click(cx, 10.0, 10.0);
    wait(cx, 500);
    click(cx, 10.0, 10.0);
    assert_eq!(runs.get(), 2);
}

#[gpui::test]
fn icon_button_clicks_like_a_button(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    let cx = mount(cx, {
        let clicks = clicks.clone();
        move || {
            let clicks = clicks.clone();
            IconButton::new("add", "Add", "+")
                .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                .into_any_element()
        }
    });

    click(cx, 10.0, 10.0);
    press(cx, "enter");
    assert_eq!(clicks.get(), 2);
}

#[gpui::test]
fn a_button_tooltip_shows_on_hover_and_keyboard_focus(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        Button::new("save", "Save")
            .tooltip("Saves the draft")
            .into_any_element()
    });
    assert!(tooltip_surface(cx).is_none());
    hover(cx, 10.0, 10.0);
    wait(cx, 250);
    assert!(tooltip_surface(cx).is_some(), "the pointer rested on it");
    hover(cx, 290.0, 290.0);
    wait(cx, 150);
    assert!(tooltip_surface(cx).is_none(), "the pointer left");

    activate(cx);
    press(cx, "tab");
    // Well under the hover delay: it is fading in.
    wait(cx, 50);
    assert!(
        tooltip_surface(cx).is_some(),
        "keyboard focus shows it at once"
    );
}

#[gpui::test]
fn a_link_button_opens_its_href_unless_disabled(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    let disabled = Rc::new(Cell::new(false));
    let cx = mount(cx, {
        let (clicks, disabled) = (clicks.clone(), disabled.clone());
        move || {
            let clicks = clicks.clone();
            let page = if disabled.get() { "other" } else { "docs" };
            Button::new("docs", "Docs")
                .href(format!("https://example.com/{page}"))
                .disabled(disabled.get())
                .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                .into_any_element()
        }
    });

    click(cx, 10.0, 10.0);
    assert_eq!(clicks.get(), 1, "its own handler runs too");
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com/docs"));

    disabled.set(true);
    click(cx, 10.0, 10.0);
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://example.com/docs"),
        "a disabled one opens nothing"
    );
}
