//! A press's smooth scroll along a row, as Chrome runs a smooth `scrollBy`.

use std::time::Instant;

use asterism_tokens::CubicBezier;

/// How far past an edge a row must be scrolled to count as overflowing
/// there, the tolerance of Astryx's `useScrollOverflow`.
pub(super) const EDGE_TOLERANCE: f32 = 1.0;
/// Chrome's curve for a smooth `scrollBy` on desktop
/// (`ScrollOffsetAnimationCurve`).
const CURVE: CubicBezier = CubicBezier {
    x1: 0.4,
    y1: 0.0,
    x2: 0.0,
    y2: 1.0,
};

/// A smooth scroll, in pixels scrolled from the start.
#[derive(Clone, Copy, Debug)]
pub(super) struct SmoothScroll {
    from: f32,
    to: f32,
    started: Instant,
    /// In seconds.
    duration: f32,
}

impl SmoothScroll {
    /// A scroll that starts `now`. It takes Chrome's duration for one that a
    /// script asks for: the square root of the distance, in frames at 60 Hz,
    /// at most 1.5s.
    pub(super) fn new(from: f32, to: f32, now: Instant) -> Self {
        Self {
            from,
            to,
            started: now,
            duration: (to - from).abs().sqrt().min(90.0) / 60.0,
        }
    }

    /// Where it goes.
    pub(super) fn to(&self) -> f32 {
        self.to
    }

    /// Where the scroll is at `now`, and whether it has arrived.
    pub(super) fn at(&self, now: Instant) -> (f32, bool) {
        let progress = if self.duration > 0.0 {
            ((now - self.started).as_secs_f32() / self.duration).min(1.0)
        } else {
            1.0
        };
        (
            self.from + (self.to - self.from) * CURVE.ease(progress),
            progress >= 1.0,
        )
    }
}

/// A scroll offset as Chrome keeps it: on device pixels.
pub(super) fn scroll_position(offset: f32, scale: f32) -> f32 {
    (offset * scale).round() / scale
}
