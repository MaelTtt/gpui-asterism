//! `Stack`, `Grid`, `Layout` and `OverflowList`.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui_asterism::{
    ActiveTheme as _, AnyElement, Button, Card, DropdownMenu, DropdownMenuItem, FormLayout,
    FormLayoutDirection, Grid, GridColumns, IntoElement, Layout, LayoutContent, LayoutHeader,
    LayoutPanel, OverflowList, ParentElement as _, Role, ScrollDelta, ScrollEvent, SpacingStep,
    StackItem, Styled as _, TestAppContext, TextInput, VStack, VisualTestContext, div, point, px,
    test::TestQueryExt as _,
};

use crate::common::*;

/// The left edges of the quads painted in `color`, in window pixels.
fn columns_of(cx: &mut VisualTestContext, color: gpui_asterism::Hsla) -> Vec<f32> {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        let mut xs: Vec<f32> = window
            .rendered_scene()
            .quads
            .iter()
            .filter(|q| q.background == gpui::Background::from(color))
            .map(|q| (q.bounds.origin.x.0 / scale).round())
            .collect();
        xs.sort_by(f32::total_cmp);
        xs.dedup();
        xs
    })
}

#[gpui::test]
fn a_responsive_grid_reflows_with_its_width(cx: &mut TestAppContext) {
    let width = Rc::new(Cell::new(300.0f32));
    let tile: gpui_asterism::Hsla = gpui_asterism::rgb(0x00ff_0000).into();
    let cx = mount(cx, {
        let width = width.clone();
        move || {
            div()
                .w(px(width.get()))
                .child(
                    Grid::new("tiles")
                        .columns(GridColumns::min_width(100.0))
                        .children((0..4).map(|_| div().h(px(20.0)).bg(tile))),
                )
                .into_any_element()
        }
    });
    // The first frame measures the grid; the next counts its columns.
    assert_eq!(columns_of(cx, tile), [0.0, 100.0, 200.0]);

    width.set(250.0);
    columns_of(cx, tile);
    assert_eq!(columns_of(cx, tile), [0.0, 125.0], "two 100px tracks fit");

    width.set(80.0);
    columns_of(cx, tile);
    assert_eq!(
        columns_of(cx, tile),
        [0.0],
        "one track shrinks to a grid narrower than it"
    );
}

/// Shows `build`'s element in a window that already drew without it, as
/// opening a page does, then runs only the frames components ask for.
fn reveal(
    cx: &mut TestAppContext,
    build: impl Fn() -> AnyElement + 'static,
) -> &mut VisualTestContext {
    let shown = Rc::new(Cell::new(false));
    let cx = mount(cx, {
        let shown = shown.clone();
        move || {
            if shown.get() {
                build()
            } else {
                div().into_any_element()
            }
        }
    });
    shown.set(true);
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        for _ in 0..4 {
            if window.simulate_next_frame(cx) == 0 {
                break;
            }
            window.draw(cx).clear(cx);
        }
    });
    cx
}

#[gpui::test]
fn measured_layouts_correct_their_first_frame_without_another_event(cx: &mut TestAppContext) {
    let tile: gpui_asterism::Hsla = gpui_asterism::rgb(0x00ff_0000).into();
    let grid = reveal(cx, move || {
        div()
            .w(px(300.0))
            .child(
                Grid::new("tiles")
                    .columns(GridColumns::min_width(100.0))
                    .children((0..4).map(|_| div().h(px(20.0)).bg(tile))),
            )
            .into_any_element()
    });
    let columns = grid.update(|window, _| {
        let scale = window.scale_factor();
        let mut xs: Vec<f32> = window
            .rendered_scene()
            .quads
            .iter()
            .filter(|q| q.background == gpui::Background::from(tile))
            .map(|q| (q.bounds.origin.x.0 / scale).round())
            .collect();
        xs.sort_by(f32::total_cmp);
        xs.dedup();
        xs
    });
    assert_eq!(columns, [0.0, 100.0, 200.0]);

    let form = reveal(cx, || {
        FormLayout::new("form")
            .direction(FormLayoutDirection::HorizontalLabels)
            .child(TextInput::new("name", "Name"))
            .child(TextInput::new("address", "Mailing address"))
            .into_any_element()
    });
    let controls: Vec<f32> = form.update(|window, _| {
        let scale = window.scale_factor();
        window
            .rendered_scene()
            .quads
            .iter()
            .filter(|q| q.border_widths.left.0 > 0.0)
            .map(|q| q.bounds.origin.x.0 / scale)
            .collect()
    });
    assert!(
        !controls.is_empty() && controls.iter().all(|&x| x > 100.0),
        "controls past the longer label: {controls:?}"
    );
}

#[gpui::test]
fn stack_spaces_its_children_and_scrolls_what_overflows(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        let block = |width: f32| {
            StackItem::new().child(div().w(px(width)).h(px(30.0)).bg(gpui_asterism::red()))
        };
        VStack::new()
            .gap(SpacingStep::S2)
            .padding(SpacingStep::S1)
            .h(px(90.0))
            .scrollable("blocks")
            .children([51.0, 52.0, 53.0].map(block))
            .into_any_element()
    });
    let tops = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let scale = window.scale_factor();
            [51.0, 52.0, 53.0].map(|width: f32| {
                window
                    .rendered_scene()
                    .quads
                    .iter()
                    .find(|q| (q.bounds.size.width.0 / scale - width).abs() < 0.01)
                    .map(|q| q.bounds.origin.y.0 / scale)
                    .expect("each block paints")
            })
        })
    };
    let (gap, padding) = cx.update(|_, cx| (cx.tokens().space.s2, cx.tokens().space.s1));
    let before = tops(cx);
    assert!(
        (before[1] - before[0] - (30.0 + gap)).abs() < 0.01,
        "a gap apart"
    );
    assert!((before[2] - before[1] - (30.0 + gap)).abs() < 0.01);
    let origin = before[0] - padding;
    cx.simulate_event(ScrollEvent {
        position: point(px(20.0), px(origin + 45.0)),
        delta: ScrollDelta::Pixels(point(px(0.0), px(-20.0))),
        ..Default::default()
    });
    let after = tops(cx);
    for (b, a) in before.iter().zip(after) {
        assert!(
            (b - a - 20.0).abs() < 0.01,
            "the overflow scrolls: {before:?} -> {after:?}"
        );
    }
}

#[gpui::test]
fn layout_content_scrolls_under_a_fixed_header(cx: &mut TestAppContext) {
    let (in_header, in_content) = (gpui_asterism::blue(), gpui_asterism::red());
    let cx = mount(cx, move || {
        Card::new()
            .h(px(160.0))
            .child(
                Layout::new()
                    .header(
                        LayoutHeader::new()
                            .has_divider(true)
                            .child(div().size(px(10.0)).bg(in_header)),
                    )
                    .content(
                        LayoutContent::new().child(
                            div()
                                .h(px(400.0))
                                .child(div().size(px(10.0)).bg(in_content)),
                        ),
                    ),
            )
            .into_any_element()
    });
    let header = quad_top(cx, in_header).expect("header painted");
    let content = quad_top(cx, in_content).expect("content painted");
    assert!(content > header);
    cx.simulate_event(ScrollEvent {
        position: point(px(100.0), px(120.0)),
        delta: ScrollDelta::Pixels(point(px(0.0), px(-10.0))),
        ..Default::default()
    });
    assert_eq!(quad_top(cx, in_header), Some(header), "the header stays");
    assert_eq!(
        quad_top(cx, in_content),
        Some(content - 10.0),
        "the content scrolls"
    );
}

#[gpui::test]
fn an_overflow_list_folds_and_unfolds_with_its_width(cx: &mut TestAppContext) {
    let width = Rc::new(Cell::new(300.0));
    let told = Rc::new(RefCell::new(Vec::new()));
    let (shown, heard) = (width.clone(), told.clone());
    let cx = mount_in_root(cx, move || {
        let heard = heard.clone();
        let list = OverflowList::new("actions")
            .children(["Save", "Share", "Export"].map(|name| Button::new(name, name)))
            .overflow_renderer(|folded, _, _| Button::new("more", format!("{folded:?}")))
            .on_overflow_change(move |folded, _, _| heard.borrow_mut().push(folded.to_vec()));
        div()
            .w(px(shown.get()))
            .child(list.into_any_element())
            .into_any_element()
    });
    assert_eq!(shown_buttons(cx), ["Save", "Share", "Export"]);
    settle(cx);
    assert!(told.borrow().is_empty(), "nothing folded yet");

    width.set(200.0);
    assert_eq!(shown_buttons(cx), ["Save", "[1, 2]"]);
    settle(cx);
    assert_eq!(*told.borrow(), [vec![1, 2]]);

    // Tab goes over what is shown only.
    press(cx, "tab");
    assert_eq!(focused_button(cx).as_deref(), Some("Save"));
    press(cx, "tab");
    assert_eq!(focused_button(cx).as_deref(), Some("[1, 2]"));

    width.set(300.0);
    assert_eq!(shown_buttons(cx), ["Save", "Share", "Export"]);
    settle(cx);
    assert_eq!(*told.borrow(), [vec![1, 2], vec![]]);
}

#[gpui::test]
fn an_overflow_list_gives_way_before_its_siblings(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        div()
            .flex()
            .w(px(280.0))
            .child(
                OverflowList::new("actions")
                    .children(["Save", "Share", "Export"].map(|name| Button::new(name, name)))
                    .overflow_renderer(|folded, _, _| {
                        Button::new("more", format!("+{}", folded.len()))
                    }),
            )
            .child(Button::new("last", "Settings"))
            .into_any_element()
    });
    let buttons = shown_buttons(cx);
    assert_eq!(buttons.first().map(String::as_str), Some("Save"));
    assert_eq!(buttons.last().map(String::as_str), Some("Settings"));
    assert!(buttons.iter().any(|name| name.starts_with('+')));
    let right = cx.update(|window, _| {
        let last = window.find_all_by_role(Role::Button);
        let last = last.iter().map(|button| button.bounds().right());
        last.fold(px(0.0), gpui::Pixels::max)
    });
    assert!(right <= px(280.5), "{right:?}");
}

#[gpui::test]
fn folded_items_go_in_a_menu(cx: &mut TestAppContext) {
    let picked = Rc::new(RefCell::new(Vec::new()));
    let log = picked.clone();
    let cx = mount_in_root(cx, move || {
        const NAMES: [&str; 4] = ["Save", "Share", "Export", "Archive"];
        let log = log.clone();
        div()
            .w(px(180.0))
            .child(
                OverflowList::new("actions")
                    .children(NAMES.map(|name| Button::new(name, name)))
                    .overflow_renderer(move |folded, _, _| {
                        let items = folded.iter().map(|&place| {
                            let log = log.clone();
                            DropdownMenuItem::new(NAMES[place])
                                .on_click(move |_, _, _| log.borrow_mut().push(NAMES[place]))
                        });
                        DropdownMenu::new("more")
                            .button(Button::new("more-button", "More"))
                            .children(items)
                    }),
            )
            .into_any_element()
    });
    assert_eq!(shown_buttons(cx), ["Save", "More"]);
    click_label(cx, "More");
    click_label(cx, "Export");
    assert_eq!(*picked.borrow(), ["Export"]);
}

#[gpui::test]
fn an_overflowing_layout_content_settles(cx: &mut TestAppContext) {
    // The content redraws once when it starts to overflow, to name its
    // scroll region, and then stays drawn.
    let renders = Rc::new(Cell::new(0));
    let cx = mount(cx, {
        let renders = renders.clone();
        move || {
            renders.set(renders.get() + 1);
            div()
                .h(px(100.0))
                .child(
                    Layout::new()
                        .content(LayoutContent::new().child(div().h(px(400.0))))
                        .end(LayoutPanel::new().width(px(80.0)).label("Details")),
                )
                .into_any_element()
        }
    });
    wait(cx, 50);
    let settled = renders.get();
    wait(cx, 50);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert!(
        renders.get() <= settled + 1,
        "{} > {settled} + 1",
        renders.get()
    );
}
