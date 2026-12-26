//! Avatars and their groups.

use serde::Deserialize;
use serde_json::{Map, Value};

use gpui_asterism::{
    AnyElement, Avatar, AvatarGroup, AvatarGroupOverflow, AvatarShape, AvatarSize, AvatarStatusDot,
    AvatarStatusDotVariant, ElementId, IntoElement, prelude::FluentBuilder as _,
};

use super::{Astryx, Children, parse};

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct AvatarProps {
    name: Option<String>,
    alt: Option<String>,
    size: Option<AvatarSizeProp>,
    #[serde(default)]
    shape: Astryx<AvatarShape>,
    status: Option<AvatarStatusElement>,
    tooltip: Option<AvatarTooltipProp>,
    href: Option<String>,
    #[serde(default)]
    on_click: bool,
}

/// An Avatar's `size`: a named size or pixels.
#[derive(Deserialize)]
#[serde(untagged)]
enum AvatarSizeProp {
    Named(Astryx<AvatarSize>),
    Pixels(f32),
}

/// An Avatar's `tooltip`: its text, or whether the name shows.
#[derive(Deserialize)]
#[serde(untagged)]
enum AvatarTooltipProp {
    Text(String),
    Shown(bool),
}

/// The `AvatarStatusDot` element an Avatar's `status` holds.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AvatarStatusElement {
    component: String,
    #[serde(default)]
    props: AvatarStatusDotProps,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct AvatarStatusDotProps {
    #[serde(default)]
    variant: Astryx<AvatarStatusDotVariant>,
    label: Option<String>,
    /// One component element, as a Popover's `content`.
    icon: Option<Value>,
}

pub(super) fn avatar(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    Ok(typed_avatar(props, id)?.into_any_element())
}

fn typed_avatar(props: &Map<String, Value>, id: ElementId) -> Result<Avatar, String> {
    let p: AvatarProps = parse(props)?;
    let status = match p.status {
        Some(status) if status.component == "AvatarStatusDot" => {
            let dot = status.props;
            let icon = match &dot.icon {
                Some(icon) => {
                    let icon_id = ElementId::Name(format!("{id}-status-icon").into());
                    let mut icon = Children {
                        value: Some(icon),
                        used: false,
                    }
                    .elements(&icon_id)
                    .map_err(|e| format!("status icon: {e}"))?;
                    match (icon.pop(), icon.is_empty()) {
                        (Some(icon), true) => Some(icon),
                        _ => return Err("status icon must be one component".into()),
                    }
                }
                None => None,
            };
            Some(
                AvatarStatusDot::new()
                    .variant(dot.variant.0)
                    .when_some(dot.label, AvatarStatusDot::label)
                    .when_some(icon, AvatarStatusDot::icon),
            )
        }
        Some(status) => {
            return Err(format!(
                "status `{}` has no GPUI equivalent (GPUI takes an AvatarStatusDot)",
                status.component
            ));
        }
        None => None,
    };
    Ok(Avatar::new(id)
        .when_some(p.name, Avatar::name)
        .when_some(p.alt, Avatar::alt)
        .map(|avatar| match p.size {
            Some(AvatarSizeProp::Named(size)) => avatar.size(size.0),
            Some(AvatarSizeProp::Pixels(side)) => avatar.size_px(side),
            None => avatar,
        })
        .shape(p.shape.0)
        .when_some(status, Avatar::status)
        .map(|avatar| match p.tooltip {
            Some(AvatarTooltipProp::Text(text)) => avatar.tooltip(text),
            Some(AvatarTooltipProp::Shown(shown)) => avatar.has_tooltip(shown),
            None => avatar,
        })
        .when_some(p.href, Avatar::href)
        .when(p.on_click, |avatar| avatar.on_click(|_, _, _| {})))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct AvatarGroupProps {
    size: Option<AvatarSizeProp>,
    #[serde(default)]
    shape: Astryx<AvatarShape>,
}

pub(super) fn avatar_group(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: AvatarGroupProps = parse(props)?;
    let mut group = AvatarGroup::new(id.clone())
        .map(|group| match p.size {
            Some(AvatarSizeProp::Named(size)) => group.size(size.0),
            Some(AvatarSizeProp::Pixels(side)) => group.size_px(side),
            None => group,
        })
        .shape(p.shape.0);
    let faces = children.components()?;
    let count = faces.len();
    for (i, child) in faces.into_iter().enumerate() {
        let child_id = ElementId::Name(format!("{id}-{i}").into());
        match child.component {
            "Avatar" if child.children.is_none() => {
                let avatar =
                    typed_avatar(child.props, child_id).map_err(|e| format!("Avatar: {e}"))?;
                group = group.child(avatar);
            }
            "AvatarGroupOverflow" if i + 1 == count => {
                let overflow = typed_avatar_group_overflow(child.props, child.children, child_id)
                    .map_err(|e| format!("AvatarGroupOverflow: {e}"))?;
                group = group.overflow(overflow);
            }
            other => {
                return Err(format!(
                    "a child must be an Avatar without children, or a last AvatarGroupOverflow, \
                     got {other}"
                ));
            }
        }
    }
    Ok(group.into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct AvatarGroupOverflowProps {
    count: usize,
    #[serde(default)]
    on_click: bool,
}

pub(super) fn avatar_group_overflow(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    children.used = true;
    Ok(typed_avatar_group_overflow(props, children.value, id)?.into_any_element())
}

fn typed_avatar_group_overflow(
    props: &Map<String, Value>,
    children: Option<&Value>,
    id: ElementId,
) -> Result<AvatarGroupOverflow, String> {
    let p: AvatarGroupOverflowProps = parse(props)?;
    let content = match children {
        None => None,
        Some(Value::String(text)) => Some(text.clone()),
        Some(other) => return Err(format!("children must be text, got {other}")),
    };
    Ok(AvatarGroupOverflow::new(id, p.count)
        .when_some(content, AvatarGroupOverflow::content)
        .when(p.on_click, |overflow| overflow.on_click(|_, _, _| {})))
}
