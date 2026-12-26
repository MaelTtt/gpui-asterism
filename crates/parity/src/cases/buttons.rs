//! Buttons, toggle buttons and their groups.

use serde::Deserialize;
use serde_json::{Map, Value};

use gpui_asterism::{
    AnyElement, Axis, Button, ButtonGroup, ButtonVariant, ElementId, ElementSize, Elevation,
    IconButton, IntoElement, ParentElement as _, Styled as _, ToggleButton, ToggleButtonGroup,
    ToggleButtonGroupType, prelude::FluentBuilder as _, px,
};

use super::{Astryx, Children, ElementProp, parse, values::OneOrMany};

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct ButtonProps {
    label: String,
    #[serde(default)]
    variant: Astryx<ButtonVariant>,
    size: Option<Astryx<ElementSize>>,
    #[serde(default)]
    elevation: Astryx<Elevation>,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    is_loading: bool,
    #[serde(default)]
    is_interruptible: bool,
    icon: Option<String>,
    #[serde(default)]
    is_icon_only: bool,
    tooltip: Option<String>,
    href: Option<String>,
    width: Option<f32>,
    end_content: Option<ElementProp>,
}

pub(super) fn button(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    Ok(typed_button(props, id)?.into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct ButtonGroupProps {
    label: String,
    orientation: Option<Astryx<Axis>>,
    size: Option<Astryx<ElementSize>>,
    #[serde(default)]
    elevation: Astryx<Elevation>,
    #[serde(default)]
    is_disabled: bool,
}

pub(super) fn button_group(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ButtonGroupProps = parse(props)?;
    Ok(ButtonGroup::new(id.clone(), p.label)
        .when_some(p.orientation, |g, o| g.orientation(o.0))
        .when_some(p.size, |g, s| g.size(s.0))
        .elevation(p.elevation.0)
        .disabled(p.is_disabled)
        .children(children.elements(&id)?)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct ToggleButtonProps {
    label: String,
    #[serde(default)]
    is_pressed: bool,
    size: Option<Astryx<ElementSize>>,
    #[serde(default)]
    elevation: Astryx<Elevation>,
    #[serde(default)]
    is_disabled: bool,
    icon: Option<String>,
    #[serde(default)]
    is_icon_only: bool,
    pressed_icon: Option<String>,
    tooltip: Option<String>,
    value: Option<String>,
}

pub(super) fn toggle_button(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ToggleButtonProps = parse(props)?;
    Ok(ToggleButton::new(id, p.label)
        .pressed(p.is_pressed)
        .when_some(p.size, |b, s| b.size(s.0))
        .elevation(p.elevation.0)
        .disabled(p.is_disabled)
        .icon_only(p.is_icon_only)
        .when_some(p.icon, ToggleButton::icon)
        .when_some(p.pressed_icon, ToggleButton::pressed_icon)
        .when_some(p.tooltip, ToggleButton::tooltip)
        .when_some(p.value, ToggleButton::value)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct ToggleButtonGroupProps {
    label: String,
    #[serde(rename = "type", default)]
    kind: Astryx<ToggleButtonGroupType>,
    value: Option<OneOrMany>,
    orientation: Option<Astryx<Axis>>,
    size: Option<Astryx<ElementSize>>,
    #[serde(default)]
    is_disabled: bool,
}

pub(super) fn toggle_button_group(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ToggleButtonGroupProps = parse(props)?;
    Ok(ToggleButtonGroup::new(id.clone(), p.label)
        .kind(p.kind.0)
        .when_some(p.value, |g, v| g.value(v.values()))
        .when_some(p.orientation, |g, o| g.orientation(o.0))
        .when_some(p.size, |g, s| g.size(s.0))
        .disabled(p.is_disabled)
        .children(children.elements(&id)?)
        .into_any_element())
}

/// A `Button` kept as one, for a slot that reads what it is given (Banner's
/// edge compensation of a ghost button).
pub(super) fn typed_button(props: &Map<String, Value>, id: ElementId) -> Result<Button, String> {
    let p: ButtonProps = parse(props)?;
    let end = p.end_content.map(|el| el.build(&id, "end")).transpose()?;
    Ok(Button::new(id, p.label)
        .variant(p.variant.0)
        .when_some(p.size, |b, s| b.size(s.0))
        .elevation(p.elevation.0)
        .disabled(p.is_disabled)
        .loading(p.is_loading)
        .interruptible(p.is_interruptible)
        .icon_only(p.is_icon_only)
        .when_some(p.icon, Button::icon)
        .when_some(p.tooltip, Button::tooltip)
        .when_some(p.href, Button::href)
        .when_some(p.width, |b, width| b.w(px(width)))
        .when_some(end, |b, end| b.child(end)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct IconButtonProps {
    label: String,
    icon: String,
    #[serde(default)]
    variant: Astryx<ButtonVariant>,
    size: Option<Astryx<ElementSize>>,
    #[serde(default)]
    elevation: Astryx<Elevation>,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    is_loading: bool,
    #[serde(default)]
    is_interruptible: bool,
    tooltip: Option<String>,
    href: Option<String>,
    width: Option<f32>,
}

pub(super) fn icon_button(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: IconButtonProps = parse(props)?;
    Ok(IconButton::new(id, p.label, p.icon)
        .variant(p.variant.0)
        .when_some(p.size, |b, s| b.size(s.0))
        .elevation(p.elevation.0)
        .disabled(p.is_disabled)
        .loading(p.is_loading)
        .interruptible(p.is_interruptible)
        .when_some(p.tooltip, IconButton::tooltip)
        .when_some(p.href, IconButton::href)
        .when_some(p.width, |b, width| b.w(px(width)))
        .into_any_element())
}
