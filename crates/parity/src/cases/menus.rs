//! Dropdown, context and more menus.

use serde::Deserialize;
use serde_json::{Map, Value};

use gpui_asterism::{
    AnyElement, ButtonVariant, ContextMenu, DropdownMenu, DropdownMenuCheckboxItem,
    DropdownMenuDivider, DropdownMenuEntry, DropdownMenuGroup, DropdownMenuItem,
    DropdownMenuItemVariant, DropdownMenuRadioGroup, DropdownMenuRadioItem, DropdownMenuSubMenu,
    DropdownMenuSubMenuPresentation, ElementId, ElementSize, IntoElement, MoreMenu,
    ParentElement as _, PopoverAlignment, PopoverPlacement, prelude::FluentBuilder as _, px,
};

use super::{Astryx, Child, Children, ElementProp, buttons::typed_button, parse};

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct DropdownMenuProps {
    /// Button props, as `Button`'s case props.
    button: Option<Map<String, Value>>,
    is_menu_open: Option<bool>,
    has_chevron: Option<bool>,
    menu_width: Option<f32>,
    menu_max_height: Option<f32>,
    #[serde(default)]
    placement: Astryx<PopoverPlacement>,
    #[serde(default)]
    alignment: Astryx<PopoverAlignment>,
    header: Option<ElementProp>,
    footer: Option<ElementProp>,
    /// A handler, which the harness passes as a no-op for `true`.
    on_click: Option<bool>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct DropdownMenuItemProps {
    label: String,
    description: Option<String>,
    icon: Option<String>,
    end_content: Option<ElementProp>,
    href: Option<String>,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    variant: Astryx<DropdownMenuItemVariant>,
    has_close_on_select: Option<bool>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct DropdownMenuCheckboxItemProps {
    label: String,
    description: Option<String>,
    icon: Option<String>,
    end_content: Option<ElementProp>,
    #[serde(default)]
    value: bool,
    #[serde(default)]
    is_disabled: bool,
    has_close_on_select: Option<bool>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct DropdownMenuRadioGroupProps {
    label: String,
    value: Option<String>,
    /// Astryx requires a handler; the harness passes a no-op for `true`.
    on_change: Option<bool>,
    has_close_on_select: Option<bool>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct DropdownMenuRadioItemProps {
    value: String,
    label: String,
    description: Option<String>,
    icon: Option<String>,
    end_content: Option<ElementProp>,
    #[serde(default)]
    is_disabled: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct DropdownMenuGroupProps {
    title: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DropdownMenuDividerProps {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct DropdownMenuSubMenuProps {
    label: String,
    description: Option<String>,
    icon: Option<String>,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    has_spinner: bool,
    menu_width: Option<f32>,
    /// A handler, which the harness passes as a no-op for `true`.
    on_open_change: Option<bool>,
    #[serde(default)]
    presentation: Astryx<DropdownMenuSubMenuPresentation>,
    /// In milliseconds.
    delay: Option<u64>,
    /// In milliseconds.
    hide_delay: Option<u64>,
    header: Option<ElementProp>,
    footer: Option<ElementProp>,
}

pub(super) fn dropdown_menu(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: DropdownMenuProps = parse(props)?;
    let button_id = ElementId::Name(format!("{id}-button").into());
    let button = p
        .button
        .map(|button| typed_button(&button, button_id).map_err(|e| format!("button: {e}")))
        .transpose()?;
    let entries = menu_entries(children.components()?, &id)?;
    let header = p.header.map(|e| e.build(&id, "header")).transpose()?;
    let footer = p.footer.map(|e| e.build(&id, "footer")).transpose()?;
    Ok(DropdownMenu::new(id)
        .when_some(button, DropdownMenu::button)
        .when_some(p.is_menu_open, DropdownMenu::open)
        .when_some(p.has_chevron, DropdownMenu::has_chevron)
        .when_some(p.menu_width, |menu, width| menu.menu_width(px(width)))
        .when_some(p.menu_max_height, |menu, height| {
            menu.menu_max_height(px(height))
        })
        .placement(p.placement.0)
        .alignment(p.alignment.0)
        .when_some(header, DropdownMenu::header)
        .when_some(footer, DropdownMenu::footer)
        .when(p.on_click == Some(true), |menu| menu.on_click(|_, _, _| {}))
        .children(entries)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct ContextMenuProps {
    /// Astryx's `ContextMenuOption` data rows.
    items: Option<Vec<Value>>,
    /// The rows as components (`ContextMenuItem` and the rest).
    menu_content: Option<Value>,
    menu_width: Option<f32>,
    size: Option<Astryx<ElementSize>>,
    label: Option<String>,
    #[serde(default)]
    is_disabled: bool,
    /// A handler, which the harness passes as a no-op for `true`.
    on_open_change: Option<bool>,
}

pub(super) fn context_menu(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ContextMenuProps = parse(props)?;
    let rows = match (p.items, p.menu_content) {
        (Some(items), None) => menu_data(&items)?,
        (None, Some(content)) => content,
        (None, None) => Value::Array(Vec::new()),
        (Some(_), Some(_)) => {
            return Err("ContextMenu takes `items` or `menuContent`, not both".into());
        }
    };
    let rows = Children {
        value: Some(&rows),
        used: false,
    }
    .components()?;
    let entries = menu_entries(rows, &id)?;
    Ok(ContextMenu::new(id.clone())
        .when_some(p.menu_width, |menu, width| menu.menu_width(px(width)))
        .when_some(p.size, |menu, size| menu.size(size.0))
        .when_some(p.label, ContextMenu::label)
        .disabled(p.is_disabled)
        .when(p.on_open_change == Some(true), |menu| {
            menu.on_open_change(|_, _, _| {})
        })
        .items(entries)
        .children(children.elements(&id)?)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct MoreMenuProps {
    /// Astryx's `DropdownMenuOption` data rows.
    items: Vec<Value>,
    label: Option<String>,
    #[serde(default)]
    variant: Option<Astryx<ButtonVariant>>,
    size: Option<Astryx<ElementSize>>,
    icon: Option<ElementProp>,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    placement: Astryx<PopoverPlacement>,
    #[serde(default)]
    alignment: Astryx<PopoverAlignment>,
    is_menu_open: Option<bool>,
    /// A handler, which the harness passes as a no-op for `true`.
    on_open_change: Option<bool>,
}

pub(super) fn more_menu(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: MoreMenuProps = parse(props)?;
    let rows = menu_data(&p.items)?;
    let rows = Children {
        value: Some(&rows),
        used: false,
    }
    .components()?;
    let entries = menu_entries(rows, &id)?;
    let icon = p.icon.map(|icon| icon.build(&id, "icon")).transpose()?;
    Ok(MoreMenu::new(id)
        .when_some(p.label, MoreMenu::label)
        .when_some(p.variant, |menu, variant| menu.variant(variant.0))
        .when_some(p.size, |menu, size| menu.size(size.0))
        .when_some(icon, MoreMenu::icon)
        .disabled(p.is_disabled)
        .placement(p.placement.0)
        .alignment(p.alignment.0)
        .when_some(p.is_menu_open, MoreMenu::open)
        .when(p.on_open_change == Some(true), |menu| {
            menu.on_open_change(|_, _, _| {})
        })
        .children(entries)
        .into_any_element())
}

/// Astryx's `DropdownMenuOption[]` data rows, as the compound children
/// `menu_entries` reads: an item (a submenu when it has `items`), a
/// `{type: "divider"}` or a `{type: "section", title, items}`.
pub(super) fn menu_data(options: &[Value]) -> Result<Value, String> {
    options
        .iter()
        .map(|option| {
            let Value::Object(option) = option else {
                return Err(format!("a menu option must be an object, got {option}"));
            };
            let mut props = option.clone();
            let items = props.remove("items");
            let node = |component: &str, props: Map<String, Value>, children: Option<Value>| {
                let mut node = Map::new();
                node.insert("component".into(), component.into());
                node.insert("props".into(), Value::Object(props));
                if let Some(children) = children {
                    node.insert("children".into(), children);
                }
                Value::Object(node)
            };
            let rows = |items: Option<Value>| match items {
                Some(Value::Array(items)) => menu_data(&items).map(Some),
                Some(other) => Err(format!("menu option items must be an array, got {other}")),
                None => Ok(None),
            };
            props.remove("id");
            Ok(
                match props.remove("type").as_ref().and_then(Value::as_str) {
                    Some("divider") => node("DropdownMenuDivider", props, None),
                    Some("section") => node("DropdownMenuGroup", props, rows(items)?),
                    Some(other) => return Err(format!("unknown menu option type `{other}`")),
                    None if items.is_some() => node("DropdownMenuSubMenu", props, rows(items)?),
                    None => node("DropdownMenuItem", props, None),
                },
            )
        })
        .collect::<Result<Vec<_>, _>>()
        .map(Value::Array)
}

/// A row component's `DropdownMenu` name: Astryx also exports the rows
/// under `ContextMenu` names.
fn menu_row(component: &str) -> String {
    component.strip_prefix("ContextMenu").map_or_else(
        || component.to_owned(),
        |rest| format!("DropdownMenu{rest}"),
    )
}

/// A menu's compound children, read as rows.
pub(super) fn menu_entries(
    children: Vec<Child<'_>>,
    parent: &ElementId,
) -> Result<Vec<DropdownMenuEntry>, String> {
    let no_children = |child: &Child<'_>| match child.children {
        Some(_) => Err(format!("{} does not take children", child.component)),
        None => Ok(()),
    };
    children
        .into_iter()
        .enumerate()
        .map(|(i, child)| {
            let id = ElementId::Name(format!("{parent}-{i}").into());
            let name = menu_row(child.component);
            let at = |e: String| format!("{name}: {e}");
            Ok(match name.as_str() {
                "DropdownMenuItem" => {
                    no_children(&child)?;
                    let p: DropdownMenuItemProps = parse(child.props).map_err(at)?;
                    let end = p.end_content.map(|e| e.build(&id, "end")).transpose()?;
                    DropdownMenuItem::new(p.label)
                        .variant(p.variant.0)
                        .disabled(p.is_disabled)
                        .when_some(p.description, DropdownMenuItem::description)
                        .when_some(p.icon, |item, name| item.icon_named(&name))
                        .when_some(p.href, DropdownMenuItem::href)
                        .when_some(end, DropdownMenuItem::end_content)
                        .when_some(p.has_close_on_select, DropdownMenuItem::close_on_select)
                        .into()
                }
                "DropdownMenuCheckboxItem" => {
                    no_children(&child)?;
                    let p: DropdownMenuCheckboxItemProps = parse(child.props).map_err(at)?;
                    let end = p.end_content.map(|e| e.build(&id, "end")).transpose()?;
                    DropdownMenuCheckboxItem::new(p.label)
                        .checked(p.value)
                        .disabled(p.is_disabled)
                        .when_some(p.description, DropdownMenuCheckboxItem::description)
                        .when_some(p.icon, |item, name| item.icon_named(&name))
                        .when_some(end, DropdownMenuCheckboxItem::end_content)
                        .when_some(
                            p.has_close_on_select,
                            DropdownMenuCheckboxItem::close_on_select,
                        )
                        .into()
                }
                "DropdownMenuRadioGroup" => {
                    let p: DropdownMenuRadioGroupProps = parse(child.props).map_err(at)?;
                    let mut group = DropdownMenuRadioGroup::new(p.label)
                        .when_some(p.value, DropdownMenuRadioGroup::value)
                        .when(p.on_change == Some(true), |group| {
                            group.on_change(|_, _, _| {})
                        })
                        .when_some(
                            p.has_close_on_select,
                            DropdownMenuRadioGroup::close_on_select,
                        );
                    let items = Children {
                        value: child.children,
                        used: false,
                    }
                    .components()?;
                    for (j, item) in items.into_iter().enumerate() {
                        if menu_row(item.component) != "DropdownMenuRadioItem" {
                            return Err(format!(
                                "a DropdownMenuRadioGroup child must be a DropdownMenuRadioItem, got {}",
                                item.component
                            ));
                        }
                        no_children(&item)?;
                        let p: DropdownMenuRadioItemProps = parse(item.props)
                            .map_err(|e| format!("DropdownMenuRadioItem: {e}"))?;
                        let item_id = ElementId::Name(format!("{id}-{j}").into());
                        let end = p.end_content.map(|e| e.build(&item_id, "end")).transpose()?;
                        group = group.child(
                            DropdownMenuRadioItem::new(p.value, p.label)
                                .disabled(p.is_disabled)
                                .when_some(p.description, DropdownMenuRadioItem::description)
                                .when_some(p.icon, |item, name| item.icon_named(&name))
                                .when_some(end, DropdownMenuRadioItem::end_content),
                        );
                    }
                    group.into()
                }
                "DropdownMenuGroup" => {
                    let p: DropdownMenuGroupProps = parse(child.props).map_err(at)?;
                    let rows = Children {
                        value: child.children,
                        used: false,
                    }
                    .components()?;
                    DropdownMenuGroup::new()
                        .when_some(p.title, DropdownMenuGroup::title)
                        .children(menu_entries(rows, &id)?)
                        .into()
                }
                "DropdownMenuSubMenu" => {
                    let p: DropdownMenuSubMenuProps = parse(child.props).map_err(at)?;
                    let rows = Children {
                        value: child.children,
                        used: false,
                    }
                    .components()?;
                    let header = p.header.map(|e| e.build(&id, "header")).transpose()?;
                    let footer = p.footer.map(|e| e.build(&id, "footer")).transpose()?;
                    let ms = std::time::Duration::from_millis;
                    DropdownMenuSubMenu::new(p.label)
                        .disabled(p.is_disabled)
                        .has_spinner(p.has_spinner)
                        .presentation(p.presentation.0)
                        .when_some(p.description, DropdownMenuSubMenu::description)
                        .when_some(p.icon, |item, name| item.icon_named(&name))
                        .when_some(p.menu_width, |sub, width| sub.menu_width(px(width)))
                        .when(p.on_open_change == Some(true), |sub| {
                            sub.on_open_change(|_, _, _| {})
                        })
                        .when_some(p.delay, |sub, delay| sub.delay(ms(delay)))
                        .when_some(p.hide_delay, |sub, delay| sub.hide_delay(ms(delay)))
                        .when_some(header, DropdownMenuSubMenu::header)
                        .when_some(footer, DropdownMenuSubMenu::footer)
                        .children(menu_entries(rows, &id)?)
                        .into()
                }
                "DropdownMenuDivider" => {
                    no_children(&child)?;
                    let _: DropdownMenuDividerProps = parse(child.props).map_err(at)?;
                    DropdownMenuDivider::new().into()
                }
                other => return Err(format!("a DropdownMenu child cannot be a {other}")),
            })
        })
        .collect()
}
