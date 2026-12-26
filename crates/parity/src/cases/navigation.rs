//! Navigation bars, tabs, breadcrumbs, steps and pages.

use serde::Deserialize;
use serde_json::{Map, Value};

use gpui_asterism::{
    AnyElement, App, AppShell, AppShellBreakpoint, AppShellVariant, Axis, BreadcrumbItem,
    Breadcrumbs, BreadcrumbsVariant, ElementId, ElementSize, IntoElement, NavHeadingMenu,
    NavHeadingMenuItem, NavIcon, Pagination, PaginationSize, PaginationVariant, ParentElement as _,
    SideNav, SideNavCollapseButton, SideNavHeading, SideNavItem, SideNavSection, StepIndicator,
    StepIndicatorPosition, StepStatus, Stepper, StepperCollapsedVariant, StepperDensity,
    Styled as _, Tab, TabList, TabListEdge, TabListLayout, TabListOverflow, TabMenu, TabMenuOption,
    TopNav, TopNavHeading, TopNavItem, TopNavMegaMenu, TopNavMegaMenuFeaturedCard,
    TopNavMegaMenuItem, TopNavMenu, TopNavMenuItem, Window, prelude::FluentBuilder as _, px,
};

use super::{
    Astryx, Children, ElementProp,
    display::typed_icon,
    layout::DividerStyle,
    menus::{menu_data, menu_entries},
    node,
    overlays::svg_image,
    parse,
    values::{ElementOrListProp, IconProp, Step},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct BreadcrumbsProps {
    separator: Option<String>,
    variant: Option<Astryx<BreadcrumbsVariant>>,
    label: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct BreadcrumbItemProps {
    href: Option<String>,
    /// Whether the case passes a click handler.
    #[serde(default)]
    on_click: bool,
    is_current: Option<bool>,
    start_icon: Option<ElementProp>,
    /// Astryx's `DropdownMenuOption` data rows.
    menu: Option<Vec<Value>>,
    menu_size: Option<Astryx<ElementSize>>,
}

pub(super) fn breadcrumbs(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: BreadcrumbsProps = parse(props)?;
    let mut trail = Breadcrumbs::new(id.clone())
        .when_some(p.separator, Breadcrumbs::separator)
        .when_some(p.variant, |this, variant| this.variant(variant.0))
        .when_some(p.label, Breadcrumbs::label);
    for (i, child) in children.components()?.into_iter().enumerate() {
        if child.component != "BreadcrumbItem" {
            return Err(format!(
                "a child must be a BreadcrumbItem, got {}",
                child.component
            ));
        }
        let Some(Value::String(label)) = child.children else {
            return Err("a BreadcrumbItem's children must be text".into());
        };
        let item: BreadcrumbItemProps =
            parse(child.props).map_err(|e| format!("BreadcrumbItem: {e}"))?;
        let item_id = ElementId::Name(format!("{id}-item-{i}").into());
        let icon = item
            .start_icon
            .map(|icon| icon.build(&item_id, "icon"))
            .transpose()?;
        let menu = item
            .menu
            .as_ref()
            .map(|options| {
                let rows = menu_data(options)?;
                let rows = Children {
                    value: Some(&rows),
                    used: false,
                }
                .components()?;
                menu_entries(rows, &item_id)
            })
            .transpose()?;
        trail = trail.child(
            BreadcrumbItem::new(item_id, label.clone())
                .when_some(item.href, BreadcrumbItem::href)
                .when(item.on_click, |this| this.on_click(|_, _, _| {}))
                .when_some(item.is_current, BreadcrumbItem::current)
                .when_some(icon, BreadcrumbItem::start_icon)
                .when_some(menu, BreadcrumbItem::menu)
                .when_some(item.menu_size, |this, size| this.menu_size(size.0)),
        );
    }
    Ok(trail.into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct StepperProps {
    active_step: usize,
    orientation: Option<Astryx<Axis>>,
    /// Whether the case passes a click handler.
    #[serde(default)]
    on_step_click: bool,
    label: Option<String>,
    density: Option<Astryx<StepperDensity>>,
    indicator_position: Option<Astryx<StepIndicatorPosition>>,
    horizontal_options: Option<StepperHorizontalOptions>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct StepperHorizontalOptions {
    minimum_step_width: Option<f32>,
    collapsed_variant: Option<Astryx<StepperCollapsedVariant>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct StepProps {
    /// The step's index, which the Rust API takes from its position.
    step: usize,
    label: String,
    description: Option<String>,
    status: Option<Astryx<StepStatus>>,
    indicator: Option<StepIndicatorProp>,
    is_disabled: Option<bool>,
    is_optional: Option<bool>,
    end_content: Option<ElementProp>,
    density: Option<Astryx<StepperDensity>>,
}

/// A Step's `indicator`: a named kind or an element.
#[derive(Deserialize)]
#[serde(untagged)]
enum StepIndicatorProp {
    Named(Astryx<StepIndicator>),
    Element(ElementProp),
}

pub(super) fn stepper(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: StepperProps = parse(props)?;
    let options = p.horizontal_options;
    let mut stepper = Stepper::new(id.clone(), p.active_step)
        .when_some(p.orientation, |this, axis| this.orientation(axis.0))
        .when(p.on_step_click, |this| this.on_step_click(|_, _, _| {}))
        .when_some(p.label, Stepper::label)
        .when_some(p.density, |this, density| this.density(density.0))
        .when_some(p.indicator_position, |this, position| {
            this.indicator_position(position.0)
        })
        .when_some(
            options.as_ref().and_then(|o| o.minimum_step_width),
            Stepper::minimum_step_width,
        )
        .when_some(
            options.and_then(|o| o.collapsed_variant),
            |this, variant| this.collapsed_variant(variant.0),
        );
    for (i, child) in children.components()?.into_iter().enumerate() {
        if child.component != "Step" {
            return Err(format!("a child must be a Step, got {}", child.component));
        }
        let s: StepProps = parse(child.props).map_err(|e| format!("Step: {e}"))?;
        if s.step != i {
            return Err(format!("Step {i} has `step` {}: steps go in order", s.step));
        }
        let step_id = ElementId::Name(format!("{id}-step-{i}").into());
        let end = s
            .end_content
            .map(|end| end.build(&step_id, "end"))
            .transpose()?;
        let content = Children {
            value: child.children,
            used: false,
        }
        .elements(&step_id)?;
        let mut step = gpui_asterism::Step::new(s.label)
            .when_some(s.description, gpui_asterism::Step::description)
            .when_some(s.status, |this, status| this.status(status.0))
            .when_some(s.is_disabled, gpui_asterism::Step::disabled)
            .when_some(s.is_optional, gpui_asterism::Step::optional)
            .when_some(end, gpui_asterism::Step::end_content)
            .when_some(s.density, |this, density| this.density(density.0))
            .children(content);
        match s.indicator {
            None => {}
            Some(StepIndicatorProp::Named(kind)) => step = step.indicator(kind.0),
            Some(StepIndicatorProp::Element(element)) => {
                step = step.indicator_element(element.build(&step_id, "indicator")?);
            }
        }
        stepper = stepper.step(step);
    }
    Ok(stepper.into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct NavHeadingMenuProps {
    #[serde(default)]
    size: Astryx<ElementSize>,
    min_width: Option<f32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct NavHeadingMenuItemProps {
    label: String,
    description: Option<String>,
    icon: Option<IconProp>,
    href: Option<String>,
    #[serde(default)]
    is_disabled: bool,
}

/// Its rows are data to it, and what else it holds is drawn as it is.
pub(super) fn nav_heading_menu(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: NavHeadingMenuProps = parse(props)?;
    let mut menu = NavHeadingMenu::new(id.clone())
        .size(p.size.0)
        .when_some(p.min_width, |menu, width| menu.min_width(px(width)));
    for (i, child) in children.components()?.into_iter().enumerate() {
        let child_id = ElementId::Name(format!("{id}-{i}").into());
        if child.component != "NavHeadingMenuItem" {
            menu = menu.child(node(
                child.component,
                child.props,
                child.children,
                child_id,
            )?);
            continue;
        }
        if child.children.is_some() {
            return Err("NavHeadingMenuItem does not take children".into());
        }
        let item: NavHeadingMenuItemProps =
            parse(child.props).map_err(|e| format!("NavHeadingMenuItem: {e}"))?;
        let mut row = NavHeadingMenuItem::new(item.label)
            .disabled(item.is_disabled)
            .when_some(item.description, NavHeadingMenuItem::description)
            .when_some(item.href, NavHeadingMenuItem::href);
        row = match item.icon {
            Some(IconProp::Name(name)) => row.icon_named(&name),
            Some(IconProp::Element(icon)) => row.icon(icon.build(&child_id, "icon")?),
            None => row,
        };
        menu = menu.item(row);
    }
    Ok(menu.into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct NavIconProps {
    icon: ElementProp,
}

pub(super) fn nav_icon(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    Ok(typed_nav_icon(props, id)?.into_any_element())
}

fn typed_nav_icon(props: &Map<String, Value>, id: ElementId) -> Result<NavIcon, String> {
    let p: NavIconProps = parse(props)?;
    Ok(NavIcon::new(p.icon.build(&id, "icon")?))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct PaginationProps {
    page: usize,
    /// A handler, which the harness passes as a no-op for `true`.
    #[serde(default)]
    on_change: bool,
    total_items: Option<usize>,
    total_pages: Option<usize>,
    #[serde(default)]
    has_more: bool,
    page_size: Option<usize>,
    #[serde(default)]
    page_size_options: Vec<usize>,
    #[serde(default)]
    variant: Astryx<PaginationVariant>,
    page_label: Option<String>,
    has_first_last: Option<bool>,
    step: Option<usize>,
    sibling_count: Option<usize>,
    #[serde(default)]
    size: Astryx<PaginationSize>,
    #[serde(default)]
    is_disabled: bool,
    label: Option<String>,
}

pub(super) fn pagination(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: PaginationProps = parse(props)?;
    Ok(Pagination::new(id, p.page)
        .when(p.on_change, |this| this.on_change(|_, _, _| {}))
        .when_some(p.total_items, Pagination::total_items)
        .when_some(p.total_pages, Pagination::total_pages)
        .has_more(p.has_more)
        .when_some(p.page_size, Pagination::page_size)
        .page_size_options(p.page_size_options)
        .variant(p.variant.0)
        .when_some(p.page_label, Pagination::page_label)
        .when_some(p.has_first_last, Pagination::has_first_last)
        .when_some(p.step, Pagination::step)
        .when_some(p.sibling_count, Pagination::sibling_count)
        .size(p.size.0)
        .disabled(p.is_disabled)
        .when_some(p.label, Pagination::label)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct TabListProps {
    value: String,
    size: Option<Astryx<ElementSize>>,
    #[serde(default)]
    layout: Astryx<TabListLayout>,
    #[serde(default)]
    has_divider: bool,
    #[serde(default)]
    overflow: Astryx<TabListOverflow>,
    edge: Option<Astryx<TabListEdge>>,
    /// Astryx's deprecated spelling of `edge: "bleed"`; `edge` wins.
    #[serde(default)]
    is_full_bleed: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct TabProps {
    value: String,
    label: String,
    /// Astryx's Tab has no `isDisabled`: it reads `aria-disabled` from the
    /// props it passes on.
    #[serde(default, rename = "aria-disabled")]
    aria_disabled: bool,
    #[serde(default)]
    is_label_hidden: bool,
    icon: Option<ElementProp>,
    selected_icon: Option<ElementProp>,
    end_content: Option<ElementProp>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct TabMenuProps {
    label: String,
    options: Vec<TabMenuOptionProps>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TabMenuOptionProps {
    value: String,
    label: String,
    icon: Option<IconProp>,
}

pub(super) fn tab_list(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    typed_tab_list(props, children, id).map(IntoElement::into_any_element)
}

pub(super) fn typed_tab_list(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<TabList, String> {
    let p: TabListProps = parse(props)?;
    let mut list = TabList::new(id.clone())
        .value(p.value)
        .when_some(p.size, |list, size| list.size(size.0))
        .layout(p.layout.0)
        .divider(p.has_divider)
        .overflow(p.overflow.0)
        .edge(match p.edge {
            Some(edge) => edge.0,
            None if p.is_full_bleed => TabListEdge::Bleed,
            None => TabListEdge::Padded,
        });
    for (n, child) in children.components()?.into_iter().enumerate() {
        if child.children.is_some() {
            return Err(format!("{} does not take children", child.component));
        }
        match child.component {
            "Tab" => {
                let tab: TabProps = parse(child.props).map_err(|e| format!("Tab: {e}"))?;
                let mut entry = Tab::new(tab.value, tab.label)
                    .disabled(tab.aria_disabled)
                    .label_hidden(tab.is_label_hidden);
                if let Some(el) = tab.icon {
                    entry = entry.icon(el.build(&id, &format!("tab-{n}-icon"))?);
                }
                if let Some(el) = tab.selected_icon {
                    entry = entry.selected_icon(el.build(&id, &format!("tab-{n}-selected-icon"))?);
                }
                if let Some(el) = tab.end_content {
                    entry = entry.end_content(el.build(&id, &format!("tab-{n}-end"))?);
                }
                list = list.tab(entry);
            }
            "TabMenu" => {
                let menu: TabMenuProps = parse(child.props).map_err(|e| format!("TabMenu: {e}"))?;
                let mut options = Vec::new();
                for (k, option) in menu.options.into_iter().enumerate() {
                    let entry = TabMenuOption::new(option.value, option.label);
                    options.push(match option.icon {
                        Some(IconProp::Name(name)) => entry.icon_named(&name),
                        Some(IconProp::Element(el)) => {
                            entry.icon(el.build(&id, &format!("menu-{n}-icon-{k}"))?)
                        }
                        None => entry,
                    });
                }
                list = list.menu(TabMenu::new(menu.label).options(options));
            }
            other => return Err(format!("a child must be a Tab or a TabMenu, got {other}")),
        }
    }
    Ok(list)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct SideNavCollapsibleConfig {
    default_is_collapsed: Option<bool>,
    is_collapsed: Option<bool>,
    has_button: Option<bool>,
    button_label: Option<String>,
    on_collapsed_change: Option<bool>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum SideNavCollapsibleProp {
    Bool(bool),
    Config(SideNavCollapsibleConfig),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct SideNavResizableConfig {
    default_width: Option<f32>,
    min_width: Option<f32>,
    max_width: Option<f32>,
    default_is_collapsed: Option<bool>,
    is_collapsed: Option<bool>,
    on_width_change: Option<bool>,
    on_collapse_change: Option<bool>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum SideNavResizableProp {
    Bool(bool),
    Config(SideNavResizableConfig),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct AppShellProps {
    #[serde(default)]
    variant: Astryx<AppShellVariant>,
    banner: Option<ElementProp>,
    top_nav: Option<ElementProp>,
    side_nav: Option<ElementProp>,
    content_padding: Option<Step>,
    mobile_nav: Option<ShellMobileNav>,
    style: ShellStyle,
}

/// A shell fills the window: a case gives it a size.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ShellStyle {
    width: Option<f32>,
    height: Option<f32>,
    /// Places what Astryx fixes to the window, the skip link, in the shell
    /// instead, where GPUI draws it.
    #[serde(rename = "contain")]
    _contain: Option<Containment>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
enum Containment {
    Layout,
}

/// Astryx's `mobileNav`: `false`, or how the shell's own behaves.
#[derive(Deserialize)]
#[serde(untagged)]
enum ShellMobileNav {
    Enabled(bool),
    Config(ShellMobileNavConfig),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ShellMobileNavConfig {
    #[serde(default)]
    breakpoint: Astryx<AppShellBreakpoint>,
    is_open: Option<bool>,
    has_toggle: Option<bool>,
}

pub(super) fn app_shell(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: AppShellProps = parse(props)?;
    let banner = p.banner.map(|b| b.build(&id, "banner")).transpose()?;
    // The shell builds them while it renders, past where an error can go.
    let nav = |nav: Option<ElementProp>, name: &'static str| {
        nav.map(|nav| {
            nav.build(&id, name)?;
            let id = id.clone();
            Ok::<_, String>(move |_: &mut Window, _: &mut App| {
                nav.build(&id, name).expect("it was built once already")
            })
        })
        .transpose()
    };
    let top_nav = nav(p.top_nav, "top-nav")?;
    let side_nav = nav(p.side_nav, "side-nav")?;
    let shell = match p.mobile_nav {
        None => AppShell::new(id.clone()),
        Some(ShellMobileNav::Enabled(enabled)) => AppShell::new(id.clone()).has_mobile_nav(enabled),
        Some(ShellMobileNav::Config(config)) => AppShell::new(id.clone())
            .breakpoint(config.breakpoint.0)
            .when_some(config.is_open, AppShell::mobile_nav_open)
            .when_some(config.has_toggle, AppShell::has_mobile_nav_toggle),
    };
    Ok(shell
        .variant(p.variant.0)
        .when_some(banner, AppShell::banner)
        .when_some(top_nav, AppShell::top_nav)
        .when_some(side_nav, AppShell::side_nav)
        .when_some(p.content_padding.map(|s| s.0), AppShell::content_padding)
        .when_some(p.style.width, |shell, width| shell.w(px(width)))
        .when_some(p.style.height, |shell, height| shell.h(px(height)))
        .children(children.elements(&id)?)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct SideNavProps {
    header: Option<ElementProp>,
    top_content: Option<ElementProp>,
    footer: Option<ElementProp>,
    footer_icons: Option<ElementOrListProp>,
    collapsible: Option<SideNavCollapsibleProp>,
    resizable: Option<SideNavResizableProp>,
    style: Option<DividerStyle>,
}

pub(super) fn side_nav(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: SideNavProps = parse(props)?;
    let mut nav = SideNav::new(id.clone());
    if let Some(header) = p.header {
        nav = nav.header(header.build(&id, "header")?);
    }
    if let Some(top) = p.top_content {
        nav = nav.top_content(top.build(&id, "top")?);
    }
    if let Some(footer) = p.footer {
        nav = nav.footer(footer.build(&id, "footer")?);
    }
    if let Some(icons) = p.footer_icons {
        nav = nav.footer_icons(icons.build(&id, "footer-icon")?);
    }
    if let Some(collapsible) = p.collapsible {
        match collapsible {
            SideNavCollapsibleProp::Bool(enabled) => nav = nav.collapsible(enabled),
            SideNavCollapsibleProp::Config(cfg) => {
                let _ = cfg.on_collapsed_change;
                nav = nav
                    .collapsible(true)
                    .when_some(cfg.default_is_collapsed, SideNav::default_collapsed)
                    .when_some(cfg.is_collapsed, SideNav::collapsed)
                    .when_some(cfg.has_button, SideNav::has_collapse_button)
                    .when_some(cfg.button_label, SideNav::collapse_button_label);
            }
        }
    }
    if let Some(resizable) = p.resizable {
        match resizable {
            SideNavResizableProp::Bool(enabled) => nav = nav.resizable(enabled),
            SideNavResizableProp::Config(cfg) => {
                let _ = (cfg.on_width_change, cfg.on_collapse_change);
                nav = nav
                    .resizable(true)
                    .when_some(cfg.default_width, |n, w| n.default_width(px(w)))
                    .when_some(cfg.min_width, |n, w| n.min_width(px(w)))
                    .when_some(cfg.max_width, |n, w| n.max_width(px(w)))
                    .when_some(cfg.default_is_collapsed, SideNav::default_collapsed)
                    .when_some(cfg.is_collapsed, SideNav::collapsed);
            }
        }
    }
    if let Some(style) = p.style {
        nav = nav
            .when_some(style.width, |n, w| n.w(px(w)))
            .when_some(style.height, |n, h| n.h(px(h)));
    }
    Ok(nav.children(children.elements(&id)?).into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct SideNavHeadingProps {
    heading: String,
    icon: Option<ElementProp>,
    heading_href: Option<String>,
    superheading: Option<String>,
    superheading_href: Option<String>,
    subheading: Option<String>,
    subheading_href: Option<String>,
    menu: Option<ElementProp>,
    header_end_content: Option<ElementProp>,
}

pub(super) fn side_nav_heading(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: SideNavHeadingProps = parse(props)?;
    let mut heading = SideNavHeading::new(id.clone(), p.heading)
        .when_some(p.heading_href, SideNavHeading::heading_href)
        .when_some(p.superheading, SideNavHeading::superheading)
        .when_some(p.superheading_href, SideNavHeading::superheading_href)
        .when_some(p.subheading, SideNavHeading::subheading)
        .when_some(p.subheading_href, SideNavHeading::subheading_href);
    if let Some(icon) = p.icon {
        // Both stay typed: the heading sets a NavIcon flush with its edge,
        // and a collapsed one draws an Icon in its menu too.
        let icon_id = ElementId::from(format!("{id}-icon"));
        heading = match icon.component.as_str() {
            "NavIcon" => heading.icon(typed_nav_icon(&icon.props, icon_id)?),
            "Icon" => heading.icon(typed_icon(&icon.props, icon_id)?),
            _ => heading.icon(icon.build(&id, "icon")?),
        };
    }
    if let Some(menu) = p.menu {
        heading = heading.menu(menu.build(&id, "menu")?);
    }
    if let Some(end) = p.header_end_content {
        heading = heading.header_end_content(end.build(&id, "end")?);
    }
    Ok(heading.into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct SideNavSectionProps {
    title: String,
    subtitle: Option<String>,
    end_content: Option<ElementProp>,
    #[serde(default)]
    is_header_hidden: bool,
}

pub(super) fn side_nav_section(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: SideNavSectionProps = parse(props)?;
    let mut section = SideNavSection::new(p.title)
        .when_some(p.subtitle, SideNavSection::subtitle)
        .header_hidden(p.is_header_hidden);
    if let Some(end) = p.end_content {
        section = section.end_content(end.build(&id, "end")?);
    }
    Ok(section.children(children.elements(&id)?).into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct SideNavItemCollapsibleConfig {
    default_is_collapsed: Option<bool>,
    is_collapsed: Option<bool>,
    on_collapsed_change: Option<bool>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum SideNavItemCollapsibleProp {
    Bool(bool),
    Config(SideNavItemCollapsibleConfig),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct SideNavItemProps {
    label: String,
    icon: Option<IconProp>,
    selected_icon: Option<IconProp>,
    #[serde(default)]
    is_selected: bool,
    #[serde(default)]
    is_disabled: bool,
    href: Option<String>,
    on_click: Option<bool>,
    end_content: Option<ElementProp>,
    actions: Option<ElementOrListProp>,
    collapsible: Option<SideNavItemCollapsibleProp>,
    #[serde(default)]
    size: Astryx<ElementSize>,
}

pub(super) fn side_nav_item(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: SideNavItemProps = parse(props)?;
    let mut item = SideNavItem::new(id.clone(), p.label)
        .selected(p.is_selected)
        .disabled(p.is_disabled)
        .size(p.size.0)
        .when_some(p.href, SideNavItem::href);
    if p.on_click == Some(true) {
        item = item.on_click(|_, _, _| {});
    }
    if let Some(icon) = p.icon {
        item = match icon {
            IconProp::Name(name) => item.icon_named(&name),
            IconProp::Element(el) => item.icon(el.build(&id, "icon")?),
        };
    }
    if let Some(icon) = p.selected_icon {
        item = match icon {
            IconProp::Name(name) => item.selected_icon_named(&name),
            IconProp::Element(el) => item.selected_icon(el.build(&id, "selected-icon")?),
        };
    }
    if let Some(end) = p.end_content {
        item = item.end_content(end.build(&id, "end")?);
    }
    if let Some(actions) = p.actions {
        let built = actions.build(&id, "action")?;
        if built.len() == 1 {
            item = item.actions(built.into_iter().next().unwrap());
        } else if !built.is_empty() {
            item = item.actions(gpui_asterism::div().flex().items_center().children(built));
        }
    }
    if let Some(collapsible) = p.collapsible {
        match collapsible {
            SideNavItemCollapsibleProp::Bool(enabled) => item = item.collapsible(enabled),
            SideNavItemCollapsibleProp::Config(cfg) => {
                let _ = cfg.on_collapsed_change;
                item = item
                    .collapsible(true)
                    .when_some(cfg.default_is_collapsed, SideNavItem::default_collapsed)
                    .when_some(cfg.is_collapsed, SideNavItem::collapsed);
            }
        }
    }
    Ok(item.children(children.elements(&id)?).into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct SideNavCollapseButtonProps {
    label: Option<String>,
    size: Option<Astryx<ElementSize>>,
    collapsible: Option<SideNavCollapsibleConfig>,
}

pub(super) fn side_nav_collapse_button(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: SideNavCollapseButtonProps = parse(props)?;
    let mut btn = SideNavCollapseButton::new(id.clone())
        .when_some(p.label, SideNavCollapseButton::label)
        .when_some(p.size, |b, s| b.size(s.0));
    if let Some(cfg) = p.collapsible {
        let _ = (
            cfg.default_is_collapsed,
            cfg.has_button,
            cfg.button_label,
            cfg.on_collapsed_change,
        );
        btn = btn.when_some(cfg.is_collapsed, SideNavCollapseButton::collapsed);
    }
    let mut kids = children.elements(&id)?;
    if let Some(icon) = kids.pop() {
        btn = btn.icon(icon);
    }
    Ok(btn.into_any_element())
}

#[derive(Deserialize)]
#[serde(untagged)]
enum HeadingProp {
    Title(String),
    Element(ElementProp),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct TopNavProps {
    heading: Option<HeadingProp>,
    start_content: Option<ElementOrListProp>,
    center_content: Option<ElementOrListProp>,
    end_content: Option<ElementOrListProp>,
    label: Option<String>,
}

pub(super) fn top_nav(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: TopNavProps = parse(props)?;
    let build = |content: Option<ElementOrListProp>, name| {
        content.map_or(Ok(Vec::new()), |content| content.build(&id, name))
    };
    let mut nav = TopNav::new(id.clone())
        .when_some(p.label, TopNav::label)
        .children(build(p.start_content, "start")?)
        .children(children.elements(&id)?);
    nav = match p.heading {
        None => nav,
        Some(HeadingProp::Title(title)) => nav.title(title),
        Some(HeadingProp::Element(heading)) => nav.heading(heading.build(&id, "heading")?),
    };
    for content in build(p.center_content, "center")? {
        nav = nav.center_content(content);
    }
    for content in build(p.end_content, "end")? {
        nav = nav.end_content(content);
    }
    Ok(nav.into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct TopNavItemProps {
    label: String,
    icon: Option<ElementProp>,
    #[serde(default)]
    is_icon_only: bool,
    #[serde(default)]
    is_selected: bool,
    #[serde(default)]
    is_disabled: bool,
    href: Option<String>,
    on_click: Option<bool>,
    #[serde(default)]
    size: Astryx<ElementSize>,
}

pub(super) fn top_nav_item(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: TopNavItemProps = parse(props)?;
    let mut item = TopNavItem::new(id.clone(), p.label)
        .icon_only(p.is_icon_only)
        .selected(p.is_selected)
        .disabled(p.is_disabled)
        .size(p.size.0)
        .when_some(p.href, TopNavItem::href);
    if p.on_click == Some(true) {
        item = item.on_click(|_, _, _| {});
    }
    if let Some(icon) = p.icon {
        item = match theme_icon(&icon) {
            Some(name) => item.icon_named(name),
            None => item.icon(icon.build(&id, "icon")?),
        };
    }
    Ok(item
        .children(children.text_or_elements(&id)?)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct TopNavHeadingProps {
    logo: Option<ElementProp>,
    logo_label: Option<String>,
    heading: Option<String>,
    heading_href: Option<String>,
    superheading: Option<String>,
    superheading_href: Option<String>,
    subheading: Option<String>,
    subheading_href: Option<String>,
    header_end_content: Option<ElementProp>,
    menu: Option<ElementProp>,
}

pub(super) fn top_nav_heading(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: TopNavHeadingProps = parse(props)?;
    let mut heading = TopNavHeading::new(id.clone())
        .when_some(p.logo_label, TopNavHeading::logo_label)
        .when_some(p.heading, TopNavHeading::heading)
        .when_some(p.heading_href, TopNavHeading::heading_href)
        .when_some(p.superheading, TopNavHeading::superheading)
        .when_some(p.superheading_href, TopNavHeading::superheading_href)
        .when_some(p.subheading, TopNavHeading::subheading)
        .when_some(p.subheading_href, TopNavHeading::subheading_href);
    if let Some(logo) = p.logo {
        // A NavIcon stays typed: the heading sets it flush with its edge.
        heading = if logo.component == "NavIcon" {
            heading.logo(typed_nav_icon(&logo.props, format!("{id}-logo").into())?)
        } else {
            heading.logo(logo.build(&id, "logo")?)
        };
    }
    if let Some(end) = p.header_end_content {
        heading = heading.header_end_content(end.build(&id, "end")?);
    }
    if let Some(menu) = p.menu {
        heading = heading.menu(menu.build(&id, "menu")?);
    }
    Ok(heading.into_any_element())
}

/// The name of one of the theme's own icons, where `icon` is Astryx's `Icon`
/// showing one.
fn theme_icon(icon: &ElementProp) -> Option<&str> {
    match (icon.component.as_str(), icon.props.get("icon")) {
        ("Icon", Some(Value::String(name))) => Some(name),
        _ => None,
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TopNavMenuItemProp {
    title: String,
    description: Option<String>,
    icon: Option<ElementProp>,
    href: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct TopNavMenuProps {
    label: String,
    items: Vec<TopNavMenuItemProp>,
    delay: Option<u64>,
    hide_delay: Option<u64>,
}

pub(super) fn top_nav_menu(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: TopNavMenuProps = parse(props)?;
    let ms = std::time::Duration::from_millis;
    let mut menu = TopNavMenu::new(id.clone(), p.label)
        .when_some(p.delay, |menu, delay| menu.delay(ms(delay)))
        .when_some(p.hide_delay, |menu, delay| menu.hide_delay(ms(delay)));
    for (i, item) in p.items.into_iter().enumerate() {
        let mut row = TopNavMenuItem::new(item.title)
            .when_some(item.description, TopNavMenuItem::description)
            .when_some(item.href, TopNavMenuItem::href);
        if let Some(icon) = item.icon {
            row = match theme_icon(&icon) {
                Some(name) => row.icon_named(name),
                None => row.icon(icon.build(&id, &format!("icon-{i}"))?),
            };
        }
        menu = menu.item(row);
    }
    Ok(menu.into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct TopNavMegaMenuProps {
    label: String,
    items: Option<ElementOrListProp>,
    featured: Option<ElementProp>,
    delay: Option<u64>,
    hide_delay: Option<u64>,
    on_open_change: Option<bool>,
}

pub(super) fn top_nav_mega_menu(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: TopNavMegaMenuProps = parse(props)?;
    let ms = std::time::Duration::from_millis;
    let items = p
        .items
        .map_or(Ok(Vec::new()), |items| items.build(&id, "item"))?;
    let featured = p.featured.map(|f| f.build(&id, "featured")).transpose()?;
    Ok(TopNavMegaMenu::new(id, p.label)
        .children(items)
        .when_some(featured, TopNavMegaMenu::featured)
        .when_some(p.delay, |menu, delay| menu.delay(ms(delay)))
        .when_some(p.hide_delay, |menu, delay| menu.hide_delay(ms(delay)))
        .when(p.on_open_change == Some(true), |menu| {
            menu.on_open_change(|_, _, _| {})
        })
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct TopNavMegaMenuItemProps {
    title: String,
    description: Option<String>,
    icon: Option<ElementProp>,
    href: Option<String>,
    on_click: Option<bool>,
    has_close_on_select: Option<bool>,
}

pub(super) fn top_nav_mega_menu_item(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: TopNavMegaMenuItemProps = parse(props)?;
    let mut item = TopNavMegaMenuItem::new(id.clone(), p.title)
        .when_some(p.description, TopNavMegaMenuItem::description)
        .when_some(p.href, TopNavMegaMenuItem::href)
        .when_some(p.has_close_on_select, TopNavMegaMenuItem::close_on_select)
        .when(p.on_click == Some(true), |item| item.on_click(|_, _, _| {}));
    if let Some(icon) = p.icon {
        item = match theme_icon(&icon) {
            Some(name) => item.icon_named(name),
            None => item.icon(icon.build(&id, "icon")?),
        };
    }
    Ok(item.into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct TopNavMegaMenuFeaturedCardProps {
    title: String,
    description: Option<String>,
    /// An SVG in a `data:` URL, which needs no server on either side.
    image: Option<String>,
    image_alt: Option<String>,
    link_label: Option<String>,
    link_href: Option<String>,
}

pub(super) fn top_nav_mega_menu_featured_card(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: TopNavMegaMenuFeaturedCardProps = parse(props)?;
    let mut card = TopNavMegaMenuFeaturedCard::new(id.clone(), p.title)
        .when_some(p.description, TopNavMegaMenuFeaturedCard::description)
        .when_some(p.image_alt, TopNavMegaMenuFeaturedCard::image_alt);
    if let Some(image) = p.image {
        card = card.image(svg_image(&image)?);
    }
    if let (Some(label), Some(href)) = (p.link_label, p.link_href) {
        card = card.link(label, href);
    }
    Ok(card.children(children.elements(&id)?).into_any_element())
}
