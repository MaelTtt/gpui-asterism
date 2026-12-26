//! Astryx's `Skeleton`: a pulsing placeholder for content still loading.

use std::time::Duration;

use asterism_tokens::{Component, Property, Tokens};
use gpui::{
    App, ElementId, IntoElement, Length, ParentElement as _, Pixels, RenderOnce, Styled as _,
    Window, px, relative,
};

use crate::mirror::div;

use super::{
    astryx_values,
    endless::{Endless, nanos},
};
use crate::theme::{ActiveTheme as _, ColorExt as _};

/// The wait before the pulse starts, so content that loads quickly never
/// flashes it, and the step between staggered skeletons (`DELAY_TIME` and
/// `STAGGER_TIME` in Astryx's `Skeleton.tsx`).
const DELAY: Duration = Duration::from_millis(1000);
const STAGGER: Duration = Duration::from_millis(100);
/// The resting opacity, and the pulse's ten held steps up from it to the
/// last (`skeletonFade` in `Skeleton.tsx`).
const REST: f32 = 0.25;
const STEP: f32 = 0.075;
const STEPS: u32 = 10;

/// The corner radius of a [`Skeleton`], on Astryx's radius scale.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SkeletonRadius {
    /// Sharp corners.
    None,
    /// `--radius-none`.
    Radius0,
    /// `--radius-inner`.
    Radius1,
    /// `--radius-element`.
    Radius2,
    /// `--radius-container`.
    #[default]
    Radius3,
    /// `--radius-container`, the same as [`Radius3`](Self::Radius3).
    Radius4,
    /// Fully rounded, for an avatar or a pill.
    Rounded,
}

astryx_values!(SkeletonRadius {
    None => "none",
    Radius0 => "0",
    Radius1 => "1",
    Radius2 => "2",
    Radius3 => "3",
    Radius4 => "4",
    Rounded => "rounded",
});

impl SkeletonRadius {
    /// The corner radius in `tokens`, for a container that clips to a
    /// skeleton's corners (an [`Overlay`](super::Overlay) over it).
    #[must_use]
    pub fn pixels(self, tokens: &Tokens) -> Pixels {
        let r = &tokens.radius;
        px(match self {
            Self::None => 0.0,
            Self::Radius0 => r.none,
            Self::Radius1 => r.inner,
            Self::Radius2 => r.element,
            Self::Radius3 | Self::Radius4 => r.container,
            Self::Rounded => r.full,
        })
    }
}

/// A placeholder shape for content still loading, as Astryx's `Skeleton`: a
/// block in the skeleton color at a quarter opacity that, after a second,
/// pulses up and back in ten steps over the theme's `--duration-medium-max`.
/// It holds still under reduced motion.
///
/// It fills its container by default; give it a [`width`](Self::width) and
/// [`height`](Self::height) to sketch a line of text or an avatar. Skeletons
/// with sequential [`index`](Self::index)es pulse in a wave. A skeleton is
/// decorative: the surrounding region should say it is loading.
///
/// ```no_run
/// # use gpui_asterism::*;
/// HStack::new()
///     .gap(SpacingStep::S3)
///     .child(
///         Skeleton::new("photo")
///             .width(px(40.0))
///             .height(px(40.0))
///             .radius(SkeletonRadius::Rounded),
///     )
///     .child(Skeleton::new("name").width(px(160.0)).height(px(16.0)).index(1));
/// ```
#[derive(IntoElement)]
pub struct Skeleton {
    id: ElementId,
    width: Length,
    height: Length,
    radius: SkeletonRadius,
    index: u32,
}

impl Skeleton {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            width: relative(1.0).into(),
            height: relative(1.0).into(),
            radius: SkeletonRadius::default(),
            index: 0,
        }
    }

    /// Its width: the container's by default.
    #[must_use]
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    /// Its height: the container's by default.
    #[must_use]
    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.height = height.into();
        self
    }

    /// Its corner radius: [`Radius3`](SkeletonRadius::Radius3) by default.
    #[must_use]
    pub fn radius(mut self, radius: SkeletonRadius) -> Self {
        self.radius = radius;
        self
    }

    /// Its place in a run of skeletons: each index starts the pulse 100 ms
    /// later, so a run pulses in a wave.
    #[must_use]
    pub fn index(mut self, index: u32) -> Self {
        self.index = index;
        self
    }
}

impl RenderOnce for Skeleton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        let radius = self.radius.pixels(&t);
        let fill = t.color.skeleton;
        let fill = t
            .component(Component::Skeleton, &[])
            .color(Property::BackgroundColor, fill)
            .unwrap_or(fill);
        let period = t.motion.duration.medium_max;
        let pulse = Endless::new(self.id, window, cx);
        // It redraws the view only when its opacity steps.
        let (opacity, next) = if cx.reduce_motion() || period.is_zero() {
            pulse.hold(cx);
            (REST, None)
        } else {
            let delay = DELAY + STAGGER * self.index;
            let (opacity, next) = pulse_at(pulse.elapsed(cx), delay, period);
            (opacity, Some(pulse.next_at(next)))
        };
        div()
            .w(self.width)
            .h(self.height)
            .rounded(radius)
            .bg(fill.hsla())
            .opacity(opacity)
            .children(next)
    }
}

/// The opacity `elapsed` after the skeleton first showed, and how long after
/// it showed the opacity next changes: at rest through `delay`, then up the
/// steps and back down, one way per `period`.
fn pulse_at(elapsed: Duration, delay: Duration, period: Duration) -> (f32, Duration) {
    let steps = u128::from(STEPS);
    let holds = elapsed
        .checked_sub(delay)
        .map_or(0, |running| running.as_nanos() * steps / period.as_nanos());
    // The way up ends on the step the way down starts from, and the reverse.
    let hold = holds % (2 * steps);
    let step = hold.min(2 * steps - 1 - hold);
    let held = if hold % steps == steps - 1 { 2 } else { 1 };
    let next = ((holds + held) * period.as_nanos()).div_ceil(steps);
    (REST + STEP * step as f32, delay + nanos(next))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder_sets_each_option() {
        let skeleton = Skeleton::new("line")
            .width(px(200.0))
            .height(px(16.0))
            .radius(SkeletonRadius::Rounded)
            .index(2);
        assert_eq!(skeleton.width, px(200.0).into());
        assert_eq!(skeleton.height, px(16.0).into());
        assert_eq!(skeleton.radius, SkeletonRadius::Rounded);
        assert_eq!(skeleton.index, 2);
        let default = Skeleton::new("block");
        assert_eq!(default.width, relative(1.0).into());
        assert_eq!(default.radius, SkeletonRadius::Radius3);
    }

    #[test]
    fn the_pulse_waits_then_steps_up_and_back() {
        let ms = Duration::from_millis;
        let (delay, period) = (ms(1000), ms(400));
        let opacity = |after| pulse_at(ms(after), delay, period).0;
        assert_eq!(opacity(999), REST);
        assert_eq!(opacity(1000), REST);
        assert!((opacity(1000 + 200) - 0.625).abs() < 1e-6);
        assert!((opacity(1000 + 399) - 0.925).abs() < 1e-6);
        assert!((opacity(1000 + 401) - 0.925).abs() < 1e-6);
        assert!((opacity(1000 + 700) - 0.4).abs() < 1e-6);
    }

    #[test]
    fn the_pulse_next_changes_when_its_opacity_does() {
        let delay = Duration::from_millis(1200);
        // Ten steps do not divide the second period evenly.
        for period in [400_000_000, 315_000_007].map(Duration::from_nanos) {
            let mut at = Duration::ZERO;
            for _ in 0..60 {
                let (opacity, next) = pulse_at(at, delay, period);
                assert!(next > at, "{next:?} is after {at:?}");
                let just_before = pulse_at(next - Duration::from_nanos(1), delay, period);
                assert_eq!(just_before, (opacity, next));
                assert_ne!(pulse_at(next, delay, period).0, opacity);
                at = next;
            }
        }
    }
}
