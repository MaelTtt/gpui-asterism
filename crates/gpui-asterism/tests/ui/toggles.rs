//! `Switch`, `Checkbox`, `CheckboxList` and `RadioList`.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui_asterism::{
    ActiveTheme as _, AnyElement, Checkbox, CheckboxList, CheckboxListItem, ColorExt as _,
    InputStatus, IntoElement, ParentElement as _, RadioList, RadioListItem, SharedString,
    Styled as _, Switch, SwitchLabelPosition, SwitchLabelSpacing, Table, TableCell, TableColumn,
    TableRow, TestAppContext, VisualTestContext, div, px,
};

use crate::common::*;

#[gpui::test]
fn select_all_counts_the_rows_it_can_change(cx: &mut TestAppContext) {
    let selected = Rc::new(Cell::new([true, true, false]));
    let cx = mount(cx, {
        let selected = selected.clone();
        move || {
            let rows = ["Ada", "Alan", "Grace"].into_iter().enumerate();
            Table::new("people")
                .columns([TableColumn::new("name", "Name")])
                .on_select_all(|_, _, _| {})
                .rows(rows.map(|(ix, name)| {
                    TableRow::new(name)
                        .selected(selected.get()[ix])
                        .selection_disabled(ix == 2)
                        .cells([TableCell::text(name)])
                }))
                .into_any_element()
        }
    });
    let all = |cx: &mut VisualTestContext| {
        let boxes = nodes_with_role(cx, "CheckBox");
        let all = boxes.iter().find(|node| node["label"] == "Select all rows");
        all.expect("a select-all checkbox")["toggled"].clone()
    };
    settle(cx);
    assert_eq!(all(cx), "True", "the disabled row does not count");
    let chosen = nodes_with_role(cx, "Row");
    let chosen = chosen.iter().filter(|row| row["selected"] == true).count();
    assert_eq!(chosen, 2, "selected rows say so");
    selected.set([false, false, true]);
    assert_eq!(all(cx), "False");
    selected.set([true, false, false]);
    assert_eq!(all(cx), "Mixed");
}

#[gpui::test]
fn checkbox_list_items_tell_their_states(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        CheckboxList::new("topics", "Topics")
            .value(Vec::<SharedString>::new())
            .status(InputStatus::error("Pick one"))
            .item(CheckboxListItem::new("news", "News").loading(true))
            .into_any_element()
    });
    let node = written_node(cx, "News");
    assert!(node.is_busy());
    assert_eq!(node.invalid(), Some(gpui::accesskit::Invalid::True));
}

#[gpui::test]
fn a_checkbox_list_row_toggles_its_value(cx: &mut TestAppContext) {
    let values: Rc<RefCell<Vec<SharedString>>> = Rc::new(RefCell::new(vec!["email".into()]));
    let cx = mount_in_root(cx, {
        let values = values.clone();
        move || {
            let next = values.clone();
            div()
                .size_full()
                .child(
                    CheckboxList::new("notify", "Notify me by")
                        .label_hidden(true)
                        .width(px(280.0))
                        .value(values.borrow().clone())
                        .item(CheckboxListItem::new("email", "Email"))
                        .item(CheckboxListItem::new("sms", "SMS"))
                        .item(CheckboxListItem::new("post", "Post").disabled(true))
                        .on_change(move |v, _, _| *next.borrow_mut() = v.clone()),
                )
                .into_any_element()
        }
    });
    cx.run_until_parked();
    // Balanced rows are 40px tall (8px padding around a 24px box).
    let row = |n: f32| 20.0 + 40.0 * n;
    click(cx, 200.0, row(1.0));
    assert_eq!(
        *values.borrow(),
        ["email", "sms"],
        "a press on the row checks it"
    );
    click(cx, 20.0, row(0.0));
    assert_eq!(
        *values.borrow(),
        ["sms"],
        "a press on the checkbox toggles it once"
    );
    click(cx, 200.0, row(2.0));
    assert_eq!(
        *values.borrow(),
        ["sms"],
        "a disabled row ignores the press"
    );
    // The click focused Email's checkbox; Tab moves on to SMS's.
    press(cx, "tab");
    press(cx, "space");
    assert!(
        values.borrow().is_empty(),
        "Space toggles the focused checkbox"
    );
}

#[gpui::test]
fn switch_reports_the_next_value(cx: &mut TestAppContext) {
    let checked = Rc::new(Cell::new(false));
    let changes = Rc::new(Cell::new(0));
    let cx = mount(cx, {
        let (checked, changes) = (checked.clone(), changes.clone());
        move || {
            let (store, changes) = (checked.clone(), changes.clone());
            Switch::new("wifi", "Wi-Fi")
                .checked(checked.get())
                .on_change(move |value, _, _| {
                    store.set(*value);
                    changes.set(changes.get() + 1);
                })
                .into_any_element()
        }
    });

    click(cx, 10.0, 10.0);
    assert!(checked.get());
    // The switch is controlled: the next render passes the stored value back.
    press(cx, "space");
    assert!(!checked.get());
    assert_eq!(changes.get(), 2);
}

#[gpui::test]
fn a_switch_slides_its_thumb_and_respects_reduced_motion(cx: &mut TestAppContext) {
    let (checked, changes) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(0)));
    let cx = mount(cx, switch(&checked, &changes, |switch| switch));
    // Away from the row, whose hover tints the track.
    hover(cx, 290.0, 290.0);
    // The thumb's left edge and width: the one round quad of the surface
    // color, 16px off and 20px on.
    let thumb = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let surface = gpui::Background::from(cx.tokens().color.background_surface.hsla());
            let scale = window.scale_factor();
            window
                .rendered_scene()
                .quads
                .iter()
                .find(|q| q.background == surface && q.bounds.size.width.0 < 21.0 * scale)
                .map(|q| (q.bounds.origin.x.0 / scale, q.bounds.size.width.0 / scale))
                .expect("the thumb")
        })
    };
    let track = |cx: &mut VisualTestContext, on: bool| {
        let color = cx.update(|_, cx| {
            let c = cx.tokens().color;
            if on { c.accent } else { c.background_gray }.hsla()
        });
        paints(cx, color)
    };
    assert_eq!(thumb(cx), (4.0, 16.0));
    assert!(track(cx, false));

    checked.set(true);
    cx.update(|window, _| window.refresh());
    thumb(cx);
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(40));
    let (x, width) = thumb(cx);
    assert!(x > 4.0 && x < 18.0, "between its two ends: {x}");
    assert!(width > 16.0 && width < 20.0, "growing: {width}");
    assert!(!track(cx, false) && !track(cx, true), "its color fades");
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(400));
    assert_eq!(thumb(cx), (18.0, 20.0));
    assert!(track(cx, true));

    cx.update(|_, cx| cx.set_reduce_motion(true));
    checked.set(false);
    cx.update(|window, _| window.refresh());
    assert_eq!(thumb(cx), (4.0, 16.0), "at once under reduced motion");
}

#[gpui::test]
fn disabled_switch_does_not_change(cx: &mut TestAppContext) {
    let changes = Rc::new(Cell::new(0));
    let cx = mount(cx, {
        let changes = changes.clone();
        move || {
            let changes = changes.clone();
            Switch::new("wifi", "Wi-Fi")
                .disabled(true)
                .on_change(move |_, _, _| changes.set(changes.get() + 1))
                .into_any_element()
        }
    });

    click(cx, 10.0, 10.0);
    assert_eq!(changes.get(), 0);
}

#[gpui::test]
fn the_label_and_description_toggle_a_switch_but_its_info_button_does_not(cx: &mut TestAppContext) {
    let (checked, changes) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(0)));
    let cx = mount(
        cx,
        switch(&checked, &changes, |switch| {
            switch
                .description("Join known networks nearby")
                .label_tooltip("Turns off in flight mode")
        }),
    );
    // The label "A" starts after the 40px track and its 8px gap, on the
    // first line of the label column; the description is under it.
    click(cx, 52.0, 10.0);
    assert!(checked.get(), "a press on the label toggles");
    click(cx, 80.0, 30.0);
    assert!(!checked.get(), "a press on the description toggles");
    assert_eq!(changes.get(), 2);
    // The info button follows the label, 4px after it.
    click(cx, 70.0, 10.0);
    assert_eq!(
        changes.get(),
        2,
        "a press on the info button does not toggle"
    );
    assert!(settled_tooltip(cx).is_some(), "it pins its help instead");
}

#[gpui::test]
fn a_loading_switch_keeps_focus_but_does_not_toggle(cx: &mut TestAppContext) {
    let (checked, changes) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(0)));
    let cx = mount(
        cx,
        switch(&checked, &changes, |switch| switch.loading(true)),
    );
    click(cx, 10.0, 12.0);
    click(cx, 52.0, 12.0);
    let focused = cx.update(|window, cx| window.focused(cx).is_some());
    assert!(focused, "the track still takes focus");
    press(cx, "space");
    assert_eq!(changes.get(), 0);
}

#[gpui::test]
fn a_spread_switch_ignores_presses_between_its_label_and_track(cx: &mut TestAppContext) {
    let (checked, changes) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(0)));
    let cx = mount(
        cx,
        switch(&checked, &changes, |switch| {
            switch
                .label_position(SwitchLabelPosition::Start)
                .label_spacing(SwitchLabelSpacing::Spread)
                .width(px(300.0))
        }),
    );
    click(cx, 150.0, 12.0);
    assert_eq!(changes.get(), 0, "the space between them is no target");
    // The label comes first; the track sits at the field's far end.
    click(cx, 280.0, 12.0);
    assert!(checked.get());
    click(cx, 4.0, 12.0);
    assert!(!checked.get());
}

#[gpui::test]
fn a_disabled_switch_shows_its_message_on_hover(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        Switch::new("alerts", "Alerts")
            .disabled(true)
            .disabled_message("Turned off for your organization")
            .into_any_element()
    });
    hover(cx, 60.0, 12.0);
    wait(cx, 250);
    assert!(tooltip_surface(cx).is_some(), "the message shows on hover");
}

#[gpui::test]
fn an_enabled_switch_shows_no_disabled_message(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        Switch::new("alerts", "Alerts")
            .disabled_message("Turned off for your organization")
            .into_any_element()
    });
    hover(cx, 60.0, 12.0);
    wait(cx, 250);
    assert!(tooltip_surface(cx).is_none());
}

#[gpui::test]
fn a_switch_reports_focus_and_blur(cx: &mut TestAppContext) {
    let events = Rc::new(RefCell::new(Vec::<&str>::new()));
    let cx = mount(cx, {
        let events = events.clone();
        move || {
            let (focus, blur) = (events.clone(), events.clone());
            Switch::new("wifi", "Wi-Fi")
                .on_focus(move |_, _, _| focus.borrow_mut().push("focus"))
                .on_blur(move |_, _, _| blur.borrow_mut().push("blur"))
                .into_any_element()
        }
    });
    activate(cx);
    click(cx, 10.0, 12.0);
    cx.update(|window, cx| {
        window.blur(cx);
        window.draw(cx).clear(cx);
    });
    assert_eq!(*events.borrow(), ["focus", "blur"]);
}

#[gpui::test]
fn checkbox_reports_the_next_value(cx: &mut TestAppContext) {
    let checked = Rc::new(Cell::new(false));
    let cx = mount(cx, {
        let checked = checked.clone();
        move || {
            let store = checked.clone();
            Checkbox::new("terms", "Accept")
                .checked(checked.get())
                .on_change(move |value, _, _| store.set(*value))
                .into_any_element()
        }
    });

    click(cx, 8.0, 8.0);
    assert!(checked.get());
    press(cx, "space");
    assert!(!checked.get());
}

#[gpui::test]
fn indeterminate_checkbox_reports_checked(cx: &mut TestAppContext) {
    let reported = Rc::new(Cell::new(None));
    let cx = mount(cx, {
        let reported = reported.clone();
        move || {
            let store = reported.clone();
            Checkbox::new("all", "Select all")
                .indeterminate(true)
                .on_change(move |value, _, _| store.set(Some(*value)))
                .into_any_element()
        }
    });

    click(cx, 8.0, 8.0);
    assert_eq!(reported.get(), Some(true));
}

/// A checkbox whose value lives in `checked`, counting its reports in
/// `changes`; `configure` adds the options under test.
fn checkbox(
    checked: &Rc<Cell<bool>>,
    changes: &Rc<Cell<usize>>,
    configure: impl Fn(Checkbox) -> Checkbox + 'static,
) -> impl Fn() -> AnyElement + 'static {
    let (checked, changes) = (checked.clone(), changes.clone());
    move || {
        let (store, changes) = (checked.clone(), changes.clone());
        configure(
            Checkbox::new("terms", "A")
                .checked(checked.get())
                .on_change(move |value, _, _| {
                    store.set(*value);
                    changes.set(changes.get() + 1);
                }),
        )
        .into_any_element()
    }
}

#[gpui::test]
fn a_checkbox_description_toggles_it_but_the_space_past_it_does_not(cx: &mut TestAppContext) {
    let (checked, changes) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(0)));
    let cx = mount(
        cx,
        checkbox(&checked, &changes, |checkbox| {
            checkbox.description("Read them first").width(px(400.0))
        }),
    );
    // The label column starts after the 24px box and its 8px gap; the
    // description is its second line.
    click(cx, 60.0, 30.0);
    assert!(checked.get(), "a press on the description toggles");
    click(cx, 360.0, 20.0);
    assert_eq!(changes.get(), 1, "the field's empty end is no target");
}

#[gpui::test]
fn loading_and_read_only_checkboxes_keep_focus_but_do_not_toggle(cx: &mut TestAppContext) {
    for configure in [
        (|checkbox: Checkbox| checkbox.loading(true)) as fn(Checkbox) -> Checkbox,
        |checkbox| checkbox.read_only(true),
    ] {
        let (checked, changes) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(0)));
        let view = mount(cx, checkbox(&checked, &changes, configure));
        click(view, 8.0, 12.0);
        let focused = view.update(|window, cx| window.focused(cx).is_some());
        assert!(focused, "the box still takes focus");
        press(view, "space");
        assert_eq!(changes.get(), 0);
    }
}

#[gpui::test]
fn a_disabled_checkbox_shows_its_message_on_hover(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        Checkbox::new("alerts", "Alerts")
            .disabled(true)
            .disabled_message("Turned off for your organization")
            .into_any_element()
    });
    hover(cx, 40.0, 12.0);
    wait(cx, 250);
    assert!(tooltip_surface(cx).is_some(), "the message shows on hover");
}

#[gpui::test]
fn a_checkbox_reports_focus_and_blur(cx: &mut TestAppContext) {
    let events = Rc::new(RefCell::new(Vec::<&str>::new()));
    let cx = mount(cx, {
        let events = events.clone();
        move || {
            let (focus, blur) = (events.clone(), events.clone());
            Checkbox::new("terms", "Accept")
                .on_focus(move |_, _, _| focus.borrow_mut().push("focus"))
                .on_blur(move |_, _, _| blur.borrow_mut().push("blur"))
                .into_any_element()
        }
    });
    activate(cx);
    click(cx, 8.0, 12.0);
    cx.update(|window, cx| {
        window.blur(cx);
        window.draw(cx).clear(cx);
    });
    assert_eq!(*events.borrow(), ["focus", "blur"]);
}

#[gpui::test]
fn a_disabled_radio_list_shows_its_message_on_hover(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        RadioList::new("contact", "Contact")
            .label_hidden(true)
            .disabled(true)
            .disabled_message("Set by your organization")
            .item(RadioListItem::new("email", "Email"))
            .into_any_element()
    });
    hover(cx, 40.0, 12.0);
    wait(cx, 250);
    assert!(tooltip_surface(cx).is_some(), "the message shows on hover");
}

#[gpui::test]
fn radio_list_reports_the_picked_value(cx: &mut TestAppContext) {
    let value = Rc::new(RefCell::new(SharedString::from("email")));
    let changes = Rc::new(Cell::new(0));
    let cx = mount(cx, {
        let (value, changes) = (value.clone(), changes.clone());
        move || {
            let (store, changes) = (value.clone(), changes.clone());
            RadioList::new("contact", "Contact")
                .label_hidden(true)
                .value(value.borrow().clone())
                .item(RadioListItem::new("email", "Email"))
                .item(RadioListItem::new("sms", "SMS"))
                .item(RadioListItem::new("push", "Push").disabled(true))
                .on_change(move |picked, _, _| {
                    *store.borrow_mut() = picked.clone();
                    changes.set(changes.get() + 1);
                })
                .into_any_element()
        }
    });

    // Rows are 24px tall with an 8px gap.
    click(cx, 8.0, 44.0);
    assert_eq!(&*value.borrow(), "sms");
    // Picking the selected option, or a disabled one, reports nothing.
    click(cx, 8.0, 44.0);
    click(cx, 8.0, 76.0);
    assert_eq!(changes.get(), 1);

    // The group is one tab stop, entered on the checked radio; the arrow
    // keys move and pick, skipping the disabled option and wrapping.
    cx.update(|window, cx| {
        window.blur(cx);
        window.focus_next(cx);
    });
    press(cx, "space");
    assert_eq!(
        changes.get(),
        1,
        "Space on the checked radio reports nothing"
    );
    press(cx, "down");
    assert_eq!(&*value.borrow(), "email");
    press(cx, "up");
    assert_eq!(&*value.borrow(), "sms");
    assert_eq!(changes.get(), 3);
}
