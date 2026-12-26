//! Switches, checkboxes and radio buttons.

use serde::Deserialize;
use serde_json::{Map, Value};

use gpui_asterism::{
    AnyElement, Axis, Checkbox, CheckboxList, CheckboxListItem, ControlSize, ElementId,
    ElementSize, IntoElement, ItemAlign, ListDensity, RadioList, RadioListItem, SegmentedControl,
    SegmentedControlItem, SegmentedControlLayout, Switch, SwitchLabelPosition, SwitchLabelSpacing,
    prelude::FluentBuilder as _, px,
};

use super::{Astryx, Children, ElementProp, parse, values::StatusProps};

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct SwitchProps {
    label: String,
    value: bool,
    #[serde(default)]
    size: Astryx<ControlSize>,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    is_label_hidden: bool,
    description: Option<String>,
    label_tooltip: Option<String>,
    label_icon: Option<String>,
    #[serde(default)]
    label_position: Astryx<SwitchLabelPosition>,
    #[serde(default)]
    label_spacing: Astryx<SwitchLabelSpacing>,
    #[serde(default)]
    is_optional: bool,
    #[serde(default)]
    is_required: bool,
    status: Option<StatusProps>,
    disabled_message: Option<String>,
    #[serde(default)]
    is_loading: bool,
    width: Option<f32>,
}

pub(super) fn switch(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: SwitchProps = parse(props)?;
    Ok(Switch::new(id, p.label)
        .checked(p.value)
        .size(p.size.0)
        .disabled(p.is_disabled)
        .label_hidden(p.is_label_hidden)
        .when_some(p.description, Switch::description)
        .when_some(p.label_tooltip, Switch::label_tooltip)
        .when_some(p.label_icon, |switch, name| switch.label_icon_named(&name))
        .label_position(p.label_position.0)
        .label_spacing(p.label_spacing.0)
        .optional(p.is_optional)
        .required(p.is_required)
        .when_some(p.status, |switch, status| switch.status(status.status()))
        .when_some(p.disabled_message, Switch::disabled_message)
        .loading(p.is_loading)
        .when_some(p.width, |switch, width| switch.width(px(width)))
        .into_any_element())
}

/// A checkbox's `value`: checked or not, or `"indeterminate"`.
#[derive(Deserialize)]
#[serde(untagged)]
enum CheckboxValue {
    Checked(bool),
    Mixed(Indeterminate),
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Indeterminate {
    Indeterminate,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct CheckboxProps {
    label: String,
    value: CheckboxValue,
    #[serde(default)]
    size: Astryx<ControlSize>,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    is_label_hidden: bool,
    description: Option<String>,
    label_icon: Option<String>,
    #[serde(default)]
    is_optional: bool,
    #[serde(default)]
    is_required: bool,
    status: Option<StatusProps>,
    disabled_message: Option<String>,
    #[serde(default)]
    is_loading: bool,
    #[serde(default)]
    is_read_only: bool,
    width: Option<f32>,
}

pub(super) fn checkbox(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: CheckboxProps = parse(props)?;
    let (checked, indeterminate) = match p.value {
        CheckboxValue::Checked(checked) => (checked, false),
        CheckboxValue::Mixed(Indeterminate::Indeterminate) => (false, true),
    };
    Ok(Checkbox::new(id, p.label)
        .checked(checked)
        .indeterminate(indeterminate)
        .size(p.size.0)
        .disabled(p.is_disabled)
        .label_hidden(p.is_label_hidden)
        .when_some(p.description, Checkbox::description)
        .when_some(p.label_icon, |checkbox, name| {
            checkbox.label_icon_named(&name)
        })
        .optional(p.is_optional)
        .required(p.is_required)
        .when_some(p.status, |checkbox, status| {
            checkbox.status(status.status())
        })
        .when_some(p.disabled_message, Checkbox::disabled_message)
        .loading(p.is_loading)
        .read_only(p.is_read_only)
        .when_some(p.width, |checkbox, width| checkbox.width(px(width)))
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct CheckboxListProps {
    label: String,
    value: Option<Vec<String>>,
    #[serde(default)]
    on_change: bool,
    description: Option<String>,
    #[serde(default)]
    is_label_hidden: bool,
    #[serde(default)]
    is_optional: bool,
    #[serde(default)]
    is_required: bool,
    #[serde(default)]
    density: Astryx<ListDensity>,
    #[serde(default)]
    has_dividers: bool,
    #[serde(default)]
    is_disabled: bool,
    disabled_message: Option<String>,
    #[serde(default)]
    is_read_only: bool,
    status: Option<StatusProps>,
    width: Option<f32>,
}

/// A `CheckboxListItem`'s `isChecked`: a state or `"indeterminate"`.
#[derive(Deserialize)]
#[serde(untagged)]
enum CheckedProp {
    State(bool),
    Mixed(String),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct CheckboxListItemProps {
    label: String,
    value: Option<String>,
    description: Option<String>,
    end_content: Option<ElementProp>,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    is_loading: bool,
    is_checked: Option<CheckedProp>,
    #[serde(default)]
    on_check: bool,
    align: Option<Astryx<ItemAlign>>,
}

pub(super) fn checkbox_list(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: CheckboxListProps = parse(props)?;
    let mut list = CheckboxList::new(id.clone(), p.label)
        .when_some(p.value, CheckboxList::value)
        .when(p.on_change, |list| list.on_change(|_, _, _| {}))
        .when_some(p.description, CheckboxList::description)
        .label_hidden(p.is_label_hidden)
        .optional(p.is_optional)
        .required(p.is_required)
        .density(p.density.0)
        .dividers(p.has_dividers)
        .disabled(p.is_disabled)
        .when_some(p.disabled_message, CheckboxList::disabled_message)
        .read_only(p.is_read_only)
        .when_some(p.status, |list, status| list.status(status.status()))
        .when_some(p.width, |list, width| list.width(px(width)));
    for (n, child) in children.components()?.into_iter().enumerate() {
        if child.component != "CheckboxListItem" {
            return Err(format!(
                "a child must be a CheckboxListItem, got {}",
                child.component
            ));
        }
        if child.children.is_some() {
            return Err("CheckboxListItem does not take children".into());
        }
        let item: CheckboxListItemProps =
            parse(child.props).map_err(|e| format!("CheckboxListItem: {e}"))?;
        let value = item.value.unwrap_or_else(|| format!("item-{n}"));
        let end = item
            .end_content
            .map(|el| el.build(&id, &format!("{value}-end")))
            .transpose()?;
        let (checked, mixed) = match item.is_checked {
            None => (false, false),
            Some(CheckedProp::State(checked)) => (checked, false),
            Some(CheckedProp::Mixed(word)) if word == "indeterminate" => (false, true),
            Some(CheckedProp::Mixed(word)) => {
                return Err(format!("CheckboxListItem: isChecked {word:?}"));
            }
        };
        let mut row = CheckboxListItem::new(value, item.label)
            .disabled(item.is_disabled)
            .loading(item.is_loading)
            .checked(checked)
            .indeterminate(mixed);
        if item.on_check {
            row = row.on_check(|_, _, _| {});
        }
        if let Some(description) = item.description {
            row = row.description(description);
        }
        if let Some(end) = end {
            row = row.end_content(end);
        }
        if let Some(align) = item.align {
            row = row.align(align.0);
        }
        list = list.item(row);
    }
    Ok(list.into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct RadioListProps {
    label: String,
    value: String,
    description: Option<String>,
    label_tooltip: Option<String>,
    orientation: Option<Astryx<Axis>>,
    #[serde(default)]
    size: Astryx<ControlSize>,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    is_label_hidden: bool,
    disabled_message: Option<String>,
    #[serde(default)]
    is_optional: bool,
    #[serde(default)]
    is_required: bool,
    status: Option<StatusProps>,
    width: Option<f32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct RadioListItemProps {
    value: String,
    label: String,
    description: Option<String>,
    #[serde(default)]
    is_disabled: bool,
    start_content: Option<ElementProp>,
    end_content: Option<ElementProp>,
    align: Option<Astryx<ItemAlign>>,
}

pub(super) fn radio_list(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: RadioListProps = parse(props)?;
    let mut list = RadioList::new(id.clone(), p.label)
        .when_some(p.label_tooltip, RadioList::label_tooltip)
        .value(p.value)
        .orientation(p.orientation.map_or(Axis::Vertical, |o| o.0))
        .size(p.size.0)
        .disabled(p.is_disabled)
        .label_hidden(p.is_label_hidden)
        .when_some(p.description, RadioList::description)
        .when_some(p.disabled_message, RadioList::disabled_message)
        .optional(p.is_optional)
        .required(p.is_required)
        .when_some(p.status, |list, status| list.status(status.status()))
        .when_some(p.width, |list, width| list.width(px(width)));
    for child in children.components()? {
        if child.component != "RadioListItem" {
            return Err(format!(
                "a child must be a RadioListItem, got {}",
                child.component
            ));
        }
        if child.children.is_some() {
            return Err("RadioListItem does not take children".into());
        }
        let item: RadioListItemProps =
            parse(child.props).map_err(|e| format!("RadioListItem: {e}"))?;
        let start = item
            .start_content
            .map(|el| el.build(&id, &format!("{}-start", item.value)))
            .transpose()?;
        let end = item
            .end_content
            .map(|el| el.build(&id, &format!("{}-end", item.value)))
            .transpose()?;
        let mut row = RadioListItem::new(item.value, item.label).disabled(item.is_disabled);
        if let Some(start) = start {
            row = row.start_content(start);
        }
        if let Some(end) = end {
            row = row.end_content(end);
        }
        if let Some(align) = item.align {
            row = row.align(align.0);
        }
        if let Some(description) = item.description {
            row = row.description(description);
        }
        list = list.item(row);
    }
    Ok(list.into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct SegmentedControlProps {
    label: String,
    value: String,
    size: Option<Astryx<ElementSize>>,
    #[serde(default)]
    layout: Astryx<SegmentedControlLayout>,
    #[serde(default)]
    is_disabled: bool,
    disabled_message: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct SegmentedControlItemProps {
    value: String,
    label: String,
    icon: Option<String>,
    #[serde(default)]
    is_label_hidden: bool,
    #[serde(default)]
    is_disabled: bool,
}

pub(super) fn segmented_control(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: SegmentedControlProps = parse(props)?;
    let mut control = SegmentedControl::new(id, p.label)
        .value(p.value)
        .when_some(p.size, |control, size| control.size(size.0))
        .layout(p.layout.0)
        .disabled(p.is_disabled)
        .when_some(p.disabled_message, SegmentedControl::disabled_message);
    for child in children.components()? {
        if child.component != "SegmentedControlItem" {
            return Err(format!(
                "a child must be a SegmentedControlItem, got {}",
                child.component
            ));
        }
        if child.children.is_some() {
            return Err("SegmentedControlItem does not take children".into());
        }
        let item: SegmentedControlItemProps =
            parse(child.props).map_err(|e| format!("SegmentedControlItem: {e}"))?;
        let mut segment = SegmentedControlItem::new(item.value, item.label)
            .label_hidden(item.is_label_hidden)
            .disabled(item.is_disabled);
        if let Some(icon) = item.icon {
            segment = segment.icon(icon);
        }
        control = control.item(segment);
    }
    Ok(control.into_any_element())
}
