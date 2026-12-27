//! `TopNav`, its menus and `Breadcrumbs`.

use std::{
    cell::{Cell, RefCell},
    collections::BTreeSet,
    rc::Rc,
};

use gpui_asterism::{
    AnyElement, BreadcrumbItem, Breadcrumbs, Button, Divider, DropdownMenuItem, IntoElement, Link,
    Markdown, NavHeadingMenu, NavHeadingMenuItem, ParentElement as _, Role, SideNav,
    SideNavHeading, SideNavItem, Styled as _, TestAppContext, TopNav, TopNavHeading, TopNavItem,
    TopNavMegaMenu, TopNavMegaMenuFeaturedCard, TopNavMegaMenuItem, VisualTestContext, div, px,
    test::TestQueryExt as _,
};

use crate::common::*;

#[gpui::test]
fn a_breadcrumb_link_opens_its_url_but_the_current_page_does_not(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    // Each crumb is about 28px tall; "Home" starts the row, the current
    // page "Docs" (marked, with a URL it ignores) follows after "/".
    let cx = mount(cx, {
        let clicks = clicks.clone();
        move || {
            let clicks = clicks.clone();
            Breadcrumbs::new("path")
                .child(
                    BreadcrumbItem::new("home", "Home")
                        .href("https://example.com/")
                        .on_click(move |_, _, _| clicks.set(clicks.get() + 1)),
                )
                .child(
                    BreadcrumbItem::new("docs", "Docs")
                        .href("https://example.com/docs")
                        .current(true),
                )
                .into_any_element()
        }
    });

    click(cx, 10.0, 14.0);
    assert_eq!(clicks.get(), 1);
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com/"));

    click(cx, 70.0, 14.0);
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://example.com/"),
        "the current page is not a link"
    );
    assert_eq!(clicks.get(), 1);
}

#[gpui::test]
fn a_breadcrumb_menu_opens_from_the_keyboard_and_runs_a_row(cx: &mut TestAppContext) {
    let chosen = Rc::new(RefCell::new(Vec::<&'static str>::new()));
    let cx = mount_in_root(cx, {
        let chosen = chosen.clone();
        move || {
            let row = |label: &'static str| {
                let chosen = chosen.clone();
                DropdownMenuItem::new(label)
                    .on_click(move |_, _, _| chosen.borrow_mut().push(label))
            };
            Breadcrumbs::new("path")
                .child(
                    BreadcrumbItem::new("projects", "Projects")
                        .href("https://example.com/ignored")
                        .menu([row("Alpha"), row("Beta")]),
                )
                .into_any_element()
        }
    });
    activate(cx);
    press(cx, "tab");
    // Enter opens the menu on its first row; Down then Enter runs the second.
    press_settled(cx, "enter");
    press_settled(cx, "down");
    press_settled(cx, "enter");
    assert_eq!(*chosen.borrow(), ["Beta"]);
    assert_eq!(cx.opened_url(), None, "a menu item does not navigate");
}

#[gpui::test]
fn top_nav_items_are_links_or_buttons_and_disabled_ones_only_take_focus(cx: &mut TestAppContext) {
    let presses = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, {
        let presses = presses.clone();
        move || {
            let count = {
                let presses = presses.clone();
                move || presses.set(presses.get() + 1)
            };
            let press = count.clone();
            TopNav::new("nav")
                .child(TopNavItem::new("docs", "Docs").href("https://example.com/docs"))
                .child(
                    TopNavItem::new("search", "Search")
                        .icon_named("search")
                        .icon_only(true)
                        .on_click(move |_, _, _| press()),
                )
                .child(
                    TopNavItem::new("soon", "Soon")
                        .disabled(true)
                        .on_click(move |_, _, _| count()),
                )
                .child(
                    TopNavItem::new("old", "Old")
                        .disabled(true)
                        .href("https://example.com/old"),
                )
                .into_any_element()
        }
    });
    cx.simulate_resize(gpui_asterism::size(px(800.0), px(600.0)));
    activate(cx);
    let state = |cx: &mut VisualTestContext, label: &str| {
        cx.update(|window, _| {
            let control = window.find_by_label(label);
            (control.role(), control.disabled() == Some(true))
        })
    };
    assert_eq!(
        state(cx, "Top navigation").0,
        Some(Role::Navigation),
        "a landmark, named"
    );
    assert_eq!(state(cx, "Docs"), (Some(Role::Link), false));
    assert_eq!(state(cx, "Search"), (Some(Role::Button), false));
    assert_eq!(state(cx, "Soon"), (Some(Role::Button), true));
    assert_eq!(state(cx, "Old"), (Some(Role::Link), true));

    click_label(cx, "Search");
    click_label(cx, "Soon");
    click_label(cx, "Old");
    assert_eq!(presses.get(), 1);
    assert_eq!(cx.opened_url(), None);

    cx.update(|window, cx| window.blur(cx));
    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com/docs"));
    press(cx, "tab");
    press(cx, "space");
    assert_eq!(presses.get(), 2);
    press(cx, "tab");
    assert_eq!(focused_of(cx, Role::Button).as_deref(), Some("Soon"));
    press(cx, "enter");
    press(cx, "space");
    assert_eq!(presses.get(), 2, "a disabled item stays inert");
    press(cx, "tab");
    assert_eq!(focused_of(cx, Role::Link).as_deref(), Some("Old"));
    press(cx, "enter");
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com/docs"));
}

/// A bar whose heading opens a menu holding a "Switch port" button, before
/// an "After" item.
fn heading_menu(
    configure: impl Fn(TopNavHeading) -> TopNavHeading + 'static,
) -> impl Fn() -> AnyElement + 'static {
    move || {
        TopNav::new("nav")
            .heading(configure(
                TopNavHeading::new("heading")
                    .heading("Harbor")
                    .menu(Button::new("switch", "Switch port")),
            ))
            .child(TopNavItem::new("after", "After").on_click(|_, _, _| {}))
            .into_any_element()
    }
}

#[gpui::test]
fn a_top_nav_heading_opens_its_menu_by_keyboard(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, heading_menu(|heading| heading));
    cx.simulate_resize(gpui_asterism::size(px(800.0), px(600.0)));
    activate(cx);
    press_settled(cx, "tab");
    assert_eq!(focused_of(cx, Role::Button).as_deref(), Some(HEADING_MENU));
    for key in ["enter", "space"] {
        press_settled(cx, key);
        wait(cx, 1000);
        assert!(is_shown(cx, "Switch port"), "{key} opens it for good");
        assert_eq!(
            focused_of(cx, Role::Button).as_deref(),
            Some("Switch port"),
            "{key}: focus goes past the heading, to the menu"
        );
        press_settled(cx, "escape");
        assert!(!is_shown(cx, "Switch port"));
        assert_eq!(
            focused_of(cx, Role::Button).as_deref(),
            Some(HEADING_MENU),
            "{key}: Escape gives focus back"
        );
    }
}

#[gpui::test]
fn a_logo_that_grows_in_an_open_menu_grows_in_the_bar(cx: &mut TestAppContext) {
    let side = Rc::new(Cell::new(20.0));
    let cx = mount_in_root(cx, {
        let side = side.clone();
        heading_menu(move |heading| heading.logo(div().size(px(side.get()))))
    });
    cx.simulate_resize(gpui_asterism::size(px(800.0), px(600.0)));
    settle(cx);
    let (closed, _) = center_of(cx, "After");
    click_label(cx, HEADING_MENU);
    settle_layers(cx);
    assert_eq!(center_of(cx, "After").0, closed);
    side.set(32.0);
    settle_layers(cx);
    assert!(is_shown(cx, "Switch port"));
    assert_eq!(center_of(cx, "After").0, closed + 12.0);
}

#[gpui::test]
fn a_top_nav_heading_opens_its_menu_on_hover(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, heading_menu(|heading| heading));
    cx.simulate_resize(gpui_asterism::size(px(800.0), px(600.0)));
    activate(cx);
    let (x, y) = center_of(cx, HEADING_MENU);
    let away = (700.0, 500.0);

    // Focus stays where it was, and leaving closes the menu after a while.
    click_label(cx, "After");
    hover(cx, x, y);
    assert!(is_shown(cx, "Switch port"));
    assert_eq!(focused_of(cx, Role::Button).as_deref(), Some("After"));
    hover(cx, away.0, away.1);
    wait(cx, 150);
    assert!(is_shown(cx, "Switch port"), "not at once");
    wait(cx, 100);
    assert!(!is_shown(cx, "Switch port"));

    // The pointer may cross to the menu, which keeps it open.
    wait(cx, 300);
    hover(cx, x, y);
    assert!(is_shown(cx, "Switch port"));
    let (menu_x, menu_y) = center_of(cx, "Switch port");
    hover(cx, menu_x, menu_y);
    wait(cx, 1000);
    assert!(is_shown(cx, "Switch port"));
    hover(cx, away.0, away.1);
    wait(cx, 250);
    assert!(!is_shown(cx, "Switch port"));

    // A press soon after keeps it open once the pointer leaves.
    wait(cx, 300);
    hover(cx, x, y);
    settle(cx);
    click(cx, x, y);
    assert!(is_shown(cx, "Switch port"), "the press confirms it");
    hover(cx, away.0, away.1);
    wait(cx, 1000);
    assert!(is_shown(cx, "Switch port"));

    // A second press closes it, and it does not open under the pointer
    // that did.
    hover(cx, x, y);
    settle(cx);
    click(cx, x, y);
    assert!(!is_shown(cx, "Switch port"));
    hover(cx, x + 1.0, y);
    assert!(!is_shown(cx, "Switch port"));
}

#[gpui::test]
fn a_menu_opened_on_hover_answers_the_keyboard(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, heading_menu(|heading| heading));
    cx.simulate_resize(gpui_asterism::size(px(800.0), px(600.0)));
    activate(cx);
    let (x, y) = center_of(cx, HEADING_MENU);

    // Escape closes it, wherever focus is.
    click_label(cx, "After");
    hover(cx, x, y);
    assert!(is_shown(cx, "Switch port"));
    press_settled(cx, "escape");
    assert!(!is_shown(cx, "Switch port"));
    assert_eq!(focused_of(cx, Role::Button).as_deref(), Some("After"));

    // Enter on the heading goes into it, and it stays once the pointer
    // leaves.
    cx.update(|window, cx| window.blur(cx));
    press_settled(cx, "tab");
    assert_eq!(focused_of(cx, Role::Button).as_deref(), Some(HEADING_MENU));
    hover(cx, 700.0, 500.0);
    wait(cx, 300);
    hover(cx, x, y);
    settle(cx);
    assert_eq!(focused_of(cx, Role::Button).as_deref(), Some(HEADING_MENU));
    wait(cx, 1000);
    press_settled(cx, "enter");
    assert!(is_shown(cx, "Switch port"));
    assert_eq!(focused_of(cx, Role::Button).as_deref(), Some("Switch port"));
    hover(cx, 700.0, 500.0);
    wait(cx, 1000);
    assert!(is_shown(cx, "Switch port"));
    press_settled(cx, "escape");
    assert!(!is_shown(cx, "Switch port"));
    assert_eq!(focused_of(cx, Role::Button).as_deref(), Some(HEADING_MENU));
}

#[gpui::test]
fn links_in_a_top_nav_heading_do_not_open_its_menu(cx: &mut TestAppContext) {
    let cx = mount_in_root(
        cx,
        heading_menu(|heading| {
            heading
                .heading_href("https://example.com/harbor")
                .subheading("Port team")
                .subheading_href("https://example.com/team")
        }),
    );
    cx.simulate_resize(gpui_asterism::size(px(800.0), px(600.0)));
    activate(cx);
    press_settled(cx, "tab");
    assert_eq!(focused_of(cx, Role::Link).as_deref(), Some("Harbor"));
    press_settled(cx, "enter");
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://example.com/harbor")
    );
    assert!(!is_shown(cx, "Switch port"));
    press_settled(cx, "tab");
    assert_eq!(focused_of(cx, Role::Button).as_deref(), Some(HEADING_MENU));
    press_settled(cx, "tab");
    assert_eq!(focused_of(cx, Role::Link).as_deref(), Some("Port team"));
    press_settled(cx, "enter");
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com/team"));
    assert!(!is_shown(cx, "Switch port"));
}

#[gpui::test]
fn the_lines_around_a_heading_with_a_menu_are_read(cx: &mut TestAppContext) {
    let cx = mount_in_root(
        cx,
        heading_menu(|heading| heading.superheading("Suite").subheading("Port team")),
    );
    let read: BTreeSet<String> = nodes_with_role(cx, "Label")
        .iter()
        .map(|text| text["value"].as_str().unwrap_or_default().to_owned())
        .collect();
    assert_eq!(
        read,
        ["Harbor", "Port team", "Suite"].map(str::to_owned).into()
    );
}

/// The rows of a `NavHeadingMenu`, in a heading of each navigation, noting
/// each pick.
fn nav_heading_menu(
    in_side_nav: bool,
    picked: &Rc<RefCell<Vec<&'static str>>>,
) -> impl Fn() -> AnyElement + 'static {
    let picked = picked.clone();
    move || {
        let row = |label: &'static str| {
            let picked = picked.clone();
            NavHeadingMenuItem::new(label).on_click(move |_, _, _| picked.borrow_mut().push(label))
        };
        let menu = NavHeadingMenu::new("ports")
            .item(row("Closed port").disabled(true))
            .item(row("North port"))
            .child(Divider::horizontal())
            .item(row("South port").disabled(true))
            .item(row("Pin ports").close_on_select(false))
            .item(row("Port map").href("https://example.com/map"));
        if in_side_nav {
            div()
                .h(px(400.0))
                .flex()
                .child(
                    SideNav::new("nav").header(SideNavHeading::new("heading", "Harbor").menu(menu)),
                )
                .into_any_element()
        } else {
            TopNav::new("nav")
                .heading(TopNavHeading::new("heading").heading("Harbor").menu(menu))
                .into_any_element()
        }
    }
}

#[gpui::test]
fn a_nav_heading_menu_is_walked_by_keys_and_closes_on_a_pick(cx: &mut TestAppContext) {
    for in_side_nav in [false, true] {
        let picked = Rc::new(RefCell::new(Vec::new()));
        let cx = mount_in_root(cx, nav_heading_menu(in_side_nav, &picked));
        cx.simulate_resize(gpui_asterism::size(px(800.0), px(600.0)));
        activate(cx);
        press_settled(cx, "tab");
        let focused = |cx: &mut VisualTestContext| focused_of(cx, Role::MenuItem);
        press_settled(cx, "enter");
        assert_eq!(
            focused(cx).as_deref(),
            Some("North port"),
            "the first enabled row"
        );

        for (key, row) in [
            ("down", "South port"),
            ("down", "Pin ports"),
            ("end", "Port map"),
            ("down", "Closed port"),
            ("up", "Port map"),
            ("home", "Closed port"),
        ] {
            press_settled(cx, key);
            assert_eq!(focused(cx).as_deref(), Some(row), "after {key}");
        }

        press_settled(cx, "enter");
        assert!(picked.borrow().is_empty(), "a disabled row stays inert");
        press_settled(cx, "p");
        assert_eq!(focused(cx).as_deref(), Some("Pin ports"));
        press_settled(cx, "enter");
        assert_eq!(*picked.borrow(), ["Pin ports"]);
        assert!(is_shown(cx, "Pin ports"), "it asks to stay open");
        press_settled(cx, "end");
        press_settled(cx, "space");
        assert_eq!(*picked.borrow(), ["Pin ports", "Port map"]);
        assert_eq!(cx.opened_url().as_deref(), Some("https://example.com/map"));
        assert!(!is_shown(cx, "Port map"), "a pick closes the menu");
        assert_eq!(
            focused_of(cx, Role::Button).as_deref(),
            Some(HEADING_MENU),
            "and gives focus back"
        );

        press_settled(cx, "enter");
        click_label(cx, "North port");
        assert_eq!(picked.borrow().last(), Some(&"North port"));
        assert!(!is_shown(cx, "North port"), "so does a press");
    }
}

#[gpui::test]
fn a_nav_heading_menu_is_one_menu_to_screen_readers(cx: &mut TestAppContext) {
    let picked = Rc::default();
    let cx = mount_in_root(cx, nav_heading_menu(false, &picked));
    cx.simulate_resize(gpui_asterism::size(px(800.0), px(600.0)));
    activate(cx);
    press_settled(cx, "tab");
    press_settled(cx, "enter");
    assert_eq!(nodes_with_role(cx, "Menu").len(), 1);
    assert_eq!(nodes_with_role(cx, "MenuItem").len(), 5);

    let cx = mount(cx, || {
        NavHeadingMenu::new("alone")
            .item(NavHeadingMenuItem::new("North port"))
            .into_any_element()
    });
    assert_eq!(nodes_with_role(cx, "Menu").len(), 1);
}

#[gpui::test]
fn a_script_address_is_not_opened(cx: &mut TestAppContext) {
    const SCRIPT: &str = "javascript:alert(1)";
    let clicks = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, {
        let clicks = clicks.clone();
        move || {
            let count = clicks.clone();
            div()
                .flex()
                .flex_col()
                .child(
                    Button::new("button", "Button")
                        .href(SCRIPT)
                        .on_click(move |_, _, _| count.set(count.get() + 1)),
                )
                .child(Link::new("link", "Link").href(SCRIPT))
                .child(SideNavItem::new("item", "Item").href(SCRIPT))
                .child(Markdown::new("markdown", format!("[Text]({SCRIPT})")))
                .into_any_element()
        }
    });
    activate(cx);
    for label in ["Button", "Link", "Item", "Text"] {
        // A Markdown may leave out a link it cannot open.
        let shown = cx.update(|window, _| window.try_find_by_label(label).is_some());
        if shown {
            click_label(cx, label);
        }
        assert_eq!(cx.opened_url(), None, "{label}");
    }
    assert_eq!(clicks.get(), 1, "the app still hears of the press");
}

type NavMenus<'a> = (
    &'a mut VisualTestContext,
    Rc<Cell<usize>>,
    Rc<RefCell<Vec<bool>>>,
);

fn mount_nav_menus(cx: &mut TestAppContext) -> NavMenus<'_> {
    let presses = Rc::new(Cell::new(0));
    let changes = Rc::new(RefCell::new(Vec::new()));
    let nav = nav_menus(&presses, &changes);
    let cx = mount_in_root(cx, move || nav().into_any_element());
    cx.simulate_resize(gpui_asterism::size(px(900.0), px(600.0)));
    activate(cx);
    // Activating the window puts the test pointer back at its corner after
    // the first move.
    hover(cx, NAV_AWAY.0, NAV_AWAY.1);
    cx.run_until_parked();
    (cx, presses, changes)
}

/// Out of reach of the bar and its menus.
const NAV_AWAY: (f32, f32) = (800.0, 550.0);

/// Moves the pointer onto a menu's trigger and keeps it there for `ms`.
fn rest_on(cx: &mut VisualTestContext, (x, y): (f32, f32), ms: u64) {
    hover(cx, x, y);
    // The menu's delay counts from here, not from when the clock has moved.
    cx.run_until_parked();
    wait(cx, ms);
}

#[gpui::test]
fn top_nav_menus_open_and_close_with_the_pointer_after_their_delays(cx: &mut TestAppContext) {
    let (cx, _, changes) = mount_nav_menus(cx);
    for (trigger, item, hide) in [
        ("Products", "Analytics", 200),
        ("Services", "Pilotage", 250),
    ] {
        let at = center_of(cx, trigger);
        rest_on(cx, at, 100);
        assert!(!is_shown(cx, item), "{trigger} waits");
        // A pointer passing by opens nothing.
        hover(cx, NAV_AWAY.0, NAV_AWAY.1);
        wait(cx, 1000);
        assert!(!is_shown(cx, item), "{trigger} was only passed over");

        rest_on(cx, at, 160);
        assert!(is_shown(cx, item), "{trigger} opens");
        // It stays open under the pointer, and closes a while after it
        // leaves.
        let (item_x, item_y) = center_of(cx, item);
        hover(cx, item_x, item_y);
        wait(cx, 1000);
        assert!(is_shown(cx, item));
        hover(cx, NAV_AWAY.0, NAV_AWAY.1);
        wait(cx, hide - 20);
        assert!(is_shown(cx, item), "{trigger} does not close at once");
        wait(cx, 40);
        assert!(!is_shown(cx, item), "{trigger} closes");
        wait(cx, 300);
    }
    assert_eq!(*changes.borrow(), [true, false]);
}

#[gpui::test]
fn a_pointer_on_its_way_to_a_top_nav_menu_keeps_it_open(cx: &mut TestAppContext) {
    let (cx, _, _) = mount_nav_menus(cx);
    let (x, y) = center_of(cx, "Products");
    rest_on(cx, (x, y), 160);
    assert!(is_shown(cx, "Keep"));
    let trigger = cx.update(|window, _| window.find_by_label("Products").bounds());
    // Out of the trigger's bottom edge, into the gap above the menu.
    let gap = f32::from(trigger.bottom());
    hover(cx, x, gap + 1.0);
    hover(cx, x + 1.0, gap + 2.0);
    wait(cx, 1000);
    assert!(is_shown(cx, "Keep"), "it is heading for the menu");
    hover(cx, NAV_AWAY.0, NAV_AWAY.1);
    wait(cx, 250);
    assert!(!is_shown(cx, "Keep"));
}

#[gpui::test]
fn a_top_nav_menu_moves_between_its_items_by_keyboard(cx: &mut TestAppContext) {
    let (cx, presses, _) = mount_nav_menus(cx);
    let item = |cx: &mut VisualTestContext| focused_of(cx, Role::MenuItem);
    press_settled(cx, "tab");
    assert_eq!(focused_of(cx, Role::Button).as_deref(), Some("Products"));
    press_settled(cx, "enter");
    assert_eq!(item(cx).as_deref(), Some("Analytics"));
    for (key, focused) in [
        ("down", "Messaging"),
        ("down", "Keep"),
        ("down", "Analytics"),
        ("up", "Keep"),
        ("home", "Analytics"),
        ("end", "Keep"),
        ("m", "Messaging"),
    ] {
        press_settled(cx, key);
        assert_eq!(item(cx).as_deref(), Some(focused), "{key}");
    }

    // A pick closes the menu and gives focus back, unless its item says not
    // to.
    press_settled(cx, "enter");
    assert_eq!(presses.get(), 1);
    assert!(!is_shown(cx, "Messaging"));
    assert_eq!(focused_of(cx, Role::Button).as_deref(), Some("Products"));
    press_settled(cx, "space");
    press_settled(cx, "end");
    press_settled(cx, "enter");
    assert_eq!(presses.get(), 11);
    assert!(is_shown(cx, "Keep"));
    press_settled(cx, "escape");
    assert!(!is_shown(cx, "Keep"));
    assert_eq!(focused_of(cx, Role::Button).as_deref(), Some("Products"));

    press_settled(cx, "enter");
    press_settled(cx, "enter");
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://example.com/analytics")
    );
    assert!(!is_shown(cx, "Analytics"));
}

#[gpui::test]
fn a_top_nav_mega_menu_moves_between_its_controls_by_keyboard(cx: &mut TestAppContext) {
    let (cx, presses, changes) = mount_nav_menus(cx);
    let link = |cx: &mut VisualTestContext| focused_of(cx, Role::Link);
    press_settled(cx, "tab");
    press_settled(cx, "tab");
    assert_eq!(focused_of(cx, Role::Button).as_deref(), Some("Services"));
    press_settled(cx, "enter");
    assert_eq!(focused_of(cx, Role::Button).as_deref(), Some("Pilotage"));
    press_settled(cx, "down");
    assert_eq!(
        link(cx).as_deref(),
        Some("Repairs"),
        "past the item without an action"
    );
    press_settled(cx, "down");
    assert_eq!(link(cx).as_deref(), Some("Read on"));
    press_settled(cx, "down");
    assert_eq!(
        focused_of(cx, Role::Button).as_deref(),
        Some("Pilotage"),
        "around to the first, past the close button"
    );
    press_settled(cx, "end");
    assert_eq!(link(cx).as_deref(), Some("Read on"));
    press_settled(cx, "home");
    assert_eq!(focused_of(cx, Role::Button).as_deref(), Some("Pilotage"));

    press_settled(cx, "enter");
    assert_eq!(presses.get(), 100);
    assert!(!is_shown(cx, "Pilotage"));
    assert_eq!(focused_of(cx, Role::Button).as_deref(), Some("Services"));
    press_settled(cx, "enter");
    press_settled(cx, "end");
    press_settled(cx, "enter");
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com/new"));
    assert!(!is_shown(cx, "Pilotage"), "the card's link closes it too");
    assert_eq!(*changes.borrow(), [true, false, true, false]);
}

#[gpui::test]
fn a_mega_menus_column_makes_room_for_its_longest_word(cx: &mut TestAppContext) {
    // The widths of the two items on the first row.
    let widths = |cx: &mut TestAppContext, own_text: bool| {
        let cx = mount_in_root(cx, move || {
            let menu = TopNavMegaMenu::new("ships", "Ships")
                .child(
                    TopNavMegaMenuItem::new("company", "Donaudampfschifffahrtsgesellschaft")
                        .on_click(|_, _, _| {}),
                )
                .child(TopNavMegaMenuItem::new("crew", "Crew").on_click(|_, _, _| {}))
                .children(own_text.then(|| {
                    div().child("Every ship on the river, by berth and by tide, for the season")
                }))
                .featured(TopNavMegaMenuFeaturedCard::new("card", "New"));
            TopNav::new("nav").child(menu).into_any_element()
        });
        cx.simulate_resize(gpui_asterism::size(px(900.0), px(600.0)));
        activate(cx);
        click_label(cx, "Ships");
        ["Donaudampfschifffahrtsgesellschaft", "Crew"].map(|item| {
            cx.update(|window, _| f32::from(window.find_by_label(item).bounds().size.width))
        })
    };
    let [company, crew] = widths(cx, false);
    assert!(company > crew + 10.0, "{company} beside {crew}");
    // GPUI's own text would take the panel's whole width.
    let [company, crew] = widths(cx, true);
    assert!((company - crew).abs() < 1.0, "{company} beside {crew}");
}

#[gpui::test]
fn a_mouse_pick_leaves_a_top_nav_menu_open(cx: &mut TestAppContext) {
    let (cx, presses, _) = mount_nav_menus(cx);
    for (trigger, item, count) in [("Products", "Messaging", 1), ("Services", "Pilotage", 101)] {
        click_label(cx, trigger);
        assert!(is_shown(cx, item), "a press opens {trigger} at once");
        click_label(cx, item);
        assert_eq!(presses.get(), count);
        assert!(is_shown(cx, item));
    }
    click(cx, NAV_AWAY.0, NAV_AWAY.1);
    assert!(!is_shown(cx, "Pilotage"), "a press outside closes it");
}

#[gpui::test]
fn opening_a_top_nav_menu_closes_the_one_before(cx: &mut TestAppContext) {
    let (cx, _, changes) = mount_nav_menus(cx);
    let services = center_of(cx, "Services");
    let products = center_of(cx, "Products");
    click_label(cx, "Products");
    hover(cx, NAV_AWAY.0, NAV_AWAY.1);
    wait(cx, 1000);
    assert!(is_shown(cx, "Analytics"), "a press opened it for good");
    rest_on(cx, services, 160);
    assert!(is_shown(cx, "Pilotage"));
    assert!(!is_shown(cx, "Analytics"));
    // A menu that has just closed ignores the pointer for a moment.
    wait(cx, 300);
    rest_on(cx, products, 160);
    assert!(is_shown(cx, "Analytics"));
    assert!(!is_shown(cx, "Pilotage"));
    assert_eq!(*changes.borrow(), [true, false]);
}
