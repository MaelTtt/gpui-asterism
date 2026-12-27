//! Layers over one another, and the focus they pass on.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui_asterism::{
    AnyElement, BottomSheet, Button, Dialog, Drawer, DropdownMenu, HoverCard, IntoElement,
    MobileNav, Modifiers, ParentElement as _, Popover, Selector, Styled as _, TestAppContext,
    ToastOptions, ToastViewport, Tooltip, Typeahead, VisualTestContext, div, point, px, show_toast,
};

use crate::common::*;

/// The names of [`logged`] blocks in the order they paint.
type PaintLog = Rc<RefCell<Vec<&'static str>>>;

/// A block that writes `name` to `log` when it paints.
fn logged(log: &PaintLog, name: &'static str) -> gpui_asterism::Div {
    let log = log.clone();
    div().size(px(20.0)).child(
        gpui_asterism::canvas(|_, _, _| {}, move |_, (), _, _| log.borrow_mut().push(name))
            .size_full(),
    )
}

/// The order the blocks paint in, once every layer has opened.
fn painted_order(cx: &mut VisualTestContext, log: &PaintLog) -> Vec<&'static str> {
    for _ in 0..3 {
        cx.update(|window, cx| window.draw(cx).clear(cx));
        wait(cx, 1_000);
    }
    log.borrow_mut().clear();
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
    log.borrow().clone()
}

#[gpui::test]
fn layers_opened_in_a_dialog_paint_over_it(cx: &mut TestAppContext) {
    fn popover(content: impl IntoElement) -> AnyElement {
        Popover::new("popover", Button::new("go", "Go"))
            .content(content)
            .open(true)
            .into_any_element()
    }
    type Layer = fn(&PaintLog) -> AnyElement;
    let layers: [(&[&str], Layer); 5] = [
        (&["dialog", "tooltip"], |log| {
            Tooltip::new("tip", Button::new("go", "Go"))
                .content(logged(log, "tooltip"))
                .open(true)
                .into_any_element()
        }),
        (&["dialog", "hover card"], |log| {
            HoverCard::new("card", Button::new("go", "Go"))
                .content(logged(log, "hover card"))
                .open(true)
                .into_any_element()
        }),
        (&["dialog", "popover"], |log| {
            popover(logged(log, "popover"))
        }),
        (&["dialog", "popover", "tooltip"], |log| {
            popover(
                Tooltip::new("tip", logged(log, "popover"))
                    .content(logged(log, "tooltip"))
                    .open(true),
            )
        }),
        (&["dialog", "popover", "inner dialog"], |log| {
            let inner = Dialog::new("inner").open(true);
            popover(
                div()
                    .child(logged(log, "popover"))
                    .child(inner.child(logged(log, "inner dialog"))),
            )
        }),
    ];
    for (expected, layer) in layers {
        let log = PaintLog::default();
        let cx = mount_in_root(cx, {
            let log = log.clone();
            move || {
                Dialog::new("dialog")
                    .open(true)
                    .child(logged(&log, "dialog"))
                    .child(layer(&log))
                    .into_any_element()
            }
        });
        assert_eq!(painted_order(cx, &log), expected);
    }
}

/// An element that writes down the text style it is laid out in.
struct Styles(Rc<RefCell<Option<gpui::TextStyle>>>);

impl gpui::Element for Styles {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<gpui::ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        window: &mut gpui::Window,
        cx: &mut gpui::App,
    ) -> (gpui::LayoutId, ()) {
        *self.0.borrow_mut() = Some(window.text_style());
        (window.request_layout(gpui::Style::default(), [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        _: gpui::Bounds<gpui::Pixels>,
        (): &mut (),
        _: &mut gpui::Window,
        _: &mut gpui::App,
    ) {
    }

    fn paint(
        &mut self,
        _: Option<&gpui::GlobalElementId>,
        _: Option<&gpui::InspectorElementId>,
        _: gpui::Bounds<gpui::Pixels>,
        (): &mut (),
        (): &mut (),
        _: &mut gpui::Window,
        _: &mut gpui::App,
    ) {
    }
}

/// Astryx's `layerTextReset`: what a layer opens from does not style it.
#[gpui::test]
fn a_layer_has_body_text_whatever_is_around_it(cx: &mut TestAppContext) {
    type Layer = fn(Styles) -> AnyElement;
    let layers: [(&str, Layer); 8] = [
        ("tooltip", |styles| {
            Tooltip::new("tip", Button::new("go", "Go"))
                .content(styles)
                .open(true)
                .into_any_element()
        }),
        ("hover card", |styles| {
            HoverCard::new("card", Button::new("go", "Go"))
                .content(styles)
                .open(true)
                .into_any_element()
        }),
        ("popover", |styles| {
            Popover::new("popover", Button::new("go", "Go"))
                .content(styles)
                .open(true)
                .into_any_element()
        }),
        ("menu", |styles| {
            DropdownMenu::new("menu")
                .trigger(Button::new("go", "Go"))
                .child(gpui_asterism::DropdownMenuItem::new("Copy"))
                .header(styles)
                .open(true)
                .into_any_element()
        }),
        ("dialog", |styles| {
            Dialog::new("dialog")
                .open(true)
                .child(styles)
                .into_any_element()
        }),
        ("drawer", |styles| {
            Drawer::new("drawer", "Drawer")
                .open(true)
                .child(styles)
                .into_any_element()
        }),
        ("bottom sheet", |styles| {
            BottomSheet::new("sheet", "Sheet")
                .open(true)
                .child(styles)
                .into_any_element()
        }),
        ("mobile nav", |styles| {
            MobileNav::new("nav")
                .open(true)
                .child(styles)
                .into_any_element()
        }),
    ];
    let mut leaks = Vec::new();
    for (name, layer) in layers {
        let style_in =
            |cx: &mut TestAppContext, around: fn(gpui_asterism::Div) -> gpui_asterism::Div| {
                let seen = Rc::new(RefCell::new(None));
                let cx = mount_in_root(cx, {
                    let seen = seen.clone();
                    move || {
                        let layer = layer(Styles(seen.clone()));
                        around(div())
                            .text_color(gpui_asterism::red())
                            .child(layer)
                            .into_any_element()
                    }
                });
                settle_layers(cx);
                let style: Option<gpui::TextStyle> = seen.take();
                style.unwrap_or_else(|| panic!("the {name} shows"))
            };
        let plain = style_in(cx, |around| around);
        let styled = style_in(cx, |around| {
            around
                .font_family("JetBrains Mono")
                .font_weight(gpui_asterism::FontWeight::BOLD)
                .text_size(px(30.0))
                .line_height(px(50.0))
                .italic()
                .whitespace_nowrap()
        });
        if styled != plain {
            leaks.push(name);
        }
        if plain.color == gpui_asterism::red() {
            leaks.push(name);
        }
    }
    assert!(leaks.is_empty(), "styled by what is around: {leaks:?}");
}

/// The size of the open tooltip, and how many lines its text is struck with.
fn long_tooltip(
    cx: &mut TestAppContext,
    around: fn(gpui_asterism::Div) -> gpui_asterism::Div,
) -> (gpui::Size<gpui::ScaledPixels>, usize) {
    let cx = mount_in_root(cx, move || {
        let content = "The older ships are still waiting in the harbor for the tide to turn";
        around(div())
            .child(
                Tooltip::new("tip", div().size(px(20.0)))
                    .content(content)
                    .open(true),
            )
            .into_any_element()
    });
    settle_layers(cx);
    cx.update(|window, cx| {
        let inverted = gpui_asterism::ActiveTheme::tokens(cx)
            .color
            .background_inverted;
        let scene = window.rendered_scene();
        let surface = scene.quads.iter().find(|quad| {
            quad.background == gpui_asterism::ColorExt::hsla(inverted).into()
                && quad.bounds.size.height.0 > 0.0
        });
        let struck = scene
            .underlines
            .iter()
            .filter(|line| line.thickness.0 > 0.0);
        (surface.expect("a tooltip").bounds.size, struck.count())
    })
}

#[gpui::test]
fn a_tooltip_wraps_in_a_cut_and_struck_line(cx: &mut TestAppContext) {
    let (plain, _) = long_tooltip(cx, |around| around);
    let (cut, _) = long_tooltip(cx, gpui_asterism::Styled::truncate);
    assert_eq!(cut, plain);
    let (_, struck) = long_tooltip(cx, |around| around.truncate().line_through());
    assert_eq!(struck, 0);
}

/// A card whose button has focus stays while keys are pressed, and gives
/// focus to its trigger as it closes.
#[gpui::test]
fn a_hover_card_keeps_focus_through_keys_and_gives_it_back(cx: &mut TestAppContext) {
    let cx = mount_in_root(cx, || {
        // The trigger is at the window's corner, where a frame drawn between
        // two moves puts a test's pointer.
        div()
            .child(
                HoverCard::new("card", Button::new("trigger", "Profile"))
                    .placement(gpui_asterism::PopoverPlacement::Below)
                    .content(Button::new("follow", "Follow")),
            )
            .child(Button::new("after", "After"))
            .into_any_element()
    });
    activate(cx);
    let rest = |cx: &mut VisualTestContext| {
        for _ in 0..3 {
            wait(cx, 500);
            settle(cx);
        }
    };
    let click_follow = |cx: &mut VisualTestContext| {
        let (x, y) = center_of_label(cx, "Profile");
        hover(cx, x, y);
        rest(cx);
        let (x, y) = center_of_label(cx, "Follow");
        hover(cx, x, y);
        click(cx, x, y);
        assert_eq!(focused_label(cx).as_deref(), Some("Follow"));
    };
    click_follow(cx);
    press_settled(cx, "left");
    rest(cx);
    assert_eq!(focused_label(cx).as_deref(), Some("Follow"));
    press_settled(cx, "escape");
    rest(cx);
    assert_eq!(nodes_with_role(cx, "Button").len(), 2, "it is closed");
    assert_eq!(focused_label(cx).as_deref(), Some("Profile"));

    cx.simulate_mouse_move(point(px(290.0), px(290.0)), None, Modifiers::default());
    click_follow(cx);
    // No frame is drawn before the card has gone.
    cx.simulate_mouse_move(point(px(290.0), px(290.0)), None, Modifiers::default());
    wait(cx, 100);
    wait(cx, 200);
    assert_eq!(nodes_with_role(cx, "Button").len(), 2, "the pointer left");
    assert_eq!(focused_label(cx).as_deref(), Some("Profile"));
}

/// A hover card its owner closes, by a button of its own or by turning it
/// off, gives focus back to its trigger too, and leaves it elsewhere.
#[gpui::test]
fn a_hover_card_closed_by_its_owner_gives_focus_back(cx: &mut TestAppContext) {
    let open = Rc::new(Cell::new(true));
    let enabled = Rc::new(Cell::new(true));
    let cx = mount_in_root(cx, {
        let open = open.clone();
        move || {
            let close = open.clone();
            let disable = enabled.clone();
            div()
                .child(
                    HoverCard::new("card", Button::new("trigger", "Profile"))
                        .placement(gpui_asterism::PopoverPlacement::Below)
                        .open(open.get())
                        .content(Button::new("done", "Done").on_click(move |_, window, _| {
                            close.set(false);
                            window.refresh();
                        })),
                )
                .child(div().h(px(80.0)))
                .child(
                    HoverCard::new("other", Button::new("team", "Team"))
                        .placement(gpui_asterism::PopoverPlacement::Below)
                        .default_open(true)
                        .enabled(enabled.get())
                        .content(Button::new("off", "Off").on_click(move |_, window, _| {
                            disable.set(false);
                            window.refresh();
                        })),
                )
                .into_any_element()
        }
    });
    activate(cx);
    settle(cx);
    wait(cx, 500);
    settle(cx);
    for (button, trigger) in [("Done", "Profile"), ("Off", "Team")] {
        let (x, y) = center_of_label(cx, button);
        click(cx, x, y);
        settle(cx);
        assert_eq!(focused_label(cx).as_deref(), Some(trigger));
    }
    assert_eq!(nodes_with_role(cx, "Button").len(), 2, "both are closed");

    open.set(true);
    cx.update(|window, _| window.refresh());
    settle(cx);
    open.set(false);
    cx.update(|window, _| window.refresh());
    settle(cx);
    assert_eq!(
        focused_label(cx).as_deref(),
        Some("Team"),
        "focus was not in it"
    );
}

#[gpui::test]
fn a_dialog_paints_over_the_page_layers_but_under_toasts(cx: &mut TestAppContext) {
    let log = PaintLog::default();
    let cx = mount_in_root(cx, {
        let log = log.clone();
        move || {
            div()
                .child(ToastViewport::new())
                .child(
                    Dialog::new("dialog")
                        .open(true)
                        .child(logged(&log, "dialog")),
                )
                .child(
                    HoverCard::new("card", Button::new("go", "Go"))
                        .content(logged(&log, "page card"))
                        .open(true),
                )
                .into_any_element()
        }
    });
    let toast = ToastOptions::new("Saved").end_content({
        let log = log.clone();
        move |_, _| {
            Tooltip::new("toast-tip", logged(&log, "toast"))
                .content(logged(&log, "toast tooltip"))
                .open(true)
                .into_any_element()
        }
    });
    cx.update(|_, cx| show_toast(toast, cx));
    assert_eq!(
        painted_order(cx, &log),
        ["page card", "dialog", "toast", "toast tooltip"]
    );
}

/// What a click opened gives focus to the control clicked as a key closes it,
/// wherever focus was before.
#[gpui::test]
fn a_key_closes_what_a_click_opened_and_focuses_its_trigger(cx: &mut TestAppContext) {
    let build: [(&str, fn() -> AnyElement); 5] = [
        ("menu", || {
            DropdownMenu::new("field")
                .trigger(Button::new("open", "Field"))
                .child(gpui_asterism::DropdownMenuItem::new("Rename"))
                .into_any_element()
        }),
        ("selector", || {
            Selector::new("field", "Field")
                .options(["Apple", "Pear"])
                .into_any_element()
        }),
        ("searched selector", || {
            Selector::new("field", "Field")
                .options(["Apple", "Pear"])
                .has_search(true)
                .into_any_element()
        }),
        ("multi-selector", || {
            gpui_asterism::MultiSelector::new("field", "Field")
                .options(["Apple", "Pear"])
                .into_any_element()
        }),
        ("popover", || {
            gpui_asterism::Popover::new("field", Button::new("open", "Field"))
                .content(Button::new("inside", "Inside"))
                .into_any_element()
        }),
    ];
    let which = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, {
        let which = which.clone();
        move || {
            div()
                .child(div().h(px(60.0)).child(build[which.get()].1()))
                .child(Button::new("other", "Other"))
                .into_any_element()
        }
    });
    activate(cx);
    for (index, (name, _)) in build.iter().enumerate() {
        for focus_before in [false, true] {
            which.set(index);
            cx.update(|window, cx| {
                window.blur(cx);
                window.refresh();
            });
            settle(cx);
            if focus_before {
                click_label(cx, "Other");
            }
            // The selectors' triggers are below their labels.
            let y = if name.contains("select") { 45.0 } else { 15.0 };
            click(cx, 30.0, y);
            wait(cx, 500);
            settle(cx);
            press_settled(cx, "escape");
            assert_eq!(
                focused_node(cx).as_deref(),
                Some("Field"),
                "{name}, with focus elsewhere before: {focus_before}"
            );
        }
    }
}

#[gpui::test]
fn tab_leaves_an_open_list_and_closes_it(cx: &mut TestAppContext) {
    fn fruit() -> Vec<gpui_asterism::SearchableItem> {
        ["Apple", "Pear"]
            .map(|name| gpui_asterism::SearchableItem::new(name, name))
            .into()
    }
    let build: [(&str, &str, fn() -> AnyElement); 4] = [
        ("selector", "Other", || {
            Selector::new("field", "Field")
                .options(["Apple", "Pear"])
                .into_any_element()
        }),
        ("multi-selector", "Other", || {
            gpui_asterism::MultiSelector::new("field", "Field")
                .options(["Apple", "Pear"])
                .into_any_element()
        }),
        ("typeahead", "Other", || {
            Typeahead::new("field", "Field", fruit())
                .has_entries_on_focus(true)
                .into_any_element()
        }),
        // Focus stays on the clear button as the value replaces its text.
        ("typeahead with a value", "Clear selection", || {
            Typeahead::new("field", "Field", fruit())
                .has_entries_on_focus(true)
                .value(fruit().remove(0))
                .into_any_element()
        }),
    ];
    let which = Rc::new(Cell::new(0));
    let cx = mount_in_root(cx, {
        let which = which.clone();
        move || {
            div()
                .child(div().h(px(60.0)).child(build[which.get()].2()))
                .child(Button::new("other", "Other"))
                .into_any_element()
        }
    });
    activate(cx);
    for (index, (name, next, _)) in build.iter().enumerate() {
        which.set(index);
        cx.update(|window, cx| {
            window.blur(cx);
            window.refresh();
        });
        settle(cx);
        click(cx, 60.0, 45.0);
        wait(cx, 500);
        settle(cx);
        press_settled(cx, "down");
        assert_eq!(nodes_with_role(cx, "ListBox").len(), 1, "{name}");
        press_settled(cx, "tab");
        wait(cx, 500);
        settle(cx);
        assert_eq!(nodes_with_role(cx, "ListBox").len(), 0, "{name}");
        assert_eq!(focused_node(cx).as_deref(), Some(*next), "{name}");
    }
}
