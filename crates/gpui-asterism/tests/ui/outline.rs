//! `Outline`.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui_asterism::{
    InteractiveElement as _, IntoElement, Markdown, Outline, OutlineItem, ParentElement as _,
    ScrollDelta, ScrollEvent, ScrollHandle, ScrollableArea, StatefulInteractiveElement as _,
    Styled as _, TestAppContext, VisualTestContext, div, point, px,
};

use crate::common::*;

#[gpui::test]
fn an_outline_follows_the_scroll_and_scrolls_to_a_clicked_heading(cx: &mut TestAppContext) {
    let page = gpui::ScrollHandle::new();
    let log = Rc::new(RefCell::new(Vec::<String>::new()));
    let cx = mount(cx, {
        let (page, log) = (page.clone(), log.clone());
        move || {
            let sections = [
                ("a", "Alpha"),
                ("b", "Beta"),
                ("c", "Gamma"),
                ("d", "Delta"),
            ];
            let (change, start, end) = (log.clone(), log.clone(), log.clone());
            let mut items = sections
                .iter()
                .enumerate()
                .map(|(ix, &(id, label))| OutlineItem::new(id, label, 2).target(ix))
                .collect::<Vec<_>>();
            items.insert(1, OutlineItem::new("e", "Missing", 2));
            div()
                .flex()
                .child(
                    div()
                        .id("article")
                        .w(px(150.0))
                        .h(px(120.0))
                        .overflow_y_scroll()
                        .track_scroll(&page)
                        .children(sections.map(|_| div().h(px(60.0)))),
                )
                .child(
                    div().w(px(150.0)).child(
                        Outline::new("toc", items)
                            .scroll_handle(&page)
                            .on_active_id_change(move |id, _, _| {
                                change.borrow_mut().push(format!("active {id}"));
                            })
                            .on_navigate_start(move |id, _, _| {
                                start.borrow_mut().push(format!("start {id}"));
                            })
                            .on_navigate_end(move |id, _, _| {
                                end.borrow_mut().push(format!("end {id}"));
                            }),
                    ),
                )
                .into_any_element()
        }
    });
    let wheel = |cx: &mut VisualTestContext, dy: f32| {
        cx.simulate_event(ScrollEvent {
            position: point(px(50.0), px(50.0)),
            delta: ScrollDelta::Pixels(point(px(0.0), px(dy))),
            ..Default::default()
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.run_until_parked();
    };
    let take = |log: &Rc<RefCell<Vec<String>>>| log.borrow_mut().drain(..).collect::<Vec<_>>();
    cx.run_until_parked();
    assert!(take(&log).is_empty(), "the first heading starts active");

    wheel(cx, -60.0);
    assert_eq!(
        take(&log),
        ["active b"],
        "the second heading reached the top"
    );
    wheel(cx, -30.0);
    assert!(take(&log).is_empty(), "the third has not");
    wheel(cx, -30.0);
    assert_eq!(
        take(&log),
        ["active d"],
        "at the end of the scroll the last heading is active"
    );

    let (x, y) = center_of_label(cx, "Beta");
    click(cx, x, y);
    settle(cx);
    wait(cx, 60);
    settle(cx);
    let midway = f32::from(page.offset().y);
    assert!((-119.0..-61.0).contains(&midway), "on its way: {midway}");
    assert_eq!(take(&log), ["start b"], "nothing is marked on the way");
    wait(cx, 500);
    settle(cx);
    assert_eq!(
        f32::from(page.offset().y),
        -60.0,
        "Beta's heading lands at the top"
    );
    assert_eq!(take(&log), ["active b", "end b"]);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
    assert!(
        take(&log).is_empty(),
        "the landed scroll keeps the clicked heading active"
    );

    let (x, y) = center_of_label(cx, "Delta");
    click(cx, x, y);
    settle(cx);
    wait(cx, 60);
    settle(cx);
    wheel(cx, 200.0);
    settle(cx);
    assert_eq!(page.offset().y, px(0.0), "the wheel takes over");
    assert_eq!(take(&log), ["start d", "end d", "active a"]);

    let (x, y) = center_of_label(cx, "Missing");
    click(cx, x, y);
    settle(cx);
    assert!(take(&log).is_empty(), "no heading, nowhere to go");

    let (x, y) = center_of_label(cx, "Alpha");
    let (delta_x, delta_y) = center_of_label(cx, "Delta");
    page.set_offset(point(px(0.0), px(-60.0)));
    settle(cx);
    take(&log);
    click(cx, x, y);
    settle(cx);
    click(cx, delta_x, delta_y);
    settle(cx);
    assert_eq!(take(&log), ["start a", "end a", "start d"]);
    wait(cx, 500);
    settle(cx);
    assert_eq!(
        f32::from(page.offset().y),
        -120.0,
        "a heading near the end scrolls as far as the scroll goes"
    );
    assert_eq!(take(&log), ["active d", "end d"]);

    cx.update(|_, cx| cx.set_reduce_motion(true));
    click(cx, x, y);
    assert_eq!(page.offset().y, px(0.0), "at once with reduced motion");
    assert_eq!(take(&log), ["start a", "active a", "end a"]);
}

/// An outline read from a Markdown source follows the document's headings,
/// as they come, and links in the text scroll to them.
#[gpui::test]
fn an_outline_follows_the_headings_of_a_markdown(cx: &mut TestAppContext) {
    const START: &str = "# Alpha\n\nTo [Gamma](#gamma) or [nowhere](#delta).";
    const WHOLE: &str = "# Alpha\n\nTo [Gamma](#gamma) or [nowhere](#delta).\n\n\
                         one\n\ntwo\n\nthree\n\n# Beta\n\none\n\ntwo\n\nthree\n\n> # Quoted\n\n\
                         # Gamma\n\none\n\ntwo\n\nthree\n\nfour\n\nfive\n\nsix\n\nseven";
    let headings = gpui_asterism::MarkdownHeadings::new(&ScrollHandle::new());
    let scroll = headings.scroll_handle().clone();
    let source = Rc::new(Cell::new(START));
    let active = Rc::new(RefCell::new(String::new()));
    let cx = mount_in_root(cx, {
        let (source, active) = (source.clone(), active.clone());
        move || {
            let active = active.clone();
            div()
                .flex()
                .child(
                    ScrollableArea::new("article", "Article")
                        .scroll_handle(headings.scroll_handle())
                        .width(px(150.0))
                        .height(px(120.0))
                        .child(Markdown::new("doc", source.get()).headings(&headings)),
                )
                .child(
                    div().w(px(140.0)).child(
                        Outline::new("toc", OutlineItem::from_markdown(source.get()))
                            .headings(&headings)
                            .on_active_id_change(move |id, _, _| {
                                *active.borrow_mut() = id.to_string();
                            }),
                    ),
                )
                .into_any_element()
        }
    });
    settle(cx);
    source.set(WHOLE);
    cx.update(|window, _| window.refresh());
    settle(cx);
    settle(cx);
    assert_eq!(*active.borrow(), "", "the first is still active");

    let (x, y) = center_of_label(cx, "Beta");
    click(cx, x, y);
    settle(cx);
    wait(cx, 1000);
    settle(cx);
    assert_eq!(*active.borrow(), "beta");
    let beta = f32::from(scroll.offset().y);
    assert!(beta < -50.0, "it scrolled there: {beta}");

    scroll.set_offset(point(px(0.0), px(beta + 5.0)));
    cx.update(|window, _| window.refresh());
    settle(cx);
    assert_eq!(*active.borrow(), "alpha", "not quite at its heading");

    scroll.set_offset(point(px(0.0), px(0.0)));
    cx.update(|window, _| window.refresh());
    settle(cx);
    activate(cx);
    // The outline's last item, the article, then the links of its text.
    for _ in 0..4 {
        press(cx, "tab");
    }
    press(cx, "enter");
    settle(cx);
    assert_eq!(scroll.offset().y, px(0.0), "no heading has this id");
    press(cx, "shift-tab");
    press(cx, "enter");
    settle(cx);
    assert_eq!(*active.borrow(), "gamma");
    assert!(f32::from(scroll.offset().y) < beta);
    assert_eq!(cx.opened_url(), None);
}
