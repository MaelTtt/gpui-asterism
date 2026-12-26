use std::{
    panic::Location,
    time::{Duration, Instant},
};

use gpui::{
    App, Bounds, Element, ElementId, Global, GlobalElementId, Hsla, InspectorElementId,
    IntoElement, LayoutId, LineCap, LineJoin, ParentElement, PathBuilder, PathStyle, Pixels, Point,
    Refineable as _, RenderOnce, SharedString, StrokeOptions, StyleRefinement, Styled, Svg,
    TimedTransformation, Transformation, Window, point, px, svg,
};

use crate::mirror::div;

use crate::{
    aria::Aria as _,
    components::{Text, TextWeight, astryx_values, copied::announcement, endless::Endless},
    i18n,
    theme::{ActiveTheme as _, ColorExt as _},
};

/// The share of the ring the turning arc covers (135°), from Astryx's
/// `Spinner.tsx` (`ARC_FRACTION`).
const ARC_FRACTION: f32 = 0.375;
/// One turn under reduced motion, from Astryx's `spinnerRotor.ts`: the ring
/// slows down but never stops, as a still ring reads as broken.
const REDUCED_TURN: Duration = Duration::from_secs(3);

/// The size of a [`Spinner`]: its ring's diameter and stroke width.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SpinnerSize {
    /// A 10px ring.
    Sm,
    /// A 14px ring.
    #[default]
    Md,
    /// An 18px ring.
    Lg,
    /// A 28px ring.
    Xl,
}

astryx_values!(SpinnerSize { Sm => "sm", Md => "md", Lg => "lg", Xl => "xl" });

impl SpinnerSize {
    /// The ring's diameter and stroke width, from Astryx's `Spinner.tsx`
    /// (`SIZES`), which hard-codes them.
    fn ring(self) -> (f32, f32) {
        match self {
            Self::Sm => (10.0, 2.0),
            Self::Md => (14.0, 3.0),
            Self::Lg => (18.0, 3.0),
            Self::Xl => (28.0, 4.0),
        }
    }

    /// The box the ring is drawn in: the diameter and a stroke on each side.
    pub(crate) fn box_size(self) -> f32 {
        let (diameter, stroke) = self.ring();
        diameter + stroke * 2.0
    }
}

/// The colors of a [`Spinner`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SpinnerShade {
    /// The accent color, on light backgrounds.
    #[default]
    Default,
    /// White, on dark or accent backgrounds and media.
    OnMedia,
    /// The secondary text color, for inline use in lists.
    Subtle,
    /// The surrounding text color with a translucent track, inside colored
    /// elements such as buttons.
    Inherit,
}

astryx_values!(SpinnerShade { Default => "default", OnMedia => "onMedia", Subtle => "subtle", Inherit => "inherit" });

impl SpinnerShade {
    /// The opacity the track is drawn at, from Astryx's `TRACK_OPACITY`.
    pub(crate) fn track_opacity(self) -> f32 {
        match self {
            Self::Default | Self::Subtle => 1.0,
            Self::OnMedia => 77.0 / 255.0,
            Self::Inherit => 0.3,
        }
    }
}

/// Where every spinner's turn starts under reduced motion, so spinners shown
/// at different times turn in step, as Astryx pins each ring to the document
/// timeline's origin. Otherwise GPUI's animation clock keeps them in step.
struct SpinnerClock(Instant);

impl Global for SpinnerClock {}

/// An Astryx spinner: a ring with a turning arc, for work of unknown
/// duration. With a [`label`](Self::label), the label shows below it.
///
/// It is a progress indicator for assistive technology, named by its
/// [`aria_label`](Self::aria_label), else its label, else "Loading" in the
/// app's language.
///
/// ```no_run
/// # use gpui_asterism::*;
/// Spinner::new("loading").size(SpinnerSize::Lg).label("Loading…");
/// ```
#[derive(IntoElement)]
pub struct Spinner {
    id: ElementId,
    size: SpinnerSize,
    shade: SpinnerShade,
    label: Option<SharedString>,
    aria_label: Option<SharedString>,
    decorative: bool,
    announced: bool,
    /// Arc and track colors painted as they are, over the shade's.
    paint: Option<(Hsla, Hsla)>,
    style: StyleRefinement,
}

impl Spinner {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            size: SpinnerSize::default(),
            shade: SpinnerShade::default(),
            label: None,
            aria_label: None,
            decorative: false,
            announced: false,
            paint: None,
            style: StyleRefinement::default(),
        }
    }

    #[must_use]
    pub fn size(mut self, size: SpinnerSize) -> Self {
        self.size = size;
        self
    }

    #[must_use]
    pub fn shade(mut self, shade: SpinnerShade) -> Self {
        self.shade = shade;
        self
    }

    /// Text shown below the ring, which also names it.
    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// The name assistive technology reads, over the label.
    #[must_use]
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = Some(label.into());
        self
    }

    /// Leave the ring out of the accessibility tree, for a component that
    /// owns the work it shows and says so itself (a loading [`Button`]).
    ///
    /// [`Button`]: crate::Button
    #[must_use]
    pub(crate) fn decorative(mut self) -> Self {
        self.decorative = true;
        self
    }

    /// [`decorative`](Self::decorative), and reads out that the control it
    /// is in is loading, as Astryx's `useBusyAnnouncement`.
    #[must_use]
    pub(crate) fn announced(mut self) -> Self {
        self.announced = true;
        self.decorative()
    }

    /// Restart the shared spinner phase at zero (used by parity captures
    /// after advancing the headless clock past overlay entrance animations).
    #[doc(hidden)]
    pub fn reset_clock(cx: &mut App) {
        if cx.has_global::<SpinnerClock>() {
            cx.remove_global::<SpinnerClock>();
        }
    }

    /// Paint the arc and the track in these colors, the track's opacity
    /// already applied: for a component that works out what a faded group
    /// shows (a disabled loading [`Button`]).
    ///
    /// [`Button`]: crate::Button
    #[must_use]
    pub(crate) fn paint(mut self, arc: Hsla, track: Hsla) -> Self {
        self.paint = Some((arc, track));
        self
    }
}

impl Styled for Spinner {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Spinner {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let name = self
            .aria_label
            .clone()
            .or_else(|| self.label.clone())
            .unwrap_or_else(|| i18n::translate(cx, "@astryx.spinner.loading", &[]));
        let turn = Turn::now(cx);
        let t = cx.tokens();
        let c = &t.color;
        // `None` paints the surrounding text color, as `currentColor`.
        let (arc, track) = match self.shade {
            SpinnerShade::Default => (Some(c.accent), Some(c.track)),
            SpinnerShade::Subtle => (Some(c.text_secondary), Some(c.track)),
            SpinnerShade::OnMedia => (Some(c.on_dark), Some(c.on_dark)),
            SpinnerShade::Inherit => (None, None),
        };
        let (arc, track) = (arc.map(|c| c.hsla()), track.map(|c| c.hsla()));
        let box_size = self.size.box_size();
        let style = self.style;

        let ring = Ring {
            size: self.size,
            turn,
            arc,
            track,
            track_opacity: self.shade.track_opacity(),
            paint: self.paint,
            svg: match turn {
                Turn::InScene(period) => svg()
                    .data(arc_svg(self.size, window.scale_factor()).as_bytes())
                    .with_timed_transformation(TimedTransformation::rotation(
                        period,
                        Transformation::default(),
                    )),
                Turn::Redrawn(_) => svg(),
            }
            .flex_none()
            .size(px(box_size)),
        };
        let redraws = matches!(turn, Turn::Redrawn(_)).then(|| {
            let turning = Endless::new((self.id.clone(), "turning"), window, cx);
            let elapsed = turning.elapsed(cx);
            turning.next_at(elapsed + Duration::from_nanos(1))
        });
        let ring_box = |this: crate::mirror::Div| {
            this.relative()
                .flex()
                .flex_none()
                .size(px(box_size))
                .child(ring)
                .children(redraws)
        };
        let labelled = self.label.is_some();
        let spinner = if self.decorative {
            let said = self.announced.then(|| announcement(self.id, name));
            refined(
                ring_box(div()).children(said),
                (!labelled).then_some(&style),
            )
            .into_any_element()
        } else {
            refined(
                gpui::base::Progress::new(self.id)
                    .indeterminate(true)
                    .accessibility_label(name)
                    .aria_live(false)
                    .child(ring_box(div())),
                (!labelled).then_some(&style),
            )
            .into_any_element()
        };

        match self.label {
            None => spinner,
            Some(label) => refined(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(t.space.s2))
                    .child(spinner)
                    .child(Text::new(label).silent().weight(TextWeight::Bold)),
                Some(&style),
            )
            .into_any_element(),
        }
    }
}

/// `element` with the caller's `style` over its own.
fn refined<E: Styled>(mut element: E, style: Option<&StyleRefinement>) -> E {
    if let Some(style) = style {
        element.style().refine(style);
    }
    element
}

/// How the arc turns. Every spinner shows the same angle either way.
#[derive(Clone, Copy)]
enum Turn {
    /// Once per this period, by the window: it turns the arc in the scene it
    /// already has, so a spinner does not redraw the view around it.
    InScene(Duration),
    /// To this angle, in degrees clockwise, until the next frame redraws it.
    /// GPUI holds what it turns in a scene still under reduced motion, where
    /// Astryx only slows the ring down.
    Redrawn(f32),
}

impl Turn {
    fn now(cx: &mut App) -> Self {
        if !cx.reduce_motion() {
            return Self::InScene(cx.tokens().motion.duration.slow_min);
        }
        let now = cx.background_executor().now();
        let origin = match cx.try_global::<SpinnerClock>() {
            Some(clock) => clock.0,
            None => {
                cx.set_global(SpinnerClock(now));
                now
            }
        };
        let turns =
            now.saturating_duration_since(origin).as_secs_f64() / REDUCED_TURN.as_secs_f64();
        Self::Redrawn((turns.fract() * 360.0) as f32)
    }
}

/// The track and the arc turning over it.
struct Ring {
    size: SpinnerSize,
    turn: Turn,
    /// `None` paints the surrounding text color.
    arc: Option<Hsla>,
    track: Option<Hsla>,
    track_opacity: f32,
    /// The arc's and the track's colors, over the ones above.
    paint: Option<(Hsla, Hsla)>,
    /// The ring's box, which draws the arc when the window turns it.
    svg: Svg,
}

impl Element for Ring {
    type RequestLayoutState = <Svg as Element>::RequestLayoutState;
    type PrepaintState = <Svg as Element>::PrepaintState;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.svg.request_layout(id, inspector_id, window, cx)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.svg
            .prepaint(id, inspector_id, bounds, request_layout, window, cx)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let current = window.text_style().color;
        let (arc, track) = self.paint.unwrap_or_else(|| {
            let track = self.track.unwrap_or(current);
            let track = Hsla {
                a: track.a * self.track_opacity,
                ..track
            };
            (self.arc.unwrap_or(current), track)
        });
        let (diameter, stroke) = self.size.ring();
        let sweep = 360.0 * ARC_FRACTION;
        let mut circle = Circle {
            center: bounds.center(),
            radius: diameter / 2.0,
            stroke,
        };
        match self.turn {
            Turn::Redrawn(degrees) => {
                circle.paint(-90.0, 360.0, track, window);
                circle.paint(degrees - 90.0, sweep, arc, window);
            }
            Turn::InScene(_) => {
                let bounds = on_device_pixels(bounds, window.scale_factor());
                circle.center = bounds.center();
                circle.paint(-90.0, 360.0, track, window);
                self.svg.style().text.color = Some(arc);
                self.svg.paint(
                    id,
                    inspector_id,
                    bounds,
                    request_layout,
                    prepaint,
                    window,
                    cx,
                );
            }
        }
    }
}

/// `bounds` moved and sized to whole device pixels. GPUI places an SVG on
/// them but turns it around the center it was given: apart, the arc would
/// wobble around its track.
fn on_device_pixels(bounds: Bounds<Pixels>, scale: f32) -> Bounds<Pixels> {
    let snap = |length: Pixels| px((f32::from(length) * scale).round() / scale);
    Bounds {
        origin: bounds.origin.map(snap),
        size: bounds.size.map(snap),
    }
}

/// The arc before it turns, from twelve o'clock, centered in a `size`'s box.
/// It is drawn in device pixels, as GPUI cuts an SVG's size to whole ones.
fn arc_svg(size: SpinnerSize, scale: f32) -> String {
    let side = (size.box_size() * scale).round();
    let (diameter, stroke) = size.ring();
    let (radius, stroke) = (diameter / 2.0 * scale, stroke * scale);
    let center = side / 2.0;
    let top = center - radius;
    let (sin, cos) = (360.0 * ARC_FRACTION).to_radians().sin_cos();
    let (x, y) = (center + radius * sin, center - radius * cos);
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{side}\" height=\"{side}\">\
         <path d=\"M{center} {top}A{radius} {radius} 0 0 1 {x} {y}\" fill=\"none\" \
         stroke=\"#000\" stroke-width=\"{stroke}\" stroke-linecap=\"round\"/></svg>"
    )
}

/// The circle a ring's strokes follow.
struct Circle {
    center: Point<Pixels>,
    radius: f32,
    stroke: f32,
}

impl Circle {
    /// Strokes `sweep` degrees of the circle clockwise from `from` (0 is
    /// three o'clock) with round caps, as an SVG circle with a dash and
    /// `stroke-linecap: round`.
    fn paint(&self, from: f32, sweep: f32, color: Hsla, window: &mut Window) {
        if self.stroke <= 0.0 || self.radius <= 0.0 || color.a <= 0.0 {
            return;
        }
        let center = self.center;
        let at = |degrees: f32| -> Point<Pixels> {
            let (sin, cos) = degrees.to_radians().sin_cos();
            point(
                center.x + px(self.radius * cos),
                center.y + px(self.radius * sin),
            )
        };
        let mut path = PathBuilder::fill().with_style(PathStyle::Stroke(StrokeOptions {
            line_width: self.stroke,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            miter_limit: 4.0,
        }));
        let radii = point(px(self.radius), px(self.radius));
        path.move_to(at(from));
        // An arc command spans at most half a turn here, so the large-arc
        // flag is never needed.
        let segments = (sweep / 180.0).ceil().max(1.0);
        let step = sweep / segments;
        for i in 1..=segments as u32 {
            path.arc_to(radii, px(0.0), false, true, at(from + step * i as f32));
        }
        if sweep >= 360.0 {
            path.close();
        }
        if let Ok(path) = path.build() {
            window.paint_path(path, color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::AstryxValue as _;

    #[test]
    fn spinner_builder() {
        let spinner = Spinner::new("loading")
            .size(SpinnerSize::Xl)
            .shade(SpinnerShade::Inherit)
            .label("Loading files")
            .aria_label("Loading your files");
        assert_eq!(spinner.size, SpinnerSize::Xl);
        assert_eq!(spinner.shade, SpinnerShade::Inherit);
        assert_eq!(spinner.label.as_deref(), Some("Loading files"));
        assert_eq!(spinner.aria_label.as_deref(), Some("Loading your files"));
    }

    #[test]
    fn spinner_boxes_hold_the_ring_and_its_stroke() {
        let boxes = SpinnerSize::ALL.iter().map(|s| s.box_size());
        assert_eq!(boxes.collect::<Vec<_>>(), [14.0, 20.0, 24.0, 36.0]);
    }
}
