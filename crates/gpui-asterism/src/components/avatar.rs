//! Astryx's `Avatar` and the `AvatarStatusDot` in its corner.

use std::{rc::Rc, sync::Arc};

use asterism_tokens::{Component, Icon, IconPaint, Property, Tokens, TypeStyle};
use gpui::{
    AnyElement, App, ClickEvent, ElementId, ImageSource, InteractiveElement as _, IntoElement,
    LineCap, LineJoin, ObjectFit, ParentElement, PathBuilder, PathStyle, Refineable as _,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, StrokeOptions,
    StyleRefinement, Styled, StyledImage as _, Window, canvas, img, point,
    prelude::FluentBuilder as _, px,
};

use crate::mirror::{self, div};
use unicode_segmentation::UnicodeSegmentation as _;

use super::{
    Tooltip,
    focus::ControlFocus,
    href::{MiddleClick as _, open_href},
    icon::current_color_icon,
    wrapped_text::wrapped_text,
};
use crate::{
    AsterismStyled as _,
    components::{AstryxValue as _, astryx_values},
    i18n::translate,
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _, FontStack},
};

/// Where a status sits on a circle's edge at 45°, as a fraction of the
/// avatar's side: `(1 - 1/√2) / 2` (`CIRCLE_EDGE_OFFSET_RATIO` in Astryx's
/// Avatar.tsx).
const CIRCLE_EDGE_OFFSET_RATIO: f32 = (1.0 - std::f32::consts::FRAC_1_SQRT_2) / 2.0;

/// The initials' font size as a fraction of the avatar's side
/// (`INITIALS_FONT_SIZE_RATIO` in Astryx's Avatar.tsx).
const INITIALS_FONT_SIZE_RATIO: f32 = 0.4;

/// The default person icon's side as a fraction of the avatar's
/// (`DefaultIcon` in Astryx's Avatar.tsx).
const DEFAULT_ICON_RATIO: f32 = 0.6;

/// The surface-colored ring around each face of an `AvatarGroup`
/// (`BORDER_WIDTH` in Astryx's Avatar.tsx and AvatarGroupOverflow.tsx).
pub(crate) const GROUP_RING_WIDTH: f32 = 2.0;

/// Astryx's `DefaultIcon`, which is Material Icons' `person` (Apache-2.0, see
/// NOTICE): its path data with the smooth curves (`s`)
/// written out as the cubic curves they stand for.
static PERSON: Icon = Icon {
    view_box: 24.0,
    paint: IconPaint::Fill { even_odd: false },
    paths: &[
        "M12 12C14.21 12 16 10.21 16 8C16 5.79 14.21 4 12 4C9.79 4 8 5.79 8 8C8 10.21 9.79 12 12 \
         12ZM12 14C9.33 14 4 15.34 4 18V20H20V18C20 15.34 14.67 14 12 14Z",
    ],
};

/// A named [`Avatar`] size. [`Avatar::size_px`] takes any other side.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AvatarSize {
    /// 20 pixels.
    Xsm,
    /// 24 pixels.
    Sm,
    /// 36 pixels.
    #[default]
    Md,
    /// 48 pixels.
    Lg,
    /// 128 pixels.
    Xl,
}

astryx_values!(AvatarSize { Xsm => "xsm", Sm => "sm", Md => "md", Lg => "lg", Xl => "xl" });

impl AvatarSize {
    /// The avatar's side in pixels.
    #[must_use]
    pub fn pixels(self) -> f32 {
        match self {
            Self::Xsm => 20.0,
            Self::Sm => 24.0,
            Self::Md => 36.0,
            Self::Lg => 48.0,
            Self::Xl => 128.0,
        }
    }
}

/// The outline of an [`Avatar`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AvatarShape {
    /// A full circle.
    #[default]
    Circle,
    /// A square with the theme's element radius.
    Rounded,
    /// A sharp square.
    Square,
}

astryx_values!(AvatarShape { Circle => "circle", Rounded => "rounded", Square => "square" });

impl AvatarShape {
    pub(crate) fn radius(self, t: &Tokens, side: f32) -> f32 {
        match self {
            // `--radius-full` is a large length; half the side draws the
            // same circle.
            Self::Circle => t.radius.full.min(side / 2.0),
            Self::Rounded => t.radius.element.min(side / 2.0),
            Self::Square => t.radius.none,
        }
    }
}

/// What an [`AvatarStatusDot`] reports. Each pairs a color with its own
/// shape, so status never rests on color alone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AvatarStatusDotVariant {
    /// A filled dot in the success color (online, accepted).
    #[default]
    Success,
    /// A ring on the surface color (away, offline, pending).
    Neutral,
    /// A dot in the error color crossed by a bar (busy).
    Error,
}

astryx_values!(AvatarStatusDotVariant { Success => "success", Neutral => "neutral", Error => "error" });

/// The status dot's measures for an avatar side (`resolveStatusDotSize` and
/// `GLYPH_STROKE_WIDTH` in Astryx's AvatarStatusDot.tsx): discrete tiers, so
/// the dot looks intentional at every size.
#[derive(Clone, Copy, Debug, PartialEq)]
struct DotTier {
    dot: f32,
    border: f32,
    /// The icon box; none at the smallest tier, where an icon is illegible.
    icon: Option<f32>,
    stroke: f32,
}

impl DotTier {
    fn for_avatar(side: f32) -> Self {
        if side <= 36.0 {
            Self {
                dot: 10.0,
                border: 1.0,
                icon: None,
                stroke: 1.0,
            }
        } else if side <= 72.0 {
            Self {
                dot: 20.0,
                border: 2.0,
                icon: Some(12.0),
                stroke: 1.5,
            }
        } else {
            Self {
                dot: 32.0,
                border: 4.0,
                icon: Some(18.0),
                stroke: 2.0,
            }
        }
    }
}

/// The fraction of the dot's inner field the error bar spans, cap to cap
/// (`MINUS_BAR_SPAN` in Astryx's AvatarStatusDot.tsx).
const MINUS_BAR_SPAN: f32 = 0.75;

/// A status dot for an [`Avatar`]'s corner, given with
/// [`Avatar::status`], which scales it to the avatar: 10 pixels up to a
/// 36 pixel avatar, 20 up to 72, then 32. On its own it is sized for a
/// 36 pixel avatar.
#[derive(IntoElement)]
pub struct AvatarStatusDot {
    variant: AvatarStatusDotVariant,
    label: Option<SharedString>,
    icon: Option<AnyElement>,
    avatar_size: f32,
}

impl AvatarStatusDot {
    pub fn new() -> Self {
        Self {
            variant: AvatarStatusDotVariant::default(),
            label: None,
            icon: None,
            avatar_size: AvatarSize::Md.pixels(),
        }
    }

    #[must_use]
    pub fn variant(mut self, variant: AvatarStatusDotVariant) -> Self {
        self.variant = variant;
        self
    }

    /// What the status means ("Online"). An avatar adds it to its
    /// accessible name ("Jane Doe, Online").
    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Drawn centered in the dot in its ink color, in place of the
    /// variant's shape. Left out on avatars of 36 pixels and less, where
    /// the shape shows instead.
    #[must_use]
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }
}

impl Default for AvatarStatusDot {
    fn default() -> Self {
        Self::new()
    }
}

impl RenderOnce for AvatarStatusDot {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        let c = &t.color;
        let (plate, ink) = match self.variant {
            AvatarStatusDotVariant::Success => (c.success, c.on_success),
            AvatarStatusDotVariant::Neutral => (c.background_surface, c.text_secondary),
            AvatarStatusDotVariant::Error => (c.error, c.on_error),
        };
        let props = [("variant", self.variant.astryx_name())];
        let themed = t.component(Component::AvatarStatusDot, &props);
        let plate = themed
            .color(Property::BackgroundColor, ink)
            .unwrap_or(plate);
        let ink = themed.color(Property::Color, ink).unwrap_or(ink);
        let tier = DotTier::for_avatar(self.avatar_size);
        let icon = self.icon.zip(tier.icon);
        let glyph = match self.variant {
            _ if icon.is_some() => None,
            AvatarStatusDotVariant::Success => None,
            AvatarStatusDotVariant::Neutral => Some(Glyph::Ring),
            AvatarStatusDotVariant::Error => Some(Glyph::Minus),
        };
        let field = tier.dot - 2.0 * tier.border;
        let radius = t.radius.full.min(tier.dot / 2.0);
        div()
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(tier.dot))
            .when(radius > 0.0, |this| this.rounded(px(radius)))
            .border(px(tier.border))
            .border_color(c.background_surface.hsla())
            .text_color(ink.hsla())
            // The plate fills the inside of the border rather than the whole
            // dot, so it does not show along the border's outer edge.
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .when(radius > tier.border, |this| {
                        this.rounded(px(radius - tier.border))
                    })
                    .bg(plate.hsla()),
            )
            .when_some(icon, |this, (icon, side)| {
                this.child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size(px(side))
                        .line_height(px(0.0))
                        .child(icon),
                )
            })
            .when_some(glyph, |this, glyph| {
                let shape = match glyph {
                    Glyph::Ring => "ring",
                    Glyph::Minus => "minus",
                };
                let props = [("shape", shape)];
                let themed = t.component(Component::AvatarStatusDotGlyph, &props);
                let ink = themed.color(Property::Color, ink).unwrap_or(ink);
                this.child(glyph_element(glyph, field, tier.stroke, ink.hsla()))
            })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Glyph {
    Ring,
    Minus,
}

/// The variant's shape, stroked into the dot's inner `field` as Astryx's
/// `StatusDotGlyph` draws its SVG: one unit per pixel of the field.
fn glyph_element(glyph: Glyph, field: f32, stroke: f32, color: gpui::Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let at = |x: f32, y: f32| point(bounds.origin.x + px(x), bounds.origin.y + px(y));
            let center = field / 2.0;
            let mut path =
                PathBuilder::stroke(px(stroke)).with_style(PathStyle::Stroke(StrokeOptions {
                    line_width: stroke,
                    line_cap: LineCap::Round,
                    line_join: LineJoin::Round,
                    ..StrokeOptions::default()
                }));
            match glyph {
                Glyph::Ring => {
                    // To the stroke's centerline, so its outer edge lands on
                    // the field.
                    let r = (field - stroke) / 2.0;
                    let radii = point(px(r), px(r));
                    path.move_to(at(center + r, center));
                    path.arc_to(radii, px(0.0), false, true, at(center - r, center));
                    path.arc_to(radii, px(0.0), false, true, at(center + r, center));
                    path.close();
                }
                Glyph::Minus => {
                    // Ends inset by half the stroke, so the round caps land
                    // inside the span.
                    let start = field * (1.0 - MINUS_BAR_SPAN) / 2.0 + stroke / 2.0;
                    let end = field * (1.0 + MINUS_BAR_SPAN) / 2.0 - stroke / 2.0;
                    path.move_to(at(start, center));
                    path.line_to(at(end, center));
                }
            }
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(field))
}

/// A first character that can stand for `word` in initials: its first
/// letter, digit or emoji, with what joins it, or none when it has none (a
/// lone `-`).
fn initial_character(word: &str) -> Option<&str> {
    let start = word.find(|c: char| c.is_alphanumeric() || is_pictographic(c))?;
    word[start..].graphemes(true).next()
}

/// Close to Unicode's `Extended_Pictographic` and `Regional_Indicator`,
/// which Astryx matches for emoji initials and Rust's standard library does
/// not expose: the emoji blocks and the older symbols drawn as emoji.
fn is_pictographic(c: char) -> bool {
    matches!(
        c,
        '\u{00A9}'
            | '\u{00AE}'
            | '\u{203C}'
            | '\u{2049}'
            | '\u{2122}'
            | '\u{2139}'
            | '\u{2194}'..='\u{2199}'
            | '\u{21A9}'..='\u{21AA}'
            | '\u{231A}'..='\u{23FF}'
            | '\u{24C2}'
            | '\u{25AA}'..='\u{27BF}'
            | '\u{2934}'..='\u{2935}'
            | '\u{2B05}'..='\u{2B55}'
            | '\u{3030}'
            | '\u{303D}'
            | '\u{3297}'
            | '\u{3299}'
            | '\u{1F000}'..='\u{1FAFF}'
            | '\u{1FC00}'..='\u{1FFFD}'
    )
}

/// Astryx's `getInitials`: the initials of the first and last words that
/// have one, uppercased.
fn initials(name: &str) -> String {
    let mut found = name.split_whitespace().filter_map(initial_character);
    let Some(first) = found.next() else {
        return String::new();
    };
    match found.next_back() {
        Some(last) => format!("{first}{last}").to_uppercase(),
        None => first.to_uppercase(),
    }
}

/// The text when it carries something: a blank one is as good as none.
fn meaningful(text: Option<SharedString>) -> Option<SharedString> {
    text.filter(|text| !text.trim().is_empty())
}

/// An avatar's side: a named size or pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Side {
    Named(AvatarSize),
    Px(f32),
}

impl Default for Side {
    fn default() -> Self {
        Self::Named(AvatarSize::default())
    }
}

impl Side {
    pub(crate) fn pixels(self) -> f32 {
        match self {
            Self::Named(size) => size.pixels(),
            Self::Px(px) => px,
        }
    }

    /// The size as Astryx's theme rules name it.
    pub(crate) fn astryx_name(self) -> SharedString {
        match self {
            Self::Named(size) => size.astryx_name().into(),
            Self::Px(px) => px.to_string().into(),
        }
    }
}

/// What an [`Avatar`]'s tooltip shows.
#[derive(Clone, Debug, PartialEq)]
enum AvatarTooltip {
    Name,
    Text(SharedString),
    Off,
}

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// A person's picture, as Astryx's `Avatar`: an image, else the initials of
/// their [name](Self::name) on a neutral plate, else a person icon.
///
/// The name shows in a tooltip above it on hover and keyboard focus (see
/// [`tooltip`](Self::tooltip)); the avatar then takes Tab focus. With
/// [`href`](Self::href) or [`on_click`](Self::on_click) it is a link or a
/// button. A [status dot](Self::status) sits on its corner.
///
/// ```no_run
/// # use gpui_asterism::*;
/// Avatar::new("ada")
///     .name("Ada Lovelace")
///     .src("https://example.com/ada.png")
///     .size(AvatarSize::Sm)
///     .status(AvatarStatusDot::new().label("Online"));
/// ```
#[derive(IntoElement)]
pub struct Avatar {
    id: ElementId,
    name: Option<SharedString>,
    alt: Option<SharedString>,
    src: Option<ImageSource>,
    fallback_src: Option<ImageSource>,
    size: Side,
    shape: AvatarShape,
    status: Option<AvatarStatusDot>,
    tooltip: AvatarTooltip,
    href: Option<SharedString>,
    on_click: Option<ClickHandler>,
    /// The overlap an `AvatarGroup` gives its faces, once in one.
    group_overlap: Option<f32>,
    style: StyleRefinement,
}

impl Avatar {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            name: None,
            alt: None,
            src: None,
            fallback_src: None,
            size: Side::Named(AvatarSize::default()),
            shape: AvatarShape::default(),
            status: None,
            tooltip: AvatarTooltip::Name,
            href: None,
            on_click: None,
            group_overlap: None,
            style: StyleRefinement::default(),
        }
    }

    /// A face of an `AvatarGroup`: its size and shape win, the face sits in a
    /// surface-colored ring and overlaps the one before it by `overlap`.
    pub(crate) fn grouped(mut self, size: Side, shape: AvatarShape, overlap: f32) -> Self {
        self.size = size;
        self.shape = shape;
        self.group_overlap = Some(overlap);
        self
    }

    /// A link or a button.
    pub(crate) fn is_interactive(&self) -> bool {
        self.href.is_some() || self.on_click.is_some()
    }

    /// The person's name: the initials when there is no image, the tooltip
    /// and, without an [`alt`](Self::alt), the accessible name.
    #[must_use]
    pub fn name(mut self, name: impl Into<SharedString>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// The accessible name, in place of the [name](Self::name).
    #[must_use]
    pub fn alt(mut self, alt: impl Into<SharedString>) -> Self {
        self.alt = Some(alt.into());
        self
    }

    /// The picture: a URL, a path GPUI's asset source resolves, or an image
    /// the app holds. It covers the avatar, cropped to its shape.
    #[must_use]
    pub fn src(mut self, src: impl Into<ImageSource>) -> Self {
        self.src = Some(src.into());
        self
    }

    /// Shown when [`src`](Self::src) fails to load. When this fails too,
    /// the initials or the icon show.
    #[must_use]
    pub fn fallback_src(mut self, src: impl Into<ImageSource>) -> Self {
        self.fallback_src = Some(src.into());
        self
    }

    #[must_use]
    pub fn size(mut self, size: AvatarSize) -> Self {
        self.size = Side::Named(size);
        self
    }

    /// A side in pixels other than the named [`size`](Self::size)s, such as
    /// 64.
    #[must_use]
    pub fn size_px(mut self, side: f32) -> Self {
        self.size = Side::Px(side);
        self
    }

    #[must_use]
    pub fn shape(mut self, shape: AvatarShape) -> Self {
        self.shape = shape;
        self
    }

    /// A status dot on the bottom end corner, scaled to the avatar.
    #[must_use]
    pub fn status(mut self, status: AvatarStatusDot) -> Self {
        self.status = Some(status);
        self
    }

    /// Shows `text` in the tooltip, in place of the name.
    #[must_use]
    pub fn tooltip(mut self, text: impl Into<SharedString>) -> Self {
        self.tooltip = AvatarTooltip::Text(text.into());
        self
    }

    /// Whether the avatar shows a tooltip (on by default). Without one, a
    /// static avatar takes no focus.
    #[must_use]
    pub fn has_tooltip(mut self, has_tooltip: bool) -> Self {
        if !has_tooltip {
            self.tooltip = AvatarTooltip::Off;
        } else if self.tooltip == AvatarTooltip::Off {
            self.tooltip = AvatarTooltip::Name;
        }
        self
    }

    /// Makes the avatar a link: activating it opens `href` with the
    /// platform, after [`on_click`](Self::on_click).
    #[must_use]
    pub fn href(mut self, href: impl Into<SharedString>) -> Self {
        self.href = Some(href.into());
        self
    }

    /// Makes the avatar a button.
    #[must_use]
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl Styled for Avatar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// The fallback plate's paint, kept to draw it again when an image fails.
#[derive(Clone)]
struct Plate {
    side: f32,
    radius: f32,
    background: gpui::Hsla,
    color: gpui::Hsla,
    font: FontStack,
    style: TypeStyle,
    initials: SharedString,
}

impl Plate {
    fn element(&self) -> AnyElement {
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(self.side))
            .when(self.radius > 0.0, |this| this.rounded(px(self.radius)))
            .bg(self.background)
            .text_color(self.color)
            .font_stack(&self.font)
            .type_style(&self.style)
            .map(|this| {
                if self.initials.is_empty() {
                    this.child(current_color_icon(
                        &PERSON,
                        self.side * DEFAULT_ICON_RATIO,
                        0.0,
                    ))
                } else {
                    this.child(wrapped_text(self.initials.clone()).said_elsewhere())
                }
            })
            .into_any_element()
    }
}

impl RenderOnce for Avatar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let base = cx.tokens();
        let side = self.size.pixels();
        let size_name = self.size.astryx_name();
        let props = [
            ("size", size_name.as_ref()),
            ("shape", self.shape.astryx_name()),
        ];
        let scoped = scoped_tokens(&base, Component::Avatar, &props, cx);
        let t = scoped.clone().unwrap_or(base);
        let radius = self.shape.radius(&t, side);
        // In a group the face's ring is a border around it, outside its side.
        let group_overlap = self.group_overlap;
        let ring_width = if group_overlap.is_some() {
            GROUP_RING_WIDTH
        } else {
            0.0
        };
        let outer = side + 2.0 * ring_width;
        let outer_radius = self.shape.radius(&t, outer);
        let surface = t.color.background_surface.hsla();

        let name = meaningful(self.name);
        let name_label = meaningful(self.alt).or_else(|| name.clone());
        let status_label = self
            .status
            .as_ref()
            .and_then(|status| meaningful(status.label.clone()));
        let accessible_name = match (name_label, status_label) {
            (Some(name), Some(status)) => Some(translate(
                cx,
                "@astryx.avatar.nameWithStatus",
                &[
                    ("name", name.as_ref().into()),
                    ("status", status.as_ref().into()),
                ],
            )),
            (name, status) => name.or(status),
        };
        let tooltip = match self.tooltip {
            AvatarTooltip::Off => None,
            AvatarTooltip::Text(text) => meaningful(Some(text)),
            AvatarTooltip::Name => name.clone(),
        };
        // A tooltip that repeats the name adds nothing to it.
        let description = tooltip
            .clone()
            .filter(|text| accessible_name.as_ref() != Some(text));
        let interactive = self.href.is_some() || self.on_click.is_some();
        let link = self.href;
        // A static face of a group shows its tooltip to the pointer only: the
        // group owns the keyboard.
        let focusable = interactive || (tooltip.is_some() && group_overlap.is_none());

        let fallback_props = [("size", size_name.as_ref())];
        let fallback = t.component(Component::AvatarFallback, &fallback_props);
        let plate = Plate {
            side,
            radius,
            background: fallback
                .color(Property::BackgroundColor, t.color.text_primary)
                .unwrap_or(t.color.neutral)
                .hsla(),
            color: fallback
                .color(Property::Color, t.color.text_primary)
                .unwrap_or(t.color.text_primary)
                .hsla(),
            font: cx.theme().body_font().clone(),
            style: TypeStyle {
                size: fallback
                    .length(Property::FontSize)
                    .unwrap_or(side * INITIALS_FONT_SIZE_RATIO),
                weight: fallback
                    .number(Property::FontWeight)
                    .unwrap_or(t.font.weight.medium),
                leading: t.text.body.leading,
            },
            initials: name.as_deref().map(initials).unwrap_or_default().into(),
        };
        let content = match (self.src, self.fallback_src) {
            (None, None) => plate.element(),
            (src, fallback_src) => {
                let picture =
                    move |src: ImageSource, fallback: Rc<dyn Fn() -> AnyElement>| -> AnyElement {
                        img(src)
                            .flex_none()
                            .size(px(side))
                            .when(radius > 0.0, |this| this.rounded(px(radius)))
                            .object_fit(ObjectFit::Cover)
                            .with_fallback(move || fallback())
                            .into_any_element()
                    };
                let plate: Rc<dyn Fn() -> AnyElement> = Rc::new(move || plate.element());
                let after_src: Rc<dyn Fn() -> AnyElement> = match fallback_src {
                    Some(fallback_src) => {
                        Rc::new(move || picture(fallback_src.clone(), plate.clone()))
                    }
                    None => plate,
                };
                match src {
                    Some(src) => picture(src, after_src),
                    None => after_src(),
                }
            }
        };

        // GPUI paints a border after the children, so the ring is a box of
        // its own, under the status dot that sits on it.
        let content = match group_overlap {
            Some(_) => div()
                .flex()
                .flex_none()
                .size(px(outer))
                .when(outer_radius > 0.0, |this| this.rounded(px(outer_radius)))
                .border(px(ring_width))
                .border_color(surface)
                .bg(surface)
                .child(content)
                .into_any_element(),
            None => content,
        };
        let status = self.status.map(|mut status| {
            status.avatar_size = side;
            let dot = DotTier::for_avatar(side).dot;
            // Astryx's `statusPositionCircle` and `statusPositionCorner`:
            // the dot's center on the circle's edge at 45°, or a quarter of
            // it past the corner.
            let start = if self.shape == AvatarShape::Circle {
                side * (1.0 - CIRCLE_EDGE_OFFSET_RATIO) - dot / 2.0
            } else {
                side - 0.75 * dot
            };
            div()
                .absolute()
                .left(px(ring_width + start))
                .top(px(ring_width + start))
                .child(status)
        });

        let focus = focusable.then(|| ControlFocus::new(&self.id, false, window, cx));
        let ring = focus
            .as_ref()
            .and_then(|focus| focus.ring(&t, t.focus.outline_color, outer_radius, 0.0));
        let locator = focus.as_ref().and_then(|focus| focus.locator(window));
        let style = self.style;
        let tooltip_id = ElementId::NamedChild(Arc::new(self.id.clone()), "tooltip".into());

        let avatar = if interactive {
            let on_click = self.on_click;
            let focus = focus.expect("an interactive avatar is focusable");
            mirror::Button::new(self.id)
                .relative()
                .flex()
                .flex_none()
                .size(px(outer))
                .when(outer_radius > 0.0, |this| this.rounded(px(outer_radius)))
                .when_some(group_overlap, |this, overlap| this.ml(px(-overlap)))
                .cursor_pointer()
                .track_focus(&focus.handle)
                .when_some(accessible_name, |this, name| this.accessibility_label(name))
                .when_some(description, |this, text| this.aria_description(text))
                .when(link.is_some(), |this| this.role(Role::Link))
                .middle_click_opens(link.clone())
                .on_click(move |event, window, cx| {
                    if let Some(on_click) = &on_click {
                        on_click(event, window, cx);
                    }
                    if let Some(href) = &link {
                        open_href(href, cx);
                    }
                })
                .child(content)
                .children(status)
                .children(ring)
                .children(locator)
                .map(|mut this| {
                    this.style().refine(&style);
                    this
                })
                .into_any_element()
        } else {
            div()
                .id(self.id)
                .relative()
                .flex()
                .flex_none()
                .size(px(outer))
                .when(outer_radius > 0.0, |this| this.rounded(px(outer_radius)))
                .when_some(group_overlap, |this, overlap| this.ml(px(-overlap)))
                .when_some(focus.as_ref(), |this, focus| {
                    this.track_focus(&focus.handle.clone().tab_index(0).tab_stop(true))
                })
                .when_some(accessible_name, |this, name| {
                    this.role(Role::Image)
                        .aria_label(name)
                        .when_some(description, |this, text| this.aria_description(text))
                })
                .child(content)
                .children(status)
                .children(ring)
                .children(locator)
                .map(|mut this| {
                    this.style().refine(&style);
                    this
                })
                .into_any_element()
        };
        let avatar = scope(scoped, avatar);
        match tooltip {
            Some(text) => Tooltip::new(tooltip_id, avatar)
                .content(text)
                .into_any_element(),
            None => avatar,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn avatar_builder() {
        let avatar = Avatar::new("jane")
            .name("Jane Doe")
            .alt("Jane")
            .src("https://example.com/jane.png")
            .fallback_src("jane.png")
            .size(AvatarSize::Lg)
            .shape(AvatarShape::Rounded)
            .status(
                AvatarStatusDot::new()
                    .variant(AvatarStatusDotVariant::Error)
                    .label("Busy"),
            )
            .tooltip("Jane Doe, Staff Engineer")
            .href("https://example.com/jane")
            .on_click(|_, _, _| {});
        assert_eq!(avatar.name.as_deref(), Some("Jane Doe"));
        assert_eq!(avatar.alt.as_deref(), Some("Jane"));
        assert!(avatar.src.is_some() && avatar.fallback_src.is_some());
        assert_eq!(avatar.size, Side::Named(AvatarSize::Lg));
        assert_eq!(avatar.shape, AvatarShape::Rounded);
        let status = avatar.status.as_ref().expect("a status");
        assert_eq!(status.variant, AvatarStatusDotVariant::Error);
        assert_eq!(status.label.as_deref(), Some("Busy"));
        assert_eq!(
            avatar.tooltip,
            AvatarTooltip::Text("Jane Doe, Staff Engineer".into())
        );
        assert!(avatar.href.is_some() && avatar.on_click.is_some());

        let avatar = Avatar::new("a").size_px(64.0).has_tooltip(false);
        assert_eq!(avatar.size.pixels(), 64.0);
        assert_eq!(avatar.tooltip, AvatarTooltip::Off);
    }

    #[test]
    fn a_picture_the_app_holds() {
        let picture = Arc::new(gpui::Image::from_bytes(
            gpui::ImageFormat::Svg,
            b"<svg xmlns='http://www.w3.org/2000/svg'/>".to_vec(),
        ));
        let avatar = Avatar::new("jane").src(picture);
        assert!(matches!(avatar.src, Some(ImageSource::Image(_))));
    }

    #[test]
    fn initials_follow_astryx() {
        assert_eq!(initials("John Doe"), "JD");
        assert_eq!(initials("alice"), "A");
        assert_eq!(initials("Northwind Workbench (automation)"), "NA");
        assert_eq!(initials("Mary Jane van der Berg"), "MB");
        assert_eq!(initials("  — () "), "");
        assert_eq!(initials("Zoë 42"), "Z4");
        assert_eq!(initials("👩‍💻 Dev"), "👩‍💻D");
        assert_eq!(initials("\"quoted\" name"), "QN");
    }

    #[test]
    fn status_dot_tiers_follow_the_avatar_size() {
        assert_eq!(DotTier::for_avatar(36.0).dot, 10.0);
        assert_eq!(DotTier::for_avatar(36.0).icon, None);
        assert_eq!(DotTier::for_avatar(40.0).dot, 20.0);
        assert_eq!(DotTier::for_avatar(72.0).border, 2.0);
        assert_eq!(DotTier::for_avatar(96.0).dot, 32.0);
        assert_eq!(DotTier::for_avatar(128.0).stroke, 2.0);
    }
}
