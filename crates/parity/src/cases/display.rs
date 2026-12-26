//! Components that show something: badges, icons, status, progress, times.

use serde::Deserialize;
use serde_json::{Map, Value};

use gpui_asterism::{
    AnyElement, AstryxValue, Axis, Badge, BadgeVariant, Banner, BannerContainer, BannerStatus,
    ElementId, ElementSize, Elevation, Icon, IconColor, IconName, IconSize, IntoElement,
    MetadataLabelPosition, MetadataList, MetadataListColumns, MetadataListItem, ParentElement as _,
    ProgressBar, ProgressBarVariant, Skeleton, SkeletonRadius, Spinner, SpinnerShade, SpinnerSize,
    StatusDot, StatusDotVariant, Styled as _, TextColor, TextRole, TextSize, TextWeight, Timer,
    TimerFormat, Timestamp, TimestampFormat, TimestampTooltipEntry, TimestampTooltipFormat, Toast,
    ToastType, Token, TokenColor, prelude::FluentBuilder as _, px,
};

use super::{
    Astryx, Children, ElementProp,
    buttons::typed_button,
    parse,
    values::{CssLength, NodeProp, WidthStyle, epoch_millis, sized},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct BadgeProps {
    label: String,
    #[serde(default)]
    variant: Astryx<BadgeVariant>,
    icon: Option<ElementProp>,
}

pub(super) fn badge(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: BadgeProps = parse(props)?;
    let mut badge = Badge::new(p.label).variant(p.variant.0);
    if let Some(icon) = p.icon {
        badge = badge.icon(icon.build(&id, "icon")?);
    }
    Ok(badge.into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct TokenProps {
    label: String,
    size: Option<Astryx<ElementSize>>,
    #[serde(default)]
    color: Astryx<TokenColor>,
    icon: Option<ElementProp>,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    on_remove: bool,
    #[serde(default)]
    on_click: bool,
    href: Option<String>,
    description: Option<String>,
    end_content: Option<ElementProp>,
    #[serde(default)]
    is_label_hidden: bool,
}

pub(super) fn token(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: TokenProps = parse(props)?;
    let icon = p.icon.map(|el| el.build(&id, "icon")).transpose()?;
    let end = p.end_content.map(|el| el.build(&id, "end")).transpose()?;
    Ok(Token::new(id, p.label)
        .when_some(p.size, |token, size| token.size(size.0))
        .color(p.color.0)
        .when_some(icon, Token::icon)
        .disabled(p.is_disabled)
        .when(p.on_remove, |token| token.on_remove(|_, _, _| {}))
        .when(p.on_click, |token| token.on_click(|_, _, _| {}))
        .when_some(p.href, Token::href)
        .when_some(p.description, Token::description)
        .when_some(end, Token::end_content)
        .label_hidden(p.is_label_hidden)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct TimerProps {
    start_time: Option<i64>,
    format: Option<Astryx<TimerFormat>>,
    #[serde(rename = "type")]
    role: Option<Astryx<TextRole>>,
    size: Option<Astryx<TextSize>>,
    color: Option<Astryx<TextColor>>,
    weight: Option<Astryx<TextWeight>>,
}

pub(super) fn timer(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: TimerProps = parse(props)?;
    let start = p.start_time.map(epoch_millis);
    Ok(Timer::new(id)
        .when_some(start, Timer::start_time)
        .when_some(p.format, |timer, format| timer.format(format.0))
        .when_some(p.role, |timer, role| timer.role(role.0))
        .when_some(p.size, |timer, size| timer.size(size.0))
        .when_some(p.color, |timer, color| timer.color(color.0))
        .when_some(p.weight, |timer, weight| timer.weight(weight.0))
        .into_any_element())
}

/// Astryx's Timestamp `value`: Unix seconds (milliseconds from 1e12) or an
/// ISO 8601 string.
#[derive(Deserialize)]
#[serde(untagged)]
enum TimestampValue {
    Number(f64),
    Text(String),
}

impl TimestampValue {
    /// Milliseconds since the epoch, as Astryx's `parseValue`; a date
    /// alone is UTC midnight, as `new Date` reads it.
    fn millis(&self) -> Result<i64, String> {
        match self {
            Self::Number(n) if *n < 1e12 => Ok((n * 1000.0).round() as i64),
            Self::Number(n) => Ok(n.round() as i64),
            Self::Text(text) => text
                .parse::<jiff::Timestamp>()
                .or_else(|_| {
                    text.parse::<jiff::civil::Date>()
                        .and_then(|date| date.to_zoned_datetime(jiff::tz::TimeZone::UTC))
                        .map(|zoned| zoned.timestamp())
                })
                .map(jiff::Timestamp::as_millisecond)
                .map_err(|err| format!("Timestamp value {text:?}: {err}")),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TimestampTooltipEntryProps {
    #[serde(rename = "timezoneID")]
    timezone_id: Option<String>,
    format: Option<Astryx<TimestampTooltipFormat>>,
    label: Option<String>,
    #[serde(default)]
    is_copyable: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct TimestampProps {
    value: TimestampValue,
    format: Option<Astryx<TimestampFormat>>,
    #[serde(rename = "timezoneID")]
    timezone_id: Option<String>,
    auto_threshold: Option<f64>,
    has_tooltip: Option<bool>,
    #[serde(default)]
    tooltip_entries: Vec<TimestampTooltipEntryProps>,
    #[serde(default)]
    is_timezone_shown: bool,
    #[serde(default)]
    is_live: bool,
    #[serde(rename = "type")]
    role: Option<Astryx<TextRole>>,
    size: Option<Astryx<TextSize>>,
    color: Option<Astryx<TextColor>>,
    weight: Option<Astryx<TextWeight>>,
    href: Option<String>,
}

pub(super) fn timestamp(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: TimestampProps = parse(props)?;
    let value = epoch_millis(p.value.millis()?);
    let entries = p.tooltip_entries.into_iter().map(|props| {
        let mut entry = TimestampTooltipEntry::new().copyable(props.is_copyable);
        if let Some(zone) = props.timezone_id {
            entry = entry.time_zone(zone);
        }
        if let Some(format) = props.format {
            entry = entry.format(format.0);
        }
        if let Some(label) = props.label {
            entry = entry.label(label);
        }
        entry
    });
    Ok(Timestamp::new(id, value)
        .when_some(p.format, |timestamp, format| timestamp.format(format.0))
        .tooltip_entries(entries)
        .timezone_shown(p.is_timezone_shown)
        .live(p.is_live)
        .when_some(p.timezone_id, Timestamp::time_zone)
        .when_some(p.auto_threshold, |timestamp, seconds| {
            timestamp.auto_threshold(std::time::Duration::from_secs_f64(seconds))
        })
        .when_some(p.has_tooltip, Timestamp::has_tooltip)
        .when_some(p.role, |timestamp, role| timestamp.role(role.0))
        .when_some(p.size, |timestamp, size| timestamp.size(size.0))
        .when_some(p.color, |timestamp, color| timestamp.color(color.0))
        .when_some(p.weight, |timestamp, weight| timestamp.weight(weight.0))
        .when_some(p.href, Timestamp::href)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct ProgressBarProps {
    label: String,
    value: Option<f32>,
    max: Option<f32>,
    #[serde(default)]
    variant: Astryx<ProgressBarVariant>,
    #[serde(default)]
    has_value_label: bool,
    #[serde(default)]
    is_indeterminate: bool,
    #[serde(default)]
    is_disabled: bool,
    #[serde(default)]
    is_label_hidden: bool,
    #[serde(default)]
    marks: Vec<ProgressBarMarkProps>,
}

/// An Astryx `ProgressBarMark`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProgressBarMarkProps {
    value: f32,
    label: String,
}

pub(super) fn progress_bar(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ProgressBarProps = parse(props)?;
    let bar = p
        .marks
        .into_iter()
        .fold(ProgressBar::new(id, p.label), |bar, mark| {
            bar.mark(mark.value, mark.label)
        });
    Ok(bar
        .variant(p.variant.0)
        .value_label(p.has_value_label)
        .indeterminate(p.is_indeterminate)
        .disabled(p.is_disabled)
        .label_hidden(p.is_label_hidden)
        .when_some(p.value, ProgressBar::value)
        .when_some(p.max, ProgressBar::max)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct IconProps {
    icon: Astryx<IconName>,
    size: Option<Astryx<IconSize>>,
    color: Option<Astryx<IconColor>>,
    label: Option<String>,
}

pub(super) fn icon(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    Ok(typed_icon(props, id)?.into_any_element())
}

pub(super) fn typed_icon(props: &Map<String, Value>, id: ElementId) -> Result<Icon, String> {
    let p: IconProps = parse(props)?;
    Ok(Icon::new(p.icon.0)
        .when_some(p.size, |this, size| this.size(size.0))
        .when_some(p.color, |this, color| this.color(color.0))
        .when_some(p.label, |this, label| this.label(id, label)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct StatusDotProps {
    variant: Astryx<StatusDotVariant>,
    label: String,
    #[serde(default)]
    is_pulsing: bool,
    tooltip: Option<String>,
    /// One component element, as a Popover's `content`.
    icon: Option<Value>,
}

pub(super) fn status_dot(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: StatusDotProps = parse(props)?;
    let icon = match &p.icon {
        Some(icon) => {
            let icon_id = ElementId::Name(format!("{id}-icon").into());
            let mut icon = Children {
                value: Some(icon),
                used: false,
            }
            .elements(&icon_id)
            .map_err(|e| format!("icon: {e}"))?;
            match (icon.pop(), icon.is_empty()) {
                (Some(icon), true) => Some(icon),
                _ => return Err("icon must be one component".into()),
            }
        }
        None => None,
    };
    Ok(StatusDot::new(id, p.variant.0, p.label)
        .pulsing(p.is_pulsing)
        .when_some(p.tooltip, StatusDot::tooltip)
        .when_some(icon, StatusDot::icon)
        .into_any_element())
}

/// Astryx's radius scale takes numbers as well as names.
#[derive(Deserialize)]
#[serde(untagged)]
pub(super) enum SkeletonRadiusProp {
    Step(u8),
    Name(Astryx<SkeletonRadius>),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct SkeletonProps {
    width: Option<CssLength>,
    height: Option<CssLength>,
    pub(super) radius: Option<SkeletonRadiusProp>,
    #[serde(default)]
    index: u32,
}

pub(super) fn skeleton(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: SkeletonProps = parse(props)?;
    let radius = skeleton_radius(p.radius)?;
    // A rem is the root font size, which Astryx leaves at the browser's.
    let rem = 16.0;
    let width = p.width.map(|w| w.length(rem)).transpose()?;
    let height = p.height.map(|h| h.length(rem)).transpose()?;
    Ok(Skeleton::new(id)
        .when_some(width, Skeleton::width)
        .when_some(height, Skeleton::height)
        .radius(radius)
        .index(p.index)
        .into_any_element())
}

pub(super) fn skeleton_radius(
    radius: Option<SkeletonRadiusProp>,
) -> Result<SkeletonRadius, String> {
    Ok(match radius {
        Some(SkeletonRadiusProp::Step(step)) => {
            let name = step.to_string();
            SkeletonRadius::from_astryx_name(&name)
                .ok_or_else(|| format!("radius `{step}` has no GPUI equivalent"))?
        }
        Some(SkeletonRadiusProp::Name(name)) => name.0,
        None => SkeletonRadius::default(),
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct SpinnerProps {
    #[serde(default)]
    size: Astryx<SpinnerSize>,
    #[serde(default)]
    shade: Astryx<SpinnerShade>,
    label: Option<String>,
    #[serde(rename = "aria-label")]
    aria_label: Option<String>,
}

pub(super) fn spinner(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: SpinnerProps = parse(props)?;
    Ok(Spinner::new(id)
        .size(p.size.0)
        .shade(p.shade.0)
        .when_some(p.label, Spinner::label)
        .when_some(p.aria_label, Spinner::aria_label)
        .into_any_element())
}

/// Astryx's `collapsible`: on or off, or a `CollapsibleConfig`.
#[derive(Deserialize)]
#[serde(untagged)]
enum BannerCollapsible {
    Enabled(bool),
    Config(CollapsibleConfig),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct CollapsibleConfig {
    default_is_open: Option<bool>,
    is_open: Option<bool>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct BannerProps {
    status: Astryx<BannerStatus>,
    title: String,
    description: Option<String>,
    icon: Option<ElementProp>,
    #[serde(default)]
    is_dismissable: bool,
    dismiss_label: Option<String>,
    end_content: Option<ElementProp>,
    #[serde(default)]
    container: Astryx<BannerContainer>,
    #[serde(default)]
    elevation: Astryx<Elevation>,
    collapsible: Option<BannerCollapsible>,
    style: Option<WidthStyle>,
}

pub(super) fn banner(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: BannerProps = parse(props)?;
    let (collapsible, open, default_open) = match p.collapsible {
        None | Some(BannerCollapsible::Enabled(true)) => (true, None, false),
        Some(BannerCollapsible::Enabled(false)) => (false, None, false),
        Some(BannerCollapsible::Config(config)) => (
            true,
            config.is_open,
            config.default_is_open.unwrap_or(false),
        ),
    };
    let icon = p.icon.map(|e| e.build(&id, "icon")).transpose()?;
    let end_id = ElementId::Name(format!("{id}-end").into());
    let end_button = match &p.end_content {
        Some(e) if e.component == "Button" && e.children.is_none() => {
            Some(typed_button(&e.props, end_id)?)
        }
        _ => None,
    };
    let end_content = match (&end_button, p.end_content) {
        (None, Some(e)) => Some(e.build(&id, "end")?),
        _ => None,
    };
    Ok(Banner::new(id.clone(), p.status.0, p.title)
        .dismissable(p.is_dismissable)
        .container(p.container.0)
        .elevation(p.elevation.0)
        .collapsible(collapsible)
        .default_open(default_open)
        .when_some(open, Banner::open)
        .when_some(p.description, Banner::description)
        .when_some(p.dismiss_label, Banner::dismiss_label)
        .when_some(icon, Banner::icon)
        .when_some(end_button, Banner::end_content)
        .when_some(end_content, Banner::end_content)
        .when_some(p.style, |b, style| b.w(px(style.width)))
        .children(children.elements(&id)?)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct ToastProps {
    body: String,
    #[serde(default, rename = "type")]
    kind: Astryx<ToastType>,
    is_auto_hide: Option<bool>,
    /// Milliseconds.
    auto_hide_duration: Option<u64>,
    end_content: Option<ElementProp>,
    #[serde(default)]
    on_dismiss: bool,
}

pub(super) fn toast(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: ToastProps = parse(props)?;
    let end = p.end_content.map(|el| el.build(&id, "end")).transpose()?;
    Ok(Toast::new(id, p.body)
        .kind(p.kind.0)
        .when_some(p.is_auto_hide, Toast::auto_hide)
        .when_some(p.auto_hide_duration, |toast, ms| {
            toast.auto_hide_duration(std::time::Duration::from_millis(ms))
        })
        .when_some(end, Toast::end_content)
        .when(p.on_dismiss, |toast| toast.on_dismiss(|_, _, _| {}))
        .into_any_element())
}

/// MetadataList's `columns`: a layout name or a column count.
#[derive(Deserialize)]
#[serde(untagged)]
enum MetadataColumnsProp {
    Count(u16),
    Named(String),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct MetadataLabelProp {
    position: Option<Astryx<MetadataLabelPosition>>,
    width: Option<f32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct MetadataListProps {
    columns: Option<MetadataColumnsProp>,
    label: Option<MetadataLabelProp>,
    max_num_of_items: Option<usize>,
    orientation: Option<Astryx<Axis>>,
    title: Option<NodeProp>,
    style: Option<WidthStyle>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct MetadataListItemProps {
    label: String,
    icon: Option<ElementProp>,
}

pub(super) fn metadata_list(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: MetadataListProps = parse(props)?;
    let columns = match p.columns {
        None => None,
        Some(MetadataColumnsProp::Count(n)) => Some(MetadataListColumns::Count(n)),
        Some(MetadataColumnsProp::Named(name)) => Some(match name.as_str() {
            "single" => MetadataListColumns::Single,
            "multi" => MetadataListColumns::Multi,
            other => return Err(format!("columns `{other}` has no GPUI equivalent")),
        }),
    };
    let title = match p.title {
        Some(NodeProp::Text(text)) => Some(text.into_any_element()),
        Some(NodeProp::Element(el)) => Some(el.build(&id, "title")?),
        None => None,
    };
    let mut list = MetadataList::new(id.clone())
        .when_some(columns, MetadataList::columns)
        .when_some(p.max_num_of_items, MetadataList::max_items)
        .when_some(p.orientation, |list, o| list.orientation(o.0))
        .when_some(title, MetadataList::title);
    if let Some(label) = p.label {
        list = list
            .when_some(label.position, |list, position| {
                list.label_position(position.0)
            })
            .when_some(label.width, |list, width| list.label_width(px(width)));
    }
    for (i, child) in children.components()?.into_iter().enumerate() {
        if child.component != "MetadataListItem" {
            return Err(format!(
                "a child must be a MetadataListItem, got {}",
                child.component
            ));
        }
        let item: MetadataListItemProps =
            parse(child.props).map_err(|e| format!("MetadataListItem: {e}"))?;
        let item_id = ElementId::Name(format!("{id}-item-{i}").into());
        let mut entry = MetadataListItem::new(item.label);
        if let Some(icon) = item.icon {
            entry = entry.icon(icon.build(&item_id, "icon")?);
        }
        let mut value = Children {
            value: child.children,
            used: false,
        };
        entry = match child.children {
            Some(Value::String(text)) => entry.child(text.clone()),
            _ => entry.children(value.elements(&item_id)?),
        };
        list = list.item(entry);
    }
    Ok(sized(list, p.style.map(|style| style.width)))
}
