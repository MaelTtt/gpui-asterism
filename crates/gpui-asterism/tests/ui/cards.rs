//! Cards that are pressed or chosen.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui_asterism::{
    AnyElement, Button, ClickableCard, IntoElement, List, ListItem, Modifiers, MouseButton,
    ParentElement as _, RadioList, RadioListItem, SelectableCard, SelectableCardGroup,
    SelectableCardGroupType, SharedString, Styled as _, Table, TableCell, TableColumn, TableRow,
    TestAppContext, Text, VisualTestContext, div, point, px, test::TestQueryExt as _,
};

use crate::common::*;

#[gpui::test]
fn a_clickable_card_runs_on_its_surface_but_not_on_a_nested_button(cx: &mut TestAppContext) {
    let (card, nested) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    let disabled = Rc::new(Cell::new(false));
    let cx = mount_in_root(cx, {
        let (card, nested, disabled) = (card.clone(), nested.clone(), disabled.clone());
        move || {
            let (card, nested) = (card.clone(), nested.clone());
            div()
                .size_full()
                .child(
                    ClickableCard::new("team", "Team")
                        .w(px(240.0))
                        .disabled(disabled.get())
                        .on_click(move |_, _, _| card.set(card.get() + 1))
                        .child(div().h(px(40.0)).child("Team"))
                        .child(
                            div().flex().child(
                                Button::new("invite", "Invite")
                                    .on_click(move |_, _, _| nested.set(nested.get() + 1)),
                            ),
                        ),
                )
                .into_any_element()
        }
    });
    cx.run_until_parked();
    // The card's surface, above the button.
    click(cx, 120.0, 24.0);
    assert_eq!(
        (card.get(), nested.get()),
        (1, 0),
        "a click on the surface runs the card"
    );
    // The button, below the 40px row inside the card's padding.
    click(cx, 30.0, 68.0);
    assert_eq!(
        (card.get(), nested.get()),
        (1, 1),
        "the nested button keeps its click"
    );
    // Tab from the button wraps to the card, the first tab stop.
    press(cx, "tab");
    press(cx, "enter");
    assert_eq!(card.get(), 2, "Enter on the focused card runs it");
    disabled.set(true);
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
    click(cx, 120.0, 24.0);
    assert_eq!(card.get(), 2, "a disabled card ignores clicks");
}

/// Rows and headers around controls: a press on the control is its own.
#[gpui::test]
fn a_control_in_a_row_keeps_its_click(cx: &mut TestAppContext) {
    let log = Rc::new(RefCell::new(Vec::<String>::new()));
    let cx = mount_in_root(cx, {
        let log = log.clone();
        move || {
            let says = |what: &str| {
                let (log, what) = (log.clone(), what.to_owned());
                move || log.borrow_mut().push(what.clone())
            };
            let button = |label: &'static str| {
                let pressed = says(label);
                Button::new(label, label).on_click(move |_, _, _| pressed())
            };
            let (picked, listed) = (says("radio"), says("item"));
            let (toggled, sorted) = (says("row"), says("sort"));
            div()
                .w(px(400.0))
                .child(
                    RadioList::new("plan", "Plan")
                        .item(RadioListItem::new("pro", "Pro").end_content(button("Radio help")))
                        .on_change(move |_, _, _| picked()),
                )
                .child(
                    List::new("files").item(
                        ListItem::new("file", "File")
                            .end_content(button("Item help"))
                            .on_click(move |_, _, _| listed()),
                    ),
                )
                .child(
                    Table::new("people")
                        .columns([TableColumn::with_header(
                            "name",
                            div()
                                .flex()
                                .child(Text::new("Full name"))
                                .child(button("Header help")),
                        )
                        .sortable(true)])
                        .on_sort_change(move |_, _, _| sorted())
                        .expand_row_click(true)
                        .on_toggle_expand(move |_, _, _| toggled())
                        .rows([
                            TableRow::new("ada").detail(Text::new("Detail")).cells([
                                TableCell::new(
                                    div()
                                        .flex()
                                        .child(Text::new("Ada"))
                                        .child(button("Row help")),
                                ),
                            ]),
                            TableRow::new("alan")
                                .expandable(false)
                                .cells([TableCell::text("Alan")]),
                        ]),
                )
                .into_any_element()
        }
    });
    settle(cx);
    for (button, around) in [
        ("Radio help", "radio"),
        ("Item help", "item"),
        ("Header help", "sort"),
        ("Row help", "row"),
    ] {
        let bounds = cx.update(|window, _| window.find_by_label(button).bounds());
        let (x, y) = (f32::from(bounds.left()), f32::from(bounds.center().y));
        click(cx, x + 10.0, y);
        assert_eq!(log.take(), [button]);
        click(cx, x - 5.0, y);
        assert_eq!(log.take(), [around]);
    }
    let bounds = cx.update(|window, _| window.find_by_label("Row help").bounds());
    let below = f32::from(bounds.bottom()) + 24.0;
    click(cx, bounds.left().into(), below);
    assert!(log.take().is_empty(), "a row with nothing to expand");
}

#[gpui::test]
fn a_middle_click_on_a_nested_control_does_not_open_the_card(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        ClickableCard::new("team", "Team")
            .href("https://example.com/team")
            .w(px(240.0))
            .child(div().h(px(40.0)))
            .child(div().flex().child(Button::new("invite", "Invite")))
            .into_any_element()
    });
    cx.run_until_parked();
    let middle_click = |cx: &mut VisualTestContext, x: f32, y: f32| {
        let position = point(px(x), px(y));
        cx.simulate_mouse_down(position, MouseButton::Middle, Modifiers::default());
        cx.simulate_mouse_up(position, MouseButton::Middle, Modifiers::default());
    };
    middle_click(cx, 30.0, 68.0);
    assert_eq!(cx.opened_url(), None);
    middle_click(cx, 120.0, 24.0);
    assert_eq!(cx.opened_url().as_deref(), Some("https://example.com/team"));
}

#[gpui::test]
fn a_selectable_card_toggles_on_its_surface_and_keys(cx: &mut TestAppContext) {
    let selected = Rc::new(Cell::new(false));
    let nested = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, {
        let (selected, nested) = (selected.clone(), nested.clone());
        move || {
            let (selected, nested) = (selected.clone(), nested.clone());
            div()
                .size_full()
                .child(
                    SelectableCard::new("plan", "Pro plan")
                        .w(px(240.0))
                        .selected(selected.get())
                        .on_change(move |next, _, _| selected.set(*next))
                        .child(div().h(px(40.0)).child("Pro plan"))
                        .child(
                            div().flex().child(
                                Button::new("details", "Details")
                                    .on_click(move |_, _, _| nested.set(nested.get() + 1)),
                            ),
                        ),
                )
                .into_any_element()
        }
    });
    cx.run_until_parked();
    click(cx, 120.0, 24.0);
    assert!(selected.get(), "a click on the surface selects it");
    click(cx, 120.0, 24.0);
    assert!(!selected.get(), "a second click deselects it");
    click(cx, 30.0, 68.0);
    assert_eq!(
        (selected.get(), nested.get()),
        (false, 1),
        "the nested button keeps its click"
    );
    // Tab from the button wraps to the card's checkbox.
    press(cx, "tab");
    press(cx, "space");
    assert!(selected.get(), "Space toggles the focused card");
}

/// A vertical card group with a hidden label across the 300px harness:
/// cards 40px tall, `spacing 3` (12px) apart, the chosen values in `value`.
fn card_group(
    kind: SelectableCardGroupType,
    value: &Rc<RefCell<Vec<SharedString>>>,
    changes: &Rc<Cell<usize>>,
    disabled: bool,
) -> impl Fn() -> AnyElement + 'static {
    let (value, changes) = (value.clone(), changes.clone());
    move || {
        let (store, changes) = (value.clone(), changes.clone());
        let card = |value: &'static str| {
            SelectableCard::new(value, value)
                .value(value)
                .h(px(40.0))
                .child(value)
        };
        SelectableCardGroup::new("plan", "Plan")
            .kind(kind)
            .label_hidden(true)
            .orientation(gpui_asterism::Axis::Vertical)
            .disabled(disabled)
            .value(value.borrow().clone())
            .on_change(move |next, _, _| {
                *store.borrow_mut() = next.to_vec();
                changes.set(changes.get() + 1);
            })
            .child(card("basic"))
            .child(card("pro"))
            .child(card("team").disabled(true))
            .into_any_element()
    }
}

/// The middle of card `i` of [`card_group`].
fn card_y(i: usize) -> f32 {
    20.0 + 52.0 * i as f32
}

#[gpui::test]
fn a_single_card_group_is_one_radio_group(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(vec![SharedString::from("basic")]));
    let changes = Rc::new(Cell::new(0));
    let cx = mount_in_root(
        cx,
        card_group(SelectableCardGroupType::Single, &value, &changes, false),
    );
    cx.run_until_parked();
    click(cx, 100.0, card_y(1));
    assert_eq!(*value.borrow(), vec![SharedString::from("pro")]);
    // A chosen card stays chosen, and a disabled one cannot be chosen.
    click(cx, 100.0, card_y(1));
    click(cx, 100.0, card_y(2));
    assert_eq!(changes.get(), 1);

    // One tab stop, entered on the chosen card; the arrow keys move and
    // choose, reaching the disabled card without choosing it, and wrap.
    cx.update(|window, cx| {
        window.blur(cx);
        window.focus_next(cx);
    });
    press(cx, "space");
    press(cx, "enter");
    assert_eq!(changes.get(), 1, "the chosen card's keys report nothing");
    press(cx, "down");
    assert_eq!(changes.get(), 1, "focus reaches the disabled card");
    press(cx, "down");
    assert_eq!(*value.borrow(), vec![SharedString::from("basic")]);
    press(cx, "down");
    assert_eq!(*value.borrow(), vec![SharedString::from("pro")]);
    cx.update(|window, cx| window.focus_next(cx));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    press(cx, "space");
    assert_eq!(changes.get(), 3, "Tab leaves the group at once");
}

#[gpui::test]
fn a_clearable_card_group_clears_by_click_and_space(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(vec![SharedString::from("basic")]));
    let changes = Rc::new(Cell::new(0));
    let cx = mount_in_root(
        cx,
        card_group(
            SelectableCardGroupType::SingleClearable,
            &value,
            &changes,
            false,
        ),
    );
    cx.run_until_parked();
    click(cx, 100.0, card_y(1));
    assert_eq!(*value.borrow(), vec![SharedString::from("pro")]);
    click(cx, 100.0, card_y(1));
    assert!(value.borrow().is_empty(), "the chosen card clears");
    click(cx, 100.0, card_y(2));
    assert_eq!(changes.get(), 2, "the disabled card reports nothing");

    // The first card is the tab stop of a cleared group.
    cx.update(|window, cx| {
        window.blur(cx);
        window.focus_next(cx);
    });
    press(cx, "enter");
    assert_eq!(*value.borrow(), vec![SharedString::from("basic")]);
    press(cx, "enter");
    assert_eq!(changes.get(), 3, "Enter never clears");
    press(cx, "space");
    assert!(value.borrow().is_empty(), "Space clears, and only clears");
    assert_eq!(changes.get(), 4);
    press(cx, "space");
    assert_eq!(*value.borrow(), vec![SharedString::from("basic")]);
    press(cx, "down");
    assert_eq!(*value.borrow(), vec![SharedString::from("pro")]);
}

#[gpui::test]
fn a_multiple_card_group_is_a_group_of_checkboxes(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(Vec::new()));
    let changes = Rc::new(Cell::new(0));
    let cx = mount_in_root(
        cx,
        card_group(SelectableCardGroupType::Multiple, &value, &changes, false),
    );
    cx.run_until_parked();
    click(cx, 100.0, card_y(1));
    click(cx, 100.0, card_y(0));
    assert_eq!(
        *value.borrow(),
        vec![SharedString::from("pro"), SharedString::from("basic")],
        "the newest choice comes last"
    );
    click(cx, 100.0, card_y(1));
    assert_eq!(*value.borrow(), vec![SharedString::from("basic")]);
    click(cx, 100.0, card_y(2));
    assert_eq!(changes.get(), 3, "the disabled card reports nothing");

    // Each card is its own tab stop.
    cx.update(|window, cx| {
        window.blur(cx);
        window.focus_next(cx);
        window.focus_next(cx);
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    press(cx, "space");
    assert_eq!(
        *value.borrow(),
        vec![SharedString::from("basic"), SharedString::from("pro")]
    );
}

#[gpui::test]
fn a_disabled_card_group_keeps_its_tab_stop(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(vec![SharedString::from("basic")]));
    let changes = Rc::new(Cell::new(0));
    let cx = mount_in_root(
        cx,
        card_group(SelectableCardGroupType::Single, &value, &changes, true),
    );
    cx.run_until_parked();
    click(cx, 100.0, card_y(1));
    cx.update(|window, cx| {
        window.blur(cx);
        window.focus_next(cx);
    });
    cx.update(|window, cx| assert!(window.focused(cx).is_some(), "a card takes focus"));
    press(cx, "down");
    press(cx, "space");
    assert_eq!(changes.get(), 0, "nothing in a disabled group chooses");
}
