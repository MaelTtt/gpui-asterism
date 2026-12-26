//! What the form fields share: labels, statuses, groups, forms.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui_asterism::{
    ActiveTheme as _, AnyElement, Button, ColorExt as _, ComplexSelector, DateInput,
    DateRangeInput, DateTimeInput, FieldStatus, FieldStatusPlacement, FieldStatusVariant,
    FileInput, FormLayout, FormLayoutDirection, InputGroup, InputGroupText, InputStatus,
    InputStatusType, IntoElement, Modifiers, MouseButton, MultiSelector, NumberInput,
    ParentElement as _, PowerSearch, PowerSearchConfig, PowerSearchField, RadioList, RadioListItem,
    SearchableItem, Selector, SharedString, Slider, Styled as _, TestAppContext, TextArea,
    TextInput, TimeInput, Tokenizer, Typeahead, VisualTestContext, div, point, px,
    test::TestQueryExt as _,
};

use crate::common::*;

#[gpui::test]
fn a_field_status_tucks_under_the_control_above_unless_detached(cx: &mut TestAppContext) {
    let variant = Rc::new(Cell::new(FieldStatusPlacement::Attached));
    let cx = mount(cx, {
        let variant = variant.clone();
        move || {
            div()
                .flex()
                .flex_col()
                .child(div().h(px(32.0)))
                .child(
                    FieldStatus::new(InputStatusType::Error, "This field is required")
                        .placement(variant.get()),
                )
                .into_any_element()
        }
    });
    // The status box: the only quads below the page's top edge.
    let status_box = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let scale = window.scale_factor();
            // GPUI may paint the box in pieces with the same bounds; the
            // rounded ones carry its corners.
            window
                .rendered_scene()
                .quads
                .iter()
                .filter(|q| q.bounds.origin.y.0 > 0.0)
                .map(|q| {
                    (
                        q.bounds.origin.y.0 / scale,
                        q.corner_radii.top_left.0 / scale,
                        q.corner_radii.bottom_left.0 / scale,
                    )
                })
                .reduce(|a, b| (a.0, a.1.max(b.1), a.2.max(b.2)))
                .expect("a status box")
        })
    };
    let (overlap, gap, radius) = cx.update(|_, cx| {
        let t = cx.tokens();
        (t.space.s1_5, t.space.s1, t.radius.element)
    });
    assert!(radius > 0.0);
    // Attached, it reaches up behind the control, with only its lower
    // corners rounded; detached, it sits a step below, rounded all around.
    assert_eq!(status_box(cx), (32.0 - overlap, 0.0, radius));
    variant.set(FieldStatusPlacement::Detached);
    assert_eq!(status_box(cx), (32.0 + gap, radius, radius));
}

/// Where the bordered boxes a form paints (its fields' frames) start.
fn form_frames(cx: &mut VisualTestContext) -> Vec<(f32, f32)> {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        let mut frames: Vec<(f32, f32)> = window
            .rendered_scene()
            .quads
            .iter()
            .filter(|q| q.border_widths.left.0 > 0.0)
            .map(|q| (q.bounds.origin.x.0 / scale, q.bounds.origin.y.0 / scale))
            .collect();
        frames.dedup();
        frames
    })
}

#[gpui::test]
fn a_horizontal_labels_form_lines_its_controls_up_past_the_widest_label(cx: &mut TestAppContext) {
    let direction = Rc::new(Cell::new(FormLayoutDirection::HorizontalLabels));
    let cx = mount(cx, {
        let direction = direction.clone();
        move || {
            FormLayout::new("form")
                .direction(direction.get())
                .child(TextInput::new("name", "Name"))
                .child(TextInput::new("address", "Mailing address"))
                .into_any_element()
        }
    });
    let frames = form_frames(cx);
    assert_eq!(frames.len(), 2, "{frames:?}");
    let (name, address) = (frames[0], frames[1]);
    assert_eq!(name.0, address.0, "one column for both controls");
    assert!(name.0 > 100.0, "past the longer label: {name:?}");
    assert!(address.1 > name.1);

    direction.set(FormLayoutDirection::Vertical);
    let frames = form_frames(cx);
    assert!(
        frames.iter().all(|f| f.0 == 0.0),
        "labels above: {frames:?}"
    );
}

#[gpui::test]
fn a_narrow_horizontal_labels_form_wraps_its_labels_before_it_narrows_an_input(
    cx: &mut TestAppContext,
) {
    let width = Rc::new(Cell::new(900.0));
    let cx = mount(cx, {
        let width = width.clone();
        move || {
            div()
                .w(px(width.get()))
                .child(
                    FormLayout::new("form")
                        .direction(FormLayoutDirection::HorizontalLabels)
                        .child(TextInput::new("name", "Name"))
                        .child(TextInput::new("address", "Mailing address")),
                )
                .into_any_element()
        }
    });
    let wide = form_frames(cx)[0].0;
    // Room for the longer label on one line, and less than an input's least
    // width beside it.
    width.set(wide + 100.0);
    let frames = form_frames(cx);
    assert!(
        frames[0].0 < wide - 1.0,
        "the label wraps: {frames:?}, {wide} with room"
    );
    assert_eq!(frames[0].0, frames[1].0, "still one column");
}

#[gpui::test]
fn a_horizontal_labels_form_is_no_wider_for_what_wraps_in_it(cx: &mut TestAppContext) {
    let tile = gpui::red();
    let cx = mount(cx, move || {
        div()
            .w(px(500.0))
            .child(
                FormLayout::new("form")
                    .direction(FormLayoutDirection::HorizontalLabels)
                    .child(
                        TextInput::new("name", "Name")
                            .description("As it is on the letters we send you. ".repeat(6))
                            .status(InputStatus::error("This is not a name we know. ".repeat(6))),
                    )
                    .child(
                        RadioList::new("contact", "Contact").item(RadioListItem::new(
                            "email",
                            "Write to the address of my account. ".repeat(6),
                        )),
                    )
                    .child(div().h(px(20.0)).bg(tile)),
            )
            .into_any_element()
    });
    let (frame, row) = cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        let across = |q: &gpui::Quad| {
            let (x, width) = (q.bounds.origin.x.0 / scale, q.bounds.size.width.0 / scale);
            (x, x + width)
        };
        let quads = &window.rendered_scene().quads;
        let frame = quads.iter().find(|q| q.border_widths.left.0 > 0.0);
        let row = quads.iter().find(|q| q.background == tile.into());
        (across(frame.unwrap()), across(row.unwrap()))
    });
    assert!(frame.0 > 0.0 && frame.1 == 500.0, "the input: {frame:?}");
    assert_eq!(row, (0.0, 500.0), "what is no field takes a whole row");
}

#[gpui::test]
fn a_focused_group_input_keeps_its_border_over_the_next_member(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        InputGroup::new("price", "Price")
            .label_hidden(true)
            .child(InputGroupText::new("$"))
            .child(TextInput::new("amount", "Amount").value("42"))
            .child(InputGroupText::new("USD"))
            .into_any_element()
    });
    cx.update(|window, cx| window.focus_next(cx));
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let accent = cx.tokens().color.accent.hsla();
        // GPUI paints a square border as a strip along each side.
        let strips: Vec<_> = window
            .rendered_scene()
            .quads
            .iter()
            .map(|q| {
                let color = q.background.as_solid().unwrap_or_default();
                (q.order, q.bounds.intersect(&q.content_mask.bounds), color)
            })
            .collect();
        let end = strips
            .iter()
            .filter(|(_, _, color)| *color == accent)
            .max_by(|a, b| a.1.left().0.total_cmp(&b.1.left().0))
            .expect("the focused input's end border");
        let over: Vec<_> = strips
            .iter()
            .filter(|(_, strip, _)| strip.contains(&end.1.center()))
            .collect();
        assert!(over.len() > 1, "the next cell starts on that border");
        let top = over.iter().max_by_key(|(order, ..)| *order).unwrap();
        assert_eq!(top.2, accent, "{over:?}");
    });
}

#[gpui::test]
fn tab_goes_through_a_group_in_order(cx: &mut TestAppContext) {
    let typed = Rc::new(RefCell::new(Vec::new()));
    let record = typed.clone();
    let cx = mount(cx, move || {
        let input = |id: &'static str| {
            let record = record.clone();
            TextInput::new(id, id).on_change(move |_, _, _| record.borrow_mut().push(id))
        };
        div()
            .child(
                InputGroup::new("range", "Range")
                    .child(input("from"))
                    .child(input("to")),
            )
            .child(input("after"))
            .into_any_element()
    });
    // Focused, an input paints its border over the row, which must not move
    // it to the end of the Tab order.
    for _ in 0..3 {
        cx.update(|window, cx| {
            window.focus_next(cx);
            window.draw(cx).clear(cx);
        });
        cx.simulate_input("1");
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
    assert_eq!(*typed.borrow(), ["from", "to", "after"]);
}

#[gpui::test]
fn an_input_group_joins_its_members_into_one_row(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        InputGroup::new("price", "Price")
            .label_hidden(true)
            .child(InputGroupText::new("$"))
            .child(TextInput::new("amount", "Amount").value("42"))
            .into_any_element()
    });
    // The bordered boxes: the text cell and the input's frame, with their
    // left edge, width and top-left and top-right corners.
    let boxes = cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        let mut boxes: Vec<[f32; 4]> = Vec::new();
        for q in &window.rendered_scene().quads {
            if q.border_widths.left.0 == 0.0 {
                continue;
            }
            let found = [
                q.bounds.origin.x.0 / scale,
                q.bounds.size.width.0 / scale,
                q.corner_radii.top_left.0 / scale,
                q.corner_radii.top_right.0 / scale,
            ];
            // GPUI may paint one box in pieces with the same bounds.
            match boxes.iter_mut().find(|b| b[..2] == found[..2]) {
                Some(b) => (b[2], b[3]) = (b[2].max(found[2]), b[3].max(found[3])),
                None => boxes.push(found),
            }
        }
        boxes
    });
    let (border, radius) =
        cx.update(|_, cx| (cx.tokens().size.border_width, cx.tokens().radius.element));
    assert_eq!(boxes.len(), 2, "{boxes:?}");
    let (cell, input) = (boxes[0], boxes[1]);
    assert_eq!(cell[0], 0.0);
    assert_eq!(
        input[0],
        cell[0] + cell[1] - border,
        "the input overlaps the cell's border"
    );
    assert_eq!(
        [cell[2], cell[3]],
        [radius, 0.0],
        "the cell rounds the start only"
    );
    assert_eq!(
        [input[2], input[3]],
        [0.0, radius],
        "the input rounds the end only"
    );
    assert_eq!(input[0] + input[1], 300.0, "the input takes the free width");
}

/// The bordered boxes, top to bottom, as (x, y, width, height) in logical
/// pixels: the fields' frames.
fn field_frames(cx: &mut VisualTestContext) -> Vec<(f32, f32, f32, f32)> {
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        let scale = window.scale_factor();
        let mut frames: Vec<_> = window
            .rendered_scene()
            .quads
            .iter()
            .filter(|q| q.border_widths.top.0 > 0.0)
            .map(|q| {
                let b = q.bounds;
                (
                    b.origin.x.0 / scale,
                    b.origin.y.0 / scale,
                    b.size.width.0 / scale,
                    b.size.height.0 / scale,
                )
            })
            .collect();
        frames.sort_by(|a, b| a.1.total_cmp(&b.1));
        // A border paints as several tiles over the same box.
        frames.dedup();
        frames
    })
}

/// Drag a text area's grip, inside its frame's bottom-right corner, by `dy`.
fn drag_grip(cx: &mut VisualTestContext, (x, y, w, h): (f32, f32, f32, f32), dy: f32) {
    let left = MouseButton::Left;
    let start = point(px(x + w - 6.0), px(y + h - 6.0));
    cx.simulate_mouse_down(start, left, Modifiers::default());
    cx.simulate_mouse_move(
        start + point(px(0.0), px(dy / 2.0)),
        left,
        Modifiers::default(),
    );
    cx.simulate_mouse_move(start + point(px(0.0), px(dy)), left, Modifiers::default());
    cx.simulate_mouse_up(start + point(px(0.0), px(dy)), left, Modifiers::default());
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

#[gpui::test]
fn text_area_grip_drags_only_its_own_height_down_to_one_row(cx: &mut TestAppContext) {
    let cx = mount(cx, || {
        div()
            .flex()
            .flex_col()
            .child(TextArea::new("notes", "Notes").rows(2))
            .child(TextArea::new("bio", "Bio").rows(2))
            .into_any_element()
    });
    let before = field_frames(cx);
    assert_eq!(before.len(), 2, "{before:?}");
    let line = cx.update(|_, cx| cx.tokens().text.body.line_height());

    drag_grip(cx, before[1], 30.0);
    let taller = field_frames(cx);
    assert!(
        (taller[1].3 - (before[1].3 + 30.0)).abs() < 0.5,
        "{taller:?} from {before:?}"
    );
    assert_eq!(taller[0], before[0], "the other field keeps its height");

    // Dragged far up, the field keeps a single row.
    drag_grip(cx, taller[1], -200.0);
    let shortest = field_frames(cx);
    assert!(
        (shortest[1].3 - (before[1].3 - line)).abs() < 0.5,
        "{shortest:?}: one row less than two rows ({before:?})"
    );
    // The height survives a re-render.
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(field_frames(cx), shortest);
}

/// A field's label tooltip is a Tab stop before its control, with a
/// visible label or a hidden one, and leaving it for the control closes it.
#[gpui::test]
fn label_tooltip_comes_before_the_control(cx: &mut TestAppContext) {
    for hidden in [false, true] {
        let value = Rc::new(RefCell::new(SharedString::default()));
        let reported = Rc::new(RefCell::new(Vec::new()));
        let input = text_input(&value, &reported, true, move |input| {
            input
                .label_hidden(hidden)
                .label_tooltip("Shown to editors only")
        });
        let cx = mount_in_root(cx, input);
        activate(cx);
        press(cx, "tab");
        assert!(
            settled_tooltip(cx).is_some(),
            "hidden {hidden}: the first Tab reaches the info tip"
        );
        press(cx, "enter");
        assert!(
            settled_tooltip(cx).is_some(),
            "hidden {hidden}: Enter pins it"
        );

        press(cx, "tab");
        wait(cx, 200);
        assert!(
            settled_tooltip(cx).is_none(),
            "hidden {hidden}: moving on to the control closes it"
        );
        cx.simulate_input("a");
        assert_eq!(
            *reported.borrow(),
            ["a"],
            "hidden {hidden}: the control has focus"
        );
    }
}

/// Where a field's label and the description under it are, at the window's
/// top-left corner.
const LABEL_AND_DESCRIPTION: [(f32, f32); 2] = [(10.0, 10.0), (10.0, 30.0)];

#[gpui::test]
fn pressing_a_label_or_description_focuses_the_text_field(cx: &mut TestAppContext) {
    let fields: [fn() -> AnyElement; 5] = [
        || {
            TextArea::new("notes", "Notes")
                .description("Help")
                .into_any_element()
        },
        || {
            NumberInput::new("seats", "Seats")
                .description("Help")
                .into_any_element()
        },
        || {
            TimeInput::new("at", "At")
                .description("Help")
                .into_any_element()
        },
        || {
            let people = [SearchableItem::new("ada", "Ada")];
            Typeahead::new("lead", "Lead", people)
                .description("Help")
                .into_any_element()
        },
        || {
            let people = [SearchableItem::new("ada", "Ada")];
            Tokenizer::new("team", "Team", people)
                .description("Help")
                .into_any_element()
        },
    ];
    for (index, field) in fields.into_iter().enumerate() {
        for (x, y) in LABEL_AND_DESCRIPTION {
            let cx = mount_in_root(cx, field);
            activate(cx);
            click(cx, x, y);
            assert!(
                cx.update(|window, cx| window.focused(cx).is_some()),
                "field {index} at {y}"
            );
        }
    }

    for (x, y) in LABEL_AND_DESCRIPTION {
        let value = Rc::new(RefCell::new(SharedString::default()));
        let reported = Rc::new(RefCell::new(Vec::new()));
        let input = text_input(&value, &reported, true, |input| input.description("Help"));
        let cx = mount_in_root(cx, input);
        activate(cx);
        click(cx, x, y);
        cx.simulate_input("a");
        assert_eq!(*reported.borrow(), ["a"], "at {y}");
    }
}

#[gpui::test]
fn pressing_a_label_opens_what_its_control_opens(cx: &mut TestAppContext) {
    let fields: [(&str, fn() -> AnyElement); 6] = [
        ("selector", || {
            Selector::new("fruit", "Fruit")
                .options(["Apple", "Pear"])
                .description("Help")
                .into_any_element()
        }),
        ("multi selector", || {
            MultiSelector::new("teams", "Teams")
                .options(["Web", "Sales"])
                .description("Help")
                .into_any_element()
        }),
        ("complex selector", || {
            gpui_asterism::ComplexSelector::new("berth", "Berth")
                .content(|_, _, _| Button::new("take", "Take").into_any_element())
                .description("Help")
                .into_any_element()
        }),
        ("date", || {
            DateInput::new("due", "Due")
                .description("Help")
                .into_any_element()
        }),
        ("date range", || {
            DateRangeInput::new("stay", "Stay")
                .description("Help")
                .into_any_element()
        }),
        ("date and time", || {
            DateTimeInput::new("start", "Start")
                .description("Help")
                .into_any_element()
        }),
    ];
    for (name, field) in fields {
        for (x, y) in LABEL_AND_DESCRIPTION {
            let cx = mount_in_root(cx, field);
            activate(cx);
            assert_eq!(open_layers(cx), 0, "{name}");
            click(cx, x, y);
            settle_layers(cx);
            assert_ne!(open_layers(cx), 0, "{name}: a press at {y} opens it");
            click(cx, x, y);
            settle_layers(cx);
            assert_eq!(open_layers(cx), 0, "{name}: another at {y} closes it");
            assert!(
                cx.update(|window, cx| window.focused(cx).is_some()),
                "{name}: it keeps the focus"
            );
            click(cx, x, y);
            settle_layers(cx);
            assert_ne!(open_layers(cx), 0, "{name}: a third at {y} opens it");
        }
    }
}

#[gpui::test]
fn pressing_a_file_inputs_label_opens_the_dialog(cx: &mut TestAppContext) {
    let cx = mount(cx, || FileInput::new("cv", "Resume").into_any_element());
    click(cx, 10.0, 10.0);
    assert!(cx.did_prompt_for_paths());
}

#[gpui::test]
fn pressing_the_label_of_a_disabled_field_or_a_group_does_nothing(cx: &mut TestAppContext) {
    let fields: [(&str, fn() -> AnyElement); 4] = [
        ("disabled input", || {
            TextInput::new("name", "Name")
                .disabled(true)
                .description("Help")
                .into_any_element()
        }),
        ("disabled selector", || {
            Selector::new("fruit", "Fruit")
                .options(["Apple", "Pear"])
                .disabled(true)
                .description("Help")
                .into_any_element()
        }),
        ("slider", || {
            Slider::new("volume", "Volume")
                .value(20.0)
                .description("Help")
                .into_any_element()
        }),
        ("group", || {
            InputGroup::new("price", "Price")
                .child(TextInput::new("amount", "Amount"))
                .description("Help")
                .into_any_element()
        }),
    ];
    for (name, field) in fields {
        for (x, y) in LABEL_AND_DESCRIPTION {
            let cx = mount_in_root(cx, field);
            activate(cx);
            click(cx, x, y);
            settle_layers(cx);
            assert_eq!(open_layers(cx), 0, "{name}");
            assert!(
                cx.update(|window, cx| window.focused(cx).is_none()),
                "{name} at {y}"
            );
        }
    }
}

#[gpui::test]
fn tab_reaches_a_disabled_field_that_says_why(cx: &mut TestAppContext) {
    const WHY: &str = "Only editors can change this";
    type Field = fn() -> AnyElement;
    macro_rules! field {
        ($field:expr) => {
            || {
                $field
                    .disabled(true)
                    .disabled_message(WHY)
                    .into_any_element()
            }
        };
    }
    fn people() -> [SearchableItem; 1] {
        [SearchableItem::new("ada", "Ada")]
    }
    let fields: [(&str, Field); 15] = [
        ("Typeahead", field!(Typeahead::new("f", "F", people()))),
        ("Tokenizer", field!(Tokenizer::new("f", "F", people()))),
        ("FileInput", field!(FileInput::new("f", "F"))),
        ("ComplexSelector", field!(ComplexSelector::new("f", "F"))),
        (
            "PowerSearch",
            field!(PowerSearch::new(
                "f",
                PowerSearchConfig::new([PowerSearchField::string("name", "Name")])
            )),
        ),
        ("TextInput", field!(TextInput::new("f", "F"))),
        ("TextArea", field!(TextArea::new("f", "F"))),
        ("NumberInput", field!(NumberInput::new("f", "F"))),
        ("DateInput", field!(DateInput::new("f", "F"))),
        ("DateRangeInput", field!(DateRangeInput::new("f", "F"))),
        ("DateTimeInput", field!(DateTimeInput::new("f", "F"))),
        ("TimeInput", field!(TimeInput::new("f", "F"))),
        ("Selector", field!(Selector::new("f", "F").option("A"))),
        (
            "MultiSelector",
            field!(MultiSelector::new("f", "F").option("A")),
        ),
        ("Slider", field!(Slider::new("f", "F"))),
    ];
    let mut silent = Vec::new();
    for (name, field) in fields {
        let cx = mount_in_root(cx, move || {
            let field = div().pt(px(80.0)).w(px(300.0)).child(field());
            field.into_any_element()
        });
        activate(cx);
        assert!(tooltip_surface(cx).is_none(), "{name} says nothing yet");
        press(cx, "tab");
        wait(cx, 250);
        if tooltip_surface(cx).is_none() {
            silent.push(name);
        }
    }
    assert_eq!(silent, [] as [&str; 0]);
}

#[gpui::test]
fn tab_reaches_the_message_behind_a_status_icon(cx: &mut TestAppContext) {
    fn status() -> InputStatus {
        InputStatus::error("Look again")
    }
    const TIP: FieldStatusVariant = FieldStatusVariant::Tooltip;
    let fields: [(&str, fn() -> AnyElement); 9] = [
        ("text", || {
            TextInput::new("f", "F")
                .status(status())
                .status_variant(TIP)
                .into_any_element()
        }),
        ("area", || {
            TextArea::new("f", "F")
                .status(status())
                .status_variant(TIP)
                .into_any_element()
        }),
        ("number", || {
            NumberInput::new("f", "F")
                .status(status())
                .status_variant(TIP)
                .into_any_element()
        }),
        ("date", || {
            DateInput::new("f", "F")
                .status(status())
                .status_variant(TIP)
                .into_any_element()
        }),
        ("time", || {
            TimeInput::new("f", "F")
                .status(status())
                .status_variant(TIP)
                .into_any_element()
        }),
        ("file", || {
            FileInput::new("f", "F")
                .status(status())
                .status_variant(TIP)
                .into_any_element()
        }),
        ("selector", || {
            Selector::new("f", "F")
                .options(["One", "Two"])
                .status(status())
                .status_variant(TIP)
                .into_any_element()
        }),
        ("typeahead", || {
            Typeahead::new("f", "F", vec![SearchableItem::new("one", "One")])
                .status(status())
                .status_variant(TIP)
                .into_any_element()
        }),
        ("tokenizer", || {
            Tokenizer::new("f", "F", vec![SearchableItem::new("one", "One")])
                .status(status())
                .status_variant(TIP)
                .into_any_element()
        }),
    ];
    for (name, field) in fields {
        let cx = mount_in_root(cx, field);
        activate(cx);
        let focused = |cx: &mut VisualTestContext| {
            cx.update(|window, _| {
                window
                    .try_find_by_label("Error details")
                    .is_some_and(|button| button.focused() == Some(true))
            })
        };
        // Past the field and the buttons in it.
        for _ in 0..3 {
            if !focused(cx) {
                press(cx, "tab");
                settle(cx);
            }
        }
        assert!(focused(cx), "{name}");
        wait(cx, 50);
        let shown = gpui_asterism::aria::texts_drawn(|| {
            cx.update(|window, cx| window.draw(cx).clear(cx));
        });
        assert!(shown.contains(&"Look again".into()), "{name}: {shown:?}");
        // Enter is the button's: no list or calendar opens.
        let open = open_layers(cx);
        press(cx, "enter");
        settle_layers(cx);
        assert_eq!(open_layers(cx), open, "{name}");
        assert!(focused(cx), "{name} keeps focus");
    }
}
