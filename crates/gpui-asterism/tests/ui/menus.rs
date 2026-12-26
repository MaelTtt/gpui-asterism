//! `DropdownMenu` and `MoreMenu`.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui_asterism::{
    ActiveTheme as _, AnyElement, Button, DateInput, DropdownMenu, DropdownMenuCheckboxItem,
    DropdownMenuItem, DropdownMenuSubMenu, DropdownMenuSubMenuPresentation, IconButton,
    IntoElement, MoreMenu, MouseButton, ParentElement as _, Popover, Styled as _, TestAppContext,
    VisualTestContext, div, point, px,
};

use crate::common::*;

#[gpui::test]
fn a_more_menu_opens_from_its_dots_and_runs_a_row(cx: &mut TestAppContext) {
    let chosen = Rc::new(RefCell::new(Vec::<&'static str>::new()));
    let opened = Rc::new(RefCell::new(Vec::<bool>::new()));
    let cx = mount_in_root(cx, {
        let (chosen, opened) = (chosen.clone(), opened.clone());
        move || {
            let row = |label: &'static str| {
                let chosen = chosen.clone();
                DropdownMenuItem::new(label)
                    .on_click(move |_, _, _| chosen.borrow_mut().push(label))
            };
            let opened = opened.clone();
            MoreMenu::new("more")
                .on_open_change(move |open, _, _| opened.borrow_mut().push(*open))
                .child(row("Rename"))
                .child(row("Remove"))
                .into_any_element()
        }
    });
    activate(cx);
    press(cx, "tab");
    press_settled(cx, "enter");
    press_settled(cx, "down");
    press_settled(cx, "enter");
    assert_eq!(*chosen.borrow(), ["Remove"]);
    assert_eq!(opened.borrow().first(), Some(&true));
    assert_eq!(opened.borrow().last(), Some(&false));
}

#[gpui::test]
fn menus_and_popovers_tell_what_they_open_and_what_is_checked(cx: &mut TestAppContext) {
    use gpui::accesskit::HasPopup;
    let open = Rc::new(Cell::new(false));
    let shown = open.clone();
    let cx = mount(cx, move || {
        let open = shown.get();
        div()
            .flex()
            .child(
                DropdownMenu::new("view")
                    .button(Button::new("view-button", "View"))
                    .open(open)
                    .child(DropdownMenuCheckboxItem::new("Wrap").checked(true))
                    .child(DropdownMenuCheckboxItem::new("Grid"))
                    .child(DropdownMenuSubMenu::new("More")),
            )
            .child(Popover::new("filters", IconButton::new("f", "Filters", "f")).open(open))
            .child(DateInput::new("day", "Day"))
            .into_any_element()
    });
    let popups = |cx: &mut VisualTestContext| {
        let nodes = written_nodes(cx);
        let find = |label: &str| {
            let node = nodes.iter().find(|node| node.label() == Some(label));
            let node = node.unwrap_or_else(|| panic!("no {label}: {nodes:?}"));
            (node.has_popup(), node.is_expanded())
        };
        (find("View"), find("Filters"))
    };
    let dialog = Some(HasPopup::Dialog);
    let menu = Some(HasPopup::Menu);
    assert_eq!(popups(cx), ((menu, Some(false)), (dialog, Some(false))));
    open.set(true);
    cx.update(|window, _| window.refresh());
    settle(cx);
    assert_eq!(popups(cx), ((menu, Some(true)), (dialog, Some(true))));
    assert_eq!(written_node(cx, "More").has_popup(), menu);
    let rows = nodes_with_role(cx, "MenuItemCheckBox");
    let checked: Vec<_> = rows.iter().map(|node| node["toggled"].as_str()).collect();
    assert_eq!(checked, [Some("True"), Some("False")]);
    // A date field says whether its calendar shows, as a combo box.
    let day = nodes_with_role(cx, "ComboBox");
    assert_eq!(day.len(), 1);
    assert_eq!(day[0]["expanded"], false);
}

#[gpui::test]
fn dropdown_menu_moves_between_rows_by_keyboard(cx: &mut TestAppContext) {
    let chosen = Rc::new(RefCell::new(Vec::new()));
    let opened = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, dropdown(&chosen, &opened));
    activate(cx);
    press(cx, "tab");
    // Down opens the menu on its first row; Enter chooses it and closes.
    press_settled(cx, "down");
    press_settled(cx, "enter");
    assert_eq!(*chosen.borrow(), ["Edit"]);
    assert_eq!(*opened.borrow(), [true, false]);
    // Focus went back to the button: Enter opens again on the first row.
    // Down reaches the disabled row, which Enter leaves alone.
    press_settled(cx, "enter");
    press_settled(cx, "down");
    assert_eq!(focused_node(cx).as_deref(), Some("Duplicate"));
    press_settled(cx, "enter");
    press_settled(cx, "space");
    assert_eq!(*chosen.borrow(), ["Edit"]);
    assert_eq!(opened.borrow().last(), Some(&true), "it stays open");
    press_settled(cx, "down");
    press_settled(cx, "enter");
    assert_eq!(chosen.borrow().last().unwrap(), "Archive");
    // Up opens on the last row; Down wraps around to the first.
    press_settled(cx, "up");
    press_settled(cx, "enter");
    assert_eq!(chosen.borrow().last().unwrap(), "view list");
    press_settled(cx, "up");
    press_settled(cx, "down");
    press_settled(cx, "enter");
    assert_eq!(chosen.borrow().last().unwrap(), "Edit");
    // End and Home jump; typing jumps to a row by its label.
    press_settled(cx, "down");
    press_settled(cx, "end");
    press_settled(cx, "home");
    press_settled(cx, "d");
    assert_eq!(focused_node(cx).as_deref(), Some("Duplicate"));
    press_settled(cx, "d");
    press_settled(cx, "enter");
    assert_eq!(chosen.borrow().last().unwrap(), "Delete");
}

#[gpui::test]
fn dropdown_menu_closes_on_escape_and_tab_and_keeps_toggles_open(cx: &mut TestAppContext) {
    let chosen = Rc::new(RefCell::new(Vec::new()));
    let opened = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, dropdown(&chosen, &opened));
    activate(cx);
    press(cx, "tab");
    press_settled(cx, "down");
    press_settled(cx, "escape");
    assert_eq!(*opened.borrow(), [true, false], "Escape closes it");
    press_settled(cx, "down");
    press_settled(cx, "tab");
    assert_eq!(
        *opened.borrow(),
        [true, false, true, false],
        "Tab closes it"
    );
    assert!(chosen.borrow().is_empty());
    // A checkbox row toggles and leaves the menu open.
    press_settled(cx, "down");
    press_settled(cx, "o");
    press_settled(cx, "space");
    assert_eq!(*chosen.borrow(), ["owner true"]);
    assert_eq!(
        opened.borrow().last(),
        Some(&true),
        "a toggle keeps it open"
    );
    press_settled(cx, "escape");
    assert_eq!(opened.borrow().last(), Some(&false));
}

#[gpui::test]
fn dropdown_menu_rows_follow_the_pointer(cx: &mut TestAppContext) {
    let chosen = Rc::new(RefCell::new(Vec::new()));
    let opened = Rc::new(RefCell::new(Vec::new()));
    let cx = mount(cx, dropdown(&chosen, &opened));
    click(cx, 10.0, 10.0);
    settle(cx);
    assert_eq!(*opened.borrow(), [true], "a click on the button opens it");
    // Wait out the entrance, which slides the menu into place.
    wait(cx, 500);
    settle(cx);
    let (first, second) = cx.update(|_, cx| {
        let t = cx.tokens();
        // The button, the gap, the menu's padding, then 32px rows 2px apart.
        let top = t.size.element_md + t.space.s1 + t.space.s1;
        let row = t.space.s1_5 * 2.0 + t.text.body.size * t.text.body.leading;
        (
            top + row / 2.0,
            top + row + t.space.s0_5 + row * 1.5 + t.space.s0_5,
        )
    });
    // The disabled second row takes no click.
    click(cx, 30.0, (first + second) / 2.0 + 1.0);
    settle(cx);
    assert!(chosen.borrow().is_empty(), "{:?}", chosen.borrow());
    click(cx, 30.0, first);
    settle(cx);
    assert_eq!(*chosen.borrow(), ["Edit"]);
    assert_eq!(*opened.borrow(), [true, false], "choosing a row closes it");
}

#[gpui::test]
fn a_press_on_a_menu_picks_the_row_it_is_let_go_on(cx: &mut TestAppContext) {
    let left = MouseButton::Left;
    let trigger = point(px(10.0), px(10.0));
    let chosen = Rc::new(RefCell::new(Vec::new()));
    let opened = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let menu = dropdown(&chosen, &opened);
        // A narrow trigger, leaving room beside its menu.
        move || div().w(px(120.0)).child(menu()).into_any_element()
    });
    activate(cx);

    hold(cx, trigger, left);
    let at = slide_to(cx, "Archive", left);
    let_go(cx, at, left);
    assert_eq!(*chosen.borrow(), ["Archive"]);
    assert_eq!(*opened.borrow(), [true, false]);

    // A disabled row takes nothing and leaves the menu open, for a click.
    hold(cx, trigger, left);
    let at = slide_to(cx, "Duplicate", left);
    let_go(cx, at, left);
    assert_eq!(chosen.borrow().len(), 1);
    assert_eq!(opened.borrow().len(), 3);
    click_label(cx, "Edit");
    settle(cx);
    assert_eq!(*chosen.borrow(), ["Archive", "Edit"], "once");

    // Back on the trigger the menu stays; outside, it closes.
    hold(cx, trigger, left);
    slide_to(cx, "Archive", left);
    let_go(cx, trigger, left);
    assert_eq!(opened.borrow().last(), Some(&true));
    press_settled(cx, "escape");
    hold(cx, trigger, left);
    slide_to(cx, "Archive", left);
    let_go(cx, point(px(280.0), px(10.0)), left);
    assert_eq!(opened.borrow().last(), Some(&false));
    assert_eq!(*chosen.borrow(), ["Archive", "Edit"]);
}

/// A menu of Edit, Share (a sub-menu of Email and Link) and Delete, logging
/// chosen rows into `log`, the menu's open requests into `opened` and the
/// sub-menu's into `sub`.
fn submenu_dropdown(
    log: &Rc<RefCell<Vec<String>>>,
    opened: &Rc<RefCell<Vec<bool>>>,
    sub: &Rc<RefCell<Vec<bool>>>,
    presentation: DropdownMenuSubMenuPresentation,
) -> impl Fn() -> AnyElement + 'static {
    let (log, opened, sub) = (log.clone(), opened.clone(), sub.clone());
    move || {
        let item = |label: &'static str| {
            let log = log.clone();
            DropdownMenuItem::new(label)
                .on_click(move |_, _, _| log.borrow_mut().push(label.into()))
        };
        let (opened, sub) = (opened.clone(), sub.clone());
        DropdownMenu::new("actions")
            .button(Button::new("actions-button", "Actions"))
            .on_open_change(move |open, _, _| opened.borrow_mut().push(*open))
            .child(item("Edit"))
            .child(
                DropdownMenuSubMenu::new("Share")
                    .presentation(presentation)
                    .delay(std::time::Duration::ZERO)
                    .on_open_change(move |open, _, _| sub.borrow_mut().push(*open))
                    .child(item("Email"))
                    .child(item("Link")),
            )
            .child(item("Delete"))
            .into_any_element()
    }
}

#[gpui::test]
fn a_submenu_flies_out_by_keyboard(cx: &mut TestAppContext) {
    let log = Rc::new(RefCell::new(Vec::new()));
    let opened = Rc::new(RefCell::new(Vec::new()));
    let sub = Rc::new(RefCell::new(Vec::new()));
    let flyout = DropdownMenuSubMenuPresentation::Flyout;
    let cx = mount_in_root(cx, submenu_dropdown(&log, &opened, &sub, flyout));
    activate(cx);
    press(cx, "tab");
    // Right on the sub-menu's row opens it on its first row; choosing a row
    // in it closes the whole menu.
    press_settled(cx, "down");
    press_settled(cx, "down");
    press_settled(cx, "right");
    assert_eq!(*sub.borrow(), [true]);
    press_settled(cx, "enter");
    assert_eq!(*log.borrow(), ["Email"]);
    assert_eq!(*opened.borrow(), [true, false]);
    assert_eq!(*sub.borrow(), [true, false]);
    // Enter opens it too; Left closes it alone, back on its row.
    press_settled(cx, "down");
    press_settled(cx, "down");
    press_settled(cx, "enter");
    press_settled(cx, "down");
    press_settled(cx, "left");
    assert_eq!(*sub.borrow(), [true, false, true, false]);
    assert_eq!(opened.borrow().last(), Some(&true));
    press_settled(cx, "enter");
    assert_eq!(*log.borrow(), ["Email"], "Enter on the row opened it again");
    // Escape closes the flyout alone; typing picks a row in the flyout.
    press_settled(cx, "escape");
    assert_eq!(opened.borrow().last(), Some(&true));
    press_settled(cx, "right");
    press_settled(cx, "l");
    press_settled(cx, "enter");
    assert_eq!(*log.borrow(), ["Email", "Link"]);
    assert_eq!(opened.borrow().last(), Some(&false));
    // Tab in a flyout closes every level.
    press_settled(cx, "down");
    press_settled(cx, "down");
    press_settled(cx, "right");
    press_settled(cx, "tab");
    assert_eq!(opened.borrow().last(), Some(&false));
    assert_eq!(sub.borrow().last(), Some(&false));
}

#[gpui::test]
fn right_to_left_a_submenu_opens_with_left_and_closes_with_right(cx: &mut TestAppContext) {
    let log = Rc::new(RefCell::new(Vec::new()));
    let opened = Rc::new(RefCell::new(Vec::new()));
    let sub = Rc::new(RefCell::new(Vec::new()));
    let flyout = DropdownMenuSubMenuPresentation::Flyout;
    let cx = mount_in_root(cx, submenu_dropdown(&log, &opened, &sub, flyout));
    cx.update(|_, cx| gpui_asterism::base::LayoutDirection::Rtl.set_global(cx));
    settle(cx);
    activate(cx);
    press(cx, "tab");
    press_settled(cx, "down");
    press_settled(cx, "down");
    press_settled(cx, "right");
    assert_eq!(*sub.borrow(), [] as [bool; 0], "right leads nowhere");
    press_settled(cx, "left");
    assert_eq!(*sub.borrow(), [true]);
    press_settled(cx, "right");
    assert_eq!(*sub.borrow(), [true, false]);
    assert_eq!(*opened.borrow(), [true], "the menu itself stays open");
}

#[gpui::test]
fn a_drill_in_submenu_replaces_the_rows(cx: &mut TestAppContext) {
    let log = Rc::new(RefCell::new(Vec::new()));
    let opened = Rc::new(RefCell::new(Vec::new()));
    let sub = Rc::new(RefCell::new(Vec::new()));
    let drill = DropdownMenuSubMenuPresentation::DrillIn;
    let cx = mount_in_root(cx, submenu_dropdown(&log, &opened, &sub, drill));
    activate(cx);
    press(cx, "tab");
    // The view lands on its first row after Back.
    press_settled(cx, "down");
    press_settled(cx, "down");
    press_settled(cx, "right");
    assert_eq!(*sub.borrow(), [true]);
    press_settled(cx, "down");
    press_settled(cx, "enter");
    assert_eq!(*log.borrow(), ["Link"]);
    assert_eq!(*opened.borrow(), [true, false]);
    assert_eq!(*sub.borrow(), [true, false]);
    // Left goes back to the row it came from.
    press_settled(cx, "down");
    press_settled(cx, "down");
    press_settled(cx, "enter");
    press_settled(cx, "left");
    assert_eq!(*sub.borrow(), [true, false, true, false]);
    press_settled(cx, "down");
    press_settled(cx, "enter");
    assert_eq!(*log.borrow(), ["Link", "Delete"]);
    // The Back row and Escape go back too.
    press_settled(cx, "down");
    press_settled(cx, "down");
    press_settled(cx, "right");
    press_settled(cx, "up");
    press_settled(cx, "enter");
    assert_eq!(sub.borrow().last(), Some(&false));
    assert_eq!(opened.borrow().last(), Some(&true));
    press_settled(cx, "enter");
    press_settled(cx, "escape");
    assert_eq!(opened.borrow().last(), Some(&true), "Escape left the view");
    press_settled(cx, "escape");
    assert_eq!(opened.borrow().last(), Some(&false));
}

#[gpui::test]
fn a_submenu_opens_on_hover_and_closes_when_the_pointer_leaves(cx: &mut TestAppContext) {
    let log = Rc::new(RefCell::new(Vec::new()));
    let opened = Rc::new(RefCell::new(Vec::new()));
    let sub = Rc::new(RefCell::new(Vec::new()));
    let flyout = DropdownMenuSubMenuPresentation::Flyout;
    let cx = mount(cx, submenu_dropdown(&log, &opened, &sub, flyout));
    click(cx, 10.0, 10.0);
    settle(cx);
    wait(cx, 500);
    settle(cx);
    let (first, second) = cx.update(|_, cx| {
        let t = cx.tokens();
        let top = t.size.element_md + t.space.s1 + t.space.s1;
        let row = t.space.s1_5 * 2.0 + t.text.body.size * t.text.body.leading;
        (top + row / 2.0, top + row + t.space.s0_5 + row / 2.0)
    });
    hover(cx, 30.0, second);
    settle(cx);
    assert_eq!(*sub.borrow(), [true], "hovering its row opens it");
    // A pointer that stops where it left the row may still be heading for
    // the flyout; its next move, away from it, lets the delay run out.
    hover(cx, 30.0, first);
    wait(cx, 300);
    settle(cx);
    assert_eq!(*sub.borrow(), [true], "still on its way to the flyout");
    hover(cx, 20.0, first);
    wait(cx, 300);
    settle(cx);
    assert_eq!(
        *sub.borrow(),
        [true, false],
        "leaving for another row closes it"
    );
    // Right after a close the row ignores the pointer, until it leaves.
    hover(cx, 30.0, second);
    settle(cx);
    assert_eq!(*sub.borrow(), [true, false], "the reopen guard holds");
    hover(cx, 30.0, first);
    hover(cx, 30.0, second);
    settle(cx);
    assert_eq!(*sub.borrow(), [true, false, true]);
    // The click that follows a hover-open pins the flyout.
    click(cx, 30.0, second);
    settle(cx);
    hover(cx, 30.0, first);
    hover(cx, 20.0, first);
    wait(cx, 300);
    settle(cx);
    assert_eq!(*sub.borrow(), [true, false, true], "a click pins it");
    assert!(log.borrow().is_empty());
    assert_eq!(*opened.borrow(), [true]);
}

#[gpui::test]
fn a_dropdown_menu_reports_trigger_clicks_and_tabs_through_its_regions(cx: &mut TestAppContext) {
    let log = Rc::new(RefCell::new(Vec::new()));
    let clicks = Rc::new(RefCell::new(Vec::new()));
    let cx = mount_in_root(cx, {
        let (log, clicks) = (log.clone(), clicks.clone());
        move || {
            let button = |label: &'static str| {
                let log = log.clone();
                Button::new(label, label).on_click(move |_, _, _| log.borrow_mut().push(label))
            };
            let clicks = clicks.clone();
            DropdownMenu::new("actions")
                .button(Button::new("actions-button", "Actions"))
                .on_click(move |opens, _, _| clicks.borrow_mut().push(*opens))
                .header(button("header"))
                .footer(button("footer"))
                .child(DropdownMenuItem::new("Edit"))
                .into_any_element()
        }
    });
    activate(cx);
    press(cx, "tab");
    press_settled(cx, "enter");
    assert_eq!(*clicks.borrow(), [true], "Enter on the trigger");
    // Tab walks the header, the menu and the footer, wrapping around.
    press_settled(cx, "tab");
    press_settled(cx, "enter");
    assert_eq!(*log.borrow(), ["footer"]);
    press_settled(cx, "tab");
    press_settled(cx, "enter");
    assert_eq!(*log.borrow(), ["footer", "header"]);
    press_settled(cx, "escape");
    assert_eq!(*clicks.borrow(), [true], "a dismissal is no trigger click");
    click(cx, 10.0, 10.0);
    settle(cx);
    assert_eq!(*clicks.borrow(), [true, true], "a press that opens it");
    click(cx, 10.0, 10.0);
    settle(cx);
    assert_eq!(*clicks.borrow(), [true, true, false], "one that closes it");
}
