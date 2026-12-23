//! The current time as [`Calendar`](crate::Calendar),
//! [`DateInput`](crate::DateInput), [`TimeInput`](crate::TimeInput),
//! [`Timer`](crate::Timer) and [`Timestamp`](crate::Timestamp) read it: the
//! system's, or a time pinned with [`set_now`] for screenshots and tests
//! that must show the same text on every run.

use std::time::SystemTime;

use gpui::{App, Global};
use jiff::{
    civil::{Date, DateTime},
    tz::TimeZone,
};

struct PinnedNow(SystemTime);

impl Global for PinnedNow {}

/// Pins the time components read to `now`, or follows the system clock
/// again with `None`, and redraws the windows.
pub fn set_now(cx: &mut App, now: Option<SystemTime>) {
    match now {
        Some(now) => cx.set_global(PinnedNow(now)),
        None => {
            cx.remove_global::<PinnedNow>();
        }
    }
    cx.refresh_windows();
}

/// [`now`] in the system's time zone.
pub(crate) fn wall(cx: &App) -> DateTime {
    jiff::Timestamp::try_from(now(cx))
        .unwrap_or_default()
        .to_zoned_datetime(TimeZone::system())
        .datetime()
}

/// The date of [`now`] in the system's time zone.
pub(crate) fn today(cx: &App) -> Date {
    wall(cx).date()
}

/// The time pinned with [`set_now`], else the system's.
#[must_use]
pub fn now(cx: &App) -> SystemTime {
    cx.try_global::<PinnedNow>()
        .map_or_else(SystemTime::now, |pinned| pinned.0)
}
