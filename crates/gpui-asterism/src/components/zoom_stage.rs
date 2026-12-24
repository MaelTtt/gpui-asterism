//! Where a photo shows as it is zoomed and panned: Astryx's `zoomStage.ts`,
//! which models a zooming UIScrollView.

use gpui::{Pixels, Point, Size, point, px, size};

/// Within this of the fitted size the photo counts as not zoomed
/// (`ZOOMED_EPSILON`).
const ZOOMED_EPSILON: f32 = 0.001;
/// How many times a double click and the keyboard zoom (`ZOOM_STEP`).
const ZOOM_STEP: f32 = 2.0;
/// The largest zoom is this many times the one at which an image pixel covers
/// a device pixel (`zoomMedia.viewer.maxPixelZoomMultiple`).
const MAX_PIXEL_ZOOM: f32 = 6.0;
/// Past a zoom limit, a pinch approaches this many times the limit
/// (`zoomMedia.overshoot.limitFactor`).
const OVERSHOOT: f32 = 2.0;
/// How much of a drag past an edge the photo follows
/// (`scroll.rubberBand.coefficient`).
const RUBBER_BAND: f32 = 0.55;

/// The fitted photo scaled about its top left corner, then moved.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Transform {
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) scale: f32,
}

impl Transform {
    /// The photo at its fitted size.
    pub(super) const FITTED: Self = Self {
        x: 0.0,
        y: 0.0,
        scale: 1.0,
    };

    pub(super) fn is_zoomed(self) -> bool {
        self.scale > 1.0 + ZOOMED_EPSILON
    }
}

/// The stage and the photo fitted in it. Points are from the stage's top left
/// corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Geometry {
    stage: Size<Pixels>,
    /// The fitted photo's top left corner.
    fit_at: Point<Pixels>,
    fit: Size<Pixels>,
    max_scale: f32,
}

/// Where a photo may rest along one axis.
#[derive(Clone, Copy)]
struct Range {
    min: f32,
    max: f32,
}

impl Range {
    /// Centered where the photo is smaller than the stage, else with no gap
    /// at either edge.
    fn new(stage: f32, fit_start: f32, fit: f32, scale: f32) -> Self {
        let shown = fit * scale;
        if shown <= stage {
            let centered = (stage - shown) / 2.0 - fit_start;
            return Self {
                min: centered,
                max: centered,
            };
        }
        Self {
            min: stage - shown - fit_start,
            max: -fit_start,
        }
    }

    /// `at` within the range, or a little past it as a drag shows it.
    fn give(self, at: f32, stage: f32) -> f32 {
        let rest = at.clamp(self.min, self.max);
        let past = at - rest;
        if self.min == self.max || past == 0.0 || stage <= 0.0 {
            return rest;
        }
        let banded = (1.0 - 1.0 / (past.abs() * RUBBER_BAND / stage + 1.0)) * stage;
        rest + banded.copysign(past)
    }
}

impl Geometry {
    /// A photo of `natural` size, shown no larger than that and whole, in the
    /// middle of `stage`. `scale_factor` is the display's.
    pub(super) fn new(stage: Size<Pixels>, natural: Size<Pixels>, scale_factor: f32) -> Self {
        let shrink = (stage.width / natural.width)
            .min(stage.height / natural.height)
            .clamp(0.0, 1.0);
        let fit = natural.map(|side| side * shrink);
        let fit_at = point(
            (stage.width - fit.width) / 2.0,
            (stage.height - fit.height) / 2.0,
        );
        let pixel_scale = natural.width / (fit.width * scale_factor);
        let max_scale = (MAX_PIXEL_ZOOM * pixel_scale).max(ZOOM_STEP);
        Self {
            stage,
            fit_at,
            fit,
            max_scale: if max_scale.is_finite() {
                max_scale
            } else {
                ZOOM_STEP
            },
        }
    }

    /// The photo's top left corner and size under `transform`.
    pub(super) fn shown(&self, transform: Transform) -> (Point<Pixels>, Size<Pixels>) {
        (
            point(
                self.fit_at.x + px(transform.x),
                self.fit_at.y + px(transform.y),
            ),
            size(
                self.fit.width * transform.scale,
                self.fit.height * transform.scale,
            ),
        )
    }

    fn ranges(&self, scale: f32) -> (Range, Range) {
        let range = |stage: Pixels, at: Pixels, fit: Pixels| {
            Range::new(stage.into(), at.into(), fit.into(), scale)
        };
        (
            range(self.stage.width, self.fit_at.x, self.fit.width),
            range(self.stage.height, self.fit_at.y, self.fit.height),
        )
    }

    /// The nearest place the photo may rest at its scale.
    pub(super) fn resting(&self, transform: Transform) -> Transform {
        let (x, y) = self.ranges(transform.scale);
        Transform {
            x: transform.x.clamp(x.min, x.max),
            y: transform.y.clamp(y.min, y.max),
            scale: transform.scale,
        }
    }

    /// Where a drag that brings the photo to `to` shows it: past an edge it
    /// gives way.
    pub(super) fn dragged(&self, to: Transform) -> Transform {
        let (x, y) = self.ranges(to.scale);
        Transform {
            x: x.give(to.x, self.stage.width.into()),
            y: y.give(to.y, self.stage.height.into()),
            scale: to.scale,
        }
    }

    /// `from` at `scale`, with what the photo shows at `at` kept there.
    pub(super) fn scaled_about(&self, from: Transform, at: Point<Pixels>, scale: f32) -> Transform {
        let x = f32::from(at.x - self.fit_at.x);
        let y = f32::from(at.y - self.fit_at.y);
        let ratio = scale / from.scale;
        Transform {
            x: x - (x - from.x) * ratio,
            y: y - (y - from.y) * ratio,
            scale,
        }
    }

    /// Where a double click at `at` leads: twice the size about that point,
    /// or back to the fitted size.
    pub(super) fn toggled(&self, from: Transform, at: Point<Pixels>) -> Transform {
        if from.is_zoomed() {
            return Transform::FITTED;
        }
        let scale = ZOOM_STEP.min(self.max_scale);
        self.resting(self.scaled_about(from, at, scale))
    }

    pub(super) fn center(&self) -> Point<Pixels> {
        point(self.stage.width / 2.0, self.stage.height / 2.0)
    }

    pub(super) fn clamp_scale(&self, scale: f32) -> f32 {
        scale.clamp(1.0, self.max_scale)
    }

    /// The scale shown for a pinch's own: past a limit it gives way.
    pub(super) fn overshot(&self, scale: f32) -> f32 {
        let (m, f) = (self.max_scale, OVERSHOOT);
        if scale > m {
            m * (f - (f - 1.0) * m / scale)
        } else if scale < 1.0 {
            1.0 / (f - (f - 1.0) * scale)
        } else {
            scale
        }
    }

    /// The transform that shows the same of the photo once the stage or the
    /// photo changed from `before` to this: its middle stays in the middle,
    /// and the photo keeps its size on screen within the new limits.
    pub(super) fn after_resize(&self, before: &Self, transform: Transform) -> Transform {
        if !transform.is_zoomed() || self.fit.width <= px(0.0) || before.fit.width <= px(0.0) {
            return Transform::FITTED;
        }
        let scale = self.clamp_scale(transform.scale * (before.fit.width / self.fit.width));
        let (at, shown) = before.shown(transform);
        let middle = before.center();
        let (u, v) = (
            (middle.x - at.x) / shown.width,
            (middle.y - at.y) / shown.height,
        );
        let middle = self.center();
        self.resting(Transform {
            x: f32::from(middle.x - self.fit_at.x - self.fit.width * scale * u),
            y: f32::from(middle.y - self.fit_at.y - self.fit.height * scale * v),
            scale,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 400 by 200 photo in the middle of an 800 by 600 stage.
    fn geometry() -> Geometry {
        Geometry::new(size(px(800.0), px(600.0)), size(px(400.0), px(200.0)), 1.0)
    }

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.01
    }

    #[test]
    fn a_photo_fits_whole_and_never_grows() {
        let (at, shown) = geometry().shown(Transform::FITTED);
        assert_eq!(at, point(px(200.0), px(200.0)));
        assert_eq!(shown, size(px(400.0), px(200.0)));
        let wide = Geometry::new(size(px(800.0), px(600.0)), size(px(1600.0), px(400.0)), 1.0);
        let (at, shown) = wide.shown(Transform::FITTED);
        assert_eq!(at, point(px(0.0), px(200.0)));
        assert_eq!(shown, size(px(800.0), px(200.0)));
        // Twice its pixels fit, six times over.
        assert!(near(wide.max_scale, 12.0));
    }

    #[test]
    fn a_double_click_zooms_about_its_point_and_back() {
        let geometry = geometry();
        let zoomed = geometry.toggled(Transform::FITTED, point(px(250.0), px(300.0)));
        assert!(near(zoomed.scale, 2.0) && zoomed.is_zoomed());
        // 800 wide, it fills the stage: no gap is left at an edge.
        assert_eq!(geometry.shown(zoomed).0, point(px(0.0), px(100.0)));
        assert_eq!(
            geometry.toggled(zoomed, point(px(1.0), px(1.0))),
            Transform::FITTED
        );
    }

    #[test]
    fn what_is_under_the_pointer_stays_there() {
        let geometry = geometry();
        let at = point(px(300.0), px(250.0));
        let scaled = geometry.scaled_about(Transform::FITTED, at, 3.0);
        let (corner, _) = geometry.shown(scaled);
        // 100 across and 50 down the photo, now three times as far.
        assert_eq!(corner, point(px(0.0), px(100.0)));
    }

    #[test]
    fn a_drag_gives_way_past_an_edge_and_rests_at_it() {
        let geometry = geometry();
        let zoomed = Transform {
            x: -200.0,
            y: 0.0,
            scale: 4.0,
        };
        let pulled = Transform {
            x: -100.0,
            ..zoomed
        };
        let shown = geometry.dragged(pulled);
        assert!(shown.x > -200.0 && shown.x < -100.0, "{shown:?}");
        assert!(near(geometry.resting(shown).x, -200.0));
        // Inside its edges it follows the pointer.
        let inside = Transform {
            x: -500.0,
            y: -250.0,
            ..zoomed
        };
        assert_eq!(geometry.dragged(inside), inside);
    }

    #[test]
    fn a_pinch_gives_way_past_the_limits() {
        let mut geometry = geometry();
        geometry.max_scale = 4.0;
        // Measured by Astryx on a UIScrollView.
        for (pinch, shown) in [
            (4.5, 4.444),
            (5.0, 4.8),
            (6.0, 5.333),
            (0.85, 0.870),
            (0.323, 0.596),
            (2.0, 2.0),
        ] {
            assert!(near(geometry.overshot(pinch), shown), "{pinch}");
        }
    }

    #[test]
    fn a_resized_window_keeps_what_is_in_the_middle() {
        let before = geometry();
        let after = Geometry::new(size(px(600.0), px(600.0)), size(px(400.0), px(200.0)), 1.0);
        let zoomed = before.toggled(Transform::FITTED, before.center());
        let kept = after.after_resize(&before, zoomed);
        assert!(near(kept.scale, 2.0));
        let (at, shown) = after.shown(kept);
        assert!(near(f32::from(at.x + shown.width / 2.0), 300.0));
        assert_eq!(
            after.after_resize(&before, Transform::FITTED),
            Transform::FITTED
        );
    }
}
