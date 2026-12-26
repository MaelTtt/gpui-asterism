//! Calendars, and the date and time inputs.

use serde::{Deserialize, Deserializer, de::Error as _};
use serde_json::{Map, Value};

use gpui_asterism::{
    AnyElement, Calendar, CalendarValue, Date, DateInput, DateInputFormat, DateRange,
    DateRangeInput, DateRangePreset, DateTime, DateTimeInput, ElementId, ElementSize,
    EntryErrorBehavior, FieldStatusVariant, HourFormat, IntoElement, Styled as _, Time, TimeInput,
    Weekday, prelude::FluentBuilder as _, px,
};

use super::{
    Astryx, Children, parse,
    values::{StatusProps, WidthStyle},
};

/// An Astryx `ISODateString`.
struct IsoDate(Date);

impl<'de> Deserialize<'de> for IsoDate {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse().map(Self).map_err(D::Error::custom)
    }
}

/// An Astryx `DateRange`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DateRangeProps {
    start: IsoDate,
    end: IsoDate,
}

impl DateRangeProps {
    fn range(&self) -> DateRange {
        DateRange::new(self.start.0, self.end.0)
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum CalendarSelection {
    Date(IsoDate),
    Range(DateRangeProps),
}

/// Astryx's `weekStartsOn`: days after Sunday, or a day's name.
#[derive(Deserialize)]
#[serde(untagged)]
enum WeekStart {
    Number(i8),
    Name(String),
}

impl WeekStart {
    fn weekday(&self) -> Result<Weekday, String> {
        let days = match self {
            Self::Number(days) => *days,
            Self::Name(name) => ["sun", "mon", "tue", "wed", "thu", "fri", "sat"]
                .iter()
                .position(|day| day.eq_ignore_ascii_case(name))
                .map_or(-1, |days| days as i8),
        };
        Weekday::from_sunday_zero_offset(days).map_err(|e| format!("weekStartsOn: {e}"))
    }
}

/// The rules a case names in `dateConstraints`, as `DATE_CONSTRAINTS` in
/// `tools/parity-web/harness.jsx`.
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum DateConstraint {
    Weekdays,
}

impl DateConstraint {
    fn accepts(&self, date: Date) -> bool {
        match self {
            Self::Weekdays => !matches!(date.weekday(), Weekday::Saturday | Weekday::Sunday),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum CalendarMode {
    Single,
    Range,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct CalendarProps {
    mode: Option<CalendarMode>,
    value: Option<CalendarSelection>,
    number_of_months: Option<u8>,
    min: Option<IsoDate>,
    max: Option<IsoDate>,
    #[serde(default)]
    date_constraints: Vec<DateConstraint>,
    max_range_span: Option<u32>,
    min_range_span: Option<u32>,
    focus_date: Option<IsoDate>,
    has_outside_days: Option<bool>,
    #[serde(default)]
    has_week_numbers: bool,
    #[serde(default)]
    has_variable_row_count: bool,
    week_starts_on: Option<WeekStart>,
    style: Option<WidthStyle>,
}

pub(super) fn calendar(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: CalendarProps = parse(props)?;
    let value = match (p.mode, p.value) {
        (None | Some(CalendarMode::Single), None) => CalendarValue::Single(None),
        (None | Some(CalendarMode::Single), Some(CalendarSelection::Date(date))) => date.0.into(),
        (Some(CalendarMode::Range), None) => CalendarValue::Range(None),
        (Some(CalendarMode::Range), Some(CalendarSelection::Range(range))) => range.range().into(),
        _ => return Err("value: a date in single mode, a range in range mode".into()),
    };
    let week_start = p.week_starts_on.map(|start| start.weekday()).transpose()?;
    let calendar = p
        .date_constraints
        .into_iter()
        .fold(Calendar::new(id).value(value), |calendar, constraint| {
            calendar.date_constraint(move |date| constraint.accepts(*date))
        });
    Ok(calendar
        .week_numbers(p.has_week_numbers)
        .variable_rows(p.has_variable_row_count)
        .when_some(p.number_of_months, Calendar::months)
        .when_some(p.min, |calendar, min| calendar.min(min.0))
        .when_some(p.max, |calendar, max| calendar.max(max.0))
        .when_some(p.max_range_span, Calendar::max_range_span)
        .when_some(p.min_range_span, Calendar::min_range_span)
        .when_some(p.focus_date, |calendar, date| calendar.focus_date(date.0))
        .when_some(p.has_outside_days, Calendar::outside_days)
        .when_some(week_start, Calendar::week_starts_on)
        .when_some(p.style, |calendar, style| calendar.w(px(style.width)))
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct DateInputProps {
    label: String,
    value: Option<IsoDate>,
    min: Option<IsoDate>,
    max: Option<IsoDate>,
    #[serde(default)]
    date_constraints: Vec<DateConstraint>,
    number_of_months: Option<u8>,
    week_starts_on: Option<WeekStart>,
    #[serde(default)]
    format: Astryx<DateInputFormat>,
    placeholder: Option<String>,
    description: Option<String>,
    label_tooltip: Option<String>,
    #[serde(default)]
    size: Astryx<ElementSize>,
    status: Option<StatusProps>,
    status_variant: Option<Astryx<FieldStatusVariant>>,
    entry_error_behavior: Option<Astryx<EntryErrorBehavior>>,
    width: Option<f32>,
    #[serde(default)]
    is_disabled: bool,
    disabled_message: Option<String>,
    #[serde(default)]
    is_loading: bool,
    #[serde(default)]
    is_optional: bool,
    #[serde(default)]
    is_required: bool,
    #[serde(default)]
    is_label_hidden: bool,
    #[serde(default)]
    has_clear: bool,
}

pub(super) fn date_input(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: DateInputProps = parse(props)?;
    let week_start = p.week_starts_on.map(|start| start.weekday()).transpose()?;
    let input = p
        .date_constraints
        .into_iter()
        .fold(DateInput::new(id, p.label), |input, constraint| {
            input.date_constraint(move |date| constraint.accepts(*date))
        });
    Ok(input
        .value(p.value.map(|date| date.0))
        .min(p.min.map(|date| date.0))
        .max(p.max.map(|date| date.0))
        .format(p.format.0)
        .size(p.size.0)
        .disabled(p.is_disabled)
        .loading(p.is_loading)
        .optional(p.is_optional)
        .required(p.is_required)
        .label_hidden(p.is_label_hidden)
        .has_clear(p.has_clear)
        .when_some(p.number_of_months, DateInput::months)
        .when_some(week_start, DateInput::week_starts_on)
        .when_some(p.placeholder, DateInput::placeholder)
        .when_some(p.description, DateInput::description)
        .when_some(p.label_tooltip, DateInput::label_tooltip)
        .when_some(p.width, |input, width| input.width(px(width)))
        .when_some(p.status, |input, status| input.status(status.status()))
        .when_some(p.status_variant, |input, v| input.status_variant(v.0))
        .when_some(p.entry_error_behavior, |input, b| {
            input.entry_error_behavior(b.0)
        })
        .when_some(p.disabled_message, DateInput::disabled_message)
        .into_any_element())
}

/// A preset, whose `range` the web side's `getRange` returns.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PresetProps {
    label: String,
    range: DateRangeProps,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct DateRangeInputProps {
    label: String,
    value: Option<DateRangeProps>,
    min: Option<IsoDate>,
    max: Option<IsoDate>,
    #[serde(default)]
    date_constraints: Vec<DateConstraint>,
    max_range_span: Option<u32>,
    min_range_span: Option<u32>,
    #[serde(default)]
    presets: Vec<PresetProps>,
    number_of_months: Option<u8>,
    week_starts_on: Option<WeekStart>,
    placeholder: Option<String>,
    description: Option<String>,
    label_tooltip: Option<String>,
    #[serde(default)]
    size: Astryx<ElementSize>,
    status: Option<StatusProps>,
    status_variant: Option<Astryx<FieldStatusVariant>>,
    width: Option<f32>,
    #[serde(default)]
    is_disabled: bool,
    disabled_message: Option<String>,
    #[serde(default)]
    is_loading: bool,
    #[serde(default)]
    is_optional: bool,
    #[serde(default)]
    is_required: bool,
    #[serde(default)]
    is_label_hidden: bool,
    has_clear: Option<bool>,
}

pub(super) fn date_range_input(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: DateRangeInputProps = parse(props)?;
    let week_start = p.week_starts_on.map(|start| start.weekday()).transpose()?;
    let input = p
        .date_constraints
        .into_iter()
        .fold(DateRangeInput::new(id, p.label), |input, constraint| {
            input.date_constraint(move |date| constraint.accepts(*date))
        });
    Ok(input
        .value(p.value.map(|range| range.range()))
        .min(p.min.map(|date| date.0))
        .max(p.max.map(|date| date.0))
        .presets(
            p.presets
                .into_iter()
                .map(|preset| DateRangePreset::new(preset.label, preset.range.range())),
        )
        .size(p.size.0)
        .disabled(p.is_disabled)
        .loading(p.is_loading)
        .optional(p.is_optional)
        .required(p.is_required)
        .label_hidden(p.is_label_hidden)
        .when_some(p.has_clear, DateRangeInput::has_clear)
        .when_some(p.max_range_span, DateRangeInput::max_range_span)
        .when_some(p.min_range_span, DateRangeInput::min_range_span)
        .when_some(p.number_of_months, DateRangeInput::months)
        .when_some(week_start, DateRangeInput::week_starts_on)
        .when_some(p.placeholder, DateRangeInput::placeholder)
        .when_some(p.description, DateRangeInput::description)
        .when_some(p.label_tooltip, DateRangeInput::label_tooltip)
        .when_some(p.width, |input, width| input.width(px(width)))
        .when_some(p.status, |input, status| input.status(status.status()))
        .when_some(p.status_variant, |input, v| input.status_variant(v.0))
        .when_some(p.disabled_message, DateRangeInput::disabled_message)
        .into_any_element())
}

/// An Astryx `ISOTimeString` ("14:30", "14:30:15").
#[derive(Clone, Copy)]
pub(super) struct IsoTime(pub(super) Time);

impl<'de> Deserialize<'de> for IsoTime {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse().map(Self).map_err(D::Error::custom)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct TimeInputProps {
    label: String,
    value: Option<IsoTime>,
    min: Option<IsoTime>,
    max: Option<IsoTime>,
    hour_format: Option<Astryx<HourFormat>>,
    #[serde(default)]
    has_seconds: bool,
    increment: Option<u32>,
    placeholder: Option<String>,
    description: Option<String>,
    label_tooltip: Option<String>,
    #[serde(default)]
    size: Astryx<ElementSize>,
    status: Option<StatusProps>,
    status_variant: Option<Astryx<FieldStatusVariant>>,
    entry_error_behavior: Option<Astryx<EntryErrorBehavior>>,
    width: Option<f32>,
    #[serde(default)]
    is_disabled: bool,
    disabled_message: Option<String>,
    #[serde(default)]
    is_loading: bool,
    #[serde(default)]
    is_optional: bool,
    #[serde(default)]
    is_required: bool,
    #[serde(default)]
    is_label_hidden: bool,
    #[serde(default)]
    has_clear: bool,
}

pub(super) fn time_input(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: TimeInputProps = parse(props)?;
    Ok(TimeInput::new(id, p.label)
        .value(p.value.map(|time| time.0))
        .min(p.min.map(|time| time.0))
        .max(p.max.map(|time| time.0))
        .has_seconds(p.has_seconds)
        .size(p.size.0)
        .disabled(p.is_disabled)
        .loading(p.is_loading)
        .optional(p.is_optional)
        .required(p.is_required)
        .label_hidden(p.is_label_hidden)
        .has_clear(p.has_clear)
        .when_some(p.hour_format, |input, format| input.hour_format(format.0))
        .when_some(p.increment, TimeInput::increment)
        .when_some(p.placeholder, TimeInput::placeholder)
        .when_some(p.description, TimeInput::description)
        .when_some(p.label_tooltip, TimeInput::label_tooltip)
        .when_some(p.width, |input, width| input.width(px(width)))
        .when_some(p.status, |input, status| input.status(status.status()))
        .when_some(p.status_variant, |input, v| input.status_variant(v.0))
        .when_some(p.entry_error_behavior, |input, b| {
            input.entry_error_behavior(b.0)
        })
        .when_some(p.disabled_message, TimeInput::disabled_message)
        .into_any_element())
}

/// An Astryx `ISODateTimeString` ("2026-03-21T14:30").
#[derive(Clone, Copy)]
struct IsoDateTime(DateTime);

impl<'de> Deserialize<'de> for IsoDateTime {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        text.parse().map(Self).map_err(D::Error::custom)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct DateTimeInputProps {
    label: String,
    value: Option<IsoDateTime>,
    min: Option<IsoDateTime>,
    max: Option<IsoDateTime>,
    #[serde(default)]
    date_constraints: Vec<DateConstraint>,
    number_of_months: Option<u8>,
    week_starts_on: Option<WeekStart>,
    hour_format: Option<Astryx<HourFormat>>,
    #[serde(default)]
    has_seconds: bool,
    time_increment: Option<u32>,
    time_option_interval: Option<u32>,
    placeholder: Option<String>,
    time_placeholder: Option<String>,
    time_label: Option<String>,
    description: Option<String>,
    label_tooltip: Option<String>,
    #[serde(default)]
    size: Astryx<ElementSize>,
    status: Option<StatusProps>,
    entry_error_behavior: Option<Astryx<EntryErrorBehavior>>,
    width: Option<f32>,
    #[serde(default)]
    is_disabled: bool,
    disabled_message: Option<String>,
    #[serde(default)]
    is_loading: bool,
    #[serde(default)]
    is_optional: bool,
    #[serde(default)]
    is_required: bool,
    #[serde(default)]
    is_label_hidden: bool,
    #[serde(default)]
    has_clear: bool,
}

pub(super) fn date_time_input(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: DateTimeInputProps = parse(props)?;
    let week_start = p.week_starts_on.map(|start| start.weekday()).transpose()?;
    let input = p
        .date_constraints
        .into_iter()
        .fold(DateTimeInput::new(id, p.label), |input, constraint| {
            input.date_constraint(move |date| constraint.accepts(*date))
        });
    Ok(input
        .value(p.value.map(|at| at.0))
        .min(p.min.map(|at| at.0))
        .max(p.max.map(|at| at.0))
        .has_seconds(p.has_seconds)
        .size(p.size.0)
        .disabled(p.is_disabled)
        .loading(p.is_loading)
        .optional(p.is_optional)
        .required(p.is_required)
        .label_hidden(p.is_label_hidden)
        .has_clear(p.has_clear)
        .when_some(p.number_of_months, DateTimeInput::months)
        .when_some(week_start, DateTimeInput::week_starts_on)
        .when_some(p.hour_format, |input, format| input.hour_format(format.0))
        .when_some(p.time_increment, DateTimeInput::time_increment)
        .when_some(p.time_option_interval, DateTimeInput::time_option_interval)
        .when_some(p.placeholder, DateTimeInput::placeholder)
        .when_some(p.time_placeholder, DateTimeInput::time_placeholder)
        .when_some(p.time_label, DateTimeInput::time_label)
        .when_some(p.description, DateTimeInput::description)
        .when_some(p.label_tooltip, DateTimeInput::label_tooltip)
        .when_some(p.width, |input, width| input.width(px(width)))
        .when_some(p.status, |input, status| input.status(status.status()))
        .when_some(p.entry_error_behavior, |input, b| {
            input.entry_error_behavior(b.0)
        })
        .when_some(p.disabled_message, DateTimeInput::disabled_message)
        .into_any_element())
}
