//! `TabList` and `TabMenu`.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui_asterism::{
    ActiveTheme as _, AnyElement, ColorExt as _, IntoElement, Modifiers, MouseButton,
    ParentElement as _, SharedString, SpacingStep, Styled as _, Tab, TabList, TabListEdge,
    TabListOverflow, TabMenu, TabMenuOption, TestAppContext, VisualTestContext, div, point,
    prelude::FluentBuilder as _, px,
};

use crate::common::*;

/// A tab list whose value lives in `value`: Home, then a "More" menu with
/// Settings and Billing. Reports every pick to `picks`.
fn tab_menu_list(
    value: &Rc<RefCell<SharedString>>,
    picks: &Rc<RefCell<Vec<SharedString>>>,
) -> impl Fn() -> AnyElement + 'static {
    let (value, picks) = (value.clone(), picks.clone());
    move || {
        let (store, picks) = (value.clone(), picks.clone());
        TabList::new("sections")
            .value(value.borrow().clone())
            .tab(Tab::new("home", "Home"))
            .menu(
                TabMenu::new("More")
                    .option(TabMenuOption::new("settings", "Settings"))
                    .option(TabMenuOption::new("billing", "Billing")),
            )
            .on_change(move |picked, _, _| {
                *store.borrow_mut() = picked.clone();
                picks.borrow_mut().push(picked.clone());
            })
            .into_any_element()
    }
}

/// Whether a surface in the popover background taller than a line of text
/// shows, once any entrance has run: an open menu's, not the keyboard
/// hint's.
fn menu_surface_shown(cx: &mut VisualTestContext) -> bool {
    wait(cx, 500);
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let background = cx.tokens().color.background_popover.hsla();
        let tall = gpui::ScaledPixels(64.0 * window.scale_factor());
        window
            .rendered_scene()
            .quads
            .iter()
            .any(|q| q.background == background.into() && q.bounds.size.height > tall)
    })
}

#[gpui::test]
fn a_tab_menu_picks_its_options_and_gives_focus_back(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("home")));
    let picks = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(cx, tab_menu_list(&value, &picks));
    assert!(!menu_surface_shown(cx));

    // A click opens it with focus on the first option, which Enter picks.
    click(cx, 100.0, 16.0);
    settle(cx);
    assert!(menu_surface_shown(cx), "a click opens the menu");
    press_settled(cx, "enter");
    assert_eq!(*picks.borrow(), ["settings"]);
    assert!(!menu_surface_shown(cx), "picking closes it");

    // Holding the selection, the trigger is the list's stop; Enter opens it.
    cx.update(|window, cx| {
        window.blur(cx);
        window.focus_next(cx);
    });
    press_settled(cx, "enter");
    assert!(menu_surface_shown(cx));
    press_settled(cx, "down");
    press_settled(cx, "enter");
    assert_eq!(&*value.borrow(), "billing");
    // Focus came back to the trigger: Enter opens it again, Escape closes.
    press_settled(cx, "enter");
    assert!(menu_surface_shown(cx), "focus went back to the trigger");
    press_settled(cx, "escape");
    assert!(!menu_surface_shown(cx));
    // Tab closes it too.
    press_settled(cx, "enter");
    press_settled(cx, "tab");
    assert!(!menu_surface_shown(cx));
    // Still on the trigger, Left reaches Home.
    press_settled(cx, "left");
    press_settled(cx, "enter");
    assert_eq!(*picks.borrow(), ["settings", "billing", "home"]);

    // A press outside closes it; a click on the trigger toggles it.
    click(cx, 100.0, 16.0);
    settle(cx);
    assert!(menu_surface_shown(cx));
    click(cx, 600.0, 500.0);
    assert!(!menu_surface_shown(cx), "a press outside closes it");
    click(cx, 100.0, 16.0);
    settle(cx);
    click(cx, 100.0, 16.0);
    assert!(!menu_surface_shown(cx), "the trigger toggles it closed");
}

#[gpui::test]
fn a_press_in_a_tab_menu_picks_the_option_it_ends_on(cx: &mut TestAppContext) {
    let left = MouseButton::Left;
    let value = Rc::new(RefCell::new(SharedString::from("home")));
    let picks = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(cx, tab_menu_list(&value, &picks));
    activate(cx);
    let open = |cx: &mut VisualTestContext| {
        click(cx, 100.0, 16.0);
        settle(cx);
        assert!(menu_surface_shown(cx));
        let (x, y) = center_of(cx, "Settings");
        point(px(x), px(y))
    };

    let settings = open(cx);
    hold(cx, settings, left);
    let billing = slide_to(cx, "Billing", left);
    let_go(cx, billing, left);
    assert_eq!(*picks.borrow(), ["billing"]);
    assert!(!menu_surface_shown(cx));

    // The option slid over has focus. Let go on the heading, nothing happens.
    let settings = open(cx);
    hold(cx, settings, left);
    cx.simulate_mouse_move(billing, Some(left), Modifiers::default());
    settle(cx);
    assert_eq!(focused_node(cx).as_deref(), Some("Billing"));
    let_go(cx, settings - point(px(0.0), px(28.0)), left);
    assert!(menu_surface_shown(cx), "let go on the heading");
    assert_eq!(picks.borrow().len(), 1);

    // Outside, it closes; a click picks once.
    hold(cx, settings, left);
    let_go(cx, point(px(600.0), px(500.0)), left);
    assert!(!menu_surface_shown(cx), "let go outside");
    let settings = open(cx);
    click(cx, settings.x.into(), settings.y.into());
    assert_eq!(*picks.borrow(), ["billing", "settings"]);
}

#[gpui::test]
fn tab_list_picks_by_pointer_and_keyboard(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("activity")));
    let picks = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(cx, tab_list(&value, &picks));

    click(cx, 20.0, 16.0);
    assert_eq!(&*value.borrow(), "home");
    // The disabled tab, at the right, reports nothing.
    click(cx, 180.0, 16.0);
    assert_eq!(*picks.borrow(), ["home"]);
    assert!(focus_ring_quads(cx).is_empty(), "no ring after a click");

    // The list is one tab stop, on the selected tab; the arrows move focus
    // and skip the disabled tab, and Space picks the focused tab.
    cx.update(|window, cx| {
        window.blur(cx);
        window.focus_next(cx);
    });
    press(cx, "right");
    assert!(
        !focus_ring_quads(cx).is_empty(),
        "the focused tab shows its ring"
    );
    press(cx, "space");
    assert_eq!(&*value.borrow(), "activity");
    press(cx, "right");
    press(cx, "enter");
    assert_eq!(
        &*value.borrow(),
        "home",
        "Right wraps past the disabled tab"
    );
    assert_eq!(*picks.borrow(), ["home", "activity", "home"]);
}

#[gpui::test]
fn tab_indicator_fades_to_the_picked_tab(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("home")));
    let picks = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(cx, tab_list(&value, &picks));
    // The indicators: quads in the accent's hue, 2px tall, with their alpha.
    let indicators = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let accent = cx.tokens().color.accent.hsla();
            let height = 2.0 * window.scale_factor();
            let mut found: Vec<(f32, f32)> = window
                .rendered_scene()
                .quads
                .iter()
                .filter_map(|q| {
                    let c = q.background.as_solid()?;
                    ((q.bounds.size.height.0 - height).abs() < 0.01
                        && (c.h - accent.h).abs() < 0.01
                        && c.a > 0.0)
                        .then(|| (q.bounds.origin.x.0 / window.scale_factor(), c.a))
                })
                .collect();
            found.dedup_by(|a, b| a.0 == b.0);
            found
        })
    };
    let rest = indicators(cx);
    assert_eq!(rest.len(), 1, "{rest:?}");
    assert!((rest[0].1 - 1.0).abs() < 0.01);

    click(cx, 100.0, 16.0);
    assert_eq!(&*value.borrow(), "activity");
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(40));
    let fading = indicators(cx);
    assert_eq!(fading.len(), 2, "both underlines while fading: {fading:?}");
    assert!(fading.iter().all(|(_, a)| *a < 1.0), "{fading:?}");
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(400));
    let after = indicators(cx);
    assert_eq!(after.len(), 1, "{after:?}");
    assert!(after[0].0 > rest[0].0, "under Activity: {after:?}");
}

/// The 2px tall underlines in the primary icon color and their alpha.
fn menu_underlines(cx: &mut VisualTestContext) -> Vec<f32> {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let icon = cx.tokens().color.icon_primary.hsla();
        let height = 2.0 * window.scale_factor();
        let mut found: Vec<f32> = window
            .rendered_scene()
            .quads
            .iter()
            .filter_map(|q| {
                let c = q.background.as_solid()?;
                let same = gpui::Hsla { a: icon.a, ..c } == icon;
                ((q.bounds.size.height.0 - height).abs() < 0.01 && same && c.a > 0.0)
                    .then_some(c.a / icon.a)
            })
            .collect();
        found.dedup();
        found
    })
}

#[gpui::test]
fn a_tab_menus_underline_fades_in_and_out(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("home")));
    let picks = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(cx, tab_menu_list(&value, &picks));
    assert!(menu_underlines(cx).is_empty());
    // Under reduced motion the underline still fades.
    for reduce_motion in [false, true] {
        cx.update(|_, cx| cx.set_reduce_motion(reduce_motion));
        for (next, rest) in [("billing", &[1.0][..]), ("home", &[])] {
            *value.borrow_mut() = next.into();
            cx.update(|window, _| window.refresh());
            menu_underlines(cx);
            cx.executor()
                .advance_clock(std::time::Duration::from_millis(40));
            let fading = menu_underlines(cx);
            assert!(
                fading.len() == 1 && fading[0] < 1.0,
                "to {next}: {fading:?}"
            );
            cx.executor()
                .advance_clock(std::time::Duration::from_millis(400));
            assert_eq!(menu_underlines(cx), rest, "at rest on {next}");
        }
    }
}

#[gpui::test]
fn an_outset_tab_list_starts_on_its_cards_content_line(cx: &mut TestAppContext) {
    let edge = Rc::new(Cell::new((TabListEdge::Padded, false)));
    let cx = mount(cx, {
        let edge = edge.clone();
        move || {
            let (edge, in_toolbar) = edge.get();
            let list = TabList::new("sections")
                .value("overview")
                .edge(edge)
                .tab(Tab::new("overview", "Overview"));
            gpui_asterism::Card::new()
                .w(px(300.0))
                .padding(SpacingStep::S4)
                .map(|card| {
                    if in_toolbar {
                        // Not an item of the toolbar itself, which would
                        // align it.
                        card.child(
                            gpui_asterism::Toolbar::new("tools", "Tools").start(div().child(list)),
                        )
                    } else {
                        card.child(list)
                    }
                })
                .into_any_element()
        }
    });
    let mut label_x = |to| {
        edge.set(to);
        cx.update(|window, _| window.refresh());
        strip_at(cx).0.unwrap()
    };
    let padded = label_x((TabListEdge::Padded, false));
    for edge in [
        TabListEdge::Outset,
        TabListEdge::OutsetStart,
        TabListEdge::Bleed,
    ] {
        assert_eq!(label_x((edge, false)), padded - 12.0, "{edge:?}");
    }
    assert_eq!(label_x((TabListEdge::OutsetEnd, false)), padded);
    assert_eq!(
        label_x((TabListEdge::Outset, true)),
        label_x((TabListEdge::Padded, true)),
        "a toolbar aligns its own items"
    );
}

/// Where the selected tab's underline starts, and the scroll arrows shown,
/// as the x of each: quads in the popover background, element-sized.
fn strip_at(cx: &mut VisualTestContext) -> (Option<f32>, Vec<f32>) {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        let accent = cx.tokens().color.accent.hsla();
        let popover = cx.tokens().color.background_popover.hsla();
        let quads = &window.rendered_scene().quads;
        let underline = quads
            .iter()
            .find(|q| {
                q.background.as_solid().is_some_and(|c| c == accent)
                    && (q.bounds.size.height.0 - 2.0 * scale).abs() < 0.01
            })
            .map(|q| q.bounds.origin.x.0 / scale);
        let mut arrows: Vec<f32> = quads
            .iter()
            .filter(|q| {
                q.background.as_solid() == Some(popover)
                    && (q.bounds.size.width.0 - 32.0 * scale).abs() < 0.01
            })
            .map(|q| q.bounds.origin.x.0 / scale)
            .collect();
        arrows.dedup();
        (underline, arrows)
    })
}

#[gpui::test]
fn a_scrolling_tab_list_shows_the_selected_tab_and_scrolls_by_its_arrows(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, scrolling_tab_list("Notifications"));
    // The last tab is scrolled into view, past the end fade, so only the
    // start arrow shows.
    let (underline, arrows) = strip_at(cx);
    let revealed = underline.expect("the selected tab's underline");
    assert!(revealed > 32.0 && revealed < 200.0 - 32.0, "{revealed}");
    assert_eq!(arrows, [0.0], "only the start arrow");

    // An arrow press scrolls most of the strip's width (160px), smoothly.
    click(cx, 16.0, 16.0);
    wait(cx, 20);
    let (moving, _) = strip_at(cx);
    let moving = moving.expect("still in view early on");
    assert!(
        moving > revealed + 1.0 && moving < revealed + 100.0,
        "{moving}"
    );
    wait(cx, 500);
    let (paged, arrows) = strip_at(cx);
    assert_eq!(paged, None, "scrolled out of view");
    assert_eq!(arrows, [0.0, 168.0], "both edges overflow");

    // Under reduced motion it scrolls at once.
    cx.update(|_, cx| cx.set_reduce_motion(true));
    click(cx, 184.0, 16.0);
    let (back, _) = strip_at(cx);
    assert_eq!(back, Some(revealed));

    // A tab taking focus scrolls into view: Home reaches the first tab and
    // the strip back to its start.
    cx.update(|window, cx| {
        window.blur(cx);
        window.focus_next(cx);
    });
    press(cx, "home");
    let (_, arrows) = strip_at(cx);
    assert_eq!(arrows, [168.0], "only the end arrow");
}

#[gpui::test]
fn a_tab_list_scrolls_a_newly_selected_tab_into_view(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new("Overview"));
    let cx = mount(cx, {
        let value = value.clone();
        move || scrolling_tab_list(*value.borrow())()
    });
    let (underline, arrows) = strip_at(cx);
    assert_eq!(underline, Some(12.0));
    assert_eq!(arrows, [168.0]);

    *value.borrow_mut() = "Security";
    cx.update(|window, _| window.refresh());
    // Once the underline has faded in under Security.
    wait(cx, 500);
    let (underline, _) = strip_at(cx);
    let shown = underline.unwrap();
    assert!(shown > 32.0 && shown < 200.0 - 32.0, "{shown}");
}

#[gpui::test]
fn a_visible_overflow_tab_list_does_not_scroll(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        div()
            .w(px(200.0))
            .child(
                TabList::new("sections")
                    .overflow(TabListOverflow::Visible)
                    .value("security")
                    .tab(Tab::new("overview", "Overview"))
                    .tab(Tab::new("activity", "Activity"))
                    .tab(Tab::new("members", "Members"))
                    .tab(Tab::new("security", "Security")),
            )
            .into_any_element()
    });
    let (underline, arrows) = strip_at(cx);
    assert!(underline.unwrap() > 200.0, "spills out: {underline:?}");
    assert!(arrows.is_empty());
}
