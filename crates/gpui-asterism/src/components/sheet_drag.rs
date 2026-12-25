//! Where a dragged [`BottomSheet`](super::BottomSheet) goes: Astryx's
//! `snapOffsets.ts` and the pointer half of its `useSheetGestures.ts`.
//!
//! Offsets are pixels down from the fully open sheet.

use std::time::{Duration, Instant};

/// Stops closer than this are one (`DETENT_DEDUP_PX`).
const DEDUP: f32 = 48.0;
/// A shortest stop at or under this share of the sheet is a peek
/// (`PEEK_MAX_HEIGHT_RATIO`).
const PEEK_RATIO: f32 = 0.25;
/// The scrim left at a peek (`MIN_PEEK_SCRIM_OPACITY`).
const PEEK_SCRIM: f32 = 0.3;
/// How near a stop starts to pull a drag (`MAGNET_RANGE`).
const MAGNET_RANGE: f32 = 40.0;
/// A pull above the fully open sheet moves it this much of the way, up to
/// [`OVERSCROLL_MAX`] (`OVERSCROLL_RESISTANCE`).
const OVERSCROLL_RESISTANCE: f32 = 0.35;
/// The furthest a sheet lifts above fully open (`OVERSCROLL_MAX`), which
/// its surface below the window covers.
pub(super) const OVERSCROLL_MAX: f32 = 48.0;
/// How far past the shortest stop closes, as a share of the height it
/// shows (`DISMISS_OVERSHOOT_RATIO`).
const DISMISS_RATIO: f32 = 0.4;
/// How long a release coasts, in seconds (`PROJECTION_FACTOR`).
const PROJECTION: f32 = 0.499;
/// The travel a release needs to coast (`PROJECTION_MIN_TRAVEL`).
const PROJECTION_MIN_TRAVEL: f32 = 48.0;
/// The weight of the newest interval in a release's speed, and how long a
/// pointer may hold still before it releases none (`UIKIT_VELOCITY`).
const CURRENT_WEIGHT: f32 = 0.2;
const STILLNESS: Duration = Duration::from_millis(40);

/// The stops of a sheet `height` tall.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Detents {
    height: f32,
    /// Ascending from 0, the fully open sheet.
    offsets: Vec<f32>,
}

/// What a release does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Release {
    Dismiss,
    /// Rest at the stop with this index.
    Settle(usize),
}

impl Detents {
    pub(super) fn new(height: f32, snaps: impl IntoIterator<Item = f32>) -> Self {
        let mut stops: Vec<f32> = snaps
            .into_iter()
            .filter(|snap| *snap > 0.0 && *snap < height)
            .map(|snap| height - snap)
            .collect();
        stops.sort_by(f32::total_cmp);
        let mut offsets = vec![0.0];
        for stop in stops {
            if stop - offsets[offsets.len() - 1] >= DEDUP {
                offsets.push(stop);
            }
        }
        Self { height, offsets }
    }

    /// The stop with this index, or the shortest if there are fewer now.
    pub(super) fn offset(&self, index: usize) -> f32 {
        self.offsets[index.min(self.offsets.len() - 1)]
    }

    fn shortest(&self) -> f32 {
        self.offsets[self.offsets.len() - 1]
    }

    /// The shortest stop when it only shows a strip of the sheet, which
    /// then slides instead of getting shorter.
    fn peek(&self) -> Option<f32> {
        let shortest = self.shortest();
        (self.offsets.len() > 1 && self.height - shortest <= PEEK_RATIO * self.height)
            .then_some(shortest)
    }

    /// How much shorter the sheet is laid out at a stop.
    pub(super) fn shortened(&self, offset: f32) -> f32 {
        if self.peek() == Some(offset) {
            0.0
        } else {
            offset
        }
    }

    fn dismiss_line(&self) -> f32 {
        let shortest = self.shortest();
        shortest + (self.height - shortest) * DISMISS_RATIO
    }

    /// The share of the scrim shown with the sheet at `offset`.
    pub(super) fn scrim(&self, offset: f32) -> f32 {
        let (start, end, floor) = match self.peek() {
            Some(peek) => (self.offsets[self.offsets.len() - 2], peek, PEEK_SCRIM),
            None => (self.shortest(), self.dismiss_line(), 0.0),
        };
        if offset <= start {
            1.0
        } else if offset >= end {
            floor
        } else {
            1.0 - (1.0 - floor) * (offset - start) / (end - start)
        }
    }

    fn nearest(&self, offset: f32, among: impl Fn(f32) -> bool) -> Option<usize> {
        self.offsets
            .iter()
            .enumerate()
            .filter(|(_, stop)| among(**stop))
            .min_by(|(_, a), (_, b)| (*a - offset).abs().total_cmp(&(*b - offset).abs()))
            .map(|(index, _)| index)
    }

    /// Where a pointer that would put the sheet at `raw` puts it: resisting
    /// above fully open, pulled toward a near stop, free past the shortest.
    pub(super) fn dragged(&self, raw: f32) -> f32 {
        if raw < 0.0 {
            return (raw * OVERSCROLL_RESISTANCE).max(-OVERSCROLL_MAX);
        }
        if raw > self.shortest() {
            return raw;
        }
        let stop = self.offset(self.nearest(raw, |_| true).unwrap_or(0));
        let distance = (raw - stop).abs() / MAGNET_RANGE;
        if distance >= 1.0 {
            raw
        } else {
            raw + (stop - raw) * (1.0 - distance * distance)
        }
    }

    /// Where a sheet that was at `base` goes when let go `travel` pixels
    /// down from there, moving at `velocity` pixels a second.
    pub(super) fn release(
        &self,
        base: f32,
        travel: f32,
        velocity: f32,
        dismissible: bool,
    ) -> Release {
        let offset = (base + travel).max(0.0);
        let projected = if travel.abs() > PROJECTION_MIN_TRAVEL {
            offset + velocity * PROJECTION
        } else {
            offset
        };
        let last = self.offsets.len() - 1;
        if travel > 0.0 && projected > self.dismiss_line() {
            return if dismissible {
                Release::Dismiss
            } else {
                Release::Settle(last)
            };
        }
        let target = projected.clamp(0.0, self.shortest());
        // Never back past where the drag began.
        let ahead = self.nearest(target, |stop| {
            (travel <= 0.0 || stop >= base) && (travel >= 0.0 || stop <= base)
        });
        Release::Settle(ahead.unwrap_or(last))
    }
}

/// How fast a pointer moves, from its last three positions (Astryx's
/// `VelocityTracker`).
#[derive(Clone, Debug, Default)]
pub(super) struct Velocity {
    moved: Vec<(f32, Instant)>,
    moves: usize,
}

impl Velocity {
    pub(super) fn add(&mut self, at: f32, now: Instant) {
        match self.moved.last_mut() {
            Some((last, _)) if (*last - at).abs() < f32::EPSILON => {}
            Some((last, time)) if *time == now => *last = at,
            last => {
                self.moves += usize::from(last.is_some());
                self.moved.push((at, now));
                if self.moved.len() > 3 {
                    self.moved.remove(0);
                }
            }
        }
    }

    /// Pixels a second as the pointer lets go: none after a single move, or
    /// once it held still.
    pub(super) fn released(&self, now: Instant) -> f32 {
        let between = |pair: &[(f32, Instant)]| {
            let seconds = (pair[1].1 - pair[0].1).as_secs_f32();
            if seconds > 0.0 {
                (pair[1].0 - pair[0].0) / seconds
            } else {
                0.0
            }
        };
        match self.moved.as_slice() {
            [.., (_, last)] if self.moves < 2 || now.duration_since(*last) > STILLNESS => 0.0,
            [a, b, c] => {
                CURRENT_WEIGHT * between(&[*b, *c]) + (1.0 - CURRENT_WEIGHT) * between(&[*a, *b])
            }
            _ => 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.01
    }

    #[test]
    fn stops_are_ordered_and_apart() {
        // 780 is 20 from fully open and 330 is 30 from 360: each joins the
        // taller stop.
        let stops = Detents::new(800.0, [330.0, 360.0, 780.0, 900.0, 0.0]);
        assert_eq!(stops.offsets, [0.0, 440.0]);
        assert!(near(stops.offset(9), 440.0));
        assert_eq!(stops.peek(), None);
        assert!(near(stops.shortened(440.0), 440.0));
    }

    #[test]
    fn a_strip_is_a_peek() {
        let stops = Detents::new(800.0, [400.0, 200.0]);
        assert_eq!(stops.peek(), Some(600.0));
        assert!(near(stops.shortened(600.0), 0.0));
        // The scrim goes from full at the stop above to its floor.
        assert!(near(stops.scrim(400.0), 1.0));
        assert!(near(stops.scrim(500.0), 0.65));
        assert!(near(stops.scrim(700.0), 0.3));
    }

    #[test]
    fn without_a_peek_the_scrim_clears_at_the_dismiss_line() {
        let stops = Detents::new(500.0, []);
        assert!(near(stops.scrim(0.0), 1.0));
        assert!(near(stops.scrim(100.0), 0.5));
        assert!(near(stops.scrim(200.0), 0.0));
    }

    #[test]
    fn a_drag_resists_above_and_sticks_to_stops() {
        let stops = Detents::new(800.0, [400.0]);
        assert!(near(stops.dragged(-100.0), -35.0));
        assert!(near(stops.dragged(-400.0), -48.0));
        assert!(near(stops.dragged(200.0), 200.0));
        assert!(near(stops.dragged(380.0), 395.0));
        assert!(near(stops.dragged(420.0), 420.0));
    }

    #[test]
    fn a_release_settles_ahead_or_closes() {
        let stops = Detents::new(800.0, [400.0]);
        let release = |base, travel, velocity| stops.release(base, travel, velocity, true);
        assert_eq!(release(0.0, 150.0, 0.0), Release::Settle(0));
        assert_eq!(release(0.0, 250.0, 0.0), Release::Settle(1));
        // A throw goes further than the pointer did.
        assert_eq!(release(0.0, 100.0, 400.0), Release::Settle(1));
        assert_eq!(release(0.0, 100.0, 2000.0), Release::Dismiss);
        // A short one does not.
        assert_eq!(release(0.0, 40.0, 2000.0), Release::Settle(0));
        // Down from the lower stop never goes back up.
        assert_eq!(release(400.0, 10.0, -900.0), Release::Settle(1));
        assert_eq!(release(400.0, 170.0, 0.0), Release::Dismiss);
        assert_eq!(stops.release(400.0, 170.0, 0.0, false), Release::Settle(1));
        assert_eq!(release(400.0, -250.0, 0.0), Release::Settle(0));
    }

    #[test]
    fn speed_comes_from_the_last_moves() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut velocity = Velocity::default();
        velocity.add(0.0, at(0));
        velocity.add(10.0, at(10));
        assert!(near(velocity.released(at(10)), 0.0));
        velocity.add(30.0, at(20));
        // 0.2 of 2000 and 0.8 of 1000.
        assert!(near(velocity.released(at(20)), 1200.0));
        velocity.add(30.0, at(50));
        assert!(near(velocity.released(at(61)), 0.0));
    }
}
