//! Controls inside something that is itself pressed.

use std::{cell::Cell, rc::Rc};

use gpui_asterism::{
    AnyElement, Button, Checkbox, CheckboxList, CheckboxListItem, ClickableCard, IntoElement, Link,
    List, ListItem, ParentElement as _, RadioList, RadioListItem, SegmentedControl,
    SegmentedControlItem, SelectableCard, Selector, SelectorOption, Slider, Styled as _, Switch,
    TestAppContext, TextInput, ToggleButton, Token, TreeList, TreeListItem, div, px,
};

use crate::common::*;

type Control = fn() -> AnyElement;
type Surface = fn(AnyElement, Rc<Cell<usize>>) -> AnyElement;

const CONTROLS: [(&str, &str, Control); 26] = [
    ("Button", "Inner", || {
        Button::new("inner", "Inner")
            .on_click(|_, _, _| {})
            .into_any_element()
    }),
    ("disabled Button", "Inner", || {
        Button::new("inner", "Inner")
            .disabled(true)
            .into_any_element()
    }),
    ("loading Button", "Inner", || {
        Button::new("inner", "Inner")
            .loading(true)
            .into_any_element()
    }),
    ("Switch", "Inner", || {
        Switch::new("inner", "Inner").into_any_element()
    }),
    ("disabled Switch", "Inner", || {
        Switch::new("inner", "Inner")
            .disabled(true)
            .into_any_element()
    }),
    ("Checkbox", "Inner", || {
        Checkbox::new("inner", "Inner").into_any_element()
    }),
    ("disabled Checkbox", "Inner", || {
        Checkbox::new("inner", "Inner")
            .disabled(true)
            .into_any_element()
    }),
    ("read-only Checkbox", "Inner", || {
        Checkbox::new("inner", "Inner")
            .read_only(true)
            .into_any_element()
    }),
    ("loading Checkbox", "Inner", || {
        Checkbox::new("inner", "Inner")
            .loading(true)
            .into_any_element()
    }),
    ("loading Switch", "Inner", || {
        Switch::new("inner", "Inner")
            .loading(true)
            .into_any_element()
    }),
    ("disabled RadioList", "Inner", || {
        RadioList::new("inner", "Group")
            .item(RadioListItem::new("a", "Inner"))
            .disabled(true)
            .into_any_element()
    }),
    ("chosen RadioList", "Inner", || {
        RadioList::new("inner", "Group")
            .item(RadioListItem::new("a", "Inner"))
            .value("a")
            .into_any_element()
    }),
    ("disabled CheckboxList", "Inner", || {
        CheckboxList::new("inner", "Group")
            .item(CheckboxListItem::new("a", "Inner"))
            .disabled(true)
            .into_any_element()
    }),
    ("SegmentedControl", "Inner", || {
        SegmentedControl::new("inner", "Group")
            .item(SegmentedControlItem::new("a", "Inner"))
            .value("a")
            .into_any_element()
    }),
    ("disabled SegmentedControl", "Inner", || {
        SegmentedControl::new("inner", "Group")
            .item(SegmentedControlItem::new("a", "Inner"))
            .disabled(true)
            .into_any_element()
    }),
    ("disabled ToggleButton", "Inner", || {
        ToggleButton::new("inner", "Inner")
            .disabled(true)
            .into_any_element()
    }),
    ("disabled TextInput", "Inner", || {
        TextInput::new("inner", "Inner")
            .disabled(true)
            .into_any_element()
    }),
    ("disabled Selector", "Inner", || {
        Selector::new("inner", "Inner")
            .option(SelectorOption::new("a", "A"))
            .disabled(true)
            .into_any_element()
    }),
    ("disabled Slider", "Inner", || {
        Slider::new("inner", "Inner")
            .disabled(true)
            .into_any_element()
    }),
    ("Link", "Inner", || {
        Link::new("inner", "Inner")
            .href("https://example.com")
            .into_any_element()
    }),
    ("disabled Link", "Inner", || {
        Link::new("inner", "Inner")
            .href("https://example.com")
            .disabled(true)
            .into_any_element()
    }),
    ("Token", "Inner", || {
        Token::new("inner", "Inner")
            .on_click(|_, _, _| {})
            .into_any_element()
    }),
    ("disabled Token", "Inner", || {
        Token::new("inner", "Inner")
            .on_click(|_, _, _| {})
            .disabled(true)
            .into_any_element()
    }),
    ("TextInput", "Inner", || {
        TextInput::new("inner", "Inner").into_any_element()
    }),
    ("Selector", "Inner", || {
        Selector::new("inner", "Inner")
            .option(SelectorOption::new("a", "A"))
            .into_any_element()
    }),
    ("Slider", "Inner", || {
        Slider::new("inner", "Inner").into_any_element()
    }),
];

const SURFACES: [(&str, Surface); 6] = [
    ("ClickableCard", |inner, count| {
        ClickableCard::new("outer", "Outer")
            .on_click(move |_, _, _| count.set(count.get() + 1))
            .child(inner)
            .into_any_element()
    }),
    ("SelectableCard", |inner, count| {
        SelectableCard::new("outer", "Outer")
            .on_change(move |_, _, _| count.set(count.get() + 1))
            .child(inner)
            .into_any_element()
    }),
    ("ListItem", |inner, count| {
        List::new("list")
            .item(
                ListItem::new("outer", "Outer")
                    .on_click(move |_, _, _| count.set(count.get() + 1))
                    .end_content(inner),
            )
            .into_any_element()
    }),
    ("TreeListItem", |inner, count| {
        TreeList::new("tree")
            .item(
                TreeListItem::new("outer", "Outer")
                    .on_click(move |_, _, _| count.set(count.get() + 1))
                    .end_content(inner),
            )
            .into_any_element()
    }),
    ("CheckboxListItem", |inner, count| {
        CheckboxList::new("list", "List")
            .item(CheckboxListItem::new("outer", "Outer").end_content(inner))
            .on_change(move |_, _, _| count.set(count.get() + 1))
            .into_any_element()
    }),
    ("RadioListItem", |inner, count| {
        RadioList::new("list", "List")
            .item(RadioListItem::new("outer", "Outer").end_content(inner))
            .on_change(move |_, _, _| count.set(count.get() + 1))
            .into_any_element()
    }),
];

/// As Astryx's `useClickableContainer`: a press on a control is the control's,
/// even where the control does nothing with it.
#[gpui::test]
fn a_control_keeps_its_presses_from_what_it_is_in(cx: &mut TestAppContext) {
    let mut taken = Vec::new();
    for (surface, wrap) in SURFACES {
        for (control, label, build) in CONTROLS {
            // One surface tries every control, the others two of them.
            if !matches!(
                (surface, control),
                ("ClickableCard", _) | (_, "Button" | "disabled Checkbox")
            ) {
                continue;
            }
            let count = Rc::new(Cell::new(0));
            let cx = mount_in_root(cx, {
                let count = count.clone();
                move || {
                    div()
                        .w(px(500.0))
                        .flex()
                        .flex_col()
                        .child(wrap(build(), count.clone()))
                        .into_any_element()
                }
            });
            settle(cx);
            click_label(cx, label);
            if count.get() > 0 {
                taken.push(format!("{control} in {surface}: press"));
                count.set(0);
            }
            for key in ["enter", "space"] {
                press_settled(cx, key);
                if count.get() > 0 {
                    taken.push(format!("{control} in {surface}: {key}"));
                    count.set(0);
                }
            }
        }
    }
    assert!(taken.is_empty(), "{taken:#?}");
}
