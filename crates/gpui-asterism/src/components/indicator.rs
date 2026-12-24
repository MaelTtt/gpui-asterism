//! What Astryx's checkbox and radio indicators share: their colors in each
//! state, how a disabled one fades, and the layer a press paints.

use asterism_tokens::{Color, ColorTokens};
use gpui::{
    InteractiveElement as _, ParentElement as _, SharedString, StatefulInteractiveElement as _,
    Styled as _, prelude::FluentBuilder as _, px,
};

use crate::mirror::{Div, div};

use crate::{fade::Fade, theme::ColorExt as _};

/// An indicator's fill and border, and both under the pointer, from
/// `CheckboxIndicator.tsx` and `RadioIndicator.tsx`: the accent when filled
/// (checked, or mixed), the surface with an emphasized border otherwise.
pub(crate) struct IndicatorColors {
    fill: Color,
    border: Color,
    fill_hover: Color,
    border_hover: Color,
}

impl IndicatorColors {
    pub(crate) fn new(filled: bool, disabled: bool, c: &ColorTokens) -> Self {
        let (fill, border, fill_hover, border_hover) = if filled {
            let hover = c.accent.mix(c.tint_hover, 0.15);
            (c.accent, c.accent, hover, hover)
        } else {
            (
                c.background_surface,
                c.border_control,
                c.background_surface.mix(c.tint_hover, 0.05),
                c.border_control.mix(c.tint_hover, 0.2),
            )
        };
        let (fill, border) = match (disabled, filled) {
            (true, true) => (fill, c.border),
            (true, false) => (c.background_muted, c.border),
            (false, _) => (fill, border),
        };
        Self {
            fill,
            border,
            fill_hover,
            border_hover,
        }
    }

    /// The fill at rest.
    pub(crate) fn fill(&self) -> Color {
        self.fill
    }

    /// Paints the fill and border on `this`, a box with a `border_width`
    /// border and `radius` corners, hovered with `group`.
    ///
    /// A disabled indicator is `fade`d. Astryx fades the whole box with
    /// `opacity: 0.5`, but GPUI fades each quad on its own, which would let
    /// the fill show through the faded border. Painting the fill inside the
    /// border, and the border already blended over the fill, each as the
    /// faded group shows them, gives what the browser composites.
    pub(crate) fn paint(
        &self,
        this: Div,
        fade: Option<Fade>,
        radius: f32,
        border_width: f32,
        group: SharedString,
    ) -> Div {
        let Self {
            fill,
            border,
            fill_hover,
            border_hover,
        } = *self;
        if let Some(fade) = fade {
            this.border_color(fade.color(border.over(fill)).hsla())
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .right_0()
                        .bottom_0()
                        .rounded(px((radius - border_width).max(0.0)))
                        .bg(fade.color(fill).hsla()),
                )
        } else {
            // GPUI paints the fill, then the border over it, and each
            // antialiases the same outer edge, so a border of the fill's
            // color only makes the rim heavier than the shape.
            let over_fill = |border: Color, fill: Color| {
                if border == fill {
                    Color::rgba(0)
                } else {
                    border
                }
            };
            let border = over_fill(border, fill);
            let border_hover = over_fill(border_hover, fill_hover);
            this.border_color(border.hsla())
                .bg(fill.hsla())
                .group_hover(group, move |s| {
                    s.bg(fill_hover.hsla()).border_color(border_hover.hsla())
                })
        }
    }
}

/// Astryx's press layer over an indicator (`indicatorPressOverlay` with
/// `indicatorPressPaintStyles.activeFill`): the pressed overlay over the
/// whole box, border included, while `group` is pressed. Like Astryx's
/// `::after` on the indicator's slot, it is a sibling after the box, so it
/// paints over the box's border.
pub(crate) fn with_press_overlay(
    indicator: Div,
    disabled: bool,
    group: SharedString,
    tint: Color,
    radius: f32,
) -> Div {
    div()
        .relative()
        .flex()
        .flex_none()
        .child(indicator)
        .when(!disabled, |this| {
            this.child(
                div()
                    .id("asterism-press")
                    .absolute()
                    .top_0()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .rounded(px(radius))
                    // GPUI reads `group_active` only on an element with a
                    // hitbox, and inserts one for `group_hover` but not for
                    // `group_active` alone.
                    .group_hover(group.clone(), |s| s)
                    .group_active(group, move |s| s.bg(tint.hsla())),
            )
        })
}
