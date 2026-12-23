//! Astryx's `Timer`: an elapsed duration that keeps itself current.

use std::time::{Duration, SystemTime};

use gpui::{App, ElementId, IntoElement, RenderOnce, Task, Window, prelude::FluentBuilder as _};

use super::{Text, TextColor, TextRole, TextSize, TextWeight, astryx_values};
use crate::i18n::{self, DurationUnit};

const SECOND_MS: u64 = 1000;
const MINUTE_MS: u64 = 60 * SECOND_MS;
const HOUR_SECONDS: u64 = 60 * 60;
/// Astryx's `MAX_TIMEOUT_MS`: the longest wait for a start time ahead.
const MAX_WAIT_MS: u64 = 2_147_483_647;

/// How a [`Timer`] writes its duration.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TimerFormat {
    /// Compact units in the locale's words ("34s", "2m 08s"), dropping
    /// the seconds from an hour on ("1h 02m").
    #[default]
    Elapsed,
    /// A stopwatch: `m:ss`, or `h:mm:ss` from an hour on.
    Clock,
}

astryx_values!(TimerFormat { Elapsed => "elapsed", Clock => "clock" });

/// The time since an operation began, as Astryx's `Timer`: supporting text
/// in the secondary color with tabular digits, which updates itself each
/// time the text it shows changes (each second, or each minute from an
/// hour on in the elapsed format).
///
/// ```no_run
/// # use gpui_asterism::{Timer, TimerFormat};
/// Timer::new("upload").format(TimerFormat::Clock);
/// ```
#[derive(IntoElement)]
pub struct Timer {
    id: ElementId,
    start: Option<SystemTime>,
    format: TimerFormat,
    role: TextRole,
    size: Option<TextSize>,
    color: TextColor,
    weight: Option<TextWeight>,
}

impl Timer {
    /// A timer counting from when it is first drawn.
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            start: None,
            format: TimerFormat::Elapsed,
            role: TextRole::Supporting,
            size: None,
            color: TextColor::Secondary,
            weight: None,
        }
    }

    /// When the measured operation began, for work that started before
    /// the timer showed. A time still ahead reads zero until it passes.
    #[must_use]
    pub fn start_time(mut self, start: SystemTime) -> Self {
        self.start = Some(start);
        self
    }

    #[must_use]
    pub fn format(mut self, format: TimerFormat) -> Self {
        self.format = format;
        self
    }

    /// The text role (Astryx's `type`); supporting by default.
    #[must_use]
    pub fn role(mut self, role: TextRole) -> Self {
        self.role = role;
        self
    }

    /// A font size over the role's.
    #[must_use]
    pub fn size(mut self, size: TextSize) -> Self {
        self.size = Some(size);
        self
    }

    /// The color role; secondary by default.
    #[must_use]
    pub fn color(mut self, color: TextColor) -> Self {
        self.color = color;
        self
    }

    /// Override the role's weight.
    #[must_use]
    pub fn weight(mut self, weight: TextWeight) -> Self {
        self.weight = Some(weight);
        self
    }
}

/// When a timer was first drawn, and the wake-up for its next change, kept
/// across frames until it fires or the start or format it waits for changes.
struct Clock {
    mounted: SystemTime,
    tick: Option<(SystemTime, TimerFormat, Task<()>)>,
}

/// The text `elapsed` milliseconds show in `format`, as Astryx's
/// `getPresentation`.
fn presentation(elapsed: u64, format: TimerFormat, locale: &str) -> String {
    let seconds = elapsed / SECOND_MS;
    if format == TimerFormat::Clock {
        let (hours, minutes, seconds) = (
            seconds / HOUR_SECONDS,
            seconds % HOUR_SECONDS / 60,
            seconds % 60,
        );
        return if hours > 0 {
            format!("{hours}:{minutes:02}:{seconds:02}")
        } else {
            format!("{minutes}:{seconds:02}")
        };
    }
    let minutes = seconds / 60;
    let parts: &[(DurationUnit, u64)] = if seconds < 60 {
        &[(DurationUnit::Second, seconds)]
    } else if minutes < 60 {
        &[
            (DurationUnit::Minute, minutes),
            (DurationUnit::Second, seconds % 60),
        ]
    } else {
        &[
            (DurationUnit::Hour, minutes / 60),
            (DurationUnit::Minute, minutes % 60),
        ]
    };
    i18n::elapsed_duration(locale, parts)
}

/// How long until the text changes, as Astryx's
/// `getMillisecondsUntilNextChange`: from `start` when it is still ahead,
/// else to the next second, or minute from an hour on in the elapsed
/// format.
fn next_change(now: SystemTime, start: SystemTime, format: TimerFormat) -> (u64, Duration) {
    let millis = |d: Duration| u64::try_from(d.as_millis()).unwrap_or(u64::MAX);
    match now.duration_since(start) {
        Ok(elapsed) => {
            let elapsed = millis(elapsed);
            let precision = if format == TimerFormat::Elapsed && elapsed >= HOUR_SECONDS * SECOND_MS
            {
                MINUTE_MS
            } else {
                SECOND_MS
            };
            (
                elapsed,
                Duration::from_millis(precision - elapsed % precision),
            )
        }
        Err(ahead) => {
            let wait = millis(ahead.duration()).saturating_add(SECOND_MS);
            (0, Duration::from_millis(wait.min(MAX_WAIT_MS)))
        }
    }
}

impl RenderOnce for Timer {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let clock = window.use_keyed_state(self.id, cx, |_, cx| Clock {
            mounted: crate::clock::now(cx),
            tick: None,
        });
        let start = self.start.unwrap_or(clock.read(cx).mounted);
        let (elapsed, wait) = next_change(crate::clock::now(cx), start, self.format);
        let waiting = clock
            .read(cx)
            .tick
            .as_ref()
            .is_some_and(|(from, format, _)| *from == start && *format == self.format);
        if !waiting {
            clock.update(cx, |clock, cx| {
                let task = cx.spawn(async move |clock, cx| {
                    cx.background_executor().timer(wait).await;
                    let _ = clock.update(cx, |clock, cx| {
                        clock.tick = None;
                        cx.notify();
                    });
                });
                clock.tick = Some((start, self.format, task));
            });
        }
        let text = presentation(elapsed, self.format, i18n::locale(cx));
        Text::new(text)
            .role(self.role)
            .color(self.color)
            .tabular_numbers(true)
            .when_some(self.size, Text::size)
            .when_some(self.weight, Text::weight)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timer_builder() {
        let timer = Timer::new("t")
            .format(TimerFormat::Clock)
            .role(TextRole::Body)
            .color(TextColor::Primary)
            .size(TextSize::Lg)
            .weight(TextWeight::Semibold);
        assert_eq!(timer.format, TimerFormat::Clock);
        assert_eq!(timer.role, TextRole::Body);
        assert_eq!(timer.color, TextColor::Primary);
        assert_eq!(timer.size, Some(TextSize::Lg));
        assert_eq!(timer.weight, Some(TextWeight::Semibold));
        assert!(timer.start.is_none());
    }

    #[test]
    fn formats_follow_astryx() {
        let s = |n: u64| n * SECOND_MS;
        assert_eq!(presentation(0, TimerFormat::Elapsed, "en"), "0s");
        assert_eq!(presentation(s(34) + 999, TimerFormat::Elapsed, "en"), "34s");
        assert_eq!(presentation(s(128), TimerFormat::Elapsed, "en"), "2m 08s");
        assert_eq!(presentation(s(3727), TimerFormat::Elapsed, "en"), "1h 02m");
        assert_eq!(presentation(s(128), TimerFormat::Clock, "en"), "2:08");
        assert_eq!(presentation(s(3727), TimerFormat::Clock, "en"), "1:02:07");
        assert_eq!(
            presentation(s(128), TimerFormat::Elapsed, "fr-FR"),
            "2min 08s"
        );
    }

    #[test]
    fn waits_for_the_next_change() {
        let start = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000);
        let at = |ms: u64| start + Duration::from_millis(ms);
        let elapsed = TimerFormat::Elapsed;
        assert_eq!(
            next_change(at(400), start, elapsed),
            (400, Duration::from_millis(600))
        );
        let hour = HOUR_SECONDS * SECOND_MS;
        assert_eq!(
            next_change(at(hour + 1_500), start, elapsed).1,
            Duration::from_millis(MINUTE_MS - 1_500)
        );
        assert_eq!(
            next_change(at(hour + 1_500), start, TimerFormat::Clock).1,
            Duration::from_millis(500)
        );
        let before = start - Duration::from_secs(5);
        assert_eq!(
            next_change(before, start, elapsed),
            (0, Duration::from_secs(6))
        );
    }
}
