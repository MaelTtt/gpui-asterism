//! Dates and times as Astryx writes them: an instant in one of Timestamp's
//! absolute formats, a zone's name, and a relative phrase ("3 hours ago").
//!
//! Astryx formats with the browser's `Intl`. Each of its locales' patterns
//! and relative-time phrases are exported from the Chrome the parity check
//! pins ([`asterism_tokens::DATE_LOCALES`]); ICU4X fills the patterns in with
//! its CLDR names, and jiff resolves time zones. A locale without Astryx's
//! data writes dates as English does, as its text does.

use std::{cell::RefCell, collections::HashMap};

use asterism_tokens::{DATE_LOCALES, DateLexicon, DateLocale, RelativeUnits, TimeLexicon};
use icu_calendar::{Date, Gregorian};
use icu_datetime::{
    fieldsets::enums::CompositeFieldSet,
    pattern::{DateTimePattern, FixedCalendarDateTimeNames},
};
use icu_locale_core::Locale;
use icu_time::{
    DateTime, Time, TimeZone as IcuZone, ZonedDateTime,
    zone::{IanaParser, UtcOffset},
};
use jiff::{Timestamp, civil, tz::TimeZone};
use writeable::TryWriteable as _;

use crate::i18n;

/// A format that names a fixed instant (Astryx's `InstantFormat`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum InstantFormat {
    /// "March 21, 2025 at 2:51:53 PM UTC", always with the zone's name.
    Full,
    /// "Mar 21, 2025".
    Date,
    /// "March 21, 2025".
    DateLong,
    /// "Fri, Mar 21, 2025".
    DateWeekday,
    /// "Mar 21, 2025, 2:51 PM".
    DateTime,
    /// "2:51 PM".
    Time,
    /// "2025-03-21".
    SystemDate,
    /// "2025-03-21 14:51:53".
    SystemDateTime,
    /// "14:51:53".
    SystemTime,
    /// "1742565113": whole seconds since the epoch, in any zone.
    UnixSeconds,
}

/// The date data for `locale`, along its chain (`fr` finds `fr-FR`), else
/// English's.
fn date_locale(locale: &str) -> &'static DateLocale {
    i18n::find_for_locale(DATE_LOCALES, |l| l.locale, locale)
        .or_else(|| DATE_LOCALES.iter().find(|l| l.locale == "en"))
        .expect("the tokens carry English date data")
}

/// `instant` in `format`, in `locale`, on the wall clock of `zone`.
/// `zone_shown` appends the zone's short name to [`InstantFormat::DateTime`]
/// and [`InstantFormat::Time`]; `long_zone` spells the zone out in
/// [`InstantFormat::Full`].
pub(crate) fn format_instant(
    instant: Timestamp,
    format: InstantFormat,
    locale: &str,
    zone: &TimeZone,
    zone_shown: bool,
    long_zone: bool,
) -> String {
    let patterns = &date_locale(locale).patterns;
    let pattern = match format {
        InstantFormat::Full if long_zone => patterns.full_long,
        InstantFormat::Full => patterns.full,
        InstantFormat::Date => patterns.date,
        InstantFormat::DateLong => patterns.date_long,
        InstantFormat::DateWeekday => patterns.date_weekday,
        InstantFormat::DateTime if zone_shown => patterns.date_time_zone,
        InstantFormat::DateTime => patterns.date_time,
        InstantFormat::Time if zone_shown => patterns.time_zone,
        InstantFormat::Time => patterns.time,
        InstantFormat::SystemDate
        | InstantFormat::SystemDateTime
        | InstantFormat::SystemTime
        | InstantFormat::UnixSeconds => return system(instant, format, zone),
    };
    format_pattern(instant, pattern, locale, zone)
}

/// The long name of `zone` at `instant` ("Pacific Daylight Time").
pub(crate) fn zone_name(instant: Timestamp, locale: &str, zone: &TimeZone) -> String {
    format_pattern(instant, "zzzz", locale, zone)
}

/// `date` in full ("Friday, March 21, 2025"), as Calendar names a day.
pub(crate) fn full_date(date: civil::Date, locale: &str) -> String {
    format_date(date, date_locale(locale).patterns.date_full, locale)
}

/// `date` without its year ("Mar 21").
pub(crate) fn short_date(date: civil::Date, locale: &str) -> String {
    format_date(date, date_locale(locale).patterns.date_short, locale)
}

/// The month of `date` as a label that stands alone ("March 2025"), which
/// some languages start with a capital they do not write in a sentence.
pub(crate) fn month_label(date: civil::Date, locale: &str) -> String {
    let data = date_locale(locale);
    let label = format_date(date, data.patterns.month_year, locale);
    if !data.month_capitalized {
        return label;
    }
    let mut chars = label.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

/// `date` in one of the date formats Timestamp and the date fields share
/// (Astryx's `formatSharedDate`).
pub(crate) fn shared_date(date: civil::Date, format: InstantFormat, locale: &str) -> String {
    date.to_zoned_datetime(TimeZone::UTC)
        .map(|midnight| {
            format_instant(
                midnight.timestamp(),
                format,
                locale,
                &TimeZone::UTC,
                false,
                false,
            )
        })
        .unwrap_or_default()
}

/// The days from `start` to `end` as [`InstantFormat::Date`] writes them,
/// with what both share written once: "Mar 3 – 5, 2025"
/// (`Intl.DateTimeFormat.formatRange`).
pub(crate) fn date_range(start: civil::Date, end: civil::Date, locale: &str) -> String {
    let data = date_locale(locale);
    let (first, last) = if start == end {
        return format_date(start, data.patterns.date, locale);
    } else if start.year() != end.year() {
        data.ranges.years
    } else if start.month() != end.month() {
        data.ranges.months
    } else {
        data.ranges.days
    };
    format_date(start, first, locale) + &format_date(end, last, locale)
}

/// How a date typed in `locale` reads.
pub(crate) fn typed_lexicon(locale: &str) -> &'static DateLexicon {
    &date_locale(locale).typed
}

/// How a time typed in `locale` reads.
pub(crate) fn time_lexicon(locale: &str) -> &'static TimeLexicon {
    &date_locale(locale).time
}

/// Whether `locale` counts twelve hours, twice a day. A `-u-hc-` extension
/// on the tag says so itself ("en-US-u-hc-h23").
pub(crate) fn counts_twelve_hours(locale: &str) -> bool {
    let mut subtags = locale.split(['-', '_']);
    let cycle = subtags
        .by_ref()
        .find(|tag| tag.eq_ignore_ascii_case("u"))
        .and_then(|_| subtags.by_ref().find(|tag| tag.eq_ignore_ascii_case("hc")))
        .and_then(|_| subtags.next())
        .map(str::to_ascii_lowercase);
    match cycle.as_deref() {
        Some("h11" | "h12") => true,
        Some("h23" | "h24") => false,
        _ => time_lexicon(locale).twelve_hour,
    }
}

/// `time` as a time field in `locale` shows it (Astryx's
/// `formatLocaleTime`): "2:30 PM", or "14:30" without `twelve_hours`.
pub(crate) fn clock_time(
    time: civil::Time,
    locale: &str,
    twelve_hours: bool,
    seconds: bool,
) -> String {
    let patterns = &date_locale(locale).patterns;
    let pattern = match (twelve_hours, seconds) {
        (true, false) => patterns.clock_12,
        (true, true) => patterns.clock_12_seconds,
        (false, false) => patterns.clock_24,
        (false, true) => patterns.clock_24_seconds,
    };
    civil::Date::constant(2000, 1, 1)
        .to_datetime(time)
        .to_zoned_datetime(TimeZone::UTC)
        .map(|instant| format_pattern(instant.timestamp(), pattern, locale, &TimeZone::UTC))
        .unwrap_or_default()
        // A person can edit a plain space.
        .replace(['\u{a0}', '\u{2007}'], " ")
}

/// The names over a calendar's columns, Sunday first.
pub(crate) fn weekday_names(locale: &str) -> &'static [&'static str; 7] {
    &date_locale(locale).weekdays
}

/// The name of a week number's field ("week").
pub(crate) fn week_name(locale: &str) -> &'static str {
    date_locale(locale).week
}

fn format_date(date: civil::Date, pattern: &'static str, locale: &str) -> String {
    date.to_zoned_datetime(TimeZone::UTC)
        .map(|midnight| format_pattern(midnight.timestamp(), pattern, locale, &TimeZone::UTC))
        .unwrap_or_default()
}

/// The machine shapes, built from the wall clock rather than a locale.
fn system(instant: Timestamp, format: InstantFormat, zone: &TimeZone) -> String {
    let wall = instant.to_zoned_datetime(zone.clone());
    let date = || format!("{:04}-{:02}-{:02}", wall.year(), wall.month(), wall.day());
    let time = || {
        format!(
            "{:02}:{:02}:{:02}",
            wall.hour(),
            wall.minute(),
            wall.second()
        )
    };
    match format {
        InstantFormat::SystemDate => date(),
        InstantFormat::SystemDateTime => format!("{} {}", date(), time()),
        InstantFormat::SystemTime => time(),
        _ => instant.as_millisecond().div_euclid(1000).to_string(),
    }
}

struct Names {
    pattern: DateTimePattern,
    names: FixedCalendarDateTimeNames<Gregorian, CompositeFieldSet>,
    /// Whether the pattern's short zone name became [`ZONE_MARK`].
    short_zone: bool,
}

/// Stands for the short zone name in a pattern, which this module writes
/// itself from Chrome's names: ICU4X's CLDR has fewer of them, and spells
/// offsets differently.
const ZONE_MARK: char = '\u{e000}';

/// `pattern` with its short zone field (`z` to `zzz`) replaced by
/// [`ZONE_MARK`], a literal as any character but an ASCII letter is, or
/// `None` when it has none.
fn mark_short_zone(pattern: &str) -> Option<String> {
    let chars: Vec<char> = pattern.chars().collect();
    let mut out = String::new();
    let (mut quoted, mut marked, mut i) = (false, false, 0);
    while i < chars.len() {
        let c = chars[i];
        if c == '\'' {
            quoted = !quoted;
        } else if c == 'z' && !quoted {
            let run = chars[i..].iter().take_while(|&&z| z == 'z').count();
            if run < 4 {
                out.push(ZONE_MARK);
                marked = true;
            } else {
                out.extend(&chars[i..i + run]);
            }
            i += run;
            continue;
        }
        out.push(c);
        i += 1;
    }
    marked.then_some(out)
}

/// The short name of a zone with an offset of `seconds` (`zone` its
/// IANA name), as Chrome writes it: its own name, else its offset.
fn short_zone_name(data: &DateLocale, zone: Option<&str>, seconds: i32) -> String {
    let parser = IanaParser::new();
    let id = zone.map_or(IcuZone::UNKNOWN, |name| parser.parse(name));
    if id != IcuZone::UNKNOWN
        && let Some((_, _, name)) = data
            .zone_names
            .iter()
            .find(|(z, offset, _)| *offset == seconds && parser.parse(z) == id)
    {
        return (*name).to_owned();
    }
    let offsets = &data.zone_offsets;
    let (hours, minutes) = (
        seconds.unsigned_abs() / 3600,
        seconds.unsigned_abs() / 60 % 60,
    );
    let template = match (seconds.signum(), minutes) {
        (0, _) => return offsets.zero.to_owned(),
        (1, 0) => offsets.positive_hours,
        (1, _) => offsets.positive_minutes,
        (_, 0) => offsets.negative_hours,
        _ => offsets.negative_minutes,
    };
    let digits = |n: u32| i18n::format_number(data.locale, f64::from(n));
    let minutes = if minutes < 10 {
        digits(0) + &digits(minutes)
    } else {
        digits(minutes)
    };
    template
        .replace("{h}", &digits(hours))
        .replace("{mm}", &minutes)
}

thread_local! {
    /// Names loaded per locale and pattern: loading costs far more than
    /// formatting, and a list of timestamps formats the same pattern often.
    static NAMES: RefCell<HashMap<(String, &'static str), Option<Names>>> =
        RefCell::new(HashMap::new());
}

/// `instant` on `zone`'s wall clock, written with a CLDR `pattern`.
fn format_pattern(
    instant: Timestamp,
    pattern: &'static str,
    locale: &str,
    zone: &TimeZone,
) -> String {
    let wall = instant.to_zoned_datetime(zone.clone());
    let (Ok(date), Ok(time)) = (
        Date::try_new_gregorian(i32::from(wall.year()), wall.month() as u8, wall.day() as u8),
        Time::try_new(
            wall.hour() as u8,
            wall.minute() as u8,
            wall.second() as u8,
            0,
        ),
    ) else {
        return String::new();
    };
    let iana = zone.iana_name();
    let id = iana.map_or(IcuZone::UNKNOWN, |name| IanaParser::new().parse(name));
    let offset_seconds = wall.offset().seconds();
    let offset = UtcOffset::try_from_seconds(offset_seconds).ok();
    let zone = id.with_offset(offset).at_date_time(DateTime { date, time });
    let input = ZonedDateTime { date, time, zone };
    let data = date_locale(locale);
    NAMES.with(|cache| {
        let mut cache = cache.borrow_mut();
        let entry = cache
            .entry((data.locale.to_owned(), pattern))
            .or_insert_with(|| load(data.locale, pattern));
        let Some(Names {
            pattern,
            names,
            short_zone,
        }) = entry
        else {
            return String::new();
        };
        let zone_name = short_zone.then(|| short_zone_name(data, iana, offset_seconds));
        names
            .include_for_pattern(pattern)
            .ok()
            .and_then(|formatter| {
                formatter
                    .format(&input)
                    .try_write_to_string()
                    .ok()
                    .map(std::borrow::Cow::into_owned)
            })
            // V8 writes a plain space where CLDR has a narrow no-break space
            // (before a day period), and so does Astryx web.
            .map(|text| {
                let text = text.replace('\u{202f}', " ");
                match &zone_name {
                    Some(name) => text.replace(ZONE_MARK, name),
                    None => text,
                }
            })
            .unwrap_or_default()
    })
}

fn load(tag: &str, pattern: &str) -> Option<Names> {
    let locale: Locale = tag.parse().ok()?;
    let marked = mark_short_zone(pattern);
    Some(Names {
        pattern: marked.as_deref().unwrap_or(pattern).parse().ok()?,
        names: FixedCalendarDateTimeNames::try_new((&locale).into()).ok()?,
        short_zone: marked.is_some(),
    })
}

/// A relative unit (`Intl.RelativeTimeFormat`'s).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Unit {
    Second,
    Minute,
    Hour,
    Day,
    Month,
    Year,
}

const MINUTE: i64 = 60;
const HOUR: i64 = 3600;
const DAY: i64 = 86_400;
const MONTH: i64 = 30 * DAY;
const YEAR: i64 = 365 * DAY;

/// How far a future instant may be and still read as "now": closer than
/// this is usually clock skew.
const FUTURE_SKEW_TOLERANCE: i64 = 30;

/// Whole seconds from `instant` to `now`, rounded as `Math.round` rounds
/// (half up); positive for the past.
pub(crate) fn seconds_since(instant: Timestamp, now: Timestamp) -> i64 {
    let ms = now.as_millisecond() - instant.as_millisecond();
    (ms + 500).div_euclid(1000)
}

/// `instant` relative to `now` (Astryx's `formatRelativeTime`): "now",
/// "3 hours ago", "in 2 days", "yesterday"; `narrow` writes "3h ago" and
/// never "yesterday".
pub(crate) fn format_relative(
    instant: Timestamp,
    now: Timestamp,
    locale: &str,
    narrow: bool,
) -> String {
    let data = date_locale(locale);
    let diff = seconds_since(instant, now);
    let abs = diff.abs();
    if abs < 10 || (diff < 0 && abs <= FUTURE_SKEW_TOLERANCE) {
        return if narrow {
            data.now_narrow
        } else {
            data.now_long
        }
        .to_owned();
    }
    let (count, unit) = if abs < MINUTE {
        (abs, Unit::Second)
    } else if abs < HOUR {
        (abs / MINUTE, Unit::Minute)
    } else if abs < DAY {
        (abs / HOUR, Unit::Hour)
    } else if abs < MONTH {
        (abs / DAY, Unit::Day)
    } else if abs < YEAR {
        (abs / MONTH, Unit::Month)
    } else {
        (abs / YEAR, Unit::Year)
    };
    let past = diff > 0;
    if !narrow && unit == Unit::Day && past && count == 1 {
        return data.yesterday.to_owned();
    }
    relative_phrase(data, narrow, unit, past, count)
}

fn relative_phrase(data: &DateLocale, narrow: bool, unit: Unit, past: bool, count: i64) -> String {
    let units: &RelativeUnits = if narrow {
        &data.relative_narrow
    } else {
        &data.relative_long
    };
    let patterns = match unit {
        Unit::Second => &units.second,
        Unit::Minute => &units.minute,
        Unit::Hour => &units.hour,
        Unit::Day => &units.day,
        Unit::Month => &units.month,
        Unit::Year => &units.year,
    };
    let n = count as f64;
    // The data's own locale picks the plural rules and digits, so the
    // pattern and the number agree.
    let category = i18n::plural_category(data.locale, n);
    patterns
        .pattern(past, category)
        .replace("{0}", &i18n::format_number(data.locale, n))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn samples() -> serde_json::Value {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../parity/intl-dates.json");
        serde_json::from_str(&std::fs::read_to_string(path).expect("parity/intl-dates.json"))
            .expect("valid samples")
    }

    fn at(seconds: i64) -> Timestamp {
        Timestamp::from_second(seconds).unwrap()
    }

    /// Locales whose long zone names ICU4X's CLDR spells otherwise than
    /// Chrome's (`docs/known-gaps.md`): "미 태평양 표준시" for "북미 태평양 표준시".
    const LONG_ZONE_NAME_GAPS: &[&str] = &["ko-KR", "no-NO", "uk-UA", "vi-VN"];

    #[test]
    fn instants_follow_intl() {
        let samples = samples();
        let mut misses = Vec::new();
        let mut gaps = std::collections::BTreeSet::new();
        let mut miss = |locale: &str, name: &str, zone: &str, got: String, expected: &str| {
            if got == expected {
                return;
            }
            if LONG_ZONE_NAME_GAPS.contains(&locale) && matches!(name, "zone_long" | "full_long") {
                gaps.insert(locale.to_owned());
            } else {
                misses.push(format!("{locale} {name} {zone}: {got:?} != {expected:?}"));
            }
        };
        let rows = samples["formats"].as_array().unwrap();
        for row in rows {
            let [locale, name, seconds, zone, expected] = row.as_array().unwrap().as_slice() else {
                panic!("a sample row has five fields");
            };
            let (locale, name, zone, expected) = (
                locale.as_str().unwrap(),
                name.as_str().unwrap(),
                zone.as_str().unwrap(),
                expected.as_str().unwrap(),
            );
            let instant = at(seconds.as_i64().unwrap());
            let tz = TimeZone::get(zone).unwrap();
            let (format, shown, long) = match name {
                // Written from a date or a time, not an instant;
                // `calendar_labels_follow_astryx` covers two by month.
                "date_full" | "month_year" | "date_short" | "clock_12" | "clock_12_seconds"
                | "clock_24" | "clock_24_seconds" => {
                    let patterns = &date_locale(locale).patterns;
                    let pattern = match name {
                        "date_full" => patterns.date_full,
                        "month_year" => patterns.month_year,
                        "date_short" => patterns.date_short,
                        "clock_12" => patterns.clock_12,
                        "clock_12_seconds" => patterns.clock_12_seconds,
                        "clock_24" => patterns.clock_24,
                        _ => patterns.clock_24_seconds,
                    };
                    let got = format_pattern(instant, pattern, locale, &tz);
                    miss(locale, name, zone, got, expected);
                    continue;
                }
                "date" => (InstantFormat::Date, false, false),
                "date_long" => (InstantFormat::DateLong, false, false),
                "date_weekday" => (InstantFormat::DateWeekday, false, false),
                "date_time" => (InstantFormat::DateTime, false, false),
                "date_time_zone" => (InstantFormat::DateTime, true, false),
                "time" => (InstantFormat::Time, false, false),
                "time_zone" => (InstantFormat::Time, true, false),
                "full" => (InstantFormat::Full, false, false),
                "full_long" => (InstantFormat::Full, false, true),
                "zone_long" => {
                    miss(
                        locale,
                        name,
                        zone,
                        zone_name(instant, locale, &tz),
                        expected,
                    );
                    continue;
                }
                other => panic!("unknown sample {other}"),
            };
            let got = format_instant(instant, format, locale, &tz, shown, long);
            miss(locale, name, zone, got, expected);
        }
        assert!(
            misses.is_empty(),
            "{} of {} differ from Intl:\n{}",
            misses.len(),
            rows.len(),
            misses.join("\n")
        );
        let gaps: Vec<_> = gaps.iter().map(String::as_str).collect();
        assert_eq!(
            gaps, LONG_ZONE_NAME_GAPS,
            "update the known long zone name gaps"
        );
    }

    #[test]
    fn calendar_labels_follow_astryx() {
        let samples = samples();
        let mut misses = Vec::new();
        let mut persian_gaps = 0;
        let rows = samples["months"].as_array().unwrap();
        for row in rows {
            let [locale, date, month, day] = [0, 1, 2, 3].map(|i| row[i].as_str().unwrap());
            let date: civil::Date = date.parse().unwrap();
            for (got, expected) in [
                (month_label(date, locale), month),
                (full_date(date, locale), day),
            ] {
                if got == expected {
                    continue;
                }
                // Chrome's CLDR ends four Persian month names in a hamza
                // that ICU4X's does not have (`docs/known-gaps.md`).
                if locale == "fa-IR" && got == expected.replace('\u{654}', "") {
                    persian_gaps += 1;
                } else {
                    misses.push(format!("{locale} {date}: {got:?} != {expected:?}"));
                }
            }
        }
        assert_eq!(persian_gaps, 8, "update the known Persian month name gap");
        assert_eq!(rows.len(), 12 * DATE_LOCALES.len());
        assert!(
            misses.is_empty(),
            "{} differ from Astryx:\n{}",
            misses.len(),
            misses.join("\n")
        );
        assert_eq!(weekday_names("de")[1], "Mo");
        assert_eq!(week_name("de"), "Woche");
    }

    #[test]
    fn date_ranges_follow_intl() {
        let samples = samples();
        let rows = samples["ranges"].as_array().unwrap();
        assert_eq!(rows.len(), 4 * DATE_LOCALES.len());
        let mut misses = Vec::new();
        for row in rows {
            let [locale, start, end, expected] = [0, 1, 2, 3].map(|i| row[i].as_str().unwrap());
            let got = date_range(start.parse().unwrap(), end.parse().unwrap(), locale);
            // The Persian month name gap of `calendar_labels_follow_astryx`.
            let persian_gap = locale == "fa-IR" && got == expected.replace('\u{654}', "");
            if got != expected && !persian_gap {
                misses.push(format!("{locale} {start} {end}: {got:?} != {expected:?}"));
            }
        }
        assert!(misses.is_empty(), "{}", misses.join("\n"));
    }

    #[test]
    fn clock_times_follow_the_locale_and_its_hour_cycle() {
        let time = civil::Time::constant(14, 5, 9, 0);
        for (locale, twelve, text) in [
            ("en", true, "2:05 PM"),
            ("de-DE", false, "14:05"),
            ("fi-FI", false, "14.05"),
            ("ko-KR", true, "오후 2:05"),
            ("en-US-u-hc-h23", false, "14:05"),
            ("de-DE-u-ca-gregory-hc-h12", true, "2:05 PM"),
        ] {
            assert_eq!(counts_twelve_hours(locale), twelve, "{locale}");
            assert_eq!(clock_time(time, locale, twelve, false), text, "{locale}");
        }
        assert_eq!(clock_time(time, "en", true, true), "2:05:09 PM");
        let midnight = civil::Time::midnight();
        assert_eq!(clock_time(midnight, "en", true, false), "12:00 AM");
        assert_eq!(clock_time(midnight, "en", false, true), "00:00:00");
    }

    #[test]
    fn short_zone_names_follow_chrome() {
        let marked = mark_short_zone("h':'mm' 'a' 'z").unwrap();
        assert_eq!(marked, "h':'mm' 'a' '\u{e000}");
        assert_eq!(mark_short_zone("H 'zz' zzzz"), None);
        let en = date_locale("en");
        assert_eq!(short_zone_name(en, Some("US/Pacific"), -7 * 3600), "PDT");
        assert_eq!(
            short_zone_name(en, Some("America/Los_Angeles"), -6 * 3600),
            "GMT-6"
        );
        assert_eq!(short_zone_name(en, None, 0), "GMT");
        let fr = date_locale("fr-FR");
        assert_eq!(short_zone_name(fr, Some("Etc/UTC"), 0), "UTC");
        assert_eq!(
            short_zone_name(fr, None, -(3 * 3600 + 30 * 60)),
            "UTC\u{2212}3:30"
        );
        let ar = date_locale("ar");
        assert_eq!(short_zone_name(ar, None, 5 * 3600 + 45 * 60), "غرينتش+٥:٤٥");
        assert_eq!(short_zone_name(ar, None, 3600 + 5 * 60), "غرينتش+١:٠٥");
    }

    #[test]
    fn relative_phrases_follow_intl() {
        let samples = samples();
        let mut misses = Vec::new();
        let rows = samples["relative"].as_array().unwrap();
        for row in rows {
            let [locale, style, unit, n, expected] = row.as_array().unwrap().as_slice() else {
                panic!("a sample row has five fields");
            };
            let locale = locale.as_str().unwrap();
            let unit = match unit.as_str().unwrap() {
                "second" => Unit::Second,
                "minute" => Unit::Minute,
                "hour" => Unit::Hour,
                "day" => Unit::Day,
                "month" => Unit::Month,
                _ => Unit::Year,
            };
            let n = n.as_i64().unwrap();
            let narrow = style == "narrow";
            let got = relative_phrase(date_locale(locale), narrow, unit, n < 0, n.abs());
            if got != expected.as_str().unwrap() {
                misses.push(format!(
                    "{locale} {style} {unit:?} {n}: {got:?} != {expected}"
                ));
            }
        }
        assert!(
            misses.is_empty(),
            "{} of {} differ from Intl:\n{}",
            misses.len(),
            rows.len(),
            misses.join("\n")
        );
    }

    #[test]
    fn relative_tiers_follow_astryx() {
        let now = at(1_767_225_600);
        let ago = |s: i64| format_relative(at(1_767_225_600 - s), now, "en", false);
        assert_eq!(ago(0), "now");
        assert_eq!(ago(9), "now");
        assert_eq!(ago(10), "10 seconds ago");
        assert_eq!(ago(-30), "now");
        assert_eq!(ago(-31), "in 31 seconds");
        assert_eq!(ago(59 * 60 + 59), "59 minutes ago");
        assert_eq!(ago(2 * HOUR), "2 hours ago");
        assert_eq!(ago(DAY), "yesterday");
        assert_eq!(ago(-DAY), "in 1 day");
        assert_eq!(ago(29 * DAY), "29 days ago");
        assert_eq!(ago(30 * DAY), "1 month ago");
        assert_eq!(ago(400 * DAY), "1 year ago");
        assert_eq!(
            format_relative(at(1_767_225_600 - DAY), now, "en", true),
            "1d ago"
        );
        assert_eq!(
            format_relative(at(1_767_225_600 - 3 * HOUR), now, "fr", false),
            "il y a 3 heures"
        );
    }

    #[test]
    fn system_formats_ignore_the_locale() {
        let instant = at(1_742_565_113);
        let utc = TimeZone::UTC;
        let la = TimeZone::get("America/Los_Angeles").unwrap();
        let f = |format, zone| format_instant(instant, format, "ar-SA", zone, true, false);
        assert_eq!(f(InstantFormat::SystemDate, &utc), "2025-03-21");
        assert_eq!(f(InstantFormat::SystemDateTime, &la), "2025-03-21 06:51:53");
        assert_eq!(f(InstantFormat::SystemTime, &utc), "13:51:53");
        assert_eq!(f(InstantFormat::UnixSeconds, &la), "1742565113");
    }
}
