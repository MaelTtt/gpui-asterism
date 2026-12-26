//! Astryx's `StatusDot`: a small colored dot for a status.

use std::time::Duration;

use asterism_tokens::{Component, CubicBezier, Property};
use gpui::{
    AnyElement, App, ElementId, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
    prelude::FluentBuilder as _, px,
};

use crate::mirror::div;

use super::{
    AstryxValue as _, Tooltip, astryx_values,
    endless::{Endless, FADE_STEP},
};
use crate::theme::{ActiveTheme as _, ColorExt as _};

/// The dot's side, which an icon fills too (`DOT_SIZE` in Astryx's
/// `StatusDot.tsx`).
const DOT_SIZE: f32 = 8.0;
/// The pulse: one loop and its lowest opacity, eased each way with CSS's
/// `ease-in-out` (`pulseKeyframes` in `StatusDot.tsx`).
const PULSE: Duration = Duration::from_secs(2);
const PULSE_FLOOR: f32 = 0.5;
const EASE_IN_OUT: CubicBezier = CubicBezier {
    x1: 0.42,
    y1: 0.0,
    x2: 0.58,
    y2: 1.0,
};

/// The dot's opacity `elapsed` into its pulse: down to the floor and back,
/// each half eased.
fn pulse_at(elapsed: Duration) -> f32 {
    let at = (elapsed.as_secs_f32() / PULSE.as_secs_f32()).fract() * 2.0;
    let dip = if at < 1.0 {
        EASE_IN_OUT.ease(at)
    } else {
        1.0 - EASE_IN_OUT.ease(at - 1.0)
    };
    1.0 - (1.0 - PULSE_FLOOR) * dip
}

/// What a [`StatusDot`] reports, each in its color.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum StatusDotVariant {
    Success,
    Warning,
    Error,
    Accent,
    #[default]
    Neutral,
}

astryx_values!(StatusDotVariant {
    Success => "success",
    Warning => "warning",
    Error => "error",
    Accent => "accent",
    Neutral => "neutral",
});

/// A small colored dot for a status (online, a severity), as Astryx's
/// `StatusDot`: 8 pixels across, announced as an image with its label.
///
/// Color alone carries the status, so pair the dot with visible text, give
/// it a different [`icon`](Self::icon) per status, or convey the status
/// elsewhere. A [`tooltip`](Self::tooltip) explains it on hover.
///
/// ```no_run
/// # use gpui_asterism::*;
/// StatusDot::new("api", StatusDotVariant::Success, "Online").pulsing(true);
/// ```
#[derive(IntoElement)]
pub struct StatusDot {
    id: ElementId,
    variant: StatusDotVariant,
    label: SharedString,
    pulsing: bool,
    tooltip: Option<SharedString>,
    icon: Option<AnyElement>,
}

impl StatusDot {
    /// A dot in `variant`'s color whose accessible name is `label`.
    pub fn new(
        id: impl Into<ElementId>,
        variant: StatusDotVariant,
        label: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            variant,
            label: label.into(),
            pulsing: false,
            tooltip: None,
            icon: None,
        }
    }

    /// Pulses its opacity to show activity (`isPulsing`); held still under
    /// reduced motion.
    #[must_use]
    pub fn pulsing(mut self, pulsing: bool) -> Self {
        self.pulsing = pulsing;
        self
    }

    /// Shown in a tooltip on hover, to explain what the status means.
    #[must_use]
    pub fn tooltip(mut self, tooltip: impl Into<SharedString>) -> Self {
        self.tooltip = Some(tooltip.into()).filter(|t| !t.is_empty());
        self
    }

    /// Drawn across the dot in its ink color, a mark beside the color.
    #[must_use]
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }
}

impl RenderOnce for StatusDot {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        let c = &t.color;
        // The plate is the status icon role, a mark on the page; the ink is
        // the surface color, the same pair the other way round.
        let (plate, ink) = match self.variant {
            StatusDotVariant::Success => (c.icon_success, c.background_surface),
            StatusDotVariant::Warning => (c.icon_warning, c.background_surface),
            StatusDotVariant::Error => (c.icon_error, c.background_surface),
            StatusDotVariant::Accent => (c.accent, c.on_accent),
            StatusDotVariant::Neutral => (c.icon_secondary, c.background_surface),
        };
        let props = [("variant", self.variant.astryx_name())];
        let themed = t.component(Component::StatusDot, &props);
        let plate = themed
            .color(Property::BackgroundColor, plate)
            .unwrap_or(plate);
        let ink = themed.color(Property::Color, ink).unwrap_or(ink);
        let pulsing = self.pulsing && !cx.reduce_motion();
        let dot = div()
            .id(self.id.clone())
            .role(Role::Image)
            .aria_label(self.label)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(DOT_SIZE))
            .rounded(px(DOT_SIZE / 2.0))
            .bg(plate.hsla())
            .text_color(ink.hsla())
            .when_some(self.icon, |this, icon| {
                this.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .line_height(px(0.0))
                        .size(px(DOT_SIZE))
                        .child(icon),
                )
            });
        let dot = if pulsing {
            let pulse = Endless::new((self.id.clone(), "pulse"), window, cx);
            let elapsed = pulse.elapsed(cx);
            dot.opacity(pulse_at(elapsed))
                .child(pulse.next_at(elapsed + FADE_STEP))
        } else {
            dot
        };
        let dot = dot.into_any_element();
        match self.tooltip {
            Some(text) => Tooltip::new((self.id, "tooltip"), dot)
                .content(text)
                .into_any_element(),
            None => dot,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder_sets_each_option() {
        let dot = StatusDot::new("live", StatusDotVariant::Success, "Live")
            .pulsing(true)
            .tooltip("Streaming now")
            .icon(div());
        assert_eq!(dot.variant, StatusDotVariant::Success);
        assert_eq!(dot.label.as_ref(), "Live");
        assert!(dot.pulsing);
        assert_eq!(dot.tooltip.as_deref(), Some("Streaming now"));
        assert!(dot.icon.is_some());
        assert_eq!(
            StatusDot::new("d", StatusDotVariant::Error, "x")
                .tooltip("")
                .tooltip,
            None
        );
    }
}
