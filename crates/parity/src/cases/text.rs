//! Text, headings, links and Markdown.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::{Map, Value};

use gpui_asterism::{
    AnyElement, Citation, CitationVariant, ElementId, Heading, HeadingType, IntoElement, Link,
    Markdown, MarkdownContentAlign, MarkdownDensity, MarkdownDisplay, MarkdownSource,
    PopoverPlacement, Styled as _, Text, TextColor, TextJustify, TextRole, TextSize, TextWeight,
    VisuallyHidden, prelude::FluentBuilder as _, px,
};

use super::{
    Astryx, Children, ElementProp, parse,
    values::{CssLength, WidthStyle, heading_level, sized},
};

/// GPUI text is always its own box; Astryx draws the same with `block`.
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Display {
    Block,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct TextProps {
    #[expect(dead_code, reason = "only `block`, which GPUI text always is")]
    display: Option<Display>,
    #[serde(default, rename = "type")]
    role: Astryx<TextRole>,
    r#as: Option<String>,
    color: Option<Astryx<TextColor>>,
    size: Option<Astryx<TextSize>>,
    weight: Option<Astryx<TextWeight>>,
    justify: Option<Astryx<TextJustify>>,
    max_lines: Option<usize>,
    has_truncate_tooltip: Option<TruncateTooltipProp>,
    #[serde(default)]
    has_strikethrough: bool,
    #[serde(default)]
    has_tabular_numbers: bool,
    style: Option<WidthStyle>,
}

/// `hasTruncateTooltip`: whether a cut text has a tooltip, or its side.
#[derive(Clone, Copy, Deserialize)]
#[serde(untagged)]
enum TruncateTooltipProp {
    Shown(bool),
    On(Astryx<PopoverPlacement>),
}

impl TruncateTooltipProp {
    fn side(self) -> Option<PopoverPlacement> {
        match self {
            Self::Shown(shown) => shown.then_some(PopoverPlacement::Above),
            Self::On(side) => Some(side.0),
        }
    }
}

/// Words and links, as a list of children holds them.
fn sentence(parts: &[Value], parent: &ElementId) -> Result<Text, String> {
    parts
        .iter()
        .enumerate()
        .try_fold(Text::new(""), |text, (i, part)| {
            if let Value::String(words) = part {
                return Ok(text.text(words.clone()));
            }
            let mut link = Children {
                value: Some(part),
                used: false,
            };
            let [link] = &link.components()?[..] else {
                return Err(format!("a sentence holds words and links, got {part}"));
            };
            if link.component != "Link" {
                return Err(format!("a sentence cannot hold a {}", link.component));
            }
            let mut words = Children {
                value: link.children,
                used: false,
            };
            let id = ElementId::Name(format!("{parent}-{i}").into());
            Ok(text.link(link_of(link.props, &mut words, id)?))
        })
}

pub(super) fn text(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: TextProps = parse(props)?;
    let text = match children.value {
        Some(Value::Array(parts)) => {
            children.used = true;
            sentence(parts, &id)?
        }
        _ => Text::new(children.text()?),
    };
    Ok(text
        .role(p.role.0)
        .when_some(heading_level(p.r#as.as_deref())?, Text::heading)
        .when_some(p.color, |text, color| text.color(color.0))
        .when_some(p.size, |text, size| text.size(size.0))
        .when_some(p.weight, |text, weight| text.weight(weight.0))
        .when_some(p.justify, |text, justify| text.justify(justify.0))
        .when_some(p.max_lines, Text::max_lines)
        .when_some(p.has_truncate_tooltip, |text, shown| {
            text.truncate_tooltip(shown.side())
        })
        .strikethrough(p.has_strikethrough)
        .tabular_numbers(p.has_tabular_numbers)
        .when_some(p.style, |text, style| text.w(px(style.width)))
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct LinkProps {
    label: Option<String>,
    href: Option<String>,
    #[serde(default)]
    has_underline: bool,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    is_external_link: bool,
    new_tab_label: Option<String>,
    /// Whether the case passes a click handler.
    #[serde(default)]
    on_click: bool,
    tooltip: Option<String>,
    #[serde(default)]
    is_standalone: bool,
    #[serde(default, rename = "type")]
    role: Astryx<TextRole>,
    weight: Option<Astryx<TextWeight>>,
    color: Option<Astryx<TextColor>>,
    size: Option<Astryx<TextSize>>,
    max_lines: Option<usize>,
    style: Option<WidthStyle>,
}

pub(super) fn link(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let width = parse::<LinkProps>(props)?.style.map(|style| style.width);
    // Astryx sizes the link's root; this one fills the box it is given up
    // to its text's width.
    Ok(sized(link_of(props, children, id)?, width))
}

fn link_of(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<Link, String> {
    let p: LinkProps = parse(props)?;
    Ok(Link::new(id, children.text()?)
        .when_some(p.label, Link::label)
        .when_some(p.href, Link::href)
        .underline(p.has_underline)
        .disabled(p.is_disabled)
        .external(p.is_external_link)
        .when_some(p.new_tab_label, Link::new_tab_label)
        .when(p.on_click, |link| link.on_click(|_, _, _| {}))
        .when_some(p.tooltip, Link::tooltip)
        .standalone(p.is_standalone)
        .role(p.role.0)
        .when_some(p.weight, |link, weight| link.weight(weight.0))
        .when_some(p.color, |link, color| link.color(color.0))
        .when_some(p.size, |link, size| link.size(size.0))
        .when_some(p.max_lines, Link::max_lines))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct HeadingProps {
    level: u8,
    accessibility_level: Option<u8>,
    #[serde(rename = "type")]
    kind: Option<Astryx<HeadingType>>,
    color: Option<Astryx<TextColor>>,
    weight: Option<Astryx<TextWeight>>,
    justify: Option<Astryx<TextJustify>>,
    max_lines: Option<usize>,
    has_truncate_tooltip: Option<TruncateTooltipProp>,
    #[serde(default)]
    has_strikethrough: bool,
    style: Option<WidthStyle>,
}

pub(super) fn heading(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    _: ElementId,
) -> Result<AnyElement, String> {
    let p: HeadingProps = parse(props)?;
    if !(1..=6).contains(&p.level) {
        return Err(format!("level {} is not 1 to 6", p.level));
    }
    Ok(Heading::new(p.level, children.text()?)
        .when_some(p.accessibility_level, Heading::accessibility_level)
        .when_some(p.kind, |heading, kind| heading.kind(kind.0))
        .when_some(p.color, |heading, color| heading.color(color.0))
        .when_some(p.weight, |heading, weight| heading.weight(weight.0))
        .when_some(p.justify, |heading, justify| heading.justify(justify.0))
        .when_some(p.max_lines, Heading::max_lines)
        .when_some(p.has_truncate_tooltip, |heading, shown| {
            heading.truncate_tooltip(shown.side())
        })
        .strikethrough(p.has_strikethrough)
        .when_some(p.style, |heading, style| heading.w(px(style.width)))
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct VisuallyHiddenProps {
    r#as: Option<String>,
}

pub(super) fn visually_hidden(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    _: ElementId,
) -> Result<AnyElement, String> {
    let p: VisuallyHiddenProps = parse(props)?;
    Ok(VisuallyHidden::new(children.text()?)
        .when_some(heading_level(p.r#as.as_deref())?, VisuallyHidden::heading)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CitationSourceProps {
    title: Option<String>,
    url: Option<String>,
    icon: Option<ElementProp>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CitationProps {
    number: u32,
    source: CitationSourceProps,
    variant: Option<Astryx<CitationVariant>>,
}

pub(super) fn citation(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: CitationProps = parse(props)?;
    let icon = p
        .source
        .icon
        .map(|icon| icon.build(&id, "icon"))
        .transpose()?;
    Ok(Citation::new(id, p.number)
        .when_some(p.source.title, Citation::title)
        .when_some(p.source.url, Citation::url)
        .when_some(icon, Citation::icon)
        .when_some(p.variant, |this, variant| this.variant(variant.0))
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MarkdownSourceProps {
    title: String,
    url: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct MarkdownProps {
    #[serde(default)]
    display: Astryx<MarkdownDisplay>,
    #[serde(default)]
    density: Astryx<MarkdownDensity>,
    heading_level_start: Option<u8>,
    #[serde(default)]
    is_streaming: bool,
    sources: Option<BTreeMap<String, MarkdownSourceProps>>,
    #[serde(default)]
    citation_style: Astryx<CitationVariant>,
    content_width: Option<CssLength>,
    #[serde(default)]
    content_align: Astryx<MarkdownContentAlign>,
    /// `"gfm"`, the one value Astryx has.
    autolink: Option<String>,
}

pub(super) fn markdown(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: MarkdownProps = parse(props)?;
    let width = p.content_width.map(|l| l.length(16.0)).transpose()?;
    let sources = p.sources.map(|sources| {
        sources.into_iter().map(|(id, source)| {
            let cited = MarkdownSource::new(source.title);
            let cited = match source.url {
                Some(url) => cited.url(url),
                None => cited,
            };
            (id, cited)
        })
    });
    Ok(Markdown::new(id, children.text()?)
        .display(p.display.0)
        .density(p.density.0)
        .when_some(p.heading_level_start, Markdown::heading_level_start)
        .streaming(p.is_streaming)
        .when_some(sources, |this, sources| this.sources(sources))
        .citation_style(p.citation_style.0)
        .when_some(width, |this, width| this.content_width(width))
        .content_align(p.content_align.0)
        .autolink(p.autolink.as_deref() == Some("gfm"))
        .into_any_element())
}
