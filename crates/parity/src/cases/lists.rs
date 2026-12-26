//! Lists, trees and transfer lists.

use serde::Deserialize;
use serde_json::{Map, Value};

use gpui_asterism::{
    AnyElement, App, ElementId, ElementSize, FieldStatusVariant, IntoElement, ItemAlign, List,
    ListDensity, ListEdge, ListItem, ListStyle, PopoverPlacement, Reorderable, Styled as _,
    TransferList, TransferListCommitBehavior, TransferListOption, TransferListSelector, TreeList,
    TreeListDensity, TreeListItem, TreeListVariant, Window, prelude::FluentBuilder as _, px,
};

use super::{
    Astryx, Children, ElementProp,
    overlays::ListEdgeCompensation,
    parse,
    selectors::SelectorHandleRef,
    values::{StatusProps, WidthStyle},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct ListProps {
    #[serde(default)]
    density: Astryx<ListDensity>,
    #[serde(default)]
    has_dividers: bool,
    edge: Option<Astryx<ListEdge>>,
    /// Astryx's deprecated spelling of `edge: "outset"`; `edge` wins.
    edge_compensation: Option<ListEdgeCompensation>,
    header: Option<ElementProp>,
    #[serde(default)]
    list_style: Astryx<ListStyle>,
    start: Option<i64>,
    reorderable: Option<ReorderableProp>,
    style: Option<WidthStyle>,
}

/// Astryx's `createReorderable` object, written as the keys of the rows it
/// keeps in place (`isReorderable`); it reports nothing.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ReorderableProp {
    #[serde(default)]
    fixed_keys: Vec<String>,
}

impl ReorderableProp {
    fn build(self) -> Reorderable {
        let fixed = self.fixed_keys;
        Reorderable::new(|_, _, _| {}).is_reorderable(move |key| !fixed.iter().any(|f| f == key))
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct ListItemProps {
    label: String,
    description: Option<String>,
    start_content: Option<ElementProp>,
    end_content: Option<ElementProp>,
    href: Option<String>,
    #[serde(default)]
    align: Astryx<ItemAlign>,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    is_selected: bool,
    item_key: Option<String>,
}

pub(super) fn list(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ListProps = parse(props)?;
    let header = p.header.map(|e| e.build(&id, "header")).transpose()?;
    let mut list = List::new(id.clone())
        .density(p.density.0)
        .dividers(p.has_dividers)
        .edge(match (p.edge, p.edge_compensation) {
            (Some(edge), _) => edge.0,
            (None, Some(ListEdgeCompensation::Inline)) => ListEdge::Outset,
            (None, None) => ListEdge::Padded,
        })
        .list_style(p.list_style.0)
        .when_some(p.start, List::start)
        .when_some(header, List::header)
        .when_some(p.reorderable, |list, reorderable| {
            list.reorderable(reorderable.build())
        })
        .when_some(p.style, |list, style| list.w(px(style.width)));
    for (i, child) in children.components()?.into_iter().enumerate() {
        if child.component != "ListItem" {
            return Err(format!(
                "a child must be a ListItem, got {}",
                child.component
            ));
        }
        if child.children.is_some() {
            return Err("ListItem does not take children".into());
        }
        let item: ListItemProps = parse(child.props).map_err(|e| format!("ListItem: {e}"))?;
        let row_id = ElementId::Name(format!("{id}-{i}").into());
        let start = item
            .start_content
            .map(|e| e.build(&row_id, "start"))
            .transpose()?;
        let end = item
            .end_content
            .map(|e| e.build(&row_id, "end"))
            .transpose()?;
        list = list.item(
            ListItem::new(row_id, item.label)
                .align(item.align.0)
                .disabled(item.is_disabled)
                .selected(item.is_selected)
                .when_some(item.description, ListItem::description)
                .when_some(item.href, ListItem::href)
                .when_some(item.item_key, ListItem::item_key)
                .when_some(start, ListItem::start_content)
                .when_some(end, ListItem::end_content),
        );
    }
    Ok(list.into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct TransferListProps {
    label: String,
    #[serde(default)]
    is_label_hidden: bool,
    description: Option<String>,
    options: Vec<TransferListOptionProps>,
    value: Vec<String>,
    selected_label: Option<String>,
    available_label: Option<String>,
    #[serde(default)]
    has_search: bool,
    #[serde(default)]
    is_disabled: bool,
    search_label: Option<String>,
    search_placeholder: Option<String>,
    reorderable: Option<ReorderableProp>,
    #[serde(default)]
    has_select_all: bool,
    #[serde(default)]
    has_clear: bool,
    /// Astryx's `renderOption`, written as the element it returns, with
    /// `{label}` for the option's label (the web harness does the same).
    render_option: Option<Value>,
    selected_empty_text: Option<String>,
    available_empty_text: Option<String>,
    empty_search_text: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TransferListOptionProps {
    value: String,
    label: String,
    description: Option<String>,
    group: Option<String>,
    #[serde(default)]
    is_transfer_disabled: bool,
    disabled_message: Option<String>,
}

impl TransferListOptionProps {
    fn option(self) -> TransferListOption {
        let mut option = TransferListOption::new(self.value, self.label)
            .transfer_disabled(self.is_transfer_disabled);
        if let Some(description) = self.description {
            option = option.description(description);
        }
        if let Some(group) = self.group {
            option = option.group(group);
        }
        if let Some(message) = self.disabled_message {
            option = option.disabled_message(message);
        }
        option
    }
}

pub(super) fn transfer_list(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: TransferListProps = parse(props)?;
    let render = render_option(p.render_option, &id, TransferListOption::label)?;
    Ok(TransferList::new(id, p.label)
        .label_hidden(p.is_label_hidden)
        .options(p.options.into_iter().map(TransferListOptionProps::option))
        .value(p.value)
        .has_search(p.has_search)
        .disabled(p.is_disabled)
        .has_select_all(p.has_select_all)
        .has_clear(p.has_clear)
        .when_some(p.description, TransferList::description)
        .when_some(p.selected_label, TransferList::selected_label)
        .when_some(p.available_label, TransferList::available_label)
        .when_some(p.search_label, TransferList::search_label)
        .when_some(p.search_placeholder, TransferList::search_placeholder)
        .when_some(p.selected_empty_text, TransferList::selected_empty_text)
        .when_some(p.available_empty_text, TransferList::available_empty_text)
        .when_some(p.empty_search_text, TransferList::empty_search_text)
        .when_some(p.reorderable, |list, reorderable| {
            list.reorderable(reorderable.build())
        })
        .when_some(render, TransferList::render_option)
        .into_any_element())
}

/// Astryx's `renderOption`, written as the element it returns, with
/// `{label}` for the option's `label` (the web harness does the same).
pub(super) fn render_option<O: 'static>(
    template: Option<Value>,
    id: &ElementId,
    label: fn(&O) -> &gpui::SharedString,
) -> Result<Option<impl Fn(&O, &mut Window, &mut App) -> AnyElement + use<O>>, String> {
    let Some(template) = template else {
        return Ok(None);
    };
    let id = id.clone();
    let render = move |label: &str| -> Result<AnyElement, String> {
        let written = template.to_string().replace("{label}", label);
        serde_json::from_str::<ElementProp>(&written)
            .map_err(|e| format!("renderOption: {e}"))?
            .build(&id, label)
    };
    render("label")?;
    Ok(Some(move |option: &O, _: &mut Window, _: &mut App| {
        render(label(option)).expect("the renderer built when the case was read")
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct TransferListSelectorProps {
    label: String,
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
    #[serde(default)]
    is_loading: bool,
    status: Option<StatusProps>,
    status_variant: Option<Astryx<FieldStatusVariant>>,
    #[serde(default)]
    size: Astryx<ElementSize>,
    width: Option<f32>,
    #[serde(default)]
    placement: Astryx<PopoverPlacement>,
    trigger_label: Option<String>,
    options: Vec<TransferListOptionProps>,
    value: Vec<String>,
    #[serde(default)]
    commit_behavior: Astryx<TransferListCommitBehavior>,
    apply_label: Option<String>,
    cancel_label: Option<String>,
    selected_label: Option<String>,
    available_label: Option<String>,
    #[serde(default)]
    has_search: bool,
    search_label: Option<String>,
    search_placeholder: Option<String>,
    reorderable: Option<ReorderableProp>,
    #[serde(default)]
    has_select_all: bool,
    #[serde(default)]
    has_clear: bool,
    render_option: Option<Value>,
    selected_empty_text: Option<String>,
    available_empty_text: Option<String>,
    empty_search_text: Option<String>,
    /// Astryx's `ref` to the trigger, written as what a case asks of it.
    r#ref: Option<SelectorHandleRef>,
}

pub(super) fn transfer_list_selector(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: TransferListSelectorProps = parse(props)?;
    let render = render_option(p.render_option, &id, TransferListOption::label)?;
    Ok(TransferListSelector::new(id, p.label)
        .label_hidden(p.is_label_hidden)
        .when_some(p.description, TransferListSelector::description)
        .when_some(p.label_tooltip, TransferListSelector::label_tooltip)
        .optional(p.is_optional)
        .required(p.is_required)
        .disabled(p.is_disabled)
        .loading(p.is_loading)
        .when_some(p.status, |sel, status| sel.status(status.status()))
        .when_some(p.status_variant, |sel, v| sel.status_variant(v.0))
        .size(p.size.0)
        .when_some(p.width, |sel, w| sel.width(px(w)))
        .placement(p.placement.0)
        .when_some(p.trigger_label, TransferListSelector::trigger_label)
        .options(p.options.into_iter().map(TransferListOptionProps::option))
        .value(p.value)
        .commit_behavior(p.commit_behavior.0)
        .when_some(p.apply_label, TransferListSelector::apply_label)
        .when_some(p.cancel_label, TransferListSelector::cancel_label)
        .when_some(p.selected_label, TransferListSelector::selected_label)
        .when_some(p.available_label, TransferListSelector::available_label)
        .has_search(p.has_search)
        .when_some(p.search_label, TransferListSelector::search_label)
        .when_some(
            p.search_placeholder,
            TransferListSelector::search_placeholder,
        )
        .when_some(p.reorderable, |sel, reorderable| {
            sel.reorderable(reorderable.build())
        })
        .has_select_all(p.has_select_all)
        .has_clear(p.has_clear)
        .when_some(render, TransferListSelector::render_option)
        .when_some(
            p.selected_empty_text,
            TransferListSelector::selected_empty_text,
        )
        .when_some(
            p.available_empty_text,
            TransferListSelector::available_empty_text,
        )
        .when_some(p.empty_search_text, TransferListSelector::empty_search_text)
        .default_open(matches!(p.r#ref, Some(SelectorHandleRef::Open)))
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct TreeListProps {
    items: Vec<TreeListItemProps>,
    #[serde(default)]
    density: Astryx<TreeListDensity>,
    #[serde(default)]
    variant: Astryx<TreeListVariant>,
    header: Option<ElementProp>,
    style: Option<WidthStyle>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TreeListItemProps {
    id: String,
    label: String,
    description: Option<String>,
    start_content: Option<ElementProp>,
    end_content: Option<ElementProp>,
    #[serde(default)]
    children: Vec<TreeListItemProps>,
    #[serde(default)]
    on_click: bool,
    href: Option<String>,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    is_selected: bool,
    #[serde(default)]
    is_expanded: bool,
}

impl TreeListItemProps {
    fn build(self, tree: &ElementId) -> Result<TreeListItem, String> {
        let row = ElementId::Name(format!("{tree}-{}", self.id).into());
        let start = self
            .start_content
            .map(|e| e.build(&row, "start"))
            .transpose()?;
        let end = self.end_content.map(|e| e.build(&row, "end")).transpose()?;
        let children = self
            .children
            .into_iter()
            .map(|child| child.build(tree))
            .collect::<Result<Vec<_>, _>>()?;
        let mut item = TreeListItem::new(self.id, self.label)
            .disabled(self.is_disabled)
            .selected(self.is_selected)
            .expanded(self.is_expanded)
            .items(children);
        if self.on_click {
            item = item.on_click(|_, _, _| {});
        }
        if let Some(description) = self.description {
            item = item.description(description);
        }
        if let Some(href) = self.href {
            item = item.href(href);
        }
        if let Some(start) = start {
            item = item.start_content(start);
        }
        if let Some(end) = end {
            item = item.end_content(end);
        }
        Ok(item)
    }
}

pub(super) fn tree_list(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: TreeListProps = parse(props)?;
    let header = p.header.map(|e| e.build(&id, "header")).transpose()?;
    let items = p
        .items
        .into_iter()
        .map(|item| item.build(&id))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(TreeList::new(id)
        .density(p.density.0)
        .variant(p.variant.0)
        .items(items)
        .when_some(header, TreeList::header)
        .when_some(p.style, |tree, style| tree.w(px(style.width)))
        .into_any_element())
}
