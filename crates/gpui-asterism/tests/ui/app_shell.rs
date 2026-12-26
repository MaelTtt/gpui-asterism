//! `AppShell` and its navigation in a narrow window.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui_asterism::{
    ActiveTheme as _, AnyElement, AppShell, BreadcrumbItem, Breadcrumbs, Button, ColorExt as _,
    IntoElement, MobileNav, MobileNavToggle, Modifiers, ParentElement as _, Role, SideNav,
    SideNavItem, Styled as _, TestAppContext, TopNav, TopNavItem, VisualTestContext, div, point,
    prelude::FluentBuilder as _, px, test::TestQueryExt as _,
};

use crate::common::*;

/// A shell, 300 pixels square, whose side navigation holds a "Home" item,
/// counted in `presses`, over a "More" group. Each change of its drawer goes
/// into `changes`.
fn shell(
    changes: &Rc<RefCell<Vec<bool>>>,
    presses: &Rc<Cell<usize>>,
    configure: impl Fn(AppShell) -> AppShell + 'static,
) -> impl Fn() -> AnyElement + 'static {
    let (changes, presses) = (changes.clone(), presses.clone());
    move || {
        let (changes, presses) = (changes.clone(), presses.clone());
        let shell = AppShell::new("shell")
            .side_nav(move |_, _| {
                let presses = presses.clone();
                SideNav::new("nav")
                    .child(
                        SideNavItem::new("home", "Home")
                            .on_click(move |_, _, _| presses.set(presses.get() + 1)),
                    )
                    .child(
                        SideNavItem::new("more", "More")
                            .collapsible(true)
                            .child(SideNavItem::new("archive", "Archive")),
                    )
            })
            .on_mobile_nav_open_change(move |open, _, _| changes.borrow_mut().push(*open));
        configure(shell).into_any_element()
    }
}

/// The middle of the shell's own toggle, at the end of its 48 pixel bar.
const SHELL_TOGGLE: (f32, f32) = (276.0, 24.0);

#[gpui::test]
fn a_narrow_shell_opens_its_navigation_in_a_drawer(cx: &mut TestAppContext) {
    let changes = Rc::new(RefCell::new(Vec::new()));
    let presses = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, shell(&changes, &presses, |shell| shell));
    cx.simulate_resize(gpui_asterism::size(px(768.0), px(600.0)));
    activate(cx);
    click(cx, SHELL_TOGGLE.0, SHELL_TOGGLE.1);
    assert!(changes.borrow().is_empty(), "no toggle at the breakpoint");

    cx.simulate_resize(gpui_asterism::size(px(500.0), px(600.0)));
    assert_eq!(drawer_panel(cx), None);
    click(cx, SHELL_TOGGLE.0, SHELL_TOGGLE.1);
    wait(cx, 1000);
    let panel = drawer_panel(cx).expect("the toggle opens the drawer");
    assert_eq!(
        (panel.origin.x, panel.size.width),
        (180.0, 320.0),
        "at the end edge, where the toggle is"
    );
    // Under the drawer's 49 pixel header: Home, then the group.
    click(cx, 300.0, 105.0);
    assert_eq!(*changes.borrow(), [true], "folding a group keeps it open");
    click(cx, 300.0, 72.0);
    assert_eq!(presses.get(), 1);
    assert_eq!(*changes.borrow(), [true, false], "an item closes it");
    wait(cx, 1000);
    assert_eq!(drawer_panel(cx), None);

    press(cx, "enter");
    wait(cx, 1000);
    assert!(drawer_panel(cx).is_some(), "focus went back to the toggle");
    press(cx, "escape");
    wait(cx, 1000);
    assert_eq!(drawer_panel(cx), None, "Escape closes it");
    assert_eq!(*changes.borrow(), [true, false, true, false]);
}

#[gpui::test]
fn a_controlled_shell_waits_for_its_owner(cx: &mut TestAppContext) {
    let changes = Rc::new(RefCell::new(Vec::new()));
    let presses = Rc::new(Cell::new(0));
    let cx = mount_in_root(
        cx,
        shell(&changes, &presses, |shell| shell.mobile_nav_open(false)),
    );
    cx.simulate_resize(gpui_asterism::size(px(500.0), px(600.0)));
    activate(cx);
    click(cx, SHELL_TOGGLE.0, SHELL_TOGGLE.1);
    wait(cx, 1000);
    assert_eq!(*changes.borrow(), [true]);
    assert_eq!(drawer_panel(cx), None);
}

#[gpui::test]
fn a_shell_drawer_opens_from_the_side_of_its_toggle(cx: &mut TestAppContext) {
    let changes = Rc::new(RefCell::new(Vec::new()));
    let presses = Rc::new(Cell::new(0));
    let cx = mount_in_root(
        cx,
        shell(&changes, &presses, |shell| {
            shell
                .has_mobile_nav_toggle(false)
                .mobile_nav(MobileNav::new("own").title("Menu").width(px(200.0)))
                .child(MobileNavToggle::new("toggle"))
        }),
    );
    cx.simulate_resize(gpui_asterism::size(px(500.0), px(600.0)));
    activate(cx);
    click(cx, 16.0, 16.0);
    wait(cx, 1000);
    let panel = drawer_panel(cx).expect("the shell opens the app's own drawer");
    assert_eq!((panel.origin.x, panel.size.width), (0.0, 200.0));
}

/// Whether a transparent box is outlined in the focus color from the left
/// edge of the window's content area, as the shell's content is.
fn content_ringed(cx: &mut VisualTestContext) -> bool {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let outline = cx.tokens().focus.outline_color.hsla();
        let scale = window.scale_factor();
        window
            .rendered_scene()
            .quads
            .iter()
            .any(|q| q.border_color == outline && q.bounds.size.width.0 / scale >= 300.0)
    })
}

#[gpui::test]
fn a_shell_skips_to_its_content_and_scrolls_it_by_keyboard(cx: &mut TestAppContext) {
    let marker = gpui_asterism::red();
    let changes = Rc::new(RefCell::new(Vec::new()));
    let presses = Rc::new(Cell::new(0));
    let height = Rc::new(Cell::new(2000.0));
    let cx = mount_in_root(cx, {
        let shell = {
            let height = height.clone();
            shell(&changes, &presses, move |shell| {
                shell.child(
                    div()
                        .h(px(height.get()))
                        .child(div().size(px(90.0)).bg(marker)),
                )
            })
        };
        move || {
            div()
                .w(px(1000.0))
                .h(px(300.0))
                .child(shell())
                .into_any_element()
        }
    });
    cx.simulate_resize(gpui_asterism::size(px(1000.0), px(600.0)));
    activate(cx);
    let skip = |cx: &mut VisualTestContext| {
        cx.update(|window, _| window.find_by_label("Skip to content").bounds())
    };
    assert_eq!(f32::from(skip(cx).size.width), 1.0, "hidden until focused");
    let navigation = cx.update(|window, _| window.find_all_by_role(Role::Navigation).remove(0));
    assert_eq!(navigation.label(), Some("Side navigation"));

    press(cx, "tab");
    let shown = skip(cx);
    assert_eq!(
        (f32::from(shown.left()), f32::from(shown.top())),
        (8.0, 8.0),
        "the first tab stop is the skip link"
    );
    assert!(f32::from(shown.size.width) > 60.0);
    press(cx, "enter");
    assert_eq!(f32::from(skip(cx).size.width), 1.0);
    assert!(!content_ringed(cx), "skipping draws no outline");
    press(cx, "down");
    assert_eq!(quad_top(cx, marker), Some(-40.0));
    press(cx, "home");
    assert_eq!(quad_top(cx, marker), Some(0.0));

    // Skip link, Home, More, Archive, then the content.
    press(cx, "tab");
    for _ in 0..4 {
        assert!(!content_ringed(cx));
        press(cx, "tab");
    }
    assert!(content_ringed(cx), "Tab outlines the content");
    press(cx, "end");
    assert_eq!(quad_top(cx, marker), None, "scrolled to the end");
    press(cx, "home");

    // Content that fits is no tab stop.
    height.set(100.0);
    cx.update(|window, _| window.refresh());
    click(cx, 20.0, 590.0);
    for _ in 0..2 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
    for _ in 0..5 {
        press(cx, "tab");
        assert!(!content_ringed(cx));
    }
}

#[gpui::test]
fn top_nav_menus_fold_in_a_narrow_shells_drawer(cx: &mut TestAppContext) {
    let presses = Rc::new(Cell::new(0));
    let changes = Rc::new(RefCell::new(Vec::new()));
    let nav = nav_menus(&presses, &changes);
    let cx = mount_in_root(cx, move || {
        let nav = nav.clone();
        AppShell::new("shell")
            .top_nav(move |_, _| nav())
            .into_any_element()
    });
    cx.simulate_resize(gpui_asterism::size(px(500.0), px(600.0)));
    activate(cx);
    assert!(!is_shown(cx, "Products"), "the bar has no menus");
    for (menu, item, count) in [("Products", "Messaging", 1), ("Services", "Pilotage", 101)] {
        click_label(cx, "Open navigation");
        wait(cx, 1000);
        assert!(is_shown(cx, menu) && !is_shown(cx, item));
        let (x, y) = center_of(cx, menu);
        hover(cx, x, y);
        wait(cx, 1000);
        assert!(!is_shown(cx, item), "hovering {menu} unfolds nothing");
        click_label(cx, menu);
        wait(cx, 1000);
        assert!(is_shown(cx, item), "{menu} unfolds");
        let expanded = cx.update(|window, _| window.find_by_label(menu).expanded());
        assert_eq!(expanded, Some(true));
        click_label(cx, item);
        assert_eq!(presses.get(), count);
        wait(cx, 1000);
        assert!(!is_shown(cx, menu), "a pick closes the drawer");
    }
    assert!(changes.borrow().is_empty(), "folding is no opening");
}

#[gpui::test]
fn a_breadcrumb_in_a_shells_drawer_closes_it(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        AppShell::new("shell")
            .side_nav(|_, _| {
                SideNav::new("nav").child(
                    Breadcrumbs::new("trail")
                        .child(BreadcrumbItem::new("fleet", "Fleet").href("https://example.com"))
                        .child(BreadcrumbItem::new("tugs", "Tugs").current(true)),
                )
            })
            .into_any_element()
    });
    cx.simulate_resize(gpui_asterism::size(px(500.0), px(600.0)));
    activate(cx);
    click_label(cx, "Open navigation");
    wait(cx, 1000);
    assert!(is_shown(cx, "Fleet"));
    let (x, y) = center_of(cx, "Fleet");
    cx.simulate_click(point(px(x), px(y)), Modifiers::shift());
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com"));
    wait(cx, 1000);
    assert!(
        is_shown(cx, "Fleet"),
        "a modifier keeps it for the next one"
    );
    click_label(cx, "Fleet");
    wait(cx, 1000);
    assert!(!is_shown(cx, "Fleet"));
}

#[gpui::test]
fn a_narrow_shell_puts_both_navigations_in_one_drawer(cx: &mut TestAppContext) {
    let changes = Rc::new(RefCell::new(Vec::new()));
    let presses = Rc::new(Cell::new(0));
    let with_items = Rc::new(Cell::new(true));
    let cx = mount_in_root(cx, {
        let (top, with_items) = (presses.clone(), with_items.clone());
        shell(&changes, &presses, move |shell| {
            let (top, with_items) = (top.clone(), with_items.get());
            shell
                .top_nav(move |_, _| {
                    let top = top.clone();
                    TopNav::new("top")
                        .title("Harbor")
                        .when(with_items, |nav| {
                            nav.child(
                                TopNavItem::new("ships", "Ships")
                                    .on_click(move |_, _, _| top.set(top.get() + 10)),
                            )
                        })
                        .end_content(Button::new("account", "Account"))
                })
                .has_mobile_nav(true)
        })
    });
    cx.simulate_resize(gpui_asterism::size(px(1000.0), px(600.0)));
    activate(cx);
    assert!(is_shown(cx, "Ships") && is_shown(cx, "Home"));
    assert!(!is_shown(cx, "Open navigation"));

    cx.simulate_resize(gpui_asterism::size(px(500.0), px(600.0)));
    assert!(is_shown(cx, "Account"), "the bar keeps its end content");
    assert!(!is_shown(cx, "Ships") && !is_shown(cx, "Home"));
    for (item, count) in [("Ships", 10), ("Home", 11)] {
        click_label(cx, "Open navigation");
        wait(cx, 1000);
        assert!(is_shown(cx, "Ships") && is_shown(cx, "Home"), "{item}");
        click_label(cx, item);
        assert_eq!(presses.get(), count);
        wait(cx, 1000);
        assert!(!is_shown(cx, item), "{item} closes the drawer");
    }
    assert_eq!(*changes.borrow(), [true, false, true, false]);

    // Without items of its own, the bar still opens the side navigation's.
    with_items.set(false);
    cx.update(|window, _| window.refresh());
    settle(cx);
    click_label(cx, "Open navigation");
    wait(cx, 1000);
    assert!(is_shown(cx, "Home"));
}
