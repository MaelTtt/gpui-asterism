//! Cards and thumbnails.

use serde::Deserialize;
use serde_json::{Map, Value};

use gpui_asterism::{
    AnyElement, Axis, Card, CardVariant, ClickableCard, ElementId, Elevation, IntoElement,
    ParentElement as _, Section, SectionDivider, SectionVariant, SelectableCard,
    SelectableCardGroup, SelectableCardGroupType, Styled as _, Thumbnail, ThumbnailShowRemoveOn,
    prelude::FluentBuilder as _, px,
};

use super::{
    Astryx, Children, parse,
    values::{OneOrMany, Step},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct CardProps {
    #[serde(default)]
    variant: Astryx<CardVariant>,
    #[serde(default)]
    elevation: Astryx<Elevation>,
    width: Option<f32>,
    height: Option<f32>,
    max_width: Option<f32>,
    min_height: Option<f32>,
    padding: Option<Step>,
}

pub(super) fn card(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: CardProps = parse(props)?;
    Ok(Card::new()
        .variant(p.variant.0)
        .elevation(p.elevation.0)
        .children(children.elements(&id)?)
        .when_some(p.width, |card, width| card.w(px(width)))
        .when_some(p.height, |card, height| card.h(px(height)))
        .when_some(p.max_width, |card, width| card.max_w(px(width)))
        .when_some(p.min_height, |card, height| card.min_h(px(height)))
        .when_some(p.padding.map(|s| s.0), Card::padding)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct ClickableCardProps {
    label: String,
    href: Option<String>,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    variant: Astryx<CardVariant>,
    #[serde(default)]
    elevation: Astryx<Elevation>,
    width: Option<f32>,
    height: Option<f32>,
    max_width: Option<f32>,
    padding: Option<Step>,
}

pub(super) fn clickable_card(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ClickableCardProps = parse(props)?;
    Ok(ClickableCard::new(id.clone(), p.label)
        .when_some(p.href, ClickableCard::href)
        .disabled(p.is_disabled)
        .variant(p.variant.0)
        .elevation(p.elevation.0)
        .children(children.elements(&id)?)
        .when_some(p.width, |card, width| card.w(px(width)))
        .when_some(p.height, |card, height| card.h(px(height)))
        .when_some(p.max_width, |card, width| card.max_w(px(width)))
        .when_some(p.padding.map(|s| s.0), ClickableCard::padding)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct ThumbnailProps {
    src: Option<String>,
    alt: Option<String>,
    label: Option<String>,
    /// The harness passes no-op handlers for `true`.
    on_remove: Option<bool>,
    on_click: Option<bool>,
    #[serde(default)]
    is_loading: bool,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    show_remove_on: Astryx<ThumbnailShowRemoveOn>,
}

pub(super) fn thumbnail(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ThumbnailProps = parse(props)?;
    Ok(Thumbnail::new(id)
        .when_some(p.src, Thumbnail::src)
        .when_some(p.alt, Thumbnail::alt)
        .when_some(p.label, Thumbnail::label)
        .when(p.on_remove == Some(true), |t| t.on_remove(|_, _, _| {}))
        .when(p.on_click == Some(true), |t| t.on_click(|_, _, _| {}))
        .loading(p.is_loading)
        .disabled(p.is_disabled)
        .show_remove_on(p.show_remove_on.0)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct SelectableCardProps {
    label: String,
    is_selected: Option<bool>,
    value: Option<String>,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    variant: Astryx<CardVariant>,
    #[serde(default)]
    elevation: Astryx<Elevation>,
    width: Option<f32>,
    height: Option<f32>,
    max_width: Option<f32>,
    padding: Option<Step>,
}

pub(super) fn selectable_card(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: SelectableCardProps = parse(props)?;
    // A value without a selection makes the card a member of its group,
    // which needs no handler of its own (Astryx's `memberValue`).
    let member = p.value.is_some() && p.is_selected.is_none();
    Ok(SelectableCard::new(id.clone(), p.label)
        .selected(p.is_selected.unwrap_or(false))
        .when(!member, |card| card.on_change(|_, _, _| {}))
        .when_some(p.value, SelectableCard::value)
        .disabled(p.is_disabled)
        .variant(p.variant.0)
        .elevation(p.elevation.0)
        .children(children.elements(&id)?)
        .when_some(p.width, |card, width| card.w(px(width)))
        .when_some(p.height, |card, height| card.h(px(height)))
        .when_some(p.max_width, |card, width| card.max_w(px(width)))
        .when_some(p.padding.map(|s| s.0), SelectableCard::padding)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct SelectableCardGroupProps {
    label: String,
    #[serde(rename = "type", default)]
    kind: Astryx<SelectableCardGroupType>,
    value: Option<OneOrMany>,
    #[serde(default)]
    is_label_hidden: bool,
    description: Option<String>,
    #[serde(default)]
    is_disabled: bool,
    orientation: Option<Astryx<Axis>>,
}

pub(super) fn selectable_card_group(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: SelectableCardGroupProps = parse(props)?;
    Ok(SelectableCardGroup::new(id.clone(), p.label)
        .kind(p.kind.0)
        .when_some(p.value, |g, v| g.value(v.values()))
        .label_hidden(p.is_label_hidden)
        .when_some(p.description, SelectableCardGroup::description)
        .disabled(p.is_disabled)
        .when_some(p.orientation, |g, o| g.orientation(o.0))
        .children(children.elements(&id)?)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct SectionProps {
    #[serde(default)]
    variant: Astryx<SectionVariant>,
    width: Option<f32>,
    height: Option<f32>,
    max_width: Option<f32>,
    min_height: Option<f32>,
    #[serde(default)]
    dividers: Vec<Astryx<SectionDivider>>,
    padding: Option<Step>,
    padding_inline: Option<Step>,
    padding_inline_start: Option<Step>,
    padding_inline_end: Option<Step>,
    padding_block: Option<Step>,
    padding_block_start: Option<Step>,
    padding_block_end: Option<Step>,
}

pub(super) fn section(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: SectionProps = parse(props)?;
    Ok(Section::new()
        .variant(p.variant.0)
        .dividers(p.dividers.into_iter().map(|d| d.0))
        .when_some(p.padding.map(|s| s.0), Section::padding)
        .when_some(p.padding_inline.map(|s| s.0), Section::padding_inline)
        .when_some(
            p.padding_inline_start.map(|s| s.0),
            Section::padding_inline_start,
        )
        .when_some(
            p.padding_inline_end.map(|s| s.0),
            Section::padding_inline_end,
        )
        .when_some(p.padding_block.map(|s| s.0), Section::padding_block)
        .when_some(
            p.padding_block_start.map(|s| s.0),
            Section::padding_block_start,
        )
        .when_some(p.padding_block_end.map(|s| s.0), Section::padding_block_end)
        .when_some(p.width, |s, width| s.w(px(width)))
        .when_some(p.height, |s, height| s.h(px(height)))
        .when_some(p.max_width, |s, width| s.max_w(px(width)))
        .when_some(p.min_height, |s, height| s.min_h(px(height)))
        .children(children.elements(&id)?)
        .into_any_element())
}
