//! `SideNav`.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui_asterism::{
    ActiveTheme as _, AnyElement, Button, ElementSize, IntoElement, ParentElement as _, Role,
    SideNav, SideNavCollapseButton, SideNavHeading, SideNavItem, SideNavSection, Styled as _,
    TestAppContext, VisualTestContext, div, prelude::FluentBuilder as _, px,
    test::TestQueryExt as _,
};

use crate::common::*;

#[gpui::test]
fn side_nav_collapse_toggles_between_expanded_and_rail(cx: &mut TestAppContext) {
    let nav_width: Rc<Cell<f32>> = Rc::new(Cell::new(0.0));
    let toggle_center: Rc<Cell<Option<gpui::Point<gpui::Pixels>>>> = Rc::new(Cell::new(None));
    let iconless_painted: Rc<Cell<bool>> = Rc::new(Cell::new(false));
    let events: Rc<RefCell<Vec<bool>>> = Rc::new(RefCell::new(Vec::new()));

    let cx = mount_in_root(cx, {
        let (nav_width, toggle_center, iconless_painted, events) = (
            nav_width.clone(),
            toggle_center.clone(),
            iconless_painted.clone(),
            events.clone(),
        );
        move || {
            let (w_cell, t_cell, iconless_cell, ev_ref) = (
                nav_width.clone(),
                toggle_center.clone(),
                iconless_painted.clone(),
                events.clone(),
            );
            div()
                .flex()
                .items_start()
                .child(
                    div()
                        .relative()
                        .h(px(260.0))
                        .child(
                            SideNav::new("test-nav")
                                .collapsible(true)
                                .on_collapsed_change(move |next, _, _| {
                                    ev_ref.borrow_mut().push(*next);
                                })
                                .header(
                                    SideNavHeading::new("head", "App").header_end_content(
                                        div()
                                            .relative()
                                            .child(
                                                SideNavCollapseButton::new("custom-toggle")
                                                    .size(ElementSize::Sm),
                                            )
                                            .child(
                                                gpui_asterism::canvas(
                                                    move |bounds, _, _| {
                                                        t_cell.set(Some(bounds.center()));
                                                    },
                                                    |_, _, _, _| {},
                                                )
                                                .absolute()
                                                .inset_0(),
                                            ),
                                    ),
                                )
                                .has_collapse_button(false)
                                .child(
                                    SideNavSection::new("Main")
                                        .child(
                                            SideNavItem::new("with-icon", "Search")
                                                .icon_named("search")
                                                .selected(true),
                                        )
                                        .child(
                                            SideNavItem::new("no-icon", "Plain").end_content(
                                                gpui_asterism::canvas(
                                                    move |_, _, _| iconless_cell.set(true),
                                                    |_, _, _, _| {},
                                                )
                                                .size(px(4.0)),
                                            ),
                                        ),
                                ),
                        )
                        .child(
                            gpui_asterism::canvas(
                                move |bounds, _, _| w_cell.set(f32::from(bounds.size.width)),
                                |_, _, _, _| {},
                            )
                            .absolute()
                            .size_full(),
                        ),
                )
                .into_any_element()
        }
    });

    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(nav_width.get(), 260.0, "starts expanded at 260px");
    assert!(
        iconless_painted.get(),
        "iconless item renders while expanded"
    );

    let btn = toggle_center.get().expect("collapse button measured");
    click(cx, f32::from(btn.x), f32::from(btn.y));
    settle(cx);
    wait(cx, 1000);
    settle(cx);
    iconless_painted.set(false);
    cx.update(|window, cx| window.draw(cx).clear(cx));

    let rail_width = cx.update(|_, cx| cx.tokens().space.s12);
    assert_eq!(*events.borrow(), [true], "clicked toggle at {btn:?}");
    assert_eq!(nav_width.get(), rail_width, "collapses to spacing-12 rail");
    assert!(
        !iconless_painted.get(),
        "items without an icon are omitted in collapsed rail"
    );
}

/// A collapsible nav, its rows with and without an icon, beside a field.
fn nav_to_collapse(
    collapsed: &Rc<Cell<bool>>,
    has_button: bool,
) -> impl Fn() -> AnyElement + 'static {
    let collapsed = collapsed.clone();
    move || {
        div()
            .flex()
            .child(
                SideNav::new("rail-nav")
                    .h(px(260.0))
                    .collapsible(true)
                    .collapsed(collapsed.get())
                    .has_collapse_button(has_button)
                    .child(SideNavItem::new("search", "Search").icon_named("search"))
                    .child(SideNavItem::new("plain", "Plain")),
            )
            .child(Button::new("beside", "Beside"))
            .into_any_element()
    }
}

#[gpui::test]
fn a_nav_that_collapses_over_focus_hands_it_to_its_toggle(cx: &mut TestAppContext) {
    let collapsed = Rc::new(Cell::new(false));
    let cx = mount_in_root(cx, nav_to_collapse(&collapsed, true));
    let mut collapse_from = |label: &str| {
        collapsed.set(false);
        cx.update(|window, _| window.refresh());
        settle(cx);
        for _ in 0..8 {
            if focused_label(cx).as_deref() == Some(label) {
                break;
            }
            press(cx, "tab");
        }
        assert_eq!(focused_label(cx).as_deref(), Some(label));
        collapsed.set(true);
        cx.update(|window, _| window.refresh());
        settle(cx);
        cx.update(|window, cx| window.simulate_next_frame(cx));
        settle(cx);
        focused_label(cx)
    };
    assert_eq!(collapse_from("Plain").as_deref(), Some("Expand sidebar"));
    assert_eq!(
        collapse_from("Search").as_deref(),
        Some("Search"),
        "a row the rail keeps keeps focus"
    );
    assert_eq!(collapse_from("Beside").as_deref(), Some("Beside"));
}

#[gpui::test]
fn a_nav_without_a_toggle_keeps_focus_in_its_rail(cx: &mut TestAppContext) {
    let collapsed = Rc::new(Cell::new(false));
    let cx = mount_in_root(cx, nav_to_collapse(&collapsed, false));
    press(cx, "tab");
    press(cx, "tab");
    assert_eq!(focused_label(cx).as_deref(), Some("Plain"));
    collapsed.set(true);
    cx.update(|window, _| window.refresh());
    settle(cx);
    cx.update(|window, cx| window.simulate_next_frame(cx));
    settle(cx);
    assert_eq!(focused_label(cx).as_deref(), Some("Search"));
}

#[gpui::test]
fn side_nav_nested_items_toggle_and_split_action_separates_clicks(cx: &mut TestAppContext) {
    let parent_clicks: Rc<Cell<usize>> = Rc::new(Cell::new(0));
    let child_painted: Rc<Cell<bool>> = Rc::new(Cell::new(false));
    let row_bounds: Rc<Cell<Option<gpui::Bounds<gpui::Pixels>>>> = Rc::new(Cell::new(None));

    let cx = mount_in_root(cx, {
        let (parent_clicks, child_painted, row_bounds) = (
            parent_clicks.clone(),
            child_painted.clone(),
            row_bounds.clone(),
        );
        move || {
            let (p_clicks, c_paint, r_bounds) = (
                parent_clicks.clone(),
                child_painted.clone(),
                row_bounds.clone(),
            );
            div()
                .flex()
                .items_start()
                .child(
                    SideNav::new("nested-nav").h(px(240.0)).child(
                        div()
                            .relative()
                            .child(
                                SideNavItem::new("group", "Projects")
                                    .collapsible(true)
                                    .default_collapsed(true)
                                    .on_click(move |_, _, _| {
                                        p_clicks.set(p_clicks.get() + 1);
                                    })
                                    .child(
                                        SideNavItem::new("sub", "Alpha").end_content(
                                            gpui_asterism::canvas(
                                                move |_, _, _| c_paint.set(true),
                                                |_, _, _, _| {},
                                            )
                                            .size(px(4.0)),
                                        ),
                                    ),
                            )
                            .child(
                                gpui_asterism::canvas(
                                    move |bounds, _, _| r_bounds.set(Some(bounds)),
                                    |_, _, _, _| {},
                                )
                                .absolute()
                                .top_0()
                                .left_0()
                                .right_0()
                                .h(px(32.0)),
                            ),
                    ),
                )
                .into_any_element()
        }
    });

    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(!child_painted.get(), "starts collapsed");

    let bounds = row_bounds.get().expect("row measured");
    let mid_y = f32::from(bounds.center().y);
    // Click primary area (left side): fires on_click, stays collapsed.
    click(cx, f32::from(bounds.left()) + 24.0, mid_y);
    settle(cx);
    assert_eq!(parent_clicks.get(), 1);
    assert!(!child_painted.get(), "primary click does not toggle");

    // Click independent chevron button at trailing edge: expands without firing on_click.
    click(cx, f32::from(bounds.right()) - 18.0, mid_y);
    wait(cx, 500);
    settle(cx);
    assert_eq!(
        parent_clicks.get(),
        1,
        "chevron click does not fire primary on_click"
    );
    assert!(child_painted.get(), "chevron click expands nested child");

    // Clicking chevron again collapses it back.
    click(cx, f32::from(bounds.right()) - 18.0, mid_y);
    wait(cx, 500);
    child_painted.set(false);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(
        !child_painted.get(),
        "second chevron click collapses nested child"
    );

    // The primary area is as tall as the row, not as its text.
    for y in [bounds.top() + px(2.0), bounds.bottom() - px(2.0)] {
        let before = parent_clicks.get();
        click(cx, f32::from(bounds.left()) + 24.0, f32::from(y));
        assert_eq!(parent_clicks.get(), before + 1, "a press at {y:?}");
    }
}

#[gpui::test]
fn side_nav_names_its_controls_and_tells_which_are_open(cx: &mut TestAppContext) {
    let railed = Rc::new(Cell::new(false));
    let cx = mount_in_root(cx, {
        let railed = railed.clone();
        move || {
            SideNav::new("nav")
                .collapsible(true)
                .collapsed(railed.get())
                .header(
                    SideNavHeading::new("heading", "Harbor")
                        .icon(div().size(px(16.0)))
                        .menu(Button::new("switch", "Switch port")),
                )
                .child(
                    SideNavItem::new("home", "Home")
                        .icon_named("search")
                        .href("https://example.com"),
                )
                .child(
                    SideNavItem::new("ships", "Ships")
                        .icon_named("search")
                        .child(SideNavItem::new("ferries", "Ferries")),
                )
                .child(
                    SideNavItem::new("crew", "Crew")
                        .default_collapsed(true)
                        .on_click(|_, _, _| {})
                        .child(SideNavItem::new("pilots", "Pilots")),
                )
                .into_any_element()
        }
    });
    activate(cx);
    let state = |cx: &mut VisualTestContext, label: &str| {
        cx.update(|window, _| {
            let control = window.find_by_label(label);
            (control.role(), control.expanded())
        })
    };
    let shown = |cx: &mut VisualTestContext, label: &str| {
        cx.update(|window, _| window.try_find_by_label(label).is_some())
    };
    assert_eq!(state(cx, "Home"), (Some(Role::Link), None));
    assert_eq!(state(cx, "Ships"), (Some(Role::Button), Some(true)));
    assert_eq!(state(cx, "Ferries"), (Some(Role::Button), None));
    assert_eq!(state(cx, "Crew"), (Some(Role::Button), None));
    assert_eq!(state(cx, "Expand Crew").1, Some(false));
    click_label(cx, "Expand Crew");
    assert_eq!(state(cx, "Collapse Crew").1, Some(true));
    wait(cx, 500);
    settle(cx);
    assert!(shown(cx, "Pilots"));
    click_label(cx, "Ships");
    assert_eq!(state(cx, "Ships").1, Some(false));

    let menu = "Harbor, Open menu";
    assert_eq!(state(cx, menu), (Some(Role::Button), Some(false)));
    cx.update(|window, cx| window.blur(cx));
    press_settled(cx, "tab");
    press_settled(cx, "enter");
    assert_eq!(state(cx, menu).1, Some(true), "the first tab stop opens it");
    assert!(shown(cx, "Switch port"));
    press_settled(cx, "escape");
    assert_eq!(state(cx, menu).1, Some(false));
    assert!(!shown(cx, "Switch port"));
    click_label(cx, menu);
    assert!(shown(cx, "Switch port"), "a press opens it once");
    press_settled(cx, "escape");

    railed.set(true);
    cx.update(|window, _| window.refresh());
    settle(cx);
    assert_eq!(state(cx, "Harbor"), (Some(Role::Button), Some(false)));
    assert_eq!(state(cx, "Home").0, Some(Role::Link));
    assert_eq!(state(cx, "Ships").1, Some(false));
    click_label(cx, "Ships");
    assert_eq!(state(cx, "Ships").1, Some(true));
    assert!(shown(cx, "Ferries"));
}

#[gpui::test]
fn a_disabled_side_nav_item_still_shows_its_children(cx: &mut TestAppContext) {
    let railed = Rc::new(Cell::new(false));
    let clicks = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, {
        let (railed, clicks) = (railed.clone(), clicks.clone());
        move || {
            let clicks = clicks.clone();
            SideNav::new("nav")
                .collapsed(railed.get())
                .child(
                    SideNavItem::new("ships", "Ships")
                        .icon_named("search")
                        .default_collapsed(true)
                        .disabled(true)
                        .child(SideNavItem::new("ferries", "Ferries")),
                )
                .child(
                    SideNavItem::new("crew", "Crew")
                        .default_collapsed(true)
                        .disabled(true)
                        .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                        .child(SideNavItem::new("pilots", "Pilots")),
                )
                .into_any_element()
        }
    });
    activate(cx);
    click_label(cx, "Ships");
    wait(cx, 500);
    assert!(is_shown(cx, "Ferries"), "the row is its expand control");
    click_label(cx, "Expand Crew");
    wait(cx, 500);
    assert!(is_shown(cx, "Pilots"));
    click_label(cx, "Crew");
    assert_eq!(clicks.get(), 0, "its own action stays disabled");

    railed.set(true);
    cx.update(|window, _| window.refresh());
    settle(cx);
    assert!(!is_shown(cx, "Ferries"));
    click_label(cx, "Ships");
    assert!(is_shown(cx, "Ferries"), "the rail's flyout opens");
}

#[gpui::test]
fn a_rail_items_flyout_opens_beside_it_and_its_items_answer(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, {
        let clicks = clicks.clone();
        move || {
            let clicks = clicks.clone();
            SideNav::new("nav")
                .collapsed(true)
                .child(
                    SideNavItem::new("ships", "Ships")
                        .icon_named("search")
                        .child(
                            SideNavItem::new("ferries", "Ferries")
                                .on_click(move |_, _, _| clicks.set(clicks.get() + 1)),
                        ),
                )
                .into_any_element()
        }
    });
    activate(cx);
    let bounds = |cx: &mut VisualTestContext, label: &str| {
        cx.update(|window, _| window.find_by_label(label).bounds())
    };
    click_label(cx, "Ships");
    settle_layers(cx);
    let (ships, ferries) = (bounds(cx, "Ships"), bounds(cx, "Ferries"));
    click_label(cx, "Ferries");
    assert_eq!(clicks.get(), 1);
    assert!(!is_shown(cx, "Ferries"), "a press closes the flyout");
    assert!(ferries.left() > ships.right(), "{ferries:?} {ships:?}");

    // The keyboard reaches its items, and gets the button back.
    cx.update(|window, cx| window.blur(cx));
    press_settled(cx, "tab");
    press_settled(cx, "enter");
    settle_layers(cx);
    assert_eq!(focused_of(cx, Role::Button).as_deref(), Some("Ferries"));
    press_settled(cx, "enter");
    assert_eq!(clicks.get(), 2);
    assert!(!is_shown(cx, "Ferries"));
    assert_eq!(focused_of(cx, Role::Button).as_deref(), Some("Ships"));

    // The pointer opens it, and closes it by leaving.
    hover(cx, 290.0, 290.0);
    wait(cx, 500);
    let (x, y) = (f32::from(ships.center().x), f32::from(ships.center().y));
    hover(cx, x, y);
    assert!(!is_shown(cx, "Ferries"), "not at once");
    wait(cx, 200);
    settle_layers(cx);
    assert!(is_shown(cx, "Ferries"));
    hover(cx, 290.0, 290.0);
    wait(cx, 500);
    assert!(!is_shown(cx, "Ferries"));
}

/// A side navigation whose heading, a link too, opens a menu.
fn side_heading_menu(collapsed: bool, linked: bool) -> impl Fn() -> AnyElement + 'static {
    move || {
        let heading = SideNavHeading::new("heading", "Harbor")
            .icon(gpui_asterism::Icon::new(gpui_asterism::IconName::Info))
            .header_end_content(Button::new("end", "End"))
            .menu(Button::new("switch", "Switch port"))
            .when(linked, |heading| {
                heading.heading_href("https://example.com/harbor")
            });
        div()
            .h(px(400.0))
            .flex()
            .child(
                SideNav::new("nav")
                    .collapsed(collapsed)
                    .header(heading)
                    .child(SideNavItem::new("home", "Home").icon_named("info")),
            )
            .into_any_element()
    }
}

#[gpui::test]
fn a_side_nav_heading_opens_its_menu_on_hover(cx: &mut TestAppContext) {
    for collapsed in [false, true] {
        let cx = mount_in_root(cx, side_heading_menu(collapsed, false));
        cx.simulate_resize(gpui_asterism::size(px(800.0), px(600.0)));
        activate(cx);
        let trigger = if collapsed { "Harbor" } else { HEADING_MENU };
        let (x, y) = center_of(cx, trigger);
        let away = (700.0, 500.0);
        if collapsed {
            let button = cx.update(|window, _| window.find_by_label(trigger).bounds());
            assert_eq!(button.size.width, px(32.0), "it fills the rail");
        }

        hover(cx, x, y);
        wait(cx, 100);
        // Drawing again takes the pointer to the test window's corner.
        assert!(!is_shown(cx, "Switch port"), "{trigger}: not at once");
        hover(cx, x, y);
        wait(cx, 200);
        settle(cx);
        assert!(is_shown(cx, "Switch port"), "{trigger}");
        let (menu_x, menu_y) = center_of(cx, "Switch port");
        hover(cx, menu_x, menu_y);
        wait(cx, 1000);
        assert!(is_shown(cx, "Switch port"), "{trigger}: from the menu");
        hover(cx, away.0, away.1);
        wait(cx, 250);
        assert!(!is_shown(cx, "Switch port"), "{trigger}: once it leaves");

        // A press soon after a hover opened it keeps it open.
        wait(cx, 300);
        hover(cx, x, y);
        wait(cx, 200);
        settle(cx);
        click(cx, x, y);
        settle(cx);
        assert!(is_shown(cx, "Switch port"), "{trigger}: the press confirms");
        assert_eq!(focused_of(cx, Role::Button).as_deref(), Some("Switch port"));
        hover(cx, away.0, away.1);
        wait(cx, 1000);
        assert!(is_shown(cx, "Switch port"), "{trigger}: pinned");
        press_settled(cx, "escape");
        assert!(!is_shown(cx, "Switch port"));
        assert_eq!(
            focused_of(cx, Role::Button).as_deref(),
            Some(trigger),
            "Escape gives focus back"
        );
    }
}

#[gpui::test]
fn links_in_a_side_nav_heading_do_not_open_its_menu(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, side_heading_menu(false, true));
    cx.simulate_resize(gpui_asterism::size(px(800.0), px(600.0)));
    activate(cx);
    let (menu_x, menu_y) = center_of(cx, HEADING_MENU);
    let (end_x, end_y) = center_of(cx, "End");
    // The heading's text is a link, after its icon and before the chevron.
    let link = (menu_x - 24.0, menu_y);
    for (x, y) in [link, (end_x, end_y)] {
        hover(cx, x, y);
        wait(cx, 1000);
        assert!(!is_shown(cx, "Switch port"), "at {x}");
        click(cx, x, y);
        settle(cx);
        assert!(!is_shown(cx, "Switch port"), "a press at {x}");
    }
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://example.com/harbor")
    );

    // From the menu's button onto a link, the pointer leaves the trigger.
    hover(cx, menu_x, menu_y);
    wait(cx, 100);
    hover(cx, link.0, link.1);
    wait(cx, 1000);
    assert!(!is_shown(cx, "Switch port"));
    hover(cx, menu_x, menu_y);
    wait(cx, 200);
    settle(cx);
    assert!(is_shown(cx, "Switch port"));
}
