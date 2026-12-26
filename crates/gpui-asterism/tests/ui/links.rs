//! `Link` and `Citation`.

use std::{cell::Cell, rc::Rc};

use gpui_asterism::{
    Citation, CitationVariant, IntoElement, Link, ParentElement as _, Styled as _, TestAppContext,
    Text, VisualTestContext, div, px,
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
