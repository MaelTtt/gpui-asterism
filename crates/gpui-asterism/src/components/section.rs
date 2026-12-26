//! Astryx's `Section`: a region with its own background, dividers and
//! padding, which escapes the padding of the container it sits in.

use asterism_tokens::{Component, Property, Tokens};
use gpui::{
    AbsoluteLength, AnyElement, App, DefiniteLength, IntoElement, Length, ParentElement,
    Refineable as _, RenderOnce, StyleRefinement, Styled, Window, prelude::FluentBuilder as _, px,
};

use crate::mirror::div;

use crate::{
    components::{AstryxValue as _, SpacingStep, astryx_values},
    container::{self, Container, LayoutVars},
    fade,
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _},
};

/// A divider's width, hard-coded in Astryx's Section.tsx (`borderTopWidth: 1`).
const DIVIDER_WIDTH: f32 = 1.0;

/// The background of a [`Section`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SectionVariant {
    /// The surface background.
    #[default]
    Section,
    Transparent,
    Muted,
}

/// A side of a [`Section`] that draws a divider. Start and end are left and
/// right.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SectionDivider {
    Top,
    Bottom,
    Start,
    End,
}

astryx_values!(SectionVariant { Section => "section", Transparent => "transparent", Muted => "muted" });
astryx_values!(SectionDivider { Top => "top", Bottom => "bottom", Start => "start", End => "end" });

/// A region of a page or a [`Card`](super::Card) with its own background.
///
/// Inside a padded container it reaches the container's edges: it escapes
/// the container's inline padding, and its block padding on the edge it is
/// the first or last child at. Its own padding, the theme's section padding
/// unless set, insets its content and is what a full-bleed child inside it
/// reaches into.
///
/// ```no_run
/// # use gpui_asterism::*;
/// Card::new().child(
///     Section::new()
///         .variant(SectionVariant::Muted)
///         .child(Text::new("Billed every month")),
/// );
/// ```
#[derive(IntoElement)]
pub struct Section {
    variant: SectionVariant,
    dividers: [bool; 4],
    padding: Option<SpacingStep>,
    padding_inline: Option<SpacingStep>,
    padding_block: Option<SpacingStep>,
    /// Top, right, bottom, left.
    edges: [Option<SpacingStep>; 4],
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl Section {
    pub fn new() -> Self {
        Self {
            variant: SectionVariant::default(),
            dividers: [false; 4],
            padding: None,
            padding_inline: None,
            padding_block: None,
            edges: [None; 4],
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    #[must_use]
    pub fn variant(mut self, variant: SectionVariant) -> Self {
        self.variant = variant;
        self
    }

    /// The sides that draw a divider.
    #[must_use]
    pub fn dividers(mut self, dividers: impl IntoIterator<Item = SectionDivider>) -> Self {
        for divider in dividers {
            self.dividers[side(divider)] = true;
        }
        self
    }

    /// Padding on every edge. Defaults to the theme's section
    /// padding, or to the padding an enclosing section was given; sections
    /// inside this one default to it too.
    #[must_use]
    pub fn padding(mut self, padding: SpacingStep) -> Self {
        self.padding = Some(padding);
        self
    }

    /// Padding on the left and right edges, over [`padding`](Self::padding).
    #[must_use]
    pub fn padding_inline(mut self, padding: SpacingStep) -> Self {
        self.padding_inline = Some(padding);
        self
    }

    /// Padding on the left edge, over the inline padding.
    #[must_use]
    pub fn padding_inline_start(mut self, padding: SpacingStep) -> Self {
        self.edges[3] = Some(padding);
        self
    }

    /// Padding on the right edge, over the inline padding.
    #[must_use]
    pub fn padding_inline_end(mut self, padding: SpacingStep) -> Self {
        self.edges[1] = Some(padding);
        self
    }

    /// Padding on the top and bottom edges, over [`padding`](Self::padding).
    #[must_use]
    pub fn padding_block(mut self, padding: SpacingStep) -> Self {
        self.padding_block = Some(padding);
        self
    }

    /// Padding on the top edge, over the block padding.
    #[must_use]
    pub fn padding_block_start(mut self, padding: SpacingStep) -> Self {
        self.edges[0] = Some(padding);
        self
    }

    /// Padding on the bottom edge, over the block padding.
    #[must_use]
    pub fn padding_block_end(mut self, padding: SpacingStep) -> Self {
        self.edges[2] = Some(padding);
        self
    }

    /// The padding the section draws with, top, right, bottom and left: the
    /// edge's own, else its axis's, else the section's, else one an
    /// enclosing section was given, else the theme's, else spacing step 4.
    /// Astryx reads the propagated padding ahead of the theme's.
    pub(crate) fn resolved_padding(&self, cx: &App) -> [f32; 4] {
        let t = cx.tokens();
        let propagated = container::current(cx).and_then(|c| c.layout.section_padding);
        self.resolve(&t, propagated)
    }

    fn resolve(&self, t: &Tokens, propagated: Option<f32>) -> [f32; 4] {
        let props = [("variant", self.variant.astryx_name())];
        let mut padding = match self.padding.map(|p| p.px(t)).or(propagated) {
            Some(padding) => [padding; 4],
            None => t
                .component(Component::Section, &props)
                .edges(Property::Padding)
                .unwrap_or([t.space.s4; 4]),
        };
        if let Some(inline) = self.padding_inline {
            padding[1] = inline.px(t);
            padding[3] = inline.px(t);
        }
        if let Some(block) = self.padding_block {
            padding[0] = block.px(t);
            padding[2] = block.px(t);
        }
        for (edge, value) in padding.iter_mut().zip(self.edges) {
            if let Some(value) = value {
                *edge = value.px(t);
            }
        }
        padding
    }
}

/// Caps a pixel width by a pixel max width. Taffy sizes a box's content
/// contribution (in a row that sizes to its content) from its width alone,
/// where CSS caps the width by the max width first.
fn cap_width(style: &mut StyleRefinement) {
    let pixels = |length: Option<Length>| match length {
        Some(Length::Definite(DefiniteLength::Absolute(AbsoluteLength::Pixels(px)))) => Some(px),
        _ => None,
    };
    if let (Some(width), Some(max)) = (pixels(style.size.width), pixels(style.max_size.width))
        && max < width
    {
        style.size.width = Some(max.into());
    }
}

/// The index of a divider's side: top, right, bottom, left.
fn side(divider: SectionDivider) -> usize {
    match divider {
        SectionDivider::Top => 0,
        SectionDivider::End => 1,
        SectionDivider::Bottom => 2,
        SectionDivider::Start => 3,
    }
}

impl Default for Section {
    fn default() -> Self {
        Self::new()
    }
}

impl Styled for Section {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for Section {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Section {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        let parent = container::current(cx);
        let padding = self.resolve(&t, parent.and_then(|c| c.layout.section_padding));
        let props = [("variant", self.variant.astryx_name())];
        // The variant's scoped colors apply to the section's own background
        // and dividers, as CSS custom properties on the same element do.
        let inside = scoped_tokens(&t, Component::Section, &props, cx);
        let colors = &inside.as_ref().unwrap_or(&t).color;
        let bg = match self.variant {
            SectionVariant::Section => Some(colors.background_surface),
            SectionVariant::Transparent => None,
            SectionVariant::Muted => Some(colors.background_muted),
        };
        let behind = fade::surface(&self.style, bg);
        let border = colors.border;

        // Escapes the parent's inline padding, and its block padding on the
        // edge this section is the first or last child at.
        let escape = parent.map_or([0.0; 4], |p| {
            [
                if p.first { p.padding[0] } else { 0.0 },
                p.padding[1],
                if p.last { p.padding[2] } else { 0.0 },
                p.padding[3],
            ]
        });
        // A container clips what reaches into its padding inside its border
        // and corners (CSS `overflow: clip`): the fill and dividers stay off
        // the parent's border, and the content keeps its place.
        let clip = parent.map_or([0.0; 4], |p| {
            let width = p.border_width;
            [
                if p.first { width } else { 0.0 },
                width,
                if p.last { width } else { 0.0 },
                width,
            ]
        });
        let dividers = self.dividers.map(|on| if on { DIVIDER_WIDTH } else { 0.0 });
        // The container's rounded clip cuts a corner the section paints at:
        // under its fill, or where a divider meets it.
        let [tl, tr, br, bl] = parent.map_or([0.0; 4], |p| {
            let paints =
                |a: usize, b: usize| bg.is_some() || dividers[a] > 0.0 || dividers[b] > 0.0;
            let corner = |r: f32, a, b| {
                if paints(a, b) {
                    (r - p.border_width).max(0.0)
                } else {
                    0.0
                }
            };
            [
                corner(p.corners[0], 0, 3),
                corner(p.corners[1], 0, 1),
                corner(p.corners[2], 2, 1),
                corner(p.corners[3], 2, 3),
            ]
        });

        let layout = LayoutVars {
            outer: Some([padding[3], padding[0]]),
            inner: Some([padding[3], padding[0]]),
            own_outer: None,
            section_padding: self
                .padding
                .map(|p| p.px(&t))
                .or(parent.and_then(|c| c.layout.section_padding)),
            ..parent.map(|c| c.layout).unwrap_or_default()
        };
        let last = self.children.len().saturating_sub(1);
        let children: Vec<AnyElement> = self
            .children
            .into_iter()
            .enumerate()
            .map(|(i, child)| {
                let child = match behind {
                    Some(bg) => fade::publish_backdrop(bg, child, cx),
                    None => child,
                };
                container::publish(
                    Container {
                        padding,
                        corners: [0.0; 4],
                        border_width: 0.0,
                        first: i == 0,
                        last: i == last,
                        layout,
                    },
                    child,
                )
            })
            .collect();

        let has_fill = bg.is_some() || dividers.iter().any(|&w| w > 0.0);
        let fill = div()
            .absolute()
            .top(px(clip[0]))
            .right(px(clip[1]))
            .bottom(px(clip[2]))
            .left(px(clip[3]))
            .rounded_tl(px(tl))
            .rounded_tr(px(tr))
            .rounded_br(px(br))
            .rounded_bl(px(bl))
            .when_some(bg, |this, bg| this.bg(bg.hsla()))
            .border_color(border.hsla())
            .border_t(px(dividers[0]))
            .border_r(px(dividers[1]))
            .border_b(px(dividers[2]))
            .border_l(px(dividers[3]));
        let mut style = self.style;
        cap_width(&mut style);
        // With a minimum height the painted box grows to the height the
        // outer one reaches, and a zero minimum lets a maximum cap it.
        let fills_min_height = style.min_size.height.is_some();
        let inner = div()
            .relative()
            .flex()
            .flex_col()
            .map(|this| {
                if fills_min_height {
                    this.flex_grow(1.0).min_h_0()
                } else {
                    // A percentage of the outer box's height: it fills a set
                    // height, not a minimum one, as CSS resolves
                    // `height: 100%`.
                    this.h_full()
                }
            })
            .pt(px(padding[0] + dividers[0]))
            .pr(px(padding[1] + dividers[1]))
            .pb(px(padding[2] + dividers[2]))
            .pl(px(padding[3] + dividers[3]))
            .when(has_fill, |this| this.child(fill))
            .children(children);
        div()
            .flex()
            .flex_col()
            .mt(px(-escape[0]))
            .mr(px(-escape[1]))
            .mb(px(-escape[2]))
            .ml(px(-escape[3]))
            .child(scope(inside, inner))
            .map(|mut this| {
                this.style().refine(&style);
                this
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn section_builder() {
        let section = Section::new()
            .variant(SectionVariant::Muted)
            .dividers([SectionDivider::Top, SectionDivider::Start])
            .padding(SpacingStep::S2)
            .padding_inline_end(SpacingStep::S0_5)
            .child("content");
        assert_eq!(section.variant, SectionVariant::Muted);
        assert_eq!(section.dividers, [true, false, false, true]);
        assert_eq!(section.padding, Some(SpacingStep::S2));
        assert_eq!(section.edges, [None, Some(SpacingStep::S0_5), None, None]);
        assert_eq!(section.children.len(), 1);
    }

    #[test]
    fn padding_resolves_edge_then_axis_then_section() {
        let t = asterism_tokens::DEFAULT.tokens(asterism_tokens::Mode::Light);
        let section = Section::new()
            .padding(SpacingStep::S2)
            .padding_block(SpacingStep::S1)
            .padding_inline_start(SpacingStep::S5);
        assert_eq!(section.resolve(t, Some(2.0)), [4.0, 8.0, 4.0, 20.0]);
        // Unset, the section takes an enclosing section's padding.
        assert_eq!(Section::new().resolve(t, Some(2.0)), [2.0; 4]);
        assert_eq!(Section::new().resolve(t, None), [t.space.s4; 4]);
        // A theme's section padding comes before the scale's step 4.
        let butter = asterism_tokens::BUTTER.tokens(asterism_tokens::Mode::Light);
        assert_eq!(Section::new().resolve(butter, None), [16.0; 4]);
    }
}
