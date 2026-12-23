//! Astryx's typed-time rules (`utils/timeFormat.ts` and
//! `utils/timeParser.ts`): what the text in a time field says, in the way
//! its locale writes a time or the way English does.

use std::sync::LazyLock;

use asterism_tokens::TimeLexicon;
use icu_normalizer::ComposingNormalizerBorrowed;
use jiff::civil::Time;
use regex::Regex;

use super::{
    astryx_values,
    number_parse::{ascii_digit, invisible},
};
use crate::datetime;

/// How a time field writes its hours.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HourFormat {
    /// "2:30 PM", with the locale's words for the halves of the day.
    TwelveHour,
    /// "14:30".
    TwentyFourHour,
}

astryx_values!(HourFormat { TwelveHour => "12h", TwentyFourHour => "24h" });

/// Why a [`TimeInput`](super::TimeInput) rejects the text a person typed,
/// as Astryx's `TimeInputEntryError` reports it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TimeInputEntryError {
    /// Text that is not a time.
    Unreadable { text: String },
    /// A time before `min` or after `max`.
    OutOfRange { text: String, time: Time },
}

impl TimeInputEntryError {
    /// The typed text.
    pub fn text(&self) -> &str {
        match self {
            Self::Unreadable { text } | Self::OutOfRange { text, .. } => text,
        }
    }

    /// The time the text names, for [`OutOfRange`](Self::OutOfRange).
    pub fn time(&self) -> Option<Time> {
        match self {
            Self::OutOfRange { time, .. } => Some(*time),
            Self::Unreadable { .. } => None,
        }
    }

    /// Astryx's `kind`: `unreadable` or `outOfRange`.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Unreadable { .. } => "unreadable",
            Self::OutOfRange { .. } => "outOfRange",
        }
    }
}

fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a valid pattern")
}

static MORNING: LazyLock<Regex> = LazyLock::new(|| regex(r"a\.?m?\.?\s*$"));
static AFTERNOON: LazyLock<Regex> = LazyLock::new(|| regex(r"p\.?m?\.?\s*$"));
static DAY_PERIOD: LazyLock<Regex> = LazyLock::new(|| regex(r"\s*[ap]\.?m?\.?\s*$"));
static CLOCK: LazyLock<Regex> =
    LazyLock::new(|| regex(r"^([0-9]{1,2}):([0-9]{2})(?::([0-9]{2}))?$"));
static COMPACT: LazyLock<Regex> = LazyLock::new(|| regex(r"^([0-9]{2})([0-9]{2})([0-9]{2})?$"));

/// Takes `word` off either end of `text`, where a digit, a space or nothing
/// is next to it: Scottish Gaelic's "m" is not in an English "pm".
fn strip<'a>(text: &'a str, word: &str) -> Option<&'a str> {
    let apart = |c: Option<char>| c.is_none_or(|c| c.is_ascii_digit() || c.is_whitespace());
    text.strip_prefix(word)
        .filter(|rest| apart(rest.chars().next()))
        .or_else(|| {
            text.strip_suffix(word)
                .filter(|rest| apart(rest.chars().next_back()))
        })
        .map(str::trim)
}

/// `text` with ":" for each `separator` between two digits, and the spaces
/// around it.
fn with_colons(text: &str, separator: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        out.push(c);
        rest = &rest[c.len_utf8()..];
        if c.is_ascii_digit()
            && let Some(after) = rest.trim_start().strip_prefix(separator)
            && after.trim_start().starts_with(|c: char| c.is_ascii_digit())
        {
            out.push(':');
            rest = after.trim_start();
        }
    }
    out
}

/// `text` as [`read_anywhere`] takes it: ASCII digits, ":" between the
/// parts, and the locale's day period as a trailing "am" or "pm".
fn normalize(text: &str, lexicon: &TimeLexicon) -> String {
    let text = ComposingNormalizerBorrowed::new_nfkc()
        .normalize(text)
        .chars()
        .filter(|&c| !invisible(c))
        .map(|c| ascii_digit(c).unwrap_or(c))
        .collect::<String>()
        .to_lowercase();
    let text = text.trim();
    let period = lexicon
        .day_periods
        .iter()
        .find_map(|&(word, afternoon)| Some((strip(text, word)?, afternoon)));
    let mut out = period.map_or(text, |(rest, _)| rest).to_owned();
    for separator in lexicon.separators {
        out = with_colons(&out, separator);
    }
    if let Some((_, afternoon)) = period {
        out.push_str(if afternoon { " pm" } else { " am" });
    }
    out
}

/// JavaScript's `parseInt`, of a part of a time: the number a text starts
/// with.
fn leading_number(text: &str) -> Option<i64> {
    let text = text.trim_start();
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    let end = digits
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(digits.len());
    let number = digits[..end].parse::<i64>().ok()?;
    Some(if text.starts_with('-') {
        -number
    } else {
        number
    })
}

/// Astryx's `parseTimeInput`: "2:30 pm", "14:30", "1430" and "2pm", in any
/// locale.
fn read_anywhere(text: &str) -> Option<Time> {
    let text = text.trim();
    let (morning, afternoon) = (MORNING.is_match(text), AFTERNOON.is_match(text));
    let digits = DAY_PERIOD.replace(text, "");
    let digits = digits.trim();
    let time = |hour: i64, minute: i64, second: i64| {
        let hour = match hour {
            _ if !(morning || afternoon) => hour,
            1..=11 if afternoon => hour + 12,
            12 if morning => 0,
            1..=12 => hour,
            _ => return None,
        };
        let part = |n: i64| i8::try_from(n).ok();
        Time::new(part(hour)?, part(minute)?, part(second)?, 0).ok()
    };
    if matches!(digits.len(), 1 | 2) && digits.bytes().all(|b| b.is_ascii_digit()) {
        return time(digits.parse().ok()?, 0, 0);
    }
    if let Some(found) = COMPACT.captures(digits) {
        let part = |i| found.get(i).map_or(Some(0), |m| m.as_str().parse().ok());
        return time(part(1)?, part(2)?, part(3)?);
    }
    match digits.split(':').collect::<Vec<_>>().as_slice() {
        [hour, minute] => time(leading_number(hour)?, leading_number(minute)?, 0),
        [hour, minute, second] => time(
            leading_number(hour)?,
            leading_number(minute)?,
            leading_number(second)?,
        ),
        _ => None,
    }
}

/// The time `text` names in `locale`, its seconds dropped unless `seconds`.
pub(super) fn read(text: &str, locale: &str, seconds: bool) -> Option<Time> {
    let time = read_anywhere(&normalize(text, datetime::time_lexicon(locale)))?;
    Some(if seconds { time } else { without_seconds(time) })
}

pub(super) fn without_seconds(time: Time) -> Time {
    Time::constant(time.hour(), time.minute(), 0, 0)
}

/// Whether `text` holds every part of a time, though it can still name none
/// ("25:99"): the hour, two digits of minutes, and of seconds where the
/// field shows them, and on twelve hours a day period, unless the hour only
/// fits twenty-four.
pub(super) fn is_complete(text: &str, locale: &str, format: HourFormat, seconds: bool) -> bool {
    let text = normalize(text, datetime::time_lexicon(locale));
    let period = DAY_PERIOD.is_match(&text);
    let digits = DAY_PERIOD.replace(&text, "");
    let digits = digits.trim();
    let Some(parts) = CLOCK
        .captures(digits)
        .or_else(|| COMPACT.captures(digits))
        .filter(|parts| !seconds || parts.get(3).is_some())
    else {
        return false;
    };
    format == HourFormat::TwentyFourHour
        || period
        || matches!(parts[1].parse::<u8>(), Ok(0 | 13..=23))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_times_read_as_astryx_reads_them() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../parity/intl-dates.json");
        let samples: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(path).expect("parity/intl-dates.json"))
                .expect("valid samples");
        let rows = samples["times"].as_array().expect("typed times");
        let misses: Vec<String> = rows
            .iter()
            .filter_map(|row| {
                let [locale, text, time, exact, complete] =
                    [0, 1, 2, 3, 4].map(|i| row[i].as_str().unwrap());
                let written = |time: Option<Time>, format: &str| {
                    time.map(|time| time.strftime(format).to_string())
                        .unwrap_or_default()
                };
                let flags: String = [HourFormat::TwelveHour, HourFormat::TwentyFourHour]
                    .into_iter()
                    .flat_map(|format| [(format, false), (format, true)])
                    .map(|(format, seconds)| {
                        if is_complete(text, locale, format, seconds) {
                            '1'
                        } else {
                            '0'
                        }
                    })
                    .collect();
                let got = [
                    written(read(text, locale, false), "%H:%M"),
                    written(read(text, locale, true), "%H:%M:%S"),
                    flags,
                ];
                (got != [time, exact, complete]).then(|| {
                    format!(
                        "{locale} {text:?}: {got:?} != {:?}",
                        [time, exact, complete]
                    )
                })
            })
            .collect();
        assert!(rows.len() > 4000, "only {} samples", rows.len());
        assert!(
            misses.is_empty(),
            "{} of {} differ from Astryx:\n{}",
            misses.len(),
            rows.len(),
            misses.join("\n")
        );
    }

    #[test]
    fn entry_errors_say_what_was_typed() {
        let time = Time::constant(18, 0, 0, 0);
        let error = TimeInputEntryError::OutOfRange {
            text: "6 pm".into(),
            time,
        };
        assert_eq!(
            (error.kind(), error.text(), error.time()),
            ("outOfRange", "6 pm", Some(time))
        );
        let error = TimeInputEntryError::Unreadable { text: "xy".into() };
        assert_eq!((error.kind(), error.time()), ("unreadable", None));
    }
}
