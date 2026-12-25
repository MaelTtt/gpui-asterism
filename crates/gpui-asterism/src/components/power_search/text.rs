//! What a filter reads as in its token, as Astryx's
//! `PowerSearch/formatTokenValue.ts`.

use std::time::SystemTime;

use gpui::{App, SharedString};
use jiff::{
    Timestamp,
    civil::{Date, DateTime},
    tz::TimeZone,
};
use unicode_segmentation::UnicodeSegmentation as _;

use super::config::{
    PowerSearchConfig, PowerSearchDay, PowerSearchFilter, PowerSearchInput, PowerSearchOption,
    PowerSearchValue,
};
use crate::{
    clock,
    datetime::{InstantFormat, clock_time, date_range, format_instant, shared_date},
    i18n::{join_list, locale, plain_number, translate},
};

/// A filter as its token shows it.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct TokenText {
    /// "Status: is".
    pub(super) label: SharedString,
    pub(super) value: Option<SharedString>,
    /// Both, which name the token.
    pub(super) full: SharedString,
}

impl TokenText {
    pub(super) fn of(
        filter: &PowerSearchFilter,
        config: &PowerSearchConfig,
        max_length: usize,
        zone: Option<&TimeZone>,
        cx: &App,
    ) -> Self {
        let field = config.field(&filter.field);
        let operator = field.and_then(|field| field.operator(&filter.operator));
        let field = field.map_or_else(|| filter.field.clone(), |field| field.label.clone());
        let compares = operator.map(|o| o.label(cx)).unwrap_or_default();
        let label = if compares.is_empty() {
            field.clone()
        } else {
            let args = [
                ("field", field.clone().into()),
                ("operator", compares.clone().into()),
            ];
            translate(cx, "@astryx.powersearch.token.fieldOperator", &args)
        };
        let room = max_length.saturating_sub(length(&field) + length(&compares));
        let value =
            operator.and_then(|o| value_text(&filter.value, &o.input, room.max(10), zone, cx));
        let full = match &value {
            Some(value) => labeled_value(label.clone(), value.clone(), cx),
            None => label.clone(),
        };
        Self { label, value, full }
    }
}

fn labeled_value(label: SharedString, value: SharedString, cx: &App) -> SharedString {
    let args = [("label", label.into()), ("value", value.into())];
    translate(cx, "@astryx.powersearch.token.labelValue", &args)
}

/// Whether the language writes a value after its label with only a space
/// between, so that the two can be drawn apart.
pub(super) fn keeps_parts(cx: &App) -> bool {
    let both = labeled_value("\u{e000}".into(), "\u{e001}".into(), cx);
    both.strip_prefix('\u{e000}')
        .and_then(|rest| rest.strip_suffix('\u{e001}'))
        .is_some_and(|between| !between.is_empty() && between.trim().is_empty())
}

/// How long JavaScript says `text` is, which Astryx's limits count.
fn length(text: &str) -> usize {
    text.encode_utf16().count()
}

/// `text`, cut to `limit` characters and an ellipsis once it is more than
/// the ellipsis longer.
fn cut(text: &str, limit: usize) -> SharedString {
    match text.grapheme_indices(true).nth(limit + 3) {
        None => text.to_owned().into(),
        Some(_) => {
            let kept: String = text.graphemes(true).take(limit).collect();
            format!("{kept}...").into()
        }
    }
}

pub(super) fn option_label(options: &[PowerSearchOption], value: &SharedString) -> SharedString {
    let option = options.iter().find(|option| option.value == *value);
    option.map_or_else(|| value.clone(), |option| option.label.clone())
}

fn counted(message: &str, count: usize, cx: &App) -> SharedString {
    let count = i64::try_from(count).unwrap_or(i64::MAX);
    translate(cx, message, &[("count", count.into())])
}

/// `items` as a list, or how many there are if they take more than `limit`.
fn list_text(items: &[SharedString], limit: usize, cx: &App) -> Option<SharedString> {
    match items {
        [] => None,
        [only] => Some(cut(only, limit)),
        _ if items.iter().map(|item| length(item)).sum::<usize>() > limit => Some(counted(
            "@astryx.powersearch.valueEditor.itemsCount",
            items.len(),
            cx,
        )),
        _ => Some(join_list(locale(cx), items).into()),
    }
}

/// The day `day` falls on in `zone`, else in UTC.
pub(super) fn resolved_day(day: PowerSearchDay, zone: Option<&TimeZone>, cx: &App) -> Date {
    let ago = match day {
        PowerSearchDay::Date(date) => return date,
        PowerSearchDay::Now => std::time::Duration::ZERO,
        PowerSearchDay::Ago(ago) => ago,
    };
    let then = clock::now(cx).checked_sub(ago);
    let then = then.unwrap_or(SystemTime::UNIX_EPOCH);
    wall_time(then, zone.unwrap_or(&TimeZone::UTC)).date()
}

/// What a clock in `zone` shows at `instant`.
pub(super) fn wall_time(instant: SystemTime, zone: &TimeZone) -> DateTime {
    zone.to_datetime(Timestamp::try_from(instant).unwrap_or_default())
}

fn value_text(
    value: &PowerSearchValue,
    input: &PowerSearchInput,
    limit: usize,
    zone: Option<&TimeZone>,
    cx: &App,
) -> Option<SharedString> {
    let locale = locale(cx);
    match (value, input) {
        (PowerSearchValue::Empty, _) => None,
        (PowerSearchValue::Enum(value), PowerSearchInput::Enum(options)) => {
            Some(cut(&option_label(options, value), limit))
        }
        (PowerSearchValue::Enum(text) | PowerSearchValue::String(text), _) => {
            Some(cut(text, limit))
        }
        (PowerSearchValue::Integer(number), _) => Some(plain_number(locale, *number as f64).into()),
        (PowerSearchValue::Float(number), _) => Some(plain_number(locale, *number).into()),
        (PowerSearchValue::EnumList(values), PowerSearchInput::EnumList(options)) => {
            let labels: Vec<_> = values.iter().map(|v| option_label(options, v)).collect();
            list_text(&labels, limit, cx)
        }
        (PowerSearchValue::EnumList(texts) | PowerSearchValue::StringList(texts), _) => {
            list_text(texts, limit, cx)
        }
        (PowerSearchValue::EntityList(entities), _) => {
            let labels: Vec<_> = entities.iter().map(|e| e.label.clone()).collect();
            list_text(&labels, limit, cx)
        }
        (PowerSearchValue::Time(time), _) => {
            Some(clock_time(*time, "en", false, time.second() != 0).into())
        }
        (PowerSearchValue::Date(date), _) => {
            Some(cut(&shared_date(*date, InstantFormat::Date, locale), limit))
        }
        (PowerSearchValue::DateTime(instant), _) => {
            let instant = Timestamp::try_from(*instant).unwrap_or_default();
            let system = TimeZone::system();
            let zone = zone.unwrap_or(&system);
            let format = InstantFormat::DateTime;
            let text = format_instant(instant, format, locale, zone, false, false);
            Some(cut(&text, limit))
        }
        (PowerSearchValue::RelativeDate(date), _) => Some(cut(&date.label(cx), limit)),
        (PowerSearchValue::DateRange { start, end }, _) => {
            let [start, end] = [*start, *end].map(|day| resolved_day(day, zone, cx));
            Some(cut(&date_range(start, end, locale), limit))
        }
        (PowerSearchValue::Custom(value), PowerSearchInput::Custom(custom)) => {
            Some(cut(&(custom.describe)(value), limit))
        }
        (PowerSearchValue::Custom(value), _) => Some(value.clone()),
        (PowerSearchValue::Nested(filters), _) => Some(counted(
            "@astryx.powersearch.valueEditor.filtersCount",
            filters.len(),
            cx,
        )),
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use gpui::TestAppContext;
    use jiff::civil;

    use super::{
        super::config::{PowerSearchDateUnit, PowerSearchField, PowerSearchRelativeDate},
        *,
    };
    use crate::i18n::set_locale;

    fn read(value: PowerSearchValue, input: PowerSearchInput, cx: &App) -> Option<String> {
        value_text(&value, &input, 20, None, cx).map(|text| text.to_string())
    }

    #[test]
    fn a_long_text_is_cut() {
        assert_eq!(cut("abcdefghijklm", 10), "abcdefghijklm");
        assert_eq!(cut("abcdefghijklmn", 10), "abcdefghij...");
        assert_eq!(cut("👨‍👩‍👧👨‍👩‍👧👨‍👩‍👧👨‍👩‍👧", 1), "👨‍👩‍👧👨‍👩‍👧👨‍👩‍👧👨‍👩‍👧");
    }

    #[gpui::test]
    fn values_read_as_astryx_writes_them(cx: &mut TestAppContext) {
        cx.update(|cx| {
            use PowerSearchInput as Input;
            use PowerSearchValue as Value;
            let options = [("open", "Open"), ("wontfix", "Won’t fix")];
            let read = |value, input| read(value, input, cx);
            let is = |text: &str| Some(text.to_owned());
            assert_eq!(read(Value::Empty, Input::Empty), None);
            assert_eq!(
                read(Value::Enum("wontfix".into()), Input::one_of(options)),
                is("Won’t fix")
            );
            assert_eq!(
                read(Value::Enum("gone".into()), Input::one_of(options)),
                is("gone")
            );
            assert_eq!(
                read(
                    Value::EnumList(vec!["open".into(), "wontfix".into()]),
                    Input::any_of(options)
                ),
                is("Open, Won’t fix")
            );
            assert_eq!(
                read(
                    Value::StringList(vec!["a longer text".into(), "another text".into()]),
                    Input::string_list()
                ),
                is("2 items")
            );
            assert_eq!(read(Value::StringList(vec![]), Input::string_list()), None);
            let numbers = || Input::Float(Default::default());
            assert_eq!(
                read(Value::Float(1234567.125), numbers()),
                is("1234567.125")
            );
            assert_eq!(read(Value::Float(-0.12345), numbers()), is("-0.12345"));
            assert_eq!(
                read(Value::Time(civil::time(9, 5, 0, 0)), Input::Date),
                is("09:05")
            );
            assert_eq!(
                read(Value::Date(civil::date(2025, 3, 3)), Input::Date),
                is("Mar 3, 2025")
            );
            assert_eq!(
                read(
                    Value::DateRange {
                        start: PowerSearchDay::Date(civil::date(2025, 3, 3)),
                        end: PowerSearchDay::Date(civil::date(2025, 3, 5)),
                    },
                    Input::DateRange
                ),
                is("Mar 3 – 5, 2025")
            );
            let relative = PowerSearchRelativeDate::ago(1, PowerSearchDateUnit::Week);
            assert_eq!(
                read(Value::RelativeDate(relative), Input::DateRange),
                is("1 week ago")
            );
            let nested = PowerSearchFilter::new("done", "is_true", Value::Empty);
            assert_eq!(
                read(Value::Nested(vec![nested]), Input::Nested),
                is("1 filter")
            );
        });
    }

    #[gpui::test]
    fn days_that_move_follow_the_clock(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let noon = SystemTime::UNIX_EPOCH + Duration::from_secs(1_742_565_113);
            clock::set_now(cx, Some(noon));
            let day = |day| resolved_day(day, None, cx);
            assert_eq!(day(PowerSearchDay::Now), civil::date(2025, 3, 21));
            let week = Duration::from_secs(7 * 86_400);
            assert_eq!(day(PowerSearchDay::Ago(week)), civil::date(2025, 3, 14));
        });
    }

    #[gpui::test]
    fn a_token_names_its_field_operator_and_value(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let config = PowerSearchConfig::new([
                PowerSearchField::string("title", "Title"),
                PowerSearchField::boolean("done", "Done"),
            ]);
            let of = |filter: PowerSearchFilter| TokenText::of(&filter, &config, 40, None, cx);
            let title = of(PowerSearchFilter::new(
                "title",
                "contains",
                PowerSearchValue::String("a title that is much longer than the token".into()),
            ));
            assert_eq!(title.label, "Title: contains");
            // 40 less "Title" and "contains".
            assert_eq!(
                title.value.as_deref(),
                Some("a title that is much longer...")
            );
            assert_eq!(title.full, "Title: contains a title that is much longer...");
            let done = of(PowerSearchFilter::new(
                "done",
                "is_true",
                PowerSearchValue::Empty,
            ));
            assert_eq!(done.full, "Done: is true");
            assert_eq!(done.value, None);
            let unknown = of(PowerSearchFilter::new(
                "gone",
                "is",
                PowerSearchValue::Empty,
            ));
            assert_eq!(unknown.full, "gone");
            assert!(keeps_parts(cx));
            set_locale(cx, "de-DE");
            assert_eq!(plain_number(locale(cx), 1234.5), "1234,5");
        });
    }
}
