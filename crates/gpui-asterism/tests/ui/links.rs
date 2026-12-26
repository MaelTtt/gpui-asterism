//! `Link` and `Citation`.

use std::{cell::Cell, rc::Rc};

use gpui_asterism::{
    AnyElement, Avatar, BreadcrumbItem, Breadcrumbs, Button, Citation, CitationVariant,
    DropdownMenu, DropdownMenuItem, IntoElement, Link, List, ListItem, Markdown, Modifiers,
    MouseButton, NavHeadingMenu, NavHeadingMenuItem, ParentElement as _, SideNav, SideNavHeading,
    SideNavItem, Styled as _, TestAppContext, Text, Token, TopNav, TopNavItem, TopNavMegaMenuItem,
    VisualTestContext, div, point, px,
};

use crate::common::*;

#[gpui::test]
fn a_text_wraps_around_its_links(cx: &mut TestAppContext) {
    let width = Rc::new(Cell::new(290.0));
    let cx = mount(cx, {
        let width = width.clone();
        move || {
            div()
                .w(px(width.get()))
                .child(
                    Text::new("See ")
                        .link(Link::new("terms", "Terms").href("https://example.com/terms"))
                        .text(" and ")
                        .link(Link::new("privacy", "Privacy").href("https://example.com/privacy"))
                        .text("."),
                )
                // Two such texts do not get in each other's way.
                .child(Text::new("Or ").link(Link::new("help", "Help")))
                .into_any_element()
        }
    });
    let (terms, privacy) = (center_of(cx, "Terms"), center_of(cx, "Privacy"));
    assert_eq!(terms.1, privacy.1, "on one line where there is room");
    click(cx, terms.0, terms.1);
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://example.com/terms")
    );
    let labels = nodes_with_role(cx, "Label");
    assert!(
        labels
            .iter()
            .any(|node| node["value"] == "See Terms and Privacy."),
        "read as one sentence: {labels:?}"
    );

    width.set(100.0);
    settle(cx);
    let (terms, privacy) = (center_of(cx, "Terms"), center_of(cx, "Privacy"));
    assert!(privacy.1 > terms.1, "the second link wraps");
    click(cx, privacy.0, privacy.1);
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://example.com/privacy")
    );
}

fn middle_click_label(cx: &mut VisualTestContext, label: &str) {
    let (x, y) = center_of(cx, label);
    let position = point(px(x), px(y));
    cx.simulate_mouse_down(position, MouseButton::Middle, Modifiers::default());
    cx.simulate_mouse_up(position, MouseButton::Middle, Modifiers::default());
    settle(cx);
}

/// As in a browser: the link opens, and the click handler hears nothing.
#[gpui::test]
fn a_middle_click_opens_every_kind_of_link(cx: &mut TestAppContext) {
    type Draw = fn(&'static str) -> AnyElement;
    let links: [(&str, Draw); 13] = [
        ("link", |href| {
            Link::new("it", "It")
                .href(href)
                .on_click(|_, _, _| panic!("clicked"))
                .into_any_element()
        }),
        ("citation", |href| {
            Citation::new("it", 1)
                .title("It")
                .url(href)
                .into_any_element()
        }),
        ("button", |href| {
            Button::new("it", "It")
                .href(href)
                .on_click(|_, _, _| panic!("clicked"))
                .into_any_element()
        }),
        ("avatar", |href| {
            Avatar::new("it").name("It").href(href).into_any_element()
        }),
        ("token", |href| {
            Token::new("it", "It").href(href).into_any_element()
        }),
        ("list-row", |href| {
            List::new("list")
                .item(
                    ListItem::new("it", "It")
                        .href(href)
                        .on_click(|_, _, _| panic!("clicked")),
                )
                .into_any_element()
        }),
        ("breadcrumb", |href| {
            Breadcrumbs::new("crumbs")
                .child(BreadcrumbItem::new("it", "It").href(href))
                .child(BreadcrumbItem::new("here", "Here"))
                .into_any_element()
        }),
        ("side-nav-row", |href| {
            SideNav::new("nav")
                .child(SideNavItem::new("it", "It").href(href))
                .into_any_element()
        }),
        ("side-nav-rail", |href| {
            SideNav::new("nav")
                .collapsed(true)
                .child(SideNavItem::new("it", "It").icon_named("search").href(href))
                .into_any_element()
        }),
        ("side-nav-heading", |href| {
            SideNav::new("nav")
                .header(SideNavHeading::new("it", "It").heading_href(href))
                .into_any_element()
        }),
        ("top-nav-item", |href| {
            TopNav::new("nav")
                .child(TopNavItem::new("it", "It").href(href))
                .into_any_element()
        }),
        ("mega-menu-item", |href| {
            TopNavMegaMenuItem::new("it", "It")
                .href(href)
                .into_any_element()
        }),
        ("heading-menu-item", |href| {
            NavHeadingMenu::new("menu")
                .item(NavHeadingMenuItem::new("It").href(href))
                .into_any_element()
        }),
    ];
    for (kind, draw) in links {
        let href: &'static str = format!("https://example.com/{kind}").leak();
        let cx = mount_in_root(cx, move || {
            div()
                .w(px(500.0))
                .h(px(300.0))
                .flex()
                .flex_col()
                .child(draw(href))
                .into_any_element()
        });
        settle(cx);
        let name = match kind {
            "citation" => "Citation 1: It",
            _ => "It",
        };
        middle_click_label(cx, name);
        assert_eq!(cx.opened_url().as_deref(), Some(href), "{kind}");
    }
}

#[gpui::test]
fn a_middle_click_leaves_a_disabled_or_unsafe_link_alone(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        div()
            .flex()
            .flex_col()
            .child(Link::new("a", "Unsafe").href("javascript:alert(1)"))
            .child(
                Link::new("b", "Off link")
                    .href("https://example.com")
                    .disabled(true),
            )
            .child(
                Button::new("c", "Off button")
                    .href("https://example.com")
                    .disabled(true),
            )
            .child(
                List::new("list").item(
                    ListItem::new("d", "Off row")
                        .href("https://example.com")
                        .disabled(true),
                ),
            )
            .into_any_element()
    });
    for label in ["Unsafe", "Off link", "Off button", "Off row"] {
        middle_click_label(cx, label);
        assert_eq!(cx.opened_url(), None, "{label}");
    }
}

#[gpui::test]
fn a_middle_click_on_a_menus_link_opens_it_and_closes_the_menu(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        DropdownMenu::new("menu")
            .button(Button::new("open", "Open"))
            .child(
                DropdownMenuItem::new("Docs")
                    .href("https://example.com/docs")
                    .on_click(|_, _, _| panic!("clicked")),
            )
            .child(DropdownMenuItem::new("Rename").on_click(|_, _, _| panic!("clicked")))
            .into_any_element()
    });
    click_label(cx, "Open");
    middle_click_label(cx, "Rename");
    assert!(is_shown(cx, "Docs"), "no link, so nothing happens");
    middle_click_label(cx, "Docs");
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com/docs"));
    settle_layers(cx);
    assert!(!is_shown(cx, "Docs"));

    click_label(cx, "Open");
    let (x, y) = center_of(cx, "Docs");
    cx.simulate_click(point(px(x), px(y)), Modifiers::shift());
    settle_layers(cx);
    assert!(!is_shown(cx, "Docs"), "nor does a click with a modifier");
}

#[gpui::test]
fn a_middle_click_opens_a_loading_buttons_link(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        Button::new("docs", "Docs")
            .href("https://example.com/docs")
            .loading(true)
            .into_any_element()
    });
    click_label(cx, "Docs");
    assert_eq!(cx.opened_url(), None);
    middle_click_label(cx, "Docs");
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com/docs"));
}

/// The app's handler still decides, and a heading's link has nothing to open.
#[gpui::test]
fn a_middle_click_opens_a_markdown_link(cx: &mut TestAppContext) {
    let kept = Rc::new(Cell::new(true));
    let cx = mount_in_root(cx, {
        let kept = kept.clone();
        move || {
            let kept = kept.clone();
            Markdown::new("doc", "[Out](https://example.com/out)\n\n[In](#in)")
                .on_link_click(move |url, _, _| {
                    assert_ne!(url, "#in");
                    !kept.get()
                })
                .into_any_element()
        }
    });
    middle_click_label(cx, "In");
    middle_click_label(cx, "Out");
    assert_eq!(cx.opened_url(), None, "the handler kept it");
    kept.set(false);
    middle_click_label(cx, "Out");
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com/out"));
}

#[gpui::test]
fn a_citation_opens_a_safe_url_and_ignores_a_blocked_one(cx: &mut TestAppContext) {
    // Each chip is 20px tall: the blocked one on top, the safe one under it.
    let cx = mount(cx, || {
        div()
            .flex()
            .flex_col()
            .items_start()
            .child(
                Citation::new("blocked", 1)
                    .title("Blocked")
                    .url("javascript:alert(1)"),
            )
            .child(
                Citation::new("report", 2)
                    .title("Annual report")
                    .url("https://example.com/report"),
            )
            .into_any_element()
    });

    click(cx, 10.0, 10.0);
    assert_eq!(cx.opened_url(), None, "a blocked scheme leaves it inert");

    click(cx, 10.0, 30.0);
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://example.com/report")
    );
}

#[gpui::test]
fn a_number_citation_opens_its_url_from_the_keyboard(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        Citation::new("report", 2)
            .title("Annual report")
            .url("https://example.com/report")
            .variant(CitationVariant::Number)
            .into_any_element()
    });
    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://example.com/report")
    );
}

#[gpui::test]
fn link_opens_its_url_runs_its_action_and_underlines_on_hover(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    let disabled = Rc::new(Cell::new(false));
    let cx = mount(cx, {
        let (clicks, disabled) = (clicks.clone(), disabled.clone());
        move || {
            let clicks = clicks.clone();
            Link::new("docs", "Documentation")
                .href("https://example.com/docs")
                .disabled(disabled.get())
                .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                .into_any_element()
        }
    });
    let underlines = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            window.rendered_scene().underlines.len()
        })
    };
    hover(cx, 290.0, 290.0);
    assert_eq!(underlines(cx), 0, "no underline at rest");
    hover(cx, 10.0, 10.0);
    assert_eq!(underlines(cx), 1, "one underline on hover");

    click(cx, 10.0, 10.0);
    assert_eq!(clicks.get(), 1);
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com/docs"));

    disabled.set(true);
    hover(cx, 12.0, 10.0);
    assert_eq!(underlines(cx), 0, "a disabled link does not underline");
    click(cx, 10.0, 10.0);
    assert_eq!(clicks.get(), 1, "nor run its action");
}
