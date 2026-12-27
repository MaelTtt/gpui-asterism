//! Which layer is over which.

use std::{cell::Cell, rc::Rc};

use gpui_asterism::{
    AnyElement, BottomSheet, Button, Dialog, Drawer, IntoElement, ParentElement as _, Popover,
    Styled as _, TestAppContext, div, px, size,
};

use crate::common::*;

/// An open modal layer with an id of its own and what it holds.
type Modal = fn(&'static str, bool, AnyElement) -> AnyElement;

const PANELS: [(&str, Modal); 2] = [
    ("drawer", |id, open, child| {
        Drawer::new(id, id)
            .has_scrim(false)
            .open(open)
            .child(child)
            .into_any_element()
    }),
    ("sheet", |id, open, child| {
        BottomSheet::new(id, id)
            .has_scrim(false)
            .open(open)
            .child(child)
            .into_any_element()
    }),
];

const MODALS: [(&str, Modal); 3] = [
    ("drawer", |id, open, child| {
        Drawer::new(id, id)
            .open(open)
            .child(child)
            .into_any_element()
    }),
    ("sheet", |id, open, child| {
        BottomSheet::new(id, id)
            .open(open)
            .child(child)
            .into_any_element()
    }),
    ("dialog", |id, open, child| {
        Dialog::new(id)
            .aria_label(id)
            .open(open)
            .child(child)
            .into_any_element()
    }),
];

/// A button that counts its presses and opens what `open` holds.
fn opener(label: &'static str, presses: &Rc<Cell<usize>>, open: &Rc<Cell<bool>>) -> AnyElement {
    let (presses, open) = (presses.clone(), open.clone());
    Button::new(label, label)
        .on_click(move |_, _, _| {
            presses.set(presses.get() + 1);
            open.set(true);
        })
        .into_any_element()
}

#[gpui::test]
fn a_modal_opened_from_a_popover_covers_it(cx: &mut TestAppContext) {
    for (name, modal) in MODALS {
        for inside in [false, true] {
            let open = Rc::new(Cell::new(false));
            let presses = Rc::new(Cell::new(0));
            let cx = mount_in_root(cx, {
                let presses = presses.clone();
                move || {
                    let layer = || modal("modal", open.get(), div().into_any_element());
                    let popover = Popover::new("popover", Button::new("trigger", "Trigger"))
                        .content(
                            div()
                                .child(opener("More", &presses, &open))
                                .children(inside.then(layer)),
                        );
                    div()
                        .p(px(40.0))
                        .child(popover)
                        .children((!inside).then(layer))
                        .into_any_element()
                }
            });
            settle(cx);
            click_label(cx, "Trigger");
            settle_layers(cx);
            let (x, y) = center_of(cx, "More");
            click(cx, x, y);
            assert_eq!(presses.get(), 1, "{name}, in the popover: {inside}");
            wait(cx, 1000);
            settle_layers(cx);
            click(cx, x, y);
            assert_eq!(presses.get(), 1, "{name}, in the popover: {inside}");
        }
    }
}

#[gpui::test]
fn a_modal_opened_from_another_covers_it_wherever_it_is_written(cx: &mut TestAppContext) {
    the_last_opened_covers_the_other(&MODALS, cx);
}

#[gpui::test]
fn a_panel_without_a_scrim_opens_over_the_ones_before_it(cx: &mut TestAppContext) {
    the_last_opened_covers_the_other(&PANELS, cx);
}

fn the_last_opened_covers_the_other(layers: &[(&'static str, Modal)], cx: &mut TestAppContext) {
    for &(first, below) in layers {
        for &(second, above) in layers {
            for before in [false, true] {
                let open = Rc::new(Cell::new(false));
                let presses = Rc::new(Cell::new(0));
                let cx = mount_in_root(cx, {
                    let presses = presses.clone();
                    move || {
                        let above = || {
                            let tall = div().h(px(400.0)).into_any_element();
                            above("above", open.get(), tall)
                        };
                        // Where a sheet reaches as well.
                        let more = opener("More", &presses, &open);
                        let top = if first == "sheet" { 0.0 } else { 280.0 };
                        let low = div().pt(px(top)).child(more).into_any_element();
                        div()
                            .size_full()
                            .children(before.then(above))
                            .child(below("below", true, low))
                            .children((!before).then(above))
                            .into_any_element()
                    }
                });
                cx.simulate_resize(size(px(500.0), px(500.0)));
                settle(cx);
                wait(cx, 1000);
                settle_layers(cx);
                let (x, y) = center_of(cx, "More");
                click(cx, x, y);
                let case = format!("{second} over {first}, written before it: {before}");
                assert_eq!(presses.get(), 1, "{case}");
                wait(cx, 1000);
                settle_layers(cx);
                click(cx, x, y);
                assert_eq!(presses.get(), 1, "{case}");
            }
        }
    }
}
