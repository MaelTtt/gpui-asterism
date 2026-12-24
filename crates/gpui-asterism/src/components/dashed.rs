//! A box's dashed border as Chrome strokes it. GPUI's own dashes are twice
//! the border's width and one apart; Chrome's are longer, and spaced so that
//! a whole number of them goes round.

use asterism_tokens::Color;
use gpui::{Bounds, IntoElement, PathBuilder, Pixels, Point, Styled as _, canvas, point, px};

use crate::theme::ColorExt as _;

/// A dashed border `width` thick, inside the edges of the positioned box it
/// is a child of, whose corners are rounded by `radius`.
pub(super) fn dashed_border(width: f32, radius: f32, color: Color) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let scale = window.scale_factor();
            let device = |v: Pixels| (f32::from(v) * scale).round();
            let bounds = Bounds::from_corners(
                point(device(bounds.left()), device(bounds.top())),
                point(device(bounds.right()), device(bounds.bottom())),
            );
            // Chrome floors a border to whole device pixels, but for a
            // hairline.
            let thickness = (width * scale).floor().max(1.0);
            let half = thickness / 2.0;
            let dashes = if radius > 0.0 {
                Outline {
                    left: bounds.left() + half,
                    top: bounds.top() + half,
                    right: bounds.right() - half,
                    bottom: bounds.bottom() - half,
                    radius: (radius * scale - half).max(0.0),
                }
                .dashes(thickness)
            } else {
                square_dashes(bounds, thickness)
            };
            let mut path = PathBuilder::stroke(px(thickness / scale));
            for dash in dashes {
                for (i, at) in dash.into_iter().enumerate() {
                    let at = point(px(at.x / scale), px(at.y / scale));
                    if i == 0 {
                        path.move_to(at);
                    } else {
                        path.line_to(at);
                    }
                }
            }
            if let Ok(path) = path.build() {
                window.paint_path(path, color.hsla());
            }
        },
    )
    .absolute()
    .inset_0()
}

/// Blink's dash and gap for a stroke `thickness` thick, before fitting
/// (`StyledStrokeData::DashLengthRatio` and `DashGapRatio`).
fn dash_and_gap(thickness: f32) -> (f32, f32) {
    if thickness >= 3.0 {
        (2.0 * thickness, thickness)
    } else {
        (3.0 * thickness, 2.0 * thickness)
    }
}

/// The dashes, `(start, length)`, Blink strokes along a line of whole pixels
/// from `left` to `right` with a `thickness` (whole pixels) line: dashes
/// three times the thickness (twice from 3px) are spaced so that one ends the
/// line, with gaps as near twice the thickness (once from 3px) as that allows
/// (`DashEffectFromStrokeStyle` and `SelectBestDashGap` in Blink's
/// styled_stroke_data.cc). A line too short for two dashes is solid.
pub(super) fn dashes(left: f32, right: f32, thickness: f32) -> Vec<(f32, f32)> {
    let (start, end) = (left.trunc(), right.trunc());
    let length = end - start;
    let (dash, gap) = dash_and_gap(thickness);
    if length <= 2.0 * dash {
        return vec![(start, length.max(0.0))];
    }
    let (dash, gap) = if length <= 2.0 * dash + gap {
        let scale = length / (2.0 * dash + gap);
        (dash * scale, gap * scale)
    } else {
        let fewer = ((length + gap) / (dash + gap)).floor();
        (dash, best_gap(length, dash, gap, fewer, fewer - 1.0))
    };
    let mut out = Vec::new();
    let mut x = start;
    while x < end - 1e-3 {
        out.push((x, dash.min(end - x)));
        x += dash + gap;
    }
    out
}

/// The gap nearest `gap` that fits `dashes` dashes and `gaps` gaps, or one
/// more of each, in `length`.
fn best_gap(length: f32, dash: f32, gap: f32, dashes: f32, gaps: f32) -> f32 {
    let fewer = (length - dashes * dash) / gaps;
    let more = (length - (dashes + 1.0) * dash) / (gaps + 1.0);
    if more <= 0.0 || (fewer - gap).abs() < (more - gap).abs() {
        fewer
    } else {
        more
    }
}

/// The dashes of a box with square corners: each side is a line of its own.
fn square_dashes(bounds: Bounds<f32>, thickness: f32) -> Vec<Vec<Point<f32>>> {
    let half = thickness / 2.0;
    let across = dashes(bounds.left(), bounds.right(), thickness);
    let down = dashes(bounds.top(), bounds.bottom(), thickness);
    let rows = [bounds.top() + half, bounds.bottom() - half];
    let columns = [bounds.left() + half, bounds.right() - half];
    let rows = rows.into_iter().flat_map(|y| {
        across
            .iter()
            .map(move |&(x, length)| vec![point(x, y), point(x + length, y)])
    });
    let columns = columns.into_iter().flat_map(|x| {
        down.iter()
            .map(move |&(y, length)| vec![point(x, y), point(x, y + length)])
    });
    rows.chain(columns).collect()
}

/// The middle of a rounded border, in device pixels.
#[derive(Clone, Copy)]
struct Outline {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
    radius: f32,
}

/// The most degrees of a corner one line of a dash stands for.
const ARC_STEP: f32 = 3.0;

impl Outline {
    /// The lengths of its eight parts, clockwise from the top side, as Skia
    /// measures them.
    fn parts(&self) -> [f32; 8] {
        let radius = self.radius;
        let across = (self.right - self.left - 2.0 * radius).max(0.0);
        let down = (self.bottom - self.top - 2.0 * radius).max(0.0);
        let arc = measured_corner(radius);
        [across, arc, down, arc, across, arc, down, arc]
    }

    /// The point `along` its `part`.
    fn at(&self, part: usize, along: f32) -> Point<f32> {
        let r = self.radius;
        let (left, right) = (self.left + r, self.right - r);
        let (top, bottom) = (self.top + r, self.bottom - r);
        let quarter = std::f32::consts::FRAC_PI_2;
        let arc = |x: f32, y: f32, from: f32| {
            let whole = measured_corner(r);
            let angle = from
                + if whole > 0.0 {
                    along / whole * quarter
                } else {
                    0.0
                };
            point(x + r * angle.sin(), y - r * angle.cos())
        };
        match part {
            0 => point(left + along, self.top),
            1 => arc(right, top, 0.0),
            2 => point(self.right, top + along),
            3 => arc(right, bottom, quarter),
            4 => point(right - along, self.bottom),
            5 => arc(left, bottom, 2.0 * quarter),
            6 => point(self.left, bottom - along),
            _ => arc(left, top, 3.0 * quarter),
        }
    }

    /// The dashes Chrome strokes round it, from the end of its top left
    /// corner (`BoxBorderPainter::DrawDashedDottedBoxSideFromPath`). The gaps
    /// fit its length in whole pixels (`GraphicsContext::StrokePath` takes an
    /// `int`), so a sliver of a dash fills what is left.
    fn dashes(&self, thickness: f32) -> Vec<Vec<Point<f32>>> {
        let length: f32 = self.parts().iter().sum();
        let (dash, gap) = dash_and_gap(thickness);
        let count = (length.floor() / (dash + gap)).floor();
        if count < 1.0 {
            return vec![self.between(0.0, length)];
        }
        let gap = best_gap(length.floor(), dash, gap, count, count);
        let mut out = Vec::new();
        let mut start = 0.0;
        while start < length {
            out.push(self.between(start, (start + dash).min(length)));
            start += dash + gap;
        }
        out
    }

    /// The part of it from `start` to `end`.
    fn between(&self, start: f32, end: f32) -> Vec<Point<f32>> {
        let mut out = Vec::new();
        let mut before = 0.0;
        for (part, length) in self.parts().into_iter().enumerate() {
            let from = (start - before).max(0.0);
            let to = (end - before).min(length);
            before += length;
            if to <= from {
                continue;
            }
            let steps = if part % 2 == 0 {
                1
            } else {
                ((to - from) / (self.radius * ARC_STEP.to_radians()))
                    .ceil()
                    .max(1.0) as usize
            };
            // A part starts where the one before it ends.
            let first = usize::from(!out.is_empty());
            out.extend(
                (first..=steps)
                    .map(|step| self.at(part, from + (to - from) * step as f32 / steps as f32)),
            );
        }
        out
    }
}

/// The length Skia measures for a quarter circle of `radius`: that of chords
/// it halves until each is within half a pixel of the curve
/// (`SkContourMeasureIter::Impl::compute_conic_segs`).
fn measured_corner(radius: f32) -> f32 {
    const TOLERANCE: f32 = 0.5;
    // The conic of a quarter circle, from (0, 0) by (1, 0) to (1, 1).
    let at = |t: f32| {
        let weight = std::f32::consts::FRAC_1_SQRT_2;
        let (a, b, c) = ((1.0 - t) * (1.0 - t), 2.0 * t * (1.0 - t) * weight, t * t);
        let sum = a + b + c;
        point(radius * (b + c) / sum, radius * c / sum)
    };
    fn chords(at: &impl Fn(f32) -> Point<f32>, from: f32, to: f32) -> f32 {
        let (a, b) = (at(from), at(to));
        let half = (from + to) / 2.0;
        let middle = at(half);
        let off = |a: f32, b: f32, middle: f32| ((a + b) / 2.0 - middle).abs();
        if off(a.x, b.x, middle.x).max(off(a.y, b.y, middle.y)) > TOLERANCE {
            chords(at, from, half) + chords(at, half, to)
        } else {
            (b.x - a.x).hypot(b.y - a.y)
        }
    }
    chords(&at, 0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dashes_match_chrome() {
        // "Hover for details" at 14px, 101.94px wide: 21 dashes 1.9px apart,
        // as Chrome draws them.
        let d = dashes(0.0, 101.94, 1.0);
        assert_eq!(d.len(), 21);
        assert_eq!(d[0], (0.0, 3.0));
        assert!((d[1].0 - 4.9).abs() < 1e-4, "{:?}", d[1]);
        let last = d[20];
        assert!((last.0 + last.1 - 101.0).abs() < 1e-3, "{last:?}");
        // At 16px the line is 2px: 6px dashes, 4px gaps.
        let d = dashes(0.0, 116.5, 2.0);
        assert_eq!(d.len(), 12);
        assert!((d[11].0 - 110.0).abs() < 1e-3, "{:?}", d[11]);
        // Too short for two dashes: solid.
        assert_eq!(dashes(10.4, 15.9, 1.0), vec![(10.0, 5.0)]);
    }

    #[test]
    fn a_rounded_border_ends_in_the_sliver_chrome_draws() {
        // A 260x98px box at two device pixels per pixel, with an 8px radius.
        let outline = Outline {
            left: 1.0,
            top: 1.0,
            right: 519.0,
            bottom: 195.0,
            radius: 15.0,
        };
        let d = outline.dashes(2.0);
        assert_eq!(d[0], [point(16.0, 1.0), point(22.0, 1.0)]);
        // Chrome's 140 dashes come 9.978px apart, and cover 0.62 of the pixel
        // before the first one.
        assert_eq!(d.len(), 141);
        assert!((d[1][0].x - d[0][0].x - 9.9786).abs() < 1e-3, "{:?}", d[1]);
        let last = d.last().expect("it has dashes");
        let sliver = 16.0 - last[0].x;
        assert!((sliver - 0.62).abs() < 0.04, "{sliver}");
        // Every dash but the sliver has its whole length.
        let length = |dash: &[Point<f32>]| -> f32 {
            dash.windows(2)
                .map(|w| (w[1].x - w[0].x).hypot(w[1].y - w[0].y))
                .sum()
        };
        for dash in &d[..d.len() - 1] {
            assert!((length(dash) - 6.0).abs() < 0.05, "{dash:?}");
        }
    }
}
