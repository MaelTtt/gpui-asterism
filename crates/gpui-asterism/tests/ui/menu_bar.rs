//! `MenuBar`.

use std::{cell::RefCell, rc::Rc};

use gpui_asterism::{
    InteractiveElement as _, IntoElement, Modifiers, MouseButton, ParentElement as _, Role,
    Styled as _, TestAppContext, VisualTestContext, div, point, px, test::TestQueryExt as _,
};

use crate::common::*;

use gpui_asterism::{FocusHandle, KeyBinding, Menu, MenuBar, MenuItem, actions};

actions!(menu_bar_tests, [New, Rename, Missing, Wrap]);

/// An app with a File, an empty, and an Edit menu, whose only field
/// handles `Rename`. Returns the field's focus and what ran.
fn mount_menus(
    cx: &mut TestAppContext,
) -> (
    &mut VisualTestContext,
    FocusHandle,
    Rc<RefCell<Vec<&'static str>>>,
) {
    let ran = Rc::new(RefCell::new(Vec::new()));
    let field = cx.update(|cx| {
        cx.on_action({
            let ran = ran.clone();
            move |_: &New, _| ran.borrow_mut().push("new")
        });
        cx.on_action({
            let ran = ran.clone();
            move |_: &Wrap, _| ran.borrow_mut().push("wrap")
        });
        cx.bind_keys([
            KeyBinding::new("ctrl-n", New, None),
            KeyBinding::new("ctrl-k ctrl-r", Rename, Some("Field")),
        ]);
        cx.set_menus([
            Menu::new("File").items([
                MenuItem::separator(),
                MenuItem::action("New", New),
                MenuItem::action("Missing", Missing),
                MenuItem::submenu(Menu::new("Recent").items([MenuItem::action("Again", New)])),
            ]),
            Menu::new("Empty"),
            Menu::new("Edit").items([
                MenuItem::action("Rename", Rename),
                MenuItem::action("Wrap lines", Wrap).checked(true),
            ]),
        ]);
        cx.focus_handle()
    });
    let cx = mount_in_root(cx, {
        let (field, ran) = (field.clone(), ran.clone());
        move || {
            let ran = ran.clone();
            div()
                .child(MenuBar::new("bar"))
                .child(
                    div()
                        .id("field")
                        .key_context("Field")
                        .track_focus(&field)
                        .on_action(move |_: &Rename, _, _| ran.borrow_mut().push("rename"))
                        .size(px(40.0)),
                )
                .into_any_element()
        }
    });
    activate(cx);
    cx.update(|window, cx| window.focus(&field, cx));
    settle(cx);
    (cx, field, ran)
}

/// The rows of the open menu and whether each is disabled.
fn rows(cx: &mut VisualTestContext) -> Vec<(String, bool)> {
    cx.update(|window, _| {
        [Role::MenuItem, Role::MenuItemCheckBox]
            .into_iter()
            .flat_map(|role| window.find_all_by_role(role))
            .map(|row| {
                (
                    row.label().unwrap().to_string(),
                    row.disabled() == Some(true),
                )
            })
            .filter(|(label, _)| !["File", "Empty", "Edit"].contains(&label.as_str()))
            .collect()
    })
}

fn focused(cx: &mut VisualTestContext, handle: &FocusHandle) -> bool {
    cx.update(|window, _| handle.is_focused(window))
}

#[gpui::test]
fn a_menu_bar_runs_actions_where_focus_was(cx: &mut TestAppContext) {
    let (cx, field, ran) = mount_menus(cx);
    click_label(cx, "Edit");
    assert_eq!(
        rows(cx),
        [
            ("Rename".to_owned(), false),
            ("Wrap lines".to_owned(), false)
        ]
    );
    click_label(cx, "Rename");
    settle(cx);
    assert_eq!(*ran.borrow(), ["rename"]);
    assert!(rows(cx).is_empty(), "choosing closes the menu");
    assert!(focused(cx, &field), "and gives focus back");

    // Without the field, nothing handles `Rename`.
    cx.update(|window, cx| window.blur(cx));
    settle(cx);
    click_label(cx, "Edit");
    assert!(rows(cx)[0].1);
    click_label(cx, "Wrap lines");
    assert_eq!(*ran.borrow(), ["rename", "wrap"]);
}

#[gpui::test]
fn a_menu_bar_moves_between_menus(cx: &mut TestAppContext) {
    let (cx, field, ran) = mount_menus(cx);
    let open = |cx: &mut VisualTestContext| rows(cx).first().map(|(label, _)| label.clone());
    // The keyboard passes over the empty menu, and wraps.
    press_settled(cx, "f10");
    assert_eq!(open(cx).as_deref(), Some("New"));
    assert!(rows(cx)[1].1, "nothing handles Missing");
    press_settled(cx, "right");
    settle(cx);
    assert_eq!(open(cx).as_deref(), Some("Rename"));
    press_settled(cx, "right");
    settle(cx);
    assert_eq!(open(cx).as_deref(), Some("New"));
    press_settled(cx, "left");
    settle(cx);
    assert_eq!(open(cx).as_deref(), Some("Rename"));
    press_settled(cx, "enter");
    settle(cx);
    assert_eq!(*ran.borrow(), ["rename"], "the first row had focus");
    assert!(focused(cx, &field));

    press_settled(cx, "f10");
    press_settled(cx, "right");
    settle(cx);
    press_settled(cx, "escape");
    settle(cx);
    assert_eq!(open(cx), None);
    assert!(focused(cx, &field), "Escape gives focus back after a move");

    // The pointer opens menus as it goes once one is open.
    let at = center_of(cx, "Edit");
    let hover = |cx: &mut VisualTestContext| {
        cx.simulate_mouse_move(point(px(at.0), px(at.1)), None, Modifiers::default());
        settle(cx);
        settle(cx);
    };
    hover(cx);
    assert_eq!(open(cx), None);
    click_label(cx, "File");
    assert_eq!(open(cx).as_deref(), Some("New"));
    hover(cx);
    assert_eq!(open(cx).as_deref(), Some("Rename"));
    click(cx, at.0, at.1);
    settle(cx);
    assert_eq!(open(cx), None, "a second press closes it");
    assert!(focused(cx, &field));
}

#[gpui::test]
fn a_press_goes_through_a_menu_bar_to_the_row_it_is_let_go_on(cx: &mut TestAppContext) {
    let left = MouseButton::Left;
    let (cx, field, ran) = mount_menus(cx);
    let (x, y) = center_of(cx, "File");
    hold(cx, point(px(x), px(y)), left);
    slide_to(cx, "Edit", left);
    wait(cx, 500);
    settle(cx);
    let at = slide_to(cx, "Wrap lines", left);
    let_go(cx, at, left);
    assert_eq!(*ran.borrow(), ["wrap"]);
    assert!(rows(cx).is_empty());
    assert!(focused(cx, &field));

    // Let go on a sub-menu's row, its flyout stays open.
    hold(cx, point(px(x), px(y)), left);
    let at = slide_to(cx, "Recent", left);
    let_go(cx, at, left);
    settle(cx);
    assert!(rows(cx).iter().any(|(label, _)| label == "Again"));
    assert_eq!(ran.borrow().len(), 1);
}

#[gpui::test]
fn a_right_arrow_opens_a_sub_menu_before_the_next_menu(cx: &mut TestAppContext) {
    let (cx, _, ran) = mount_menus(cx);
    press_settled(cx, "f10");
    press_settled(cx, "end");
    press_settled(cx, "right");
    settle(cx);
    assert!(rows(cx).iter().any(|(label, _)| label == "Again"));
    press_settled(cx, "left");
    assert!(!rows(cx).iter().any(|(label, _)| label == "Again"));
    press_settled(cx, "right");
    settle(cx);
    press_settled(cx, "enter");
    settle(cx);
    assert_eq!(*ran.borrow(), ["new"]);
}

#[gpui::test]
fn a_menu_bar_goes_right_to_left(cx: &mut TestAppContext) {
    let (cx, _, _) = mount_menus(cx);
    cx.update(|window, cx| {
        gpui_asterism::base::LayoutDirection::Rtl.set_global(cx);
        window.refresh();
    });
    settle(cx);
    assert!(center_of(cx, "File").0 > center_of(cx, "Edit").0);
    press_settled(cx, "f10");
    press_settled(cx, "left");
    settle(cx);
    assert_eq!(rows(cx)[0].0, "Rename");
}
