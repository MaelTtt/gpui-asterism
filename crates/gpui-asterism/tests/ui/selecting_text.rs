//! Selecting and copying text.

use std::{cell::Cell, rc::Rc};

use gpui_asterism::{
    AnyElement, ClickableCard, ClipboardItem, CodeBlock, Heading, IntoElement, Layout,
    LayoutContent, LayoutPanel, Markdown, ParentElement as _, SpacingStep, Styled as _,
    TestAppContext, Text, VisualTestContext, div, point, px,
};

use crate::common::*;

/// A selectable heading and paragraph, 40px tall each, around a paragraph
/// that is not selectable.
fn selectable_texts() -> AnyElement {
    let row = || div().h(px(40.0));
    div()
        .child(row().child(Heading::new(3, "Release notes").selectable("title")))
        .child(row().child(Text::new("Not this one")))
        .child(row().child(Text::new("Faster lists").selectable("body")))
        .into_any_element()
}

#[gpui::test]
fn selectable_text_is_dragged_over_and_copied(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, selectable_texts);
    drag(cx, (1.0, 10.0), (290.0, 10.0));
    assert_eq!(selected(cx), "Release notes");
    press(cx, "secondary-c");
    let copied = cx.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(copied.as_deref(), Some("Release notes"));

    click(cx, 290.0, 200.0);
    assert_eq!(selected(cx), "", "a press elsewhere lets go");

    drag(cx, (1.0, 50.0), (290.0, 50.0));
    assert_eq!(selected(cx), "", "text is not selectable unless asked");
}

#[gpui::test]
fn a_selection_runs_across_selectable_texts(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, selectable_texts);
    drag(cx, (1.0, 10.0), (290.0, 90.0));
    assert_eq!(selected(cx), "Release notes\nFaster lists");
}

#[gpui::test]
fn a_selection_stays_in_the_region_it_starts_in(cx: &mut TestAppContext) {
    fn rows(names: [&'static str; 2]) -> impl Iterator<Item = gpui::Div> {
        names
            .into_iter()
            .map(|name| div().h(px(40.0)).child(Text::new(name).selectable(name)))
    }
    let cx = mount_in_root(cx, || {
        div()
            .flex()
            .size_full()
            .child(div().w(px(90.0)).h_full().child(
                gpui_asterism::ChatLayout::new("chat", div()).children(rows(["Hello", "Bye"])),
            ))
            .child(
                div().w(px(180.0)).h_full().child(
                    Layout::new()
                        .start(
                            LayoutPanel::new()
                                .width(px(90.0))
                                .padding(SpacingStep::S0)
                                .children(rows(["Files", "Trash"])),
                        )
                        .content(
                            LayoutContent::new()
                                .padding(SpacingStep::S0)
                                .children(rows(["Title", "Body"])),
                        ),
                ),
            )
            .into_any_element()
    });
    for (left, text) in [
        (0.0, "Hello\nBye"),
        (90.0, "Files\nTrash"),
        (180.0, "Title\nBody"),
    ] {
        drag(cx, (left + 1.0, 10.0), (left + 85.0, 50.0));
        assert_eq!(selected(cx), text);
    }
}

#[gpui::test]
fn a_double_click_selects_a_word(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, selectable_texts);
    let at = point(px(8.0), px(90.0));
    for click_count in 1..=2 {
        cx.simulate_event(gpui::MouseDownEvent {
            position: at,
            click_count,
            ..Default::default()
        });
        cx.simulate_event(gpui::MouseUpEvent {
            position: at,
            click_count,
            ..Default::default()
        });
    }
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(selected(cx), "Faster");
}

#[gpui::test]
fn selecting_text_in_a_card_does_not_click_it(cx: &mut TestAppContext) {
    let clicks = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, {
        let clicks = clicks.clone();
        move || {
            let clicks = clicks.clone();
            ClickableCard::new("team", "Team")
                .w(px(240.0))
                .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
                .child(Text::new("Design systems").selectable("name"))
                .into_any_element()
        }
    });
    let text = (18.0, 26.0);
    drag(cx, text, (200.0, 26.0));
    assert_eq!(selected(cx), "Design systems");
    assert_eq!(clicks.get(), 0);

    click(cx, text.0, text.1);
    assert_eq!(clicks.get(), 1, "a plain click still opens the card");
}

/// Right-clicks at `at`, chooses Copy if a menu shows it, and says what the
/// clipboard has.
fn copied_from_menu(cx: &mut VisualTestContext, at: (f32, f32)) -> Option<String> {
    cx.update(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string("before".into())));
    right_click(cx, at.0, at.1);
    let rows = nodes_with_role(cx, "MenuItem");
    if rows.is_empty() {
        return None;
    }
    assert_eq!(rows.len(), 1, "{rows:?}");
    let (x, y) = center_of_label(cx, "Copy");
    hover(cx, x, y);
    click(cx, x, y);
    settle(cx);
    assert!(nodes_with_role(cx, "MenuItem").is_empty());
    clipboard(cx)
}

#[gpui::test]
fn a_right_click_on_selected_text_copies_it(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        let row = || div().h(px(40.0));
        div()
            .child(row().child(Heading::new(3, "Release notes").selectable("title")))
            .child(row().child(Text::new("Faster lists").selectable("body")))
            .child(row().child(Markdown::new("reply", "Some **bold** words")))
            .child(
                CodeBlock::new("code", "let a = 1;")
                    .copy_button(false)
                    .width(px(280.0)),
            )
            .into_any_element()
    });
    activate(cx);
    assert_eq!(copied_from_menu(cx, (20.0, 10.0)), None, "nothing selected");
    for (y, text) in [
        (10.0, "Release notes"),
        (50.0, "Faster lists"),
        (90.0, "Some bold words"),
        (140.0, "let a = 1;"),
    ] {
        drag(cx, (1.0, y), (270.0, y));
        assert_eq!(selected(cx).trim(), text);
        assert_eq!(copied_from_menu(cx, (30.0, y)).as_deref(), Some(text));
    }
}

/// The menu's row is drawn the same whatever the style of the text it copies.
#[gpui::test]
fn the_menu_to_copy_takes_no_style_from_its_text(cx: &mut TestAppContext) {
    let styled = Rc::new(Cell::new(false));
    let cx = mount_in_root(cx, {
        let styled = styled.clone();
        move || {
            let text = Text::new("Faster lists").selectable("body");
            let text = if styled.get() {
                text.role(gpui_asterism::TextRole::Code)
                    .weight(gpui_asterism::TextWeight::Bold)
                    .size(gpui_asterism::TextSize::Xl)
                    .justify(gpui_asterism::TextJustify::Center)
                    .strikethrough(true)
                    .italic()
            } else {
                text
            };
            div()
                .child(div().h(px(60.0)).w(px(280.0)).child(text))
                .into_any_element()
        }
    });
    activate(cx);
    let row = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        drag(cx, (1.0, 10.0), (279.0, 10.0));
        right_click(cx, 30.0, 10.0);
        let menu = menu_surface(cx).expect("the menu is open");
        let glyphs = cx.update(|window, _| {
            let scale = window.scale_factor();
            let mut glyphs: Vec<_> = window
                .rendered_scene()
                .monochrome_sprites
                .iter()
                .map(|sprite| sprite.bounds.map(|v| v.0 / scale))
                .filter(|glyph| glyph.origin.y >= menu.origin.y)
                .map(|glyph| (glyph.origin.x.to_bits(), glyph.size.width.to_bits()))
                .collect();
            glyphs.sort_unstable();
            glyphs
        });
        press_settled(cx, "escape");
        wait(cx, 500);
        settle(cx);
        (menu, glyphs)
    };
    let plain = row(cx);
    styled.set(true);
    cx.update(|window, _| window.refresh());
    settle(cx);
    assert_eq!(row(cx), plain);
}

/// Around text of its own menu an app's `ContextMenu` opens, not Copy.
#[gpui::test]
fn an_apps_context_menu_is_ahead_of_the_one_to_copy(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        gpui_asterism::ContextMenu::new("message")
            .item(gpui_asterism::ContextMenuItem::new("Reply"))
            .w(px(280.0))
            .child(Text::new("Faster lists").selectable("body"))
            .into_any_element()
    });
    activate(cx);
    cx.run_until_parked();
    drag(cx, (1.0, 10.0), (200.0, 10.0));
    assert_eq!(selected(cx), "Faster lists");
    right_click(cx, 30.0, 10.0);
    let rows = nodes_with_role(cx, "MenuItem");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["label"], "Reply");
}
