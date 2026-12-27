use asterism_tokens::{Color, Component, Property};
use gpui::{
    AnyElement, App, BoxShadow, InteractiveElement as _, IntoElement, ParentElement,
    Refineable as _, RenderOnce, SharedString, StatefulInteractiveElement as _, StyleRefinement,
    Styled, Window, point, prelude::FluentBuilder as _, px,
};

use crate::mirror::div;

use super::{Elevation, SpacingStep, drop_shadows, padding_box, snap_border_width};
use crate::{
    components::{AstryxValue as _, astryx_values},
    container::{self, Container, LayoutVars},
    fade,
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _, shadows},
};

/// The background of a [`Card`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CardVariant {
    /// The card background with a border.
    #[default]
    Default,
    Transparent,
    Muted,
    Blue,
    Cyan,
    Gray,
    Green,
    Orange,
    Pink,
    Purple,
    Red,
    Teal,
    Yellow,
}

/// A container for one self-contained item. Its children are in a column
/// unless you say otherwise with GPUI's `Styled` methods.
///
/// ```no_run
/// # use gpui_asterism::*;
/// Card::new()
///     .elevation(Elevation::Low)
///     .child(Heading::new(3, "Storage"))
///     .child(Text::new("12 of 50 GB used"));
/// ```
#[derive(IntoElement)]
pub struct Card {
    variant: CardVariant,
    elevation: Elevation,
    padding: Option<SpacingStep>,
    children: Vec<AnyElement>,
    style: StyleRefinement,
    /// How a clickable or selectable card around this one restyles it.
    press: Option<Pressable>,
    /// A selected card's ring color.
    ring: Option<Color>,
}

/// How an interactive card wrapping a [`Card`] (`ClickableCard`,
/// `SelectableCard`) restyles it.
pub(crate) struct Pressable {
    /// The hover group around the card, which tints it on hover and press.
    pub(crate) group: SharedString,
    /// Whether the card tints on hover and press; a disabled card does
    /// not, but its wrapper's theme rules still apply.
    pub(crate) tinted: bool,
    /// The wrapper's theme target and its props: its rules sit on the same
    /// element as the card's in Astryx, and win over them.
    pub(crate) target: (Component, Vec<(&'static str, &'static str)>),
    /// Emphasize the default variant's border on hover.
    pub(crate) emphasize_border: bool,
    /// Round the tint with the card's own corners (`border-radius:
    /// inherit`) rather than its padding box's.
    pub(crate) inherit_radius: bool,
}

impl Card {
    pub fn new() -> Self {
        Self {
            variant: CardVariant::default(),
            elevation: Elevation::None,
            padding: None,
            children: Vec::new(),
            style: StyleRefinement::default(),
            press: None,
            ring: None,
        }
    }

    /// Tint the card while the pointer is over the wrapper's group or
    /// presses it, over its content (Astryx's interaction overlay).
    #[must_use]
    pub(crate) fn pressable(mut self, press: Pressable) -> Self {
        self.press = Some(press);
        self
    }

    /// Show the card selected: a 2px inset ring and a border in `color`
    /// (Astryx's `SelectableCard`, through the card's `--_card-ring`).
    #[must_use]
    pub(crate) fn selected(mut self, color: Option<Color>) -> Self {
        self.ring = color;
        self
    }

    #[must_use]
    pub fn variant(mut self, variant: CardVariant) -> Self {
        self.variant = variant;
        self
    }

    #[must_use]
    pub fn elevation(mut self, elevation: Elevation) -> Self {
        self.elevation = elevation;
        self
    }

    /// Padding on every edge. Defaults to the theme's card padding (step 4
    /// with no theme).
    #[must_use]
    pub fn padding(mut self, padding: SpacingStep) -> Self {
        self.padding = Some(padding);
        self
    }
}

/// The width of a selected card's inset ring (Astryx's `SelectableCard`
/// `inset 0 0 0 2px`).
const SELECTED_RING: f32 = 2.0;

impl Default for Card {
    fn default() -> Self {
        Self::new()
    }
}

impl Styled for Card {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for Card {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

astryx_values!(CardVariant { Default => "default", Transparent => "transparent", Muted => "muted", Blue => "blue", Cyan => "cyan", Gray => "gray", Green => "green", Orange => "orange", Pink => "pink", Purple => "purple", Red => "red", Teal => "teal", Yellow => "yellow" });

impl RenderOnce for Card {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        let c = &t.color;
        let props = [
            ("variant", self.variant.astryx_name()),
            ("elevation", self.elevation.astryx_name()),
        ];
        let themed = t.component(Component::Card, &props);
        let bg = match self.variant {
            CardVariant::Default => Some(c.background_card),
            CardVariant::Transparent => None,
            CardVariant::Muted => Some(c.background_muted),
            CardVariant::Blue => Some(c.background_blue),
            CardVariant::Cyan => Some(c.background_cyan),
            CardVariant::Gray => Some(c.background_gray),
            CardVariant::Green => Some(c.background_green),
            CardVariant::Orange => Some(c.background_orange),
            CardVariant::Pink => Some(c.background_pink),
            CardVariant::Purple => Some(c.background_purple),
            CardVariant::Red => Some(c.background_red),
            CardVariant::Teal => Some(c.background_teal),
            CardVariant::Yellow => Some(c.background_yellow),
        };
        let bg = themed
            .color(Property::BackgroundColor, c.text_primary)
            .or(bg);
        let behind = fade::surface(&self.style, bg);
        // Only the default variant draws a border, inside the padding: the
        // border and padding together inset the content by the padding.
        let border = (self.variant == CardVariant::Default).then(|| {
            (
                snap_border_width(
                    themed
                        .length(Property::BorderWidth)
                        .unwrap_or(t.size.border_width),
                    window.scale_factor(),
                ),
                self.ring.unwrap_or_else(|| {
                    themed
                        .color(Property::BorderColor, c.text_primary)
                        .unwrap_or(c.border)
                }),
            )
        });
        let border_width = border.map_or(0.0, |(width, _)| width);
        let padding = match self.padding {
            Some(padding) => [padding.px(&t); 4],
            None => themed.edges(Property::Padding).unwrap_or([t.space.s4; 4]),
        };
        let [top, right, bottom, left] = padding.map(|p| (p - border_width).max(0.0));
        let [tl, tr, br, bl] = themed
            .edges(Property::BorderRadius)
            .unwrap_or([t.radius.container; 4]);
        // A Layout inside insets its regions by the card's inline-start and
        // block-start padding (Astryx's `container({useThemeDefault: 'card'})`).
        let inset = [padding[3], padding[0]];
        let layout = LayoutVars {
            outer: Some(inset),
            inner: Some(inset),
            own_outer: None,
            max_height: None,
            kind: Some("card"),
            slot: None,
            ..container::current(cx).map(|c| c.layout).unwrap_or_default()
        };
        // Each child reads the padding, the first the top corners and the
        // last the bottom ones, as Astryx's container publishes them.
        let last = self.children.len().saturating_sub(1);
        let children: Vec<AnyElement> = self
            .children
            .into_iter()
            .enumerate()
            .map(|(i, child)| {
                let (first, last) = (i == 0, i == last);
                let corners = [
                    if first { tl } else { 0.0 },
                    if first { tr } else { 0.0 },
                    if last { br } else { 0.0 },
                    if last { bl } else { 0.0 },
                ];
                // What the card's children paint over, for a faded one.
                let child = match behind {
                    Some(bg) => fade::publish_backdrop(bg, child, cx),
                    None => child,
                };
                container::publish(
                    Container {
                        padding,
                        corners,
                        border_width,
                        first,
                        last,
                        layout,
                    },
                    child,
                )
            })
            .collect();
        let ring = self.ring.map(|color| BoxShadow {
            color: color.hsla(),
            offset: point(px(0.0), px(0.0)),
            blur_radius: px(0.0),
            spread_radius: px(SELECTED_RING),
            inset: true,
        });
        let (inset, outset): (Vec<_>, Vec<_>) = ring
            .into_iter()
            .chain(shadows(self.elevation.layers(&t)))
            .partition(|shadow| shadow.inset);
        let mut style = self.style;
        // Astryx's card clips what overflows it inside its border (CSS
        // `overflow: clip`). The children sit in a layer over the padding
        // box that clips, rather than the card itself clipping, so the drop
        // shadows, which paint outside the card, stay whole. That layer lays
        // the children out, so it takes the flow the caller set on the card.
        let flow = StyleRefinement {
            flex_direction: style.flex_direction.take(),
            flex_wrap: style.flex_wrap.take(),
            align_items: style.align_items.take(),
            align_content: style.align_content.take(),
            justify_content: style.justify_content.take(),
            gap: std::mem::take(&mut style.gap),
            ..StyleRefinement::default()
        };
        let content = div()
            .flex()
            .flex_col()
            .flex_grow(1.0)
            .min_h_0()
            .mt(px(-top))
            .mr(px(-right))
            .mb(px(-bottom))
            .ml(px(-left))
            .pt(px(top))
            .pr(px(right))
            .pb(px(bottom))
            .pl(px(left))
            .overflow_hidden()
            .children(children)
            .map(|mut this| {
                this.style().refine(&flow);
                this
            });
        let card = div()
            .relative()
            // As Astryx's: wide content is cut, rather than widening a row.
            .min_w_0()
            .flex()
            .flex_col()
            .pt(px(top))
            .pr(px(right))
            .pb(px(bottom))
            .pl(px(left))
            .rounded_tl(px(tl))
            .rounded_tr(px(tr))
            .rounded_br(px(br))
            .rounded_bl(px(bl))
            .when_some(bg, |this, bg| this.bg(bg.hsla()))
            .when_some(border, |this, (width, color)| {
                this.border(px(width)).border_color(color.hsla())
            })
            .when(!outset.is_empty(), |this| {
                this.child(drop_shadows(outset, [tl, tr, br, bl], border_width))
            })
            // Before the children, so the shadow paints under them.
            .when(!inset.is_empty(), |this| {
                this.child(padding_box(border_width, [tl, tr, br, bl]).shadow(inset))
            })
            .child(content)
            .when_some(self.press.as_ref().filter(|p| p.tinted), |this, press| {
                let group = press.group.clone();
                let (hover, pressed) = (c.overlay_hover.hsla(), c.overlay_pressed.hsla());
                let emphasized = c.border_emphasized.hsla();
                this.when(border.is_some() && press.emphasize_border, |this| {
                    this.group_hover(group.clone(), move |s| s.border_color(emphasized))
                })
                .child(
                    padding_box(
                        if press.inherit_radius {
                            0.0
                        } else {
                            border_width
                        },
                        [tl, tr, br, bl],
                    )
                    .id("asterism-press")
                    .group_hover(group.clone(), move |s| s.bg(hover))
                    .group_active(group, move |s| s.bg(pressed)),
                )
            })
            .map(|mut this| {
                this.style().refine(&style);
                this
            });
        let tokens = scoped_tokens(&t, Component::Card, &props, cx);
        let tokens = match self.press {
            Some(Pressable {
                target: (target, props),
                ..
            }) => scoped_tokens(tokens.as_ref().unwrap_or(&t), target, &props, cx).or(tokens),
            None => tokens,
        };
        scope(tokens, card)
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn card_builder() {
        let card = Card::new()
            .variant(CardVariant::Muted)
            .elevation(Elevation::Low)
            .padding(SpacingStep::S2)
            .child("content");
        assert_eq!(card.variant, CardVariant::Muted);
        assert_eq!(card.elevation, Elevation::Low);
        assert_eq!(card.padding, Some(SpacingStep::S2));
        assert_eq!(card.children.len(), 1);
    }
}
