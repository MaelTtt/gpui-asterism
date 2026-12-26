//! Dialogs, drawers, sheets, popovers and tooltips.

use serde::Deserialize;
use serde_json::{Map, Value};

use gpui_asterism::{
    AlertDialog, AnyElement, App, BottomSheet, BottomSheetHeight, BottomSheetSnapPoint,
    ButtonVariant, Dialog, DialogHeader, DialogPosition, DialogPurpose, DialogVariant, Drawer,
    DrawerHeader, DrawerSide, EdgeCompensation, ElementId, HoverCard, InfoTip, InfoTipSize,
    IntoElement, Lightbox, LightboxMedia, MobileNav, MobileNavSide, Overlay, OverlayAlign,
    OverlayPosition, OverlayScrim, OverlayShowOn, ParentElement as _, Popover, PopoverAlignment,
    PopoverPlacement, RenderOnce, SkeletonRadius, Tooltip, TooltipFocusTrigger, ViewElement,
    Window, prelude::FluentBuilder as _, px,
};

use super::{
    Astryx, Children, ElementProp,
    display::{SkeletonProps, skeleton_radius},
    parse,
    values::{NodeProp, Step},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct PopoverProps {
    content: Value,
    #[serde(default)]
    placement: Astryx<PopoverPlacement>,
    #[serde(default)]
    alignment: Astryx<PopoverAlignment>,
    is_open: Option<bool>,
    width: Option<f32>,
    has_close_button: Option<bool>,
    close_button_label: Option<String>,
    padding: Option<Step>,
}

pub(super) fn popover(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: PopoverProps = parse(props)?;
    let mut trigger = children.elements(&id)?;
    let trigger = match (trigger.pop(), trigger.is_empty()) {
        (Some(trigger), true) => trigger,
        _ => return Err("children must be one trigger component".into()),
    };
    let content_id = ElementId::Name(format!("{id}-content").into());
    let mut content = Children {
        value: Some(&p.content),
        used: false,
    }
    .elements(&content_id)
    .map_err(|e| format!("content: {e}"))?;
    let content = match (content.pop(), content.is_empty()) {
        (Some(content), true) => content,
        _ => return Err("content must be one component".into()),
    };
    Ok(Popover::new(id, trigger)
        .content(content)
        .placement(p.placement.0)
        .alignment(p.alignment.0)
        .when_some(p.is_open, Popover::open)
        .when_some(p.width, |popover, width| popover.width(px(width)))
        .when_some(p.has_close_button, Popover::has_close_button)
        .when_some(p.close_button_label, Popover::close_button_label)
        .when_some(p.padding.map(|s| s.0), Popover::padding)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct DialogProps {
    is_open: Option<bool>,
    /// Astryx requires a handler; the harness passes a no-op for `true`.
    on_open_change: Option<bool>,
    width: Option<f32>,
    max_height: Option<f32>,
    #[serde(default)]
    variant: Astryx<DialogVariant>,
    #[serde(default)]
    purpose: Astryx<DialogPurpose>,
    padding: Option<Step>,
    position: Option<DialogPositionProp>,
    #[serde(default)]
    is_inline: bool,
}

/// Astryx's `DialogPosition`, in pixels.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DialogPositionProp {
    top: Option<f32>,
    bottom: Option<f32>,
    start: Option<f32>,
    end: Option<f32>,
}

pub(super) fn dialog(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: DialogProps = parse(props)?;
    Ok(Dialog::new(id.clone())
        .open(p.is_open.unwrap_or(false))
        .when(p.on_open_change == Some(true), |dialog| {
            dialog.on_open_change(|_, _, _| {})
        })
        .variant(p.variant.0)
        .purpose(p.purpose.0)
        .when_some(p.width, |dialog, width| dialog.width(px(width)))
        .when_some(p.max_height, |dialog, height| dialog.max_height(px(height)))
        .when_some(p.padding.map(|s| s.0), Dialog::padding)
        .when_some(p.position, |dialog, p| {
            dialog.position(DialogPosition {
                top: p.top.map(px),
                bottom: p.bottom.map(px),
                start: p.start.map(px),
                end: p.end.map(px),
            })
        })
        .inline(p.is_inline)
        .children(children.elements(&id)?)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct LightboxProps {
    is_open: bool,
    /// Astryx requires a handler; the harness passes a no-op for `true`.
    #[expect(dead_code, reason = "nothing it changes shows")]
    on_open_change: bool,
    media: LightboxMediaProps,
    index: Option<usize>,
    default_index: Option<usize>,
    #[serde(default)]
    has_zoom: bool,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum LightboxMediaProps {
    One(LightboxMediaProp),
    Several(Vec<LightboxMediaProp>),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LightboxMediaProp {
    /// An SVG in a `data:` URL, which needs no server on either side.
    src: String,
    alt: String,
    caption: Option<String>,
}

impl LightboxMediaProp {
    fn build(self) -> Result<LightboxMedia, String> {
        let media = LightboxMedia::new(svg_image(&self.src)?, self.alt);
        Ok(match self.caption {
            Some(caption) => media.caption(caption),
            None => media,
        })
    }
}

/// The SVG in a `data:` URL.
pub(super) fn svg_image(url: &str) -> Result<std::sync::Arc<gpui::Image>, String> {
    let svg = url
        .strip_prefix("data:image/svg+xml,")
        .ok_or("image: expected a data:image/svg+xml, URL")?;
    Ok(std::sync::Arc::new(gpui::Image::from_bytes(
        gpui::ImageFormat::Svg,
        svg.as_bytes().to_vec(),
    )))
}

pub(super) fn lightbox(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: LightboxProps = parse(props)?;
    let media = match p.media {
        LightboxMediaProps::One(item) => vec![item],
        LightboxMediaProps::Several(items) => items,
    };
    let media: Vec<_> = media
        .into_iter()
        .map(LightboxMediaProp::build)
        .collect::<Result<_, _>>()?;
    Ok(Lightbox::new(id)
        .open(p.is_open)
        .media(media)
        .when_some(p.index, Lightbox::index)
        .when_some(p.default_index, Lightbox::default_index)
        .has_zoom(p.has_zoom)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct AlertDialogProps {
    is_open: bool,
    /// Astryx requires both handlers; the harness passes no-ops for `true`.
    on_open_change: Option<bool>,
    on_action: Option<bool>,
    title: String,
    description: String,
    action_label: String,
    cancel_label: Option<String>,
    #[serde(default = "destructive")]
    action_variant: Astryx<ButtonVariant>,
    #[serde(default)]
    is_action_loading: bool,
    width: Option<f32>,
    #[serde(default)]
    is_inline: bool,
}

fn destructive() -> Astryx<ButtonVariant> {
    Astryx(ButtonVariant::Destructive)
}

pub(super) fn alert_dialog(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: AlertDialogProps = parse(props)?;
    Ok(AlertDialog::new(id, p.title, p.description, p.action_label)
        .open(p.is_open)
        .when(p.on_open_change == Some(true), |dialog| {
            dialog.on_open_change(|_, _, _| {})
        })
        .when(p.on_action == Some(true), |dialog| {
            dialog.on_action(|_, _, _| {})
        })
        .when_some(p.cancel_label, AlertDialog::cancel_label)
        .action_variant(p.action_variant.0)
        .action_loading(p.is_action_loading)
        .when_some(p.width, |dialog, width| dialog.width(px(width)))
        .inline(p.is_inline)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct DialogHeaderProps {
    title: String,
    subtitle: Option<String>,
    /// The harness passes a no-op handler for `true`: the close button
    /// shows.
    on_open_change: Option<bool>,
    has_divider: Option<bool>,
    start_content: Option<ElementProp>,
    end_content: Option<ElementProp>,
    end_content_edge_compensation: Option<Astryx<EdgeCompensation>>,
}

#[derive(Deserialize)]
pub(super) enum ListEdgeCompensation {
    #[serde(rename = "inline")]
    Inline,
}

pub(super) fn dialog_header(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    Ok(typed_dialog_header(props, id)?.into_any_element())
}

pub(super) fn typed_dialog_header(
    props: &Map<String, Value>,
    id: ElementId,
) -> Result<DialogHeader, String> {
    let p: DialogHeaderProps = parse(props)?;
    let start = p
        .start_content
        .map(|el| el.build(&id, "start"))
        .transpose()?;
    let end = p.end_content.map(|el| el.build(&id, "end")).transpose()?;
    Ok(DialogHeader::new(id, p.title)
        .when_some(p.subtitle, DialogHeader::subtitle)
        .when_some(start, DialogHeader::start_content)
        .when_some(end, DialogHeader::end_content)
        .when_some(p.end_content_edge_compensation, |header, edges| {
            header.end_content_edge_compensation(edges.0)
        })
        .when(p.on_open_change == Some(true), |header| {
            header.on_open_change(|_, _, _| {})
        })
        .when_some(p.has_divider, DialogHeader::has_divider))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct BottomSheetProps {
    is_open: bool,
    /// Astryx requires a handler; the harness passes a no-op for `true`.
    on_open_change: Option<bool>,
    label: String,
    #[serde(default)]
    purpose: Astryx<DialogPurpose>,
    padding: Option<Step>,
    height: Option<SheetHeight>,
    #[serde(default)]
    snap_points: Vec<SheetSnapPoint>,
    has_scrim: Option<bool>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum SheetHeight {
    Named(Astryx<BottomSheetHeight>),
    Pixels(f32),
}

/// A share of the window, or a string in `%` or `px`.
#[derive(Deserialize)]
#[serde(untagged)]
enum SheetSnapPoint {
    Share(f32),
    Text(String),
}

impl SheetSnapPoint {
    fn point(self) -> Result<BottomSheetSnapPoint, String> {
        let number = |text: &str| text.parse::<f32>().map_err(|e| format!("{text}: {e}"));
        match self {
            Self::Share(share) => Ok(share.into()),
            Self::Text(text) => match (text.strip_suffix('%'), text.strip_suffix("px")) {
                (Some(percent), _) => Ok((number(percent)? / 100.0).into()),
                (_, Some(pixels)) => Ok(px(number(pixels)?).into()),
                _ => Err(format!("snap point {text:?} is neither a % nor a px")),
            },
        }
    }
}

pub(super) fn bottom_sheet(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: BottomSheetProps = parse(props)?;
    let snaps = p
        .snap_points
        .into_iter()
        .map(SheetSnapPoint::point)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(BottomSheet::new(id.clone(), p.label)
        .open(p.is_open)
        .when(p.on_open_change == Some(true), |sheet| {
            sheet.on_open_change(|_, _, _| {})
        })
        .purpose(p.purpose.0)
        .map(|sheet| match p.height {
            Some(SheetHeight::Named(height)) => sheet.height(height.0),
            Some(SheetHeight::Pixels(height)) => sheet.fixed_height(px(height)),
            None => sheet,
        })
        .snap_points(snaps)
        .when_some(p.has_scrim, BottomSheet::has_scrim)
        .when_some(p.padding.map(|s| s.0), BottomSheet::padding)
        .children(children.elements(&id)?)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct DrawerProps {
    is_open: bool,
    /// Astryx requires a handler; the harness passes a no-op for `true`.
    on_open_change: Option<bool>,
    label: String,
    #[serde(default)]
    side: Astryx<DrawerSide>,
    width: Option<f32>,
    experimental: Option<DrawerExperimental>,
    has_scrim: Option<bool>,
    #[serde(default)]
    purpose: Astryx<DialogPurpose>,
    padding: Option<Step>,
}

/// Astryx's `experimental` drawer options.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct DrawerExperimental {
    #[serde(default)]
    is_full_width_on_mobile: bool,
}

pub(super) fn drawer(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: DrawerProps = parse(props)?;
    Ok(Drawer::new(id.clone(), p.label)
        .open(p.is_open)
        .when(p.on_open_change == Some(true), |drawer| {
            drawer.on_open_change(|_, _, _| {})
        })
        .side(p.side.0)
        .purpose(p.purpose.0)
        .when_some(p.width, |drawer, width| drawer.width(px(width)))
        .when_some(p.experimental, |drawer, e| {
            drawer.full_width_on_mobile(e.is_full_width_on_mobile)
        })
        .when_some(p.has_scrim, Drawer::has_scrim)
        .when_some(p.padding.map(|s| s.0), Drawer::padding)
        .children(children.elements(&id)?)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct MobileNavProps {
    is_open: bool,
    header: Option<NodeProp>,
    width: Option<f32>,
    #[serde(default)]
    side: Astryx<MobileNavSide>,
    label: Option<String>,
}

pub(super) fn mobile_nav(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: MobileNavProps = parse(props)?;
    let nav = MobileNav::new(id.clone())
        .open(p.is_open)
        .side(p.side.0)
        .when_some(p.width, |nav, width| nav.width(px(width)))
        .when_some(p.label, MobileNav::label)
        .children(children.elements(&id)?);
    Ok(match p.header {
        Some(NodeProp::Text(title)) => nav.title(title),
        Some(header) => nav.header(header.build(&id, "header")?),
        None => nav,
    }
    .into_any_element())
}

pub(super) fn drawer_header(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    Ok(typed_drawer_header(props, id)?.into_any_element())
}

pub(super) fn typed_drawer_header(
    props: &Map<String, Value>,
    id: ElementId,
) -> Result<DrawerHeader, String> {
    let p: DialogHeaderProps = parse(props)?;
    let start = p
        .start_content
        .map(|el| el.build(&id, "start"))
        .transpose()?;
    let end = p.end_content.map(|el| el.build(&id, "end")).transpose()?;
    Ok(DrawerHeader::new(id, p.title)
        .when_some(p.subtitle, DrawerHeader::subtitle)
        .when_some(start, DrawerHeader::start_content)
        .when_some(end, DrawerHeader::end_content)
        .when_some(p.end_content_edge_compensation, |header, edges| {
            header.end_content_edge_compensation(edges.0)
        })
        .when(p.on_open_change == Some(true), |header| {
            header.on_open_change(|_, _, _| {})
        })
        .when_some(p.has_divider, DrawerHeader::has_divider))
}

#[derive(Deserialize)]
#[serde(untagged)]
enum ScrimProp {
    /// `scrim={false}`.
    Off(bool),
    Mode(Astryx<OverlayScrim>),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct OverlayProps {
    content: NodeProp,
    #[serde(default)]
    show_on: Astryx<OverlayShowOn>,
    is_open: Option<bool>,
    scrim: Option<ScrimProp>,
    #[serde(default)]
    position: Astryx<OverlayPosition>,
    #[serde(default)]
    align: Astryx<OverlayAlign>,
}

pub(super) fn overlay(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: OverlayProps = parse(props)?;
    let scrim = match p.scrim {
        None => OverlayScrim::default(),
        Some(ScrimProp::Off(false)) => OverlayScrim::None,
        Some(ScrimProp::Off(true)) => return Err("`scrim` takes false, not true".into()),
        Some(ScrimProp::Mode(mode)) => mode.0,
    };
    // Astryx copies the first child's corner radius onto the overlay; the
    // cases' media are skeletons, whose radius the case reads here.
    let radius = match children.components()?.first() {
        Some(first) if first.component == "Skeleton" => {
            let skeleton: SkeletonProps = parse(first.props)?;
            Some(skeleton_radius(skeleton.radius)?)
        }
        _ => None,
    };
    let content = match p.content {
        NodeProp::Text(text) => text.into_any_element(),
        NodeProp::Element(el) => el.build(&id, "content")?,
    };
    let overlay = Overlay::new(id.clone(), content)
        .show_on(p.show_on.0)
        .when_some(p.is_open, Overlay::open)
        .scrim(scrim)
        .position(p.position.0)
        .align(p.align.0)
        .children(children.elements(&id)?);
    Ok(OverlayCase { overlay, radius }.into_any_element())
}

/// An overlay whose radius is its skeleton media's, which takes the theme.
struct OverlayCase {
    overlay: Overlay,
    radius: Option<SkeletonRadius>,
}

impl IntoElement for OverlayCase {
    type Element = ViewElement<Self>;

    fn into_element(self) -> Self::Element {
        ViewElement::new(self)
    }
}

impl RenderOnce for OverlayCase {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let radius = self
            .radius
            .map(|r| r.pixels(&gpui_asterism::ActiveTheme::tokens(cx)));
        self.overlay
            .when_some(radius.filter(|r| *r > px(0.0)), Overlay::radius)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct InfoTipProps {
    content: String,
    label: Option<String>,
    size: Option<Astryx<InfoTipSize>>,
}

pub(super) fn info_tip(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: InfoTipProps = parse(props)?;
    Ok(InfoTip::new(id, p.content)
        .when_some(p.label, InfoTip::label)
        .when_some(p.size, |tip, size| tip.size(size.0))
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct TooltipProps {
    content: Value,
    placement: Option<Astryx<PopoverPlacement>>,
    alignment: Option<Astryx<PopoverAlignment>>,
    is_open: Option<bool>,
    has_hover_indication: Option<bool>,
    focus_trigger: Option<Astryx<TooltipFocusTrigger>>,
}

pub(super) fn tooltip(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: TooltipProps = parse(props)?;
    let tooltip = if let Some(Value::String(text)) = children.value {
        children.used = true;
        Tooltip::text(id.clone(), text.clone())
    } else {
        let mut trigger = children.elements(&id)?;
        match (trigger.pop(), trigger.is_empty()) {
            (Some(trigger), true) => Tooltip::new(id.clone(), trigger),
            _ => return Err("children must be text or one trigger component".into()),
        }
    };
    let tooltip = match &p.content {
        Value::String(text) => tooltip.content(text.clone()),
        content => {
            let content_id = ElementId::Name(format!("{id}-content").into());
            let mut content = Children {
                value: Some(content),
                used: false,
            }
            .elements(&content_id)
            .map_err(|e| format!("content: {e}"))?;
            match (content.pop(), content.is_empty()) {
                (Some(content), true) => tooltip.content(content),
                _ => return Err("content must be text or one component".into()),
            }
        }
    };
    Ok(tooltip
        .when_some(p.placement, |tooltip, placement| {
            tooltip.placement(placement.0)
        })
        .when_some(p.alignment, |tooltip, alignment| {
            tooltip.alignment(alignment.0)
        })
        .when_some(p.is_open, Tooltip::open)
        .when_some(p.has_hover_indication, Tooltip::hover_indication)
        .when_some(p.focus_trigger, |tooltip, focus_trigger| {
            tooltip.focus_trigger(focus_trigger.0)
        })
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct HoverCardProps {
    content: Value,
    placement: Option<Astryx<PopoverPlacement>>,
    alignment: Option<Astryx<PopoverAlignment>>,
    is_open: Option<bool>,
    has_hover_indication: Option<bool>,
    focus_trigger: Option<Astryx<TooltipFocusTrigger>>,
}

pub(super) fn hover_card(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: HoverCardProps = parse(props)?;
    let card = if let Some(Value::String(text)) = children.value {
        children.used = true;
        HoverCard::text(id.clone(), text.clone())
    } else {
        let mut trigger = children.elements(&id)?;
        match (trigger.pop(), trigger.is_empty()) {
            (Some(trigger), true) => HoverCard::new(id.clone(), trigger),
            _ => return Err("children must be text or one trigger component".into()),
        }
    };
    let card = match &p.content {
        Value::String(text) => card.content(text.clone()),
        content => {
            let content_id = ElementId::Name(format!("{id}-content").into());
            let mut content = Children {
                value: Some(content),
                used: false,
            }
            .elements(&content_id)
            .map_err(|e| format!("content: {e}"))?;
            match (content.pop(), content.is_empty()) {
                (Some(content), true) => card.content(content),
                _ => return Err("content must be text or one component".into()),
            }
        }
    };
    Ok(card
        .when_some(p.placement, |card, placement| card.placement(placement.0))
        .when_some(p.alignment, |card, alignment| card.alignment(alignment.0))
        .when_some(p.is_open, HoverCard::open)
        .when_some(p.has_hover_indication, HoverCard::hover_indication)
        .when_some(p.focus_trigger, |card, focus_trigger| {
            card.focus_trigger(focus_trigger.0)
        })
        .into_any_element())
}
