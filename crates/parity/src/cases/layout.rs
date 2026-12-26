//! Components that place others: stacks, grids, layouts, collapsibles, scroll areas.

use serde::Deserialize;
use serde_json::{Map, Value};

use gpui_asterism::{
    AnyElement, App, AspectRatio, AspectRatioFit, Axis, Center, CenterAxis, Collapsible,
    CollapsibleChevronPosition, CollapsibleDensity, CollapsibleGroup, CollapsibleGroupType,
    DialogHeader, Divider, DividerVariant, DrawerHeader, ElementId, EntryErrorBehavior, FormLayout,
    FormLayoutDirection, FormOptionality, Grid, GridAlign, GridColumns, GridRepeat, GridSpan,
    GridSpanColumns, HStack, IntoElement, Layout, LayoutContent, LayoutFooter, LayoutHeader,
    LayoutHeight, LayoutPanel, MediaTheme, MediaThemeMode, OverflowCollapse, OverflowList,
    ParentElement as _, PillPlacement, RenderOnce, Resizable, ResizableState, ResizeHandle,
    ResizeHandlePosition, ScrollAxis, ScrollableArea, ScrollableAreaRole, SpacingStep, Stack,
    StackAlign, StackItem, StackItemSize, StackWrap, Styled as _, VStack, ViewElement, Window, div,
    prelude::FluentBuilder as _, px,
};

use super::{
    Astryx, Children, ElementProp, node,
    overlays::{typed_dialog_header, typed_drawer_header},
    parse,
    values::{CssLength, OneOrMany, Step, WidthStyle, sized},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct CenterProps {
    #[serde(default)]
    axis: Astryx<CenterAxis>,
    width: Option<CssLength>,
    height: Option<CssLength>,
    max_width: Option<CssLength>,
    min_height: Option<CssLength>,
    padding: Option<Step>,
    padding_inline: Option<Step>,
    padding_inline_start: Option<Step>,
    padding_inline_end: Option<Step>,
    padding_block: Option<Step>,
    padding_block_start: Option<Step>,
    padding_block_end: Option<Step>,
}

pub(super) fn center(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: CenterProps = parse(props)?;
    let rem = 16.0;
    let length = |l: Option<CssLength>| l.map(|l| l.length(rem)).transpose();
    let (width, height) = (length(p.width)?, length(p.height)?);
    let (max_width, min_height) = (length(p.max_width)?, length(p.min_height)?);
    let mut center = Center::new().axis(p.axis.0);
    for (step, set) in [
        (
            p.padding,
            Center::padding as fn(Center, SpacingStep) -> Center,
        ),
        (p.padding_inline, Center::padding_inline),
        (p.padding_inline_start, Center::padding_inline_start),
        (p.padding_inline_end, Center::padding_inline_end),
        (p.padding_block, Center::padding_block),
        (p.padding_block_start, Center::padding_block_start),
        (p.padding_block_end, Center::padding_block_end),
    ] {
        if let Some(step) = step {
            center = set(center, step.0);
        }
    }
    Ok(center
        .when_some(width, |c, w| c.w(w))
        .when_some(height, |c, h| c.h(h))
        .when_some(max_width, |c, w| c.max_w(w))
        .when_some(min_height, |c, h| c.min_h(h))
        .children(children.elements(&id)?)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct AspectRatioProps {
    ratio: f32,
    fit: Option<Astryx<AspectRatioFit>>,
}

pub(super) fn aspect_ratio(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: AspectRatioProps = parse(props)?;
    let ratio = AspectRatio::new(p.ratio).children(children.elements(&id)?);
    Ok(match p.fit {
        Some(fit) => ratio.fit(fit.0),
        None => ratio,
    }
    .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct OverflowListProps {
    gap: Option<Step>,
    min_visible_items: Option<usize>,
    max_visible_items: Option<usize>,
    max_rows: Option<usize>,
    collapse_from: Option<Astryx<OverflowCollapse>>,
    /// Astryx's `overflowRenderer`, written as the element it returns, with
    /// `{count}` for the number of folded items (the web harness does the
    /// same).
    overflow_renderer: Option<Value>,
    style: Option<WidthStyle>,
}

pub(super) fn overflow_list(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    typed_overflow_list(props, children, id).map(IntoElement::into_any_element)
}

pub(super) fn typed_overflow_list(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<OverflowList, String> {
    let p: OverflowListProps = parse(props)?;
    let count = children.components()?.len();
    let indicator = |template: &Value, count: usize| -> Result<ElementProp, String> {
        let written = template.to_string().replace("{count}", &count.to_string());
        serde_json::from_str(&written).map_err(|e| format!("overflowRenderer: {e}"))
    };
    if let Some(template) = &p.overflow_renderer {
        indicator(template, count)?.build(&id, "more")?;
    }
    let mut list = OverflowList::new(id.clone())
        .children(children.elements(&id)?)
        .when_some(p.gap, |list, gap| list.gap(gap.0))
        .when_some(p.min_visible_items, OverflowList::min_visible_items)
        .when_some(p.max_visible_items, OverflowList::max_visible_items)
        .when_some(p.max_rows, OverflowList::max_rows)
        .when_some(p.collapse_from, |list, from| list.collapse_from(from.0))
        .when_some(p.style, |list, style| list.w(px(style.width)));
    if let Some(template) = p.overflow_renderer {
        list = list.overflow_renderer(move |folded, _, _| {
            indicator(&template, folded.len())
                .and_then(|element| element.build(&id, "more"))
                .expect("the renderer built when the case was read")
        });
    }
    Ok(list)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct StackProps {
    direction: Option<Astryx<Axis>>,
    gap: Option<Step>,
    padding: Option<Step>,
    padding_inline: Option<Step>,
    padding_inline_start: Option<Step>,
    padding_inline_end: Option<Step>,
    padding_block: Option<Step>,
    padding_block_start: Option<Step>,
    padding_block_end: Option<Step>,
    #[serde(default)]
    is_scrollable: bool,
    width: Option<CssLength>,
    height: Option<CssLength>,
    max_width: Option<CssLength>,
    min_height: Option<CssLength>,
    h_align: Option<Astryx<StackAlign>>,
    v_align: Option<Astryx<StackAlign>>,
    justify: Option<Astryx<StackAlign>>,
    align: Option<Astryx<StackAlign>>,
    wrap: Option<Astryx<StackWrap>>,
}

pub(super) fn stack(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: StackProps = parse(props)?;
    let stack = Stack::new().direction(p.direction.map_or(Axis::Vertical, |d| d.0));
    stack_with(stack, p, children, &id)
}

/// `stack` with `p`'s props but its direction.
fn stack_with(
    stack: Stack,
    p: StackProps,
    children: &mut Children<'_>,
    id: &ElementId,
) -> Result<AnyElement, String> {
    // A rem is the root font size, which Astryx leaves at the browser's.
    let rem = 16.0;
    let length = |l: Option<CssLength>| l.map(|l| l.length(rem)).transpose();
    let (width, height) = (length(p.width)?, length(p.height)?);
    let (max_width, min_height) = (length(p.max_width)?, length(p.min_height)?);
    Ok(stack
        .when_some(p.gap, |s, g| s.gap(g.0))
        .when_some(p.padding, |s, g| s.padding(g.0))
        .when_some(p.padding_inline, |s, g| s.padding_inline(g.0))
        .when_some(p.padding_inline_start, |s, g| s.padding_inline_start(g.0))
        .when_some(p.padding_inline_end, |s, g| s.padding_inline_end(g.0))
        .when_some(p.padding_block, |s, g| s.padding_block(g.0))
        .when_some(p.padding_block_start, |s, g| s.padding_block_start(g.0))
        .when_some(p.padding_block_end, |s, g| s.padding_block_end(g.0))
        .when(p.is_scrollable, |s| s.scrollable(id.clone()))
        .when_some(width, |s, w| s.w(w))
        .when_some(height, |s, h| s.h(h))
        .when_some(max_width, |s, w| s.max_w(w))
        .when_some(min_height, |s, h| s.min_h(h))
        .when_some(p.h_align, |s, a| s.h_align(a.0))
        .when_some(p.v_align, |s, a| s.v_align(a.0))
        .when_some(p.justify, |s, a| s.justify(a.0))
        .when_some(p.align, |s, a| s.align(a.0))
        .when_some(p.wrap, |s, w| s.wrap(w.0))
        .children(children.elements(id)?)
        .into_any_element())
}

/// `HStack` and `VStack`: a [`Stack`] with its direction fixed; their other
/// props reach the same `Stack` setters.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct DirectedStackProps {
    gap: Option<Step>,
    padding: Option<Step>,
    padding_inline: Option<Step>,
    padding_inline_start: Option<Step>,
    padding_inline_end: Option<Step>,
    padding_block: Option<Step>,
    padding_block_start: Option<Step>,
    padding_block_end: Option<Step>,
    #[serde(default)]
    is_scrollable: bool,
    width: Option<CssLength>,
    height: Option<CssLength>,
    max_width: Option<CssLength>,
    min_height: Option<CssLength>,
    h_align: Option<Astryx<StackAlign>>,
    v_align: Option<Astryx<StackAlign>>,
    justify: Option<Astryx<StackAlign>>,
    align: Option<Astryx<StackAlign>>,
    wrap: Option<Astryx<StackWrap>>,
}

impl From<DirectedStackProps> for StackProps {
    fn from(p: DirectedStackProps) -> Self {
        Self {
            direction: None,
            gap: p.gap,
            padding: p.padding,
            padding_inline: p.padding_inline,
            padding_inline_start: p.padding_inline_start,
            padding_inline_end: p.padding_inline_end,
            padding_block: p.padding_block,
            padding_block_start: p.padding_block_start,
            padding_block_end: p.padding_block_end,
            is_scrollable: p.is_scrollable,
            width: p.width,
            height: p.height,
            max_width: p.max_width,
            min_height: p.min_height,
            h_align: p.h_align,
            v_align: p.v_align,
            justify: p.justify,
            align: p.align,
            wrap: p.wrap,
        }
    }
}

fn directed_stack(
    stack: Stack,
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: &ElementId,
) -> Result<AnyElement, String> {
    let p: DirectedStackProps = parse(props)?;
    stack_with(stack, p.into(), children, id)
}

pub(super) fn h_stack(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    directed_stack(HStack::new(), props, children, &id)
}

pub(super) fn v_stack(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    directed_stack(VStack::new(), props, children, &id)
}

/// Astryx's `columns`: a count or responsive columns.
#[derive(Deserialize)]
#[serde(untagged)]
enum GridColumnsProp {
    Count(u16),
    Responsive(ResponsiveColumnsProp),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ResponsiveColumnsProp {
    min_width: f32,
    max: Option<u16>,
    repeat: Option<Astryx<GridRepeat>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct GridProps {
    columns: Option<GridColumnsProp>,
    width: Option<CssLength>,
    height: Option<CssLength>,
    max_width: Option<CssLength>,
    min_height: Option<CssLength>,
    gap: Option<Step>,
    row_gap: Option<Step>,
    column_gap: Option<Step>,
    row_height: Option<f32>,
    align: Option<Astryx<GridAlign>>,
    justify: Option<Astryx<GridAlign>>,
}

pub(super) fn grid(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: GridProps = parse(props)?;
    // A rem is the root font size, which Astryx leaves at the browser's.
    let rem = 16.0;
    let length = |l: Option<CssLength>| l.map(|l| l.length(rem)).transpose();
    let (width, height) = (length(p.width)?, length(p.height)?);
    let (max_width, min_height) = (length(p.max_width)?, length(p.min_height)?);
    let columns = p.columns.map(|c| match c {
        GridColumnsProp::Count(n) => GridColumns::Count(n),
        GridColumnsProp::Responsive(r) => {
            let columns = GridColumns::min_width(r.min_width)
                .repeat(r.repeat.map_or(GridRepeat::Fill, |r| r.0));
            match r.max {
                Some(max) => columns.max(max),
                None => columns,
            }
        }
    });
    let mut grid = Grid::new(id.clone())
        .when_some(columns, Grid::columns)
        .when_some(p.gap, |g, s| g.gap(s.0))
        .when_some(p.row_gap, |g, s| g.row_gap(s.0))
        .when_some(p.column_gap, |g, s| g.column_gap(s.0))
        .when_some(p.row_height, Grid::row_height)
        .when_some(p.align, |g, a| g.align(a.0))
        .when_some(p.justify, |g, a| g.justify(a.0))
        .when_some(width, |g, w| g.w(w))
        .when_some(height, |g, h| g.h(h))
        .when_some(max_width, |g, w| g.max_w(w))
        .when_some(min_height, |g, h| g.min_h(h));
    for (i, child) in children.components()?.into_iter().enumerate() {
        let child_id = ElementId::Name(format!("{id}-{i}").into());
        if child.component == "GridSpan" {
            let p: GridSpanProps = parse(child.props)?;
            let mut nested = Children {
                value: child.children,
                used: false,
            };
            let span = GridSpan::new()
                .map(|s| match p.columns {
                    Some(GridSpanColumnsProp::Count(n)) => s.columns(n),
                    Some(GridSpanColumnsProp::Full(_)) => s.columns(GridSpanColumns::Full),
                    None => s,
                })
                .when_some(p.rows, GridSpan::rows)
                .children(nested.elements(&child_id)?);
            grid = grid.span(span);
        } else {
            grid = grid.child(node(
                child.component,
                child.props,
                child.children,
                child_id,
            )?);
        }
    }
    Ok(grid.into_any_element())
}

/// `GridSpan`'s `columns`: a count or `'full'`.
#[derive(Deserialize)]
#[serde(untagged)]
enum GridSpanColumnsProp {
    Count(u16),
    Full(FullSpan),
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum FullSpan {
    Full,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct GridSpanProps {
    columns: Option<GridSpanColumnsProp>,
    rows: Option<u16>,
}

/// A `GridSpan` is only drawn by the `Grid` it is a child of.
pub(super) fn grid_span(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    _: ElementId,
) -> Result<AnyElement, String> {
    parse::<GridSpanProps>(props)?;
    Err("a GridSpan is only drawn as a child of a Grid".into())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct StackItemProps {
    #[serde(default)]
    size: Astryx<StackItemSize>,
    #[serde(default)]
    is_scrollable: bool,
    cross_align_self: Option<Astryx<StackAlign>>,
}

pub(super) fn stack_item(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: StackItemProps = parse(props)?;
    Ok(StackItem::new()
        .size(p.size.0)
        .when(p.is_scrollable, |s| s.scrollable(id.clone()))
        .when_some(p.cross_align_self, |s, a| s.cross_align_self(a.0))
        .children(children.elements(&id)?)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct CollapsibleProps {
    trigger: String,
    default_is_open: Option<bool>,
    is_open: Option<bool>,
    #[serde(default)]
    is_disabled: bool,
    chevron_position: Option<Astryx<CollapsibleChevronPosition>>,
    value: Option<String>,
    style: Option<WidthStyle>,
}

fn typed_collapsible(
    props: &Map<String, Value>,
    children: Option<&Value>,
    id: ElementId,
) -> Result<(Collapsible, Option<f32>), String> {
    let p: CollapsibleProps = parse(props)?;
    let content = Children {
        value: children,
        used: false,
    }
    .elements(&id)?;
    let item = Collapsible::new(id, p.trigger)
        .when_some(p.default_is_open, Collapsible::default_open)
        .when_some(p.is_open, Collapsible::open)
        .disabled(p.is_disabled)
        .when_some(p.chevron_position, |c, position| {
            c.chevron_position(position.0)
        })
        .when_some(p.value, Collapsible::value)
        .children(content);
    Ok((item, p.style.map(|s| s.width)))
}

pub(super) fn collapsible(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    children.used = true;
    let (item, width) = typed_collapsible(props, children.value, id)?;
    Ok(sized(item, width))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct CollapsibleGroupProps {
    #[serde(rename = "type", default)]
    kind: Astryx<CollapsibleGroupType>,
    default_value: Option<OneOrMany>,
    value: Option<OneOrMany>,
    #[serde(default)]
    has_dividers: bool,
    density: Option<Astryx<CollapsibleDensity>>,
    chevron_position: Option<Astryx<CollapsibleChevronPosition>>,
    style: Option<WidthStyle>,
}

pub(super) fn collapsible_group(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: CollapsibleGroupProps = parse(props)?;
    if p.style.is_some() && !p.has_dividers {
        return Err("a group without dividers renders no element to style; size the case".into());
    }
    let mut group = CollapsibleGroup::new(id.clone())
        .kind(p.kind.0)
        .when_some(p.default_value, |g, v| g.default_value(v.values()))
        .when_some(p.value, |g, v| g.value(v.values()))
        .dividers(p.has_dividers)
        .when_some(p.density, |g, d| g.density(d.0))
        .when_some(p.chevron_position, |g, c| g.chevron_position(c.0));
    for (i, child) in children.components()?.into_iter().enumerate() {
        if child.component != "Collapsible" {
            return Err(format!(
                "a child must be a Collapsible, got {}",
                child.component
            ));
        }
        let child_id = ElementId::Name(format!("{id}-{i}").into());
        let (item, width) = typed_collapsible(child.props, child.children, child_id)
            .map_err(|e| format!("Collapsible: {e}"))?;
        if width.is_some() {
            return Err("size the group, not its items".into());
        }
        group = group.child(item);
    }
    Ok(sized(group, p.style.map(|s| s.width)))
}

/// A Layout header or footer slot, kept typed so the Layout sees the
/// divider it asks for.
fn layout_edge(prop: &ElementProp, parent: &ElementId, name: &str) -> Result<LayoutEdge, String> {
    let id = ElementId::Name(format!("{parent}-{name}").into());
    let mut children = Children {
        value: prop.children.as_ref(),
        used: false,
    };
    let edge = match prop.component.as_str() {
        "LayoutHeader" => LayoutEdge::Header(typed_layout_header(&prop.props, &mut children, &id)?),
        "LayoutFooter" => LayoutEdge::Footer(typed_layout_footer(&prop.props, &mut children, &id)?),
        "DialogHeader" => LayoutEdge::Dialog(typed_dialog_header(&prop.props, id)?),
        "DrawerHeader" => LayoutEdge::Drawer(typed_drawer_header(&prop.props, id)?),
        _ => return prop.build(parent, name).map(LayoutEdge::Other),
    };
    if children.value.is_some() && !children.used {
        return Err(format!("{} does not take children", prop.component));
    }
    Ok(edge)
}

enum LayoutEdge {
    Header(LayoutHeader),
    Footer(LayoutFooter),
    Dialog(DialogHeader),
    Drawer(DrawerHeader),
    Other(AnyElement),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct LayoutProps {
    header: Option<ElementProp>,
    start: Option<ElementProp>,
    content: Option<ElementProp>,
    end: Option<ElementProp>,
    footer: Option<ElementProp>,
    height: Option<Astryx<LayoutHeight>>,
    content_width: Option<f32>,
    default_has_dividers: Option<bool>,
    padding: Option<Step>,
    /// A Layout fills its container's height, not its width: a case gives
    /// it a width as a page would.
    style: Option<DividerStyle>,
}

pub(super) fn layout(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: LayoutProps = parse(props)?;
    let mut layout = Layout::new()
        .when_some(p.height, |layout, height| layout.height(height.0))
        .when_some(p.content_width, |layout, width| {
            layout.content_width(px(width))
        })
        .when_some(p.default_has_dividers, Layout::default_has_dividers)
        .when_some(p.padding.map(|s| s.0), Layout::padding)
        .when_some(p.style.as_ref().and_then(|s| s.width), |layout, width| {
            layout.w(px(width))
        })
        .when_some(p.style.as_ref().and_then(|s| s.height), |layout, height| {
            layout.h(px(height))
        })
        .children(children.elements(&id)?);
    for (slot, name, header) in [(&p.header, "header", true), (&p.footer, "footer", false)] {
        let Some(prop) = slot else { continue };
        let edge = layout_edge(prop, &id, name)?;
        layout = match (header, edge) {
            (true, LayoutEdge::Header(e)) => layout.header(e),
            (true, LayoutEdge::Footer(e)) => layout.header(e),
            (true, LayoutEdge::Dialog(e)) => layout.header(e),
            (true, LayoutEdge::Drawer(e)) => layout.header(e),
            (true, LayoutEdge::Other(e)) => layout.header(e),
            (false, LayoutEdge::Header(e)) => layout.footer(e),
            (false, LayoutEdge::Footer(e)) => layout.footer(e),
            (false, LayoutEdge::Dialog(e)) => layout.footer(e),
            (false, LayoutEdge::Drawer(e)) => layout.footer(e),
            (false, LayoutEdge::Other(e)) => layout.footer(e),
        };
    }
    if let Some(start) = &p.start {
        layout = layout.start(start.build(&id, "start")?);
    }
    if let Some(content) = &p.content {
        layout = layout.content(content.build(&id, "content")?);
    }
    if let Some(end) = &p.end {
        layout = layout.end(end.build(&id, "end")?);
    }
    Ok(layout.into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct LayoutHeaderProps {
    has_divider: Option<bool>,
    height: Option<f32>,
    padding: Option<Step>,
    padding_block_end: Option<Step>,
    label: Option<String>,
    role: Option<String>,
}

/// An ARIA role a Layout region takes, by its web name.
fn aria_role(role: Option<String>) -> Result<Option<gpui_asterism::Role>, String> {
    use gpui_asterism::Role;
    let Some(role) = role else {
        return Ok(None);
    };
    Ok(Some(match role.as_str() {
        "main" => Role::Main,
        "navigation" => Role::Navigation,
        "banner" => Role::Banner,
        "contentinfo" => Role::ContentInfo,
        "complementary" => Role::Complementary,
        "region" => Role::Region,
        "group" => Role::Group,
        "toolbar" => Role::Toolbar,
        other => return Err(format!("role: no mapping for {other:?}")),
    }))
}

fn typed_layout_header(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: &ElementId,
) -> Result<LayoutHeader, String> {
    let p: LayoutHeaderProps = parse(props)?;
    Ok(LayoutHeader::new()
        .id(id.clone())
        .when_some(p.label, LayoutHeader::label)
        .when_some(aria_role(p.role)?, LayoutHeader::role)
        .when_some(p.has_divider, LayoutHeader::has_divider)
        .when_some(p.height, |header, height| header.height(px(height)))
        .when_some(p.padding.map(|s| s.0), LayoutHeader::padding)
        .when_some(
            p.padding_block_end.map(|s| s.0),
            LayoutHeader::padding_block_end,
        )
        .children(children.elements(id)?))
}

pub(super) fn layout_header(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    Ok(typed_layout_header(props, children, &id)?.into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct LayoutFooterProps {
    has_divider: Option<bool>,
    height: Option<f32>,
    padding: Option<Step>,
    label: Option<String>,
    role: Option<String>,
}

fn typed_layout_footer(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: &ElementId,
) -> Result<LayoutFooter, String> {
    let p: LayoutFooterProps = parse(props)?;
    Ok(LayoutFooter::new()
        .id(id.clone())
        .when_some(p.label, LayoutFooter::label)
        .when_some(aria_role(p.role)?, LayoutFooter::role)
        .when_some(p.has_divider, LayoutFooter::has_divider)
        .when_some(p.height, |footer, height| footer.height(px(height)))
        .when_some(p.padding.map(|s| s.0), LayoutFooter::padding)
        .children(children.elements(id)?))
}

pub(super) fn layout_footer(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    Ok(typed_layout_footer(props, children, &id)?.into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct LayoutContentProps {
    padding: Option<Step>,
    is_scrollable: Option<bool>,
    label: Option<String>,
    role: Option<String>,
}

pub(super) fn layout_content(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: LayoutContentProps = parse(props)?;
    Ok(LayoutContent::new()
        .id(id.clone())
        .when_some(p.label, LayoutContent::label)
        .when_some(aria_role(p.role)?, LayoutContent::role)
        .when_some(p.padding.map(|s| s.0), LayoutContent::padding)
        .when_some(p.is_scrollable, LayoutContent::scrollable)
        .children(children.elements(&id)?)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct LayoutPanelProps {
    has_divider: Option<bool>,
    padding: Option<Step>,
    is_scrollable: Option<bool>,
    width: Option<f32>,
    label: Option<String>,
    role: Option<String>,
}

pub(super) fn layout_panel(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: LayoutPanelProps = parse(props)?;
    Ok(LayoutPanel::new()
        .id(id.clone())
        .when_some(p.label, LayoutPanel::label)
        .when_some(aria_role(p.role)?, LayoutPanel::role)
        .when_some(p.has_divider, LayoutPanel::has_divider)
        .when_some(p.padding.map(|s| s.0), LayoutPanel::padding)
        .when_some(p.is_scrollable, LayoutPanel::scrollable)
        .when_some(p.width, |panel, width| panel.width(px(width)))
        .children(children.elements(&id)?)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct MediaThemeProps {
    mode: Astryx<MediaThemeMode>,
}

pub(super) fn media_theme(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: MediaThemeProps = parse(props)?;
    let mut elements = children.elements(&id)?;
    // Astryx's wrapper is `display: contents`: its children sit in the
    // case's row.
    let child = if elements.len() == 1 {
        elements.remove(0)
    } else {
        HStack::new()
            .align(StackAlign::Start)
            .children(elements)
            .into_any_element()
    };
    Ok(MediaTheme::new(p.mode.0, child).into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct FormLayoutProps {
    direction: Option<Astryx<FormLayoutDirection>>,
    default_optionality: Option<Astryx<FormOptionality>>,
    default_entry_error_behavior: Option<Astryx<EntryErrorBehavior>>,
    style: Option<WidthStyle>,
}

pub(super) fn form_layout(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: FormLayoutProps = parse(props)?;
    let elements = children.elements(&id)?;
    let layout = FormLayout::new(id)
        .when_some(p.direction, |layout, d| layout.direction(d.0))
        .when_some(p.default_optionality, |layout, o| {
            layout.default_optionality(o.0)
        })
        .when_some(p.default_entry_error_behavior, |layout, b| {
            layout.default_entry_error_behavior(b.0)
        })
        .children(elements);
    Ok(sized(layout, p.style.map(|style| style.width)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct ScrollableAreaProps {
    label: String,
    axis: Option<Astryx<ScrollAxis>>,
    role: Option<Astryx<ScrollableAreaRole>>,
    width: Option<CssLength>,
    height: Option<CssLength>,
    max_width: Option<CssLength>,
    min_height: Option<CssLength>,
    padding: Option<Step>,
    padding_inline: Option<Step>,
    padding_inline_start: Option<Step>,
    padding_inline_end: Option<Step>,
    padding_block: Option<Step>,
    padding_block_start: Option<Step>,
    padding_block_end: Option<Step>,
    #[serde(default)]
    is_full_bleed: bool,
}

pub(super) fn scrollable_area(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ScrollableAreaProps = parse(props)?;
    // A rem is the root font size, which Astryx leaves at the browser's.
    let rem = 16.0;
    let length = |l: Option<CssLength>| l.map(|l| l.length(rem)).transpose();
    let (width, height) = (length(p.width)?, length(p.height)?);
    let (max_width, min_height) = (length(p.max_width)?, length(p.min_height)?);
    let elements = children.elements(&id)?;
    Ok(ScrollableArea::new(id, p.label)
        .when_some(p.axis, |a, axis| a.axis(axis.0))
        .when_some(p.role, |a, role| a.role(role.0))
        .when_some(width, |a, w| a.width(w))
        .when_some(height, |a, h| a.height(h))
        .when_some(max_width, |a, w| a.max_width(w))
        .when_some(min_height, |a, h| a.min_height(h))
        .when_some(p.padding, |a, s| a.padding(s.0))
        .when_some(p.padding_inline, |a, s| a.padding_inline(s.0))
        .when_some(p.padding_inline_start, |a, s| a.padding_inline_start(s.0))
        .when_some(p.padding_inline_end, |a, s| a.padding_inline_end(s.0))
        .when_some(p.padding_block, |a, s| a.padding_block(s.0))
        .when_some(p.padding_block_start, |a, s| a.padding_block_start(s.0))
        .when_some(p.padding_block_end, |a, s| a.padding_block_end(s.0))
        .full_bleed(p.is_full_bleed)
        .children(elements)
        .into_any_element())
}

/// A divider fills its parent, which a case shrinks to fit; `style` gives
/// it a size, as a page would. A Layout takes the same.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct DividerStyle {
    pub(super) width: Option<f32>,
    pub(super) height: Option<f32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct DividerProps {
    orientation: Option<Astryx<Axis>>,
    #[serde(default)]
    variant: Astryx<DividerVariant>,
    label: Option<String>,
    #[serde(default)]
    is_full_bleed: bool,
    style: Option<DividerStyle>,
}

pub(super) fn divider(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    _: ElementId,
) -> Result<AnyElement, String> {
    let p: DividerProps = parse(props)?;
    let divider = match p.orientation.map_or(Axis::Horizontal, |o| o.0) {
        Axis::Horizontal => Divider::horizontal(),
        Axis::Vertical => Divider::vertical(),
    };
    let style = p.style.unwrap_or(DividerStyle {
        width: None,
        height: None,
    });
    Ok(divider
        .variant(p.variant.0)
        .when_some(p.label, Divider::label)
        .full_bleed(p.is_full_bleed)
        .when_some(style.width, |d, width| d.w(px(width)))
        .when_some(style.height, |d, height| d.h(px(height)))
        .into_any_element())
}

/// The frame a ResizeHandle case lays its pane, handle and the rest out
/// in, as `ResizeHandleCase` in tools/parity-web/harness.jsx does.
const RESIZE_FRAME: [f32; 2] = [240.0, 120.0];

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct ResizeHandleProps {
    direction: Option<Astryx<Axis>>,
    position: Option<Astryx<ResizeHandlePosition>>,
    #[serde(default)]
    is_reversed: bool,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    has_divider: bool,
    is_always_visible: Option<bool>,
    pill_placement: Option<Astryx<PillPlacement>>,
    label: Option<String>,
    resizable: ResizableProp,
}

/// `useResizable`'s options, which the harness passes to the hook.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ResizableProp {
    default_size: Option<f32>,
    min_size: Option<f32>,
    max_size: Option<f32>,
    #[serde(default)]
    collapsible: bool,
    collapsed_size: Option<f32>,
    snaps: Option<Vec<f32>>,
    #[serde(default)]
    default_is_collapsed: bool,
}

pub(super) fn resize_handle(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let props: ResizeHandleProps = parse(props)?;
    Ok(ResizeHandleCase { id, props }.into_any_element())
}

/// A pane, its handle and the rest of the frame, keeping the region's state
/// as `useResizable` does, so keys and drags move the handle.
struct ResizeHandleCase {
    id: ElementId,
    props: ResizeHandleProps,
}

impl IntoElement for ResizeHandleCase {
    type Element = ViewElement<Self>;

    fn into_element(self) -> Self::Element {
        ViewElement::new(self)
    }
}

impl RenderOnce for ResizeHandleCase {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = self.props;
        let r = &p.resizable;
        let initial =
            ResizableState::new(r.default_size.unwrap_or(250.0)).collapsed(r.default_is_collapsed);
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| initial);
        let kept = state.clone();
        let mut region = Resizable::new(self.id, *state.read(cx))
            .collapsible(r.collapsible)
            .snaps(r.snaps.clone().unwrap_or_default())
            .on_change(move |next, _, cx| {
                kept.update(cx, |s, cx| {
                    *s = *next;
                    cx.notify();
                });
            });
        if let Some(min) = r.min_size {
            region = region.min_size(min);
        }
        if let Some(max) = r.max_size {
            region = region.max_size(max);
        }
        if let Some(collapsed) = r.collapsed_size {
            region = region.collapsed_size(collapsed);
        }
        let direction = p.direction.map_or(Axis::Horizontal, |d| d.0);
        let horizontal = direction == Axis::Horizontal;
        let overlay = p
            .position
            .is_some_and(|position| position.0 == ResizeHandlePosition::Overlay);
        let handle = ResizeHandle::new(&region)
            .direction(direction)
            .when_some(p.position, |h, position| h.position(position.0))
            .reversed(p.is_reversed)
            .disabled(p.is_disabled)
            .has_divider(p.has_divider)
            .when_some(p.is_always_visible, ResizeHandle::always_visible)
            .when_some(p.pill_placement, |h, side| h.pill_placement(side.0))
            .when_some(p.label, ResizeHandle::label);
        let size = px(region.size());
        let handle = Some(handle.into_any_element());
        let (inside, beside) = if overlay {
            (handle, None)
        } else {
            (None, handle)
        };
        // The frame and the pane are stacks, which turn right to left as the
        // web's boxes do; a plain `div` stays as it is.
        let pane = Stack::new()
            .relative()
            .flex_none()
            .map(|pane| {
                if horizontal {
                    pane.w(size).h_full()
                } else {
                    pane.h(size).w_full()
                }
            })
            .children(inside)
            .into_any_element();
        let rest = div().flex_1().min_w_0().min_h_0().into_any_element();
        let parts: Vec<AnyElement> = if p.is_reversed {
            [Some(rest), beside, Some(pane)]
                .into_iter()
                .flatten()
                .collect()
        } else {
            [Some(pane), beside, Some(rest)]
                .into_iter()
                .flatten()
                .collect()
        };
        let [width, height] = RESIZE_FRAME;
        Stack::new()
            .direction(direction)
            .w(px(width))
            .h(px(height))
            .children(parts)
    }
}
