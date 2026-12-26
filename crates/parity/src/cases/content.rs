//! Longer content: code, quotes, outlines, empty states, carousels.

use serde::Deserialize;
use serde_json::{Map, Value};

use gpui_asterism::{
    AnyElement, Blockquote, Carousel, CarouselHandle, Code, CodeBlock, CodeBlockContainer,
    CodeBlockSize, CodeColor, CodeSize, ElementId, EmptyState, IntoElement, Kbd, Outline,
    OutlineDensity, OutlineItem, ParentElement as _, Styled as _, div, prelude::FluentBuilder as _,
    px,
};

use super::{
    Astryx, Children, ElementProp, parse,
    values::{CssLength, ElementProps, NodeProp, Step, WidthStyle},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct OutlineProps {
    items: Vec<OutlineItemProp>,
    active_id: Option<String>,
    label: Option<String>,
    #[serde(default)]
    density: Astryx<OutlineDensity>,
}

/// Astryx's `OutlineItem` record.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OutlineItemProp {
    id: String,
    label: String,
    level: u8,
}

pub(super) fn outline(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: OutlineProps = parse(props)?;
    let items = p
        .items
        .into_iter()
        .map(|item| OutlineItem::new(item.id, item.label, item.level));
    Ok(Outline::new(id, items)
        .when_some(p.active_id, Outline::active_id)
        .when_some(p.label, Outline::label)
        .density(p.density.0)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct CodeProps {
    #[serde(default)]
    color: Astryx<CodeColor>,
    size: Option<Astryx<CodeSize>>,
}

pub(super) fn code(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    _: ElementId,
) -> Result<AnyElement, String> {
    let p: CodeProps = parse(props)?;
    let code = Code::new(children.text()?).color(p.color.0);
    Ok(match p.size {
        Some(size) => code.size(size.0),
        None => code,
    }
    .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct CodeBlockProps {
    code: String,
    language: Option<String>,
    #[serde(default)]
    is_diff: bool,
    title: Option<String>,
    has_language_label: Option<bool>,
    #[serde(default)]
    has_line_numbers: bool,
    start_line_number: Option<usize>,
    #[serde(default)]
    highlight_lines: Vec<usize>,
    has_copy_button: Option<bool>,
    end_content: Option<ElementProp>,
    #[serde(default)]
    is_wrapped: bool,
    max_height: Option<CssLength>,
    #[serde(default)]
    is_collapsible: bool,
    collapsible_threshold: Option<usize>,
    #[serde(default)]
    size: Astryx<CodeBlockSize>,
    width: Option<CssLength>,
    #[serde(default)]
    container: Astryx<CodeBlockContainer>,
}

pub(super) fn code_block(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: CodeBlockProps = parse(props)?;
    let rem = 16.0;
    let max_height = p.max_height.map(|l| l.length(rem)).transpose()?;
    let width = p.width.map(|l| l.length(rem)).transpose()?;
    let end = p.end_content.map(|e| e.build(&id, "end")).transpose()?;
    Ok(CodeBlock::new(id, p.code)
        .when_some(p.language, CodeBlock::language)
        .diff(p.is_diff)
        .when_some(p.title, CodeBlock::title)
        .when_some(p.has_language_label, CodeBlock::language_label)
        .line_numbers(p.has_line_numbers)
        .when_some(p.start_line_number, CodeBlock::start_line_number)
        .highlight_lines(p.highlight_lines)
        .when_some(p.has_copy_button, CodeBlock::copy_button)
        .when_some(end, |block, end| block.end_content(end))
        .wrapped(p.is_wrapped)
        .when_some(max_height, |block, height| block.max_height(height))
        .collapsible(p.is_collapsible)
        .when_some(p.collapsible_threshold, CodeBlock::collapsible_threshold)
        .size(p.size.0)
        .when_some(width, |block, width| block.width(width))
        .container(p.container.0)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct EmptyStateProps {
    title: String,
    heading_level: Option<u8>,
    description: Option<String>,
    icon: Option<ElementProp>,
    actions: Option<ElementProps>,
    #[serde(default)]
    is_compact: bool,
    style: Option<WidthStyle>,
}

pub(super) fn empty_state(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: EmptyStateProps = parse(props)?;
    let mut empty = EmptyState::new(p.title).compact(p.is_compact);
    if let Some(level) = p.heading_level {
        empty = empty.heading_level(level);
    }
    if let Some(description) = p.description {
        empty = empty.description(description);
    }
    if let Some(icon) = p.icon {
        empty = empty.icon(icon.build(&id, "icon")?);
    }
    let actions = p.actions.map(ElementProps::into_vec).unwrap_or_default();
    for (i, action) in actions.into_iter().enumerate() {
        empty = empty.action(action.build(&id, &format!("action-{i}"))?);
    }
    Ok(empty
        .when_some(p.style, |empty, style| empty.w(px(style.width)))
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct CarouselProps {
    label: Option<String>,
    gap: Option<Step>,
    padding: Option<Step>,
    has_buttons: Option<bool>,
    has_edge_fade: Option<bool>,
    #[serde(default)]
    has_loop: bool,
    #[serde(default)]
    has_snap: bool,
    handle_ref: Option<CarouselHandleRef>,
}

/// Astryx's `handleRef` as a case writes it: the item it scrolls to once the
/// carousel has mounted.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct CarouselHandleRef {
    scroll_to: usize,
}

pub(super) fn carousel(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: CarouselProps = parse(props)?;
    let handle = CarouselHandle::new();
    let once = ElementId::Name(format!("{id}-scrolled").into());
    let carousel = Carousel::new(id.clone())
        .when_some(p.label, Carousel::label)
        .when_some(p.gap, |carousel, gap| carousel.gap(gap.0))
        .when_some(p.padding, |carousel, padding| carousel.padding(padding.0))
        .when_some(p.has_buttons, Carousel::has_buttons)
        .when_some(p.has_edge_fade, Carousel::has_edge_fade)
        .has_loop(p.has_loop)
        .has_snap(p.has_snap)
        .handle(&handle)
        .children(children.elements(&id)?);
    let Some(CarouselHandleRef { scroll_to }) = p.handle_ref else {
        return Ok(carousel.into_any_element());
    };
    // Its items have places once it is laid out.
    let scroll = gpui::canvas(
        move |_, window, cx| {
            let scrolled = window.use_keyed_state(once, cx, |_, _| false);
            if !scrolled.update(cx, |scrolled, _| std::mem::replace(scrolled, true)) {
                handle.scroll_to(scroll_to, window, cx);
                window.request_animation_frame();
            }
        },
        |_, (), _, _| {},
    );
    Ok(div()
        .w_full()
        .child(carousel)
        .child(scroll.absolute().size_0())
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct BlockquoteProps {
    cite: Option<NodeProp>,
    style: Option<WidthStyle>,
}

pub(super) fn blockquote(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: BlockquoteProps = parse(props)?;
    let cite = p.cite.map(|cite| cite.build(&id, "cite")).transpose()?;
    let quote = match children.value {
        Some(Value::String(_)) => Blockquote::new().child(children.text()?),
        _ => Blockquote::new().children(children.elements(&id)?),
    };
    Ok(quote
        .when_some(cite, Blockquote::cite)
        .when_some(p.style, |quote, style| quote.w(px(style.width)))
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct KbdProps {
    keys: String,
}

pub(super) fn kbd(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    _: ElementId,
) -> Result<AnyElement, String> {
    let p: KbdProps = parse(props)?;
    Ok(Kbd::new(p.keys).into_any_element())
}
