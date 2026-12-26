//! Selectors.

use serde::Deserialize;
use serde_json::{Map, Value};

use gpui_asterism::{
    AnyElement, ComplexSelector, ElementId, ElementSize, FieldStatusVariant, HStack, IntoElement,
    MultiSelector, MultiSelectorTriggerDisplay, ParentElement as _, PopoverAlignment,
    PopoverPlacement, Selector, SelectorEntry, SelectorIndicatorPosition, SelectorOption,
    SelectorOptionLayout, SelectorSection, SelectorVariant, prelude::FluentBuilder as _, px,
};

use super::{Astryx, Children, ElementProp, lists::render_option, parse, values::StatusProps};

/// Option fields matching Astryx's `SelectorOption` component, for
/// `docs/coverage.md`.
#[cfg(test)]
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
#[expect(dead_code, reason = "read by the coverage test")]
pub(super) struct SelectorOptionComponentProps {
    label: String,
    description: Option<String>,
    icon: Option<String>,
    #[serde(default)]
    layout: Astryx<SelectorOptionLayout>,
    end_content: Option<ElementProp>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct SelectorOptionObjectProps {
    value: String,
    label: String,
    description: Option<String>,
    #[serde(default)]
    disabled: bool,
    icon: Option<String>,
    layout: Option<Astryx<SelectorOptionLayout>>,
    end_content: Option<ElementProp>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct SelectorSectionProps {
    #[serde(rename = "type")]
    kind: String,
    title: Option<String>,
    options: Vec<SelectorOptionItem>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SelectorDividerProps {
    #[serde(rename = "type")]
    kind: String,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum SelectorOptionItem {
    String(String),
    Divider(SelectorDividerProps),
    Section(SelectorSectionProps),
    Object(SelectorOptionObjectProps),
}

fn selector_option_from_object(
    o: SelectorOptionObjectProps,
    parent: &ElementId,
    index: usize,
) -> Result<SelectorOption, String> {
    let mut opt = SelectorOption::new(o.value, o.label)
        .disabled(o.disabled)
        .when_some(o.description, SelectorOption::description)
        .when_some(o.layout, |opt, l| opt.layout(l.0));
    if let Some(name) = o.icon {
        opt = opt.icon_named(&name);
    }
    if let Some(end) = o.end_content {
        opt = opt.end_content(end.build(parent, &format!("end-{index}"))?);
    }
    Ok(opt)
}

fn selector_entries(
    items: Vec<SelectorOptionItem>,
    parent: &ElementId,
) -> Result<Vec<SelectorEntry>, String> {
    let mut out = Vec::with_capacity(items.len());
    for (i, item) in items.into_iter().enumerate() {
        match item {
            SelectorOptionItem::String(s) => {
                out.push(SelectorEntry::Option(SelectorOption::from(s)))
            }
            SelectorOptionItem::Divider(d) => {
                if d.kind != "divider" {
                    return Err(format!("unknown selector entry type `{}`", d.kind));
                }
                out.push(SelectorEntry::Divider);
            }
            SelectorOptionItem::Section(sec) => {
                if sec.kind != "section" {
                    return Err(format!("unknown selector entry type `{}`", sec.kind));
                }
                let mut opts = Vec::with_capacity(sec.options.len());
                for (j, sub) in sec.options.into_iter().enumerate() {
                    match sub {
                        SelectorOptionItem::String(s) => opts.push(SelectorOption::from(s)),
                        SelectorOptionItem::Object(o) => {
                            opts.push(selector_option_from_object(o, parent, i * 100 + j)?);
                        }
                        _ => return Err("nested section or divider in selector section".into()),
                    }
                }
                let section = SelectorSection::new()
                    .when_some(sec.title, SelectorSection::title)
                    .options(opts);
                out.push(SelectorEntry::Section(section));
            }
            SelectorOptionItem::Object(o) => {
                out.push(SelectorEntry::Option(selector_option_from_object(
                    o, parent, i,
                )?));
            }
        }
    }
    Ok(out)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct SelectorProps {
    label: String,
    options: Vec<SelectorOptionItem>,
    value: Option<String>,
    /// Astryx accepts a handler; the harness passes a no-op for `true`.
    on_change: Option<bool>,
    #[serde(default)]
    has_clear: bool,
    #[serde(default)]
    has_search: bool,
    search_placeholder: Option<String>,
    empty_text: Option<String>,
    empty_search_text: Option<String>,
    placeholder: Option<String>,
    size: Option<Astryx<ElementSize>>,
    #[serde(default)]
    variant: Astryx<SelectorVariant>,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    is_read_only: bool,
    #[serde(default)]
    is_label_hidden: bool,
    description: Option<String>,
    label_tooltip: Option<String>,
    #[serde(default)]
    is_optional: bool,
    #[serde(default)]
    is_required: bool,
    status: Option<StatusProps>,
    status_variant: Option<Astryx<FieldStatusVariant>>,
    start_icon: Option<String>,
    disabled_message: Option<String>,
    #[serde(default)]
    indicator_position: Astryx<SelectorIndicatorPosition>,
    /// Written as the element it returns, as `TransferList`'s.
    render_option: Option<Value>,
    render_value: Option<Value>,
    placement: Option<Astryx<PopoverPlacement>>,
    #[serde(default)]
    is_default_open: bool,
    width: Option<f32>,
    #[serde(default)]
    is_loading: bool,
}

pub(super) fn selector(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: SelectorProps = parse(props)?;
    let _ = p.on_change;
    let entries = selector_entries(p.options, &id)?;
    let drawn_option = render_option(p.render_option, &id, SelectorOption::label)?;
    let drawn_value = render_option(p.render_value, &id, SelectorOption::label)?;
    Ok(Selector::new(id, p.label)
        .when_some(drawn_option, Selector::render_option)
        .when_some(drawn_value, Selector::render_value)
        .when_some(p.label_tooltip, Selector::label_tooltip)
        .options(entries)
        .when_some(p.value, Selector::value)
        .has_clear(p.has_clear)
        .has_search(p.has_search)
        .when_some(p.search_placeholder, Selector::search_placeholder)
        .when_some(p.empty_text, Selector::empty_text)
        .when_some(p.empty_search_text, Selector::empty_search_text)
        .when_some(p.placeholder, Selector::placeholder)
        .when_some(p.size, |sel, size| sel.size(size.0))
        .variant(p.variant.0)
        .disabled(p.is_disabled)
        .read_only(p.is_read_only)
        .label_hidden(p.is_label_hidden)
        .when_some(p.description, Selector::description)
        .optional(p.is_optional)
        .required(p.is_required)
        .when_some(p.status, |sel, status| sel.status(status.status()))
        .when_some(p.status_variant, |sel, v| sel.status_variant(v.0))
        .when_some(p.start_icon, |sel, name| sel.start_icon_named(&name))
        .when_some(p.disabled_message, Selector::disabled_message)
        .indicator_position(p.indicator_position.0)
        .when_some(p.placement, |sel, pl| sel.placement(pl.0))
        .default_open(p.is_default_open)
        .when_some(p.width, |sel, w| sel.width(px(w)))
        .loading(p.is_loading)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct MultiSelectorProps {
    label: String,
    options: Vec<SelectorOptionItem>,
    value: Vec<String>,
    /// Astryx requires a handler; the harness always passes a no-op.
    on_change: Option<bool>,
    #[serde(default)]
    has_clear: bool,
    #[serde(default)]
    trigger_display: Astryx<MultiSelectorTriggerDisplay>,
    /// Written as a template: `{count}` takes the number of items.
    format_value: Option<String>,
    max_badges: Option<usize>,
    #[serde(default)]
    has_select_all: bool,
    select_all_label: Option<String>,
    #[serde(default)]
    has_search: bool,
    search_placeholder: Option<String>,
    empty_text: Option<String>,
    empty_search_text: Option<String>,
    #[serde(default)]
    has_create: bool,
    placeholder: Option<String>,
    size: Option<Astryx<ElementSize>>,
    #[serde(default)]
    variant: Astryx<SelectorVariant>,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    is_read_only: bool,
    #[serde(default)]
    is_label_hidden: bool,
    description: Option<String>,
    label_tooltip: Option<String>,
    #[serde(default)]
    is_optional: bool,
    #[serde(default)]
    is_required: bool,
    status: Option<StatusProps>,
    status_variant: Option<Astryx<FieldStatusVariant>>,
    start_icon: Option<String>,
    disabled_message: Option<String>,
    indicator_position: Option<Astryx<SelectorIndicatorPosition>>,
    /// Written as the element it returns, as `TransferList`'s.
    render_option: Option<Value>,
    /// Written as the element it returns.
    render_trigger: Option<ElementProp>,
    #[serde(default)]
    is_default_open: bool,
    width: Option<f32>,
    #[serde(default)]
    is_loading: bool,
}

pub(super) fn multi_selector(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: MultiSelectorProps = parse(props)?;
    let _ = p.on_change;
    let entries = selector_entries(p.options, &id)?;
    let drawn_option = render_option(p.render_option, &id, SelectorOption::label)?;
    let trigger = p
        .render_trigger
        .map(|trigger| trigger.build(&id, "opener"))
        .transpose()?;
    Ok(MultiSelector::new(id, p.label)
        .when_some(drawn_option, MultiSelector::render_option)
        .when_some(trigger, |sel, trigger| {
            sel.render_trigger(move |_, _, _| trigger)
        })
        .options(entries)
        .value(p.value)
        .has_clear(p.has_clear)
        .trigger_display(p.trigger_display.0)
        .when_some(p.format_value, |sel, template| {
            sel.format_value(move |items| {
                template.replace("{count}", &items.len().to_string()).into()
            })
        })
        .when_some(p.max_badges, MultiSelector::max_badges)
        .has_select_all(p.has_select_all)
        .when_some(p.select_all_label, MultiSelector::select_all_label)
        .has_search(p.has_search)
        .when_some(p.search_placeholder, MultiSelector::search_placeholder)
        .when_some(p.empty_text, MultiSelector::empty_text)
        .when_some(p.empty_search_text, MultiSelector::empty_search_text)
        .has_create(p.has_create)
        .when_some(p.placeholder, MultiSelector::placeholder)
        .when_some(p.size, |sel, size| sel.size(size.0))
        .variant(p.variant.0)
        .disabled(p.is_disabled)
        .read_only(p.is_read_only)
        .label_hidden(p.is_label_hidden)
        .when_some(p.description, MultiSelector::description)
        .when_some(p.label_tooltip, MultiSelector::label_tooltip)
        .optional(p.is_optional)
        .required(p.is_required)
        .when_some(p.status, |sel, status| sel.status(status.status()))
        .when_some(p.status_variant, |sel, v| sel.status_variant(v.0))
        .when_some(p.start_icon, |sel, name| sel.start_icon_named(&name))
        .when_some(p.disabled_message, MultiSelector::disabled_message)
        .when_some(p.indicator_position, |sel, v| sel.indicator_position(v.0))
        .default_open(p.is_default_open)
        .when_some(p.width, |sel, w| sel.width(px(w)))
        .loading(p.is_loading)
        .into_any_element())
}

/// Astryx's `handleRef` as a case writes it: what it asks of the selector
/// once it has mounted.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum SelectorHandleRef {
    Open,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct ComplexSelectorProps {
    label: String,
    /// Handed to the content, which a case writes without it.
    value: Option<String>,
    trigger_label: Option<String>,
    placeholder: Option<String>,
    #[serde(default)]
    is_label_hidden: bool,
    description: Option<String>,
    label_tooltip: Option<String>,
    #[serde(default)]
    is_optional: bool,
    #[serde(default)]
    is_required: bool,
    #[serde(default)]
    is_disabled: bool,
    disabled_message: Option<String>,
    #[serde(default)]
    is_loading: bool,
    status: Option<StatusProps>,
    status_variant: Option<Astryx<FieldStatusVariant>>,
    #[serde(default)]
    size: Astryx<ElementSize>,
    #[serde(default)]
    variant: Astryx<SelectorVariant>,
    start_icon: Option<String>,
    width: Option<f32>,
    #[serde(default)]
    placement: Astryx<PopoverPlacement>,
    #[serde(default)]
    alignment: Astryx<PopoverAlignment>,
    handle_ref: Option<SelectorHandleRef>,
}

pub(super) fn complex_selector(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ComplexSelectorProps = parse(props)?;
    let _ = p.value;
    let content = children.elements(&ElementId::Name(format!("{id}-content").into()))?;
    Ok(ComplexSelector::new(id, p.label)
        .when_some(p.trigger_label, ComplexSelector::trigger_label)
        .when_some(p.placeholder, ComplexSelector::placeholder)
        .label_hidden(p.is_label_hidden)
        .when_some(p.description, ComplexSelector::description)
        .when_some(p.label_tooltip, ComplexSelector::label_tooltip)
        .optional(p.is_optional)
        .required(p.is_required)
        .disabled(p.is_disabled)
        .when_some(p.disabled_message, ComplexSelector::disabled_message)
        .loading(p.is_loading)
        .when_some(p.status, |sel, status| sel.status(status.status()))
        .when_some(p.status_variant, |sel, v| sel.status_variant(v.0))
        .size(p.size.0)
        .variant(p.variant.0)
        .when_some(p.start_icon, |sel, name| sel.start_icon_named(&name))
        .when_some(p.width, |sel, w| sel.width(px(w)))
        .placement(p.placement.0)
        .alignment(p.alignment.0)
        .default_open(matches!(p.handle_ref, Some(SelectorHandleRef::Open)))
        // A control keeps its own width, as in a browser's block.
        .content(move |_, _, _| HStack::new().children(content))
        .into_any_element())
}
