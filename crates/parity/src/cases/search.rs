//! Command palettes, typeaheads, tokenizers and power search.

use serde::Deserialize;
use serde_json::{Map, Value};

use gpui_asterism::{
    AnyElement, CommandPalette, CommandPaletteEmpty, CommandPaletteFooter, CommandPaletteGroup,
    CommandPaletteInput, CommandPaletteItem, CommandPaletteList, Date, ElementId, ElementSize,
    FieldStatusVariant, IntoElement, ParentElement as _, PowerSearch, PowerSearchConfig,
    PowerSearchDateUnit, PowerSearchDay, PowerSearchEntity, PowerSearchField, PowerSearchFilter,
    PowerSearchInput, PowerSearchNumbers, PowerSearchOperator, PowerSearchOption,
    PowerSearchRelativeDate, PowerSearchResultCount, PowerSearchValue, SearchSource,
    SearchableItem, Styled as _, Tokenizer, TokenizerOverflowBehavior, Typeahead, TypeaheadItem,
    prelude::FluentBuilder as _, px,
};

use super::{
    Astryx, Children, ElementProp,
    dates::IsoTime,
    parse,
    values::{StatusProps, WidthStyle, epoch_millis},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct CommandPaletteProps {
    is_open: bool,
    /// Astryx requires a handler; the harness passes a no-op for `true`.
    on_open_change: Option<bool>,
    search_source: SearchSourceProp,
    input: Option<ElementProp>,
    footer: Option<ElementProp>,
    /// What `renderItem` draws, by item id.
    render_item: Option<Map<String, Value>>,
    empty_search_text: Option<String>,
    empty_bootstrap_text: Option<String>,
    value: Option<String>,
    label: Option<String>,
    width: Option<f32>,
    max_height: Option<f32>,
    #[serde(default)]
    is_inline: bool,
}

/// Astryx's `SearchSource`, written as the items it finds, or as one that
/// never answers.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct SearchSourceProp {
    items: Vec<SearchItemProp>,
    #[serde(default)]
    is_pending: bool,
}

impl SearchSourceProp {
    pub(super) fn build(self) -> SearchSource {
        if self.is_pending {
            return SearchSource::search(|_, _, cx| {
                gpui_asterism::AppContext::background_spawn(cx, std::future::pending())
            });
        }
        SearchSource::new(self.items.into_iter().map(SearchItemProp::build))
    }
}

impl SearchItemProp {
    fn build(self) -> SearchableItem {
        let found = SearchableItem::new(self.id, self.label).keywords(self.keywords);
        match self.group {
            Some(group) => found.group(group),
            None => found,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct TypeaheadProps {
    label: String,
    search_source: SearchSourceProp,
    value: Option<SearchItemProp>,
    placeholder: Option<String>,
    description: Option<String>,
    label_tooltip: Option<String>,
    size: Option<Astryx<ElementSize>>,
    status: Option<StatusProps>,
    status_variant: Option<Astryx<FieldStatusVariant>>,
    width: Option<f32>,
    #[serde(default)]
    is_disabled: bool,
    disabled_message: Option<String>,
    #[serde(default)]
    is_optional: bool,
    #[serde(default)]
    is_required: bool,
    #[serde(default)]
    is_label_hidden: bool,
    #[serde(default)]
    has_auto_focus: bool,
    start_icon: Option<String>,
    has_clear: Option<bool>,
    #[serde(default)]
    has_entries_on_focus: bool,
    max_menu_items: Option<usize>,
    min_query_length: Option<usize>,
    debounce_ms: Option<u64>,
    empty_search_text: Option<String>,
    /// What `renderItem` draws, by item id.
    render_item: Option<Map<String, Value>>,
}

pub(super) fn typeahead(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: TypeaheadProps = parse(props)?;
    let rows = p
        .render_item
        .map(|rows| search_rows(rows, &id))
        .transpose()?;
    let parent = id.clone();
    Ok(Typeahead::new(id, p.label, p.search_source.build())
        .value(p.value.map(SearchItemProp::build))
        .when_some(p.size, |field, size| field.size(size.0))
        .disabled(p.is_disabled)
        .optional(p.is_optional)
        .required(p.is_required)
        .label_hidden(p.is_label_hidden)
        .autofocus(p.has_auto_focus)
        .has_entries_on_focus(p.has_entries_on_focus)
        .when_some(p.placeholder, Typeahead::placeholder)
        .when_some(p.description, Typeahead::description)
        .when_some(p.label_tooltip, Typeahead::label_tooltip)
        .when_some(p.width, |field, width| field.width(px(width)))
        .when_some(p.status, |field, status| field.status(status.status()))
        .when_some(p.status_variant, |field, v| field.status_variant(v.0))
        .when_some(p.disabled_message, Typeahead::disabled_message)
        .when_some(p.start_icon, |field, name| field.start_icon_named(&name))
        .when_some(p.has_clear, Typeahead::has_clear)
        .when_some(p.max_menu_items, Typeahead::max_menu_items)
        .when_some(p.min_query_length, Typeahead::min_query_length)
        .when_some(p.debounce_ms, |field, ms| {
            field.debounce(std::time::Duration::from_millis(ms))
        })
        .when_some(p.empty_search_text, Typeahead::empty_search_text)
        .when_some(rows, |field, rows| {
            field.render_item(move |item, _, _| search_row(&rows, item, &parent))
        })
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct TypeaheadItemProps {
    item: SearchItemProp,
    icon: Option<ElementProp>,
    description: Option<String>,
    #[serde(default)]
    is_disabled: bool,
}

pub(super) fn typeahead_item(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: TypeaheadItemProps = parse(props)?;
    let icon = p.icon.map(|icon| icon.build(&id, "icon")).transpose()?;
    Ok(TypeaheadItem::new(&p.item.build())
        .disabled(p.is_disabled)
        .when_some(p.description, TypeaheadItem::description)
        .when_some(icon, TypeaheadItem::icon)
        .into_any_element())
}

/// A FileInput's `value`: its file's name, or a list of them.
#[derive(Deserialize)]
#[serde(untagged)]
pub(super) enum FilesProp {
    One(String),
    Several(Vec<String>),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct TokenizerProps {
    label: String,
    search_source: SearchSourceProp,
    value: Vec<SearchItemProp>,
    placeholder: Option<String>,
    description: Option<String>,
    label_tooltip: Option<String>,
    size: Option<Astryx<ElementSize>>,
    status: Option<StatusProps>,
    status_variant: Option<Astryx<FieldStatusVariant>>,
    width: Option<f32>,
    #[serde(default)]
    is_disabled: bool,
    disabled_message: Option<String>,
    #[serde(default)]
    is_optional: bool,
    #[serde(default)]
    is_required: bool,
    #[serde(default)]
    is_label_hidden: bool,
    #[serde(default)]
    has_auto_focus: bool,
    start_icon: Option<String>,
    end_content: Option<ElementProp>,
    #[serde(default)]
    has_clear: bool,
    #[serde(default)]
    has_create: bool,
    #[serde(default)]
    has_entries_on_focus: bool,
    max_entries: Option<usize>,
    max_menu_items: Option<usize>,
    menu_width: Option<f32>,
    min_query_length: Option<usize>,
    debounce_ms: Option<u64>,
    empty_search_text: Option<String>,
    token_overflow_behavior: Option<Astryx<TokenizerOverflowBehavior>>,
    /// What `renderItem` draws, by item id.
    render_item: Option<Map<String, Value>>,
    /// What `renderToken` draws, by item id.
    render_token: Option<Map<String, Value>>,
}

pub(super) fn tokenizer(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: TokenizerProps = parse(props)?;
    let drawn = |rows: Option<Map<String, Value>>| {
        rows.map(|rows| search_rows(rows, &id))
            .transpose()
            .map(|rows| rows.map(|rows| (rows, id.clone())))
    };
    let (rows, tokens) = (drawn(p.render_item)?, drawn(p.render_token)?);
    let end = p.end_content.map(|end| end.build(&id, "end")).transpose()?;
    Ok(Tokenizer::new(id, p.label, p.search_source.build())
        .value(p.value.into_iter().map(SearchItemProp::build))
        .when_some(p.size, |field, size| field.size(size.0))
        .disabled(p.is_disabled)
        .optional(p.is_optional)
        .required(p.is_required)
        .label_hidden(p.is_label_hidden)
        .autofocus(p.has_auto_focus)
        .has_clear(p.has_clear)
        .has_create(p.has_create)
        .has_entries_on_focus(p.has_entries_on_focus)
        .when_some(p.placeholder, Tokenizer::placeholder)
        .when_some(p.description, Tokenizer::description)
        .when_some(p.label_tooltip, Tokenizer::label_tooltip)
        .when_some(p.width, |field, width| field.width(px(width)))
        .when_some(p.status, |field, status| field.status(status.status()))
        .when_some(p.status_variant, |field, v| field.status_variant(v.0))
        .when_some(p.disabled_message, Tokenizer::disabled_message)
        .when_some(p.start_icon, |field, name| field.start_icon_named(&name))
        .when_some(end, Tokenizer::end_content)
        .when_some(p.max_entries, Tokenizer::max_entries)
        .when_some(p.max_menu_items, Tokenizer::max_menu_items)
        .when_some(p.menu_width, |field, width| field.menu_width(px(width)))
        .when_some(p.min_query_length, Tokenizer::min_query_length)
        .when_some(p.debounce_ms, |field, ms| {
            field.debounce(std::time::Duration::from_millis(ms))
        })
        .when_some(p.empty_search_text, Tokenizer::empty_search_text)
        .when_some(p.token_overflow_behavior, |field, v| {
            field.token_overflow_behavior(v.0)
        })
        .when_some(rows, |field, (rows, id)| {
            field.render_item(move |item, _, _| search_row(&rows, item, &id))
        })
        .when_some(tokens, |field, (tokens, id)| {
            field.render_token(move |item, _, _, _| search_row(&tokens, item, &id))
        })
        .into_any_element())
}

/// What a `renderItem` draws for each item, by its id.
type SearchRows = std::collections::HashMap<String, ElementProp>;

pub(super) fn search_rows(rows: Map<String, Value>, id: &ElementId) -> Result<SearchRows, String> {
    rows.into_iter()
        .map(|(item, row)| {
            let row = ElementProp::deserialize(row).map_err(|e| e.to_string())?;
            // Built once here to report a mistake in the case.
            row.build(id, &item)?;
            Ok((item, row))
        })
        .collect()
}

pub(super) fn search_row(rows: &SearchRows, item: &SearchableItem, id: &ElementId) -> AnyElement {
    rows.get(item.id().as_ref())
        .and_then(|row| row.build(id, item.id()).ok())
        .unwrap_or_else(|| item.label().clone().into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct PowerSearchProps {
    config: PowerSearchConfigProp,
    filters: Vec<PowerSearchFilterProp>,
    label: Option<String>,
    is_label_hidden: Option<bool>,
    placeholder: Option<String>,
    #[serde(default)]
    has_auto_focus: bool,
    has_clear: Option<bool>,
    #[serde(default)]
    is_read_only: bool,
    #[serde(default)]
    is_disabled: bool,
    disabled_message: Option<String>,
    status: Option<StatusProps>,
    status_variant: Option<Astryx<FieldStatusVariant>>,
    start_icon: Option<String>,
    max_token_length: Option<usize>,
    max_operator_menu_items: Option<usize>,
    max_search_results: Option<usize>,
    menu_width: Option<f32>,
    popover_save_button_label: Option<String>,
    #[serde(rename = "timezoneID")]
    timezone_id: Option<String>,
    end_content: Option<ElementProp>,
    result_count: Option<ResultCountProp>,
    size: Option<Astryx<ElementSize>>,
    token_overflow_behavior: Option<Astryx<TokenizerOverflowBehavior>>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum ResultCountProp {
    Count(usize),
    Text(String),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct PowerSearchConfigProp {
    /// Not shown anywhere.
    #[serde(rename = "name")]
    _name: String,
    fields: Vec<PowerSearchFieldProp>,
    content_search_field_key: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct PowerSearchFieldProp {
    key: String,
    label: String,
    operators: Vec<PowerSearchOperatorProp>,
    icon: Option<ElementProp>,
    default_operator: Option<String>,
    group: Option<String>,
    description: Option<String>,
    #[serde(default)]
    typeahead_aliases: Vec<String>,
    typeahead_min_query_length: Option<usize>,
    is_value_match_allowed: Option<bool>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct PowerSearchOperatorProp {
    key: String,
    label: Option<String>,
    i18n_key: Option<String>,
    value: PowerSearchInputProp,
    #[serde(default)]
    is_value_only_match_allowed: bool,
}

/// Astryx's `OperatorValue`.
#[derive(Deserialize)]
#[serde(
    tag = "type",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
enum PowerSearchInputProp {
    Empty,
    String {
        search_source: Option<SearchSourceProp>,
    },
    StringList {
        search_source: Option<SearchSourceProp>,
        is_arbitrary_string_allowed: Option<bool>,
    },
    Integer {
        min_value: Option<f64>,
        max_value: Option<f64>,
        units: Option<String>,
    },
    Float {
        min_value: Option<f64>,
        max_value: Option<f64>,
        units: Option<String>,
    },
    Time {
        min_value: Option<IsoTime>,
        max_value: Option<IsoTime>,
    },
    DateAbsolute {
        is_date_only: Option<bool>,
    },
    DateRelative {
        is_past_allowed: Option<bool>,
        is_future_allowed: Option<bool>,
    },
    DateRange,
    Enum {
        values: Vec<PowerSearchOptionProp>,
    },
    EnumList {
        values: Vec<PowerSearchOptionProp>,
    },
    EntityList {
        search_source: SearchSourceProp,
    },
    Nested,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PowerSearchOptionProp {
    value: String,
    label: String,
}

impl PowerSearchInputProp {
    fn build(self) -> PowerSearchInput {
        let numbers = |min, max, units: Option<String>| PowerSearchNumbers {
            min,
            max,
            units: units.map(Into::into),
        };
        let options = |values: Vec<PowerSearchOptionProp>| {
            values
                .into_iter()
                .map(|option| PowerSearchOption::new(option.value, option.label))
        };
        match self {
            Self::Empty => PowerSearchInput::Empty,
            Self::String { search_source } => PowerSearchInput::String {
                source: search_source.map(SearchSourceProp::build),
            },
            Self::StringList {
                search_source,
                is_arbitrary_string_allowed,
            } => PowerSearchInput::StringList {
                has_create: search_source.is_none() || is_arbitrary_string_allowed == Some(true),
                source: search_source.map(SearchSourceProp::build),
            },
            Self::Integer {
                min_value,
                max_value,
                units,
            } => PowerSearchInput::Integer(numbers(min_value, max_value, units)),
            Self::Float {
                min_value,
                max_value,
                units,
            } => PowerSearchInput::Float(numbers(min_value, max_value, units)),
            Self::Time {
                min_value,
                max_value,
            } => PowerSearchInput::Time {
                min: min_value.map(|time| time.0),
                max: max_value.map(|time| time.0),
            },
            Self::DateAbsolute {
                is_date_only: Some(false),
            } => PowerSearchInput::DateTime,
            Self::DateAbsolute { .. } => PowerSearchInput::Date,
            Self::DateRelative {
                is_past_allowed,
                is_future_allowed,
            } => PowerSearchInput::RelativeDate {
                has_past: is_past_allowed.unwrap_or(true),
                has_future: is_future_allowed.unwrap_or(true),
            },
            Self::DateRange => PowerSearchInput::DateRange,
            Self::Enum { values } => PowerSearchInput::one_of(options(values)),
            Self::EnumList { values } => PowerSearchInput::any_of(options(values)),
            Self::EntityList { search_source } => PowerSearchInput::entities(search_source.build()),
            Self::Nested => PowerSearchInput::Nested,
        }
    }
}

impl PowerSearchFieldProp {
    fn build(self, id: &ElementId) -> Result<PowerSearchField, String> {
        let operators = self
            .operators
            .into_iter()
            .map(|operator| {
                let input = operator.value.build();
                let built = match (operator.label, operator.i18n_key) {
                    (Some(label), None) => PowerSearchOperator::new(operator.key, label, input),
                    (None, Some(message)) => {
                        PowerSearchOperator::translated(operator.key, message, input)
                    }
                    _ => return Err(format!("{}: one of label and i18nKey", operator.key)),
                };
                Ok(built.value_only_match(operator.is_value_only_match_allowed))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let icon_id = ElementId::Name(format!("{id}-{}", self.key).into());
        let mut field = PowerSearchField::new(self.key, self.label, operators)
            .aliases(self.typeahead_aliases)
            .value_match(self.is_value_match_allowed.unwrap_or(true));
        if let Some(icon) = self.icon {
            // Built once here to report a mistake in the case.
            icon.build(&icon_id, "icon")?;
            field = field.icon(move || {
                let drawn = icon.build(&icon_id, "icon");
                drawn.unwrap_or_else(|_| gpui_asterism::Empty.into_any_element())
            });
        }
        if let Some(operator) = self.default_operator {
            field = field.default_operator(operator);
        }
        if let Some(group) = self.group {
            field = field.group(group);
        }
        if let Some(description) = self.description {
            field = field.description(description);
        }
        if let Some(length) = self.typeahead_min_query_length {
            field = field.min_query_length(length);
        }
        Ok(field)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct PowerSearchFilterProp {
    field: String,
    operator: String,
    value: PowerSearchValueProp,
    #[serde(default)]
    is_read_only: bool,
}

/// Astryx's `FilterValue`.
#[derive(Deserialize)]
#[serde(
    tag = "type",
    rename_all = "snake_case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
enum PowerSearchValueProp {
    Empty,
    String { value: String },
    StringList { value: Vec<String> },
    Integer { value: i64 },
    Float { value: f64 },
    Time { value: IsoTime },
    DateAbsolute { unix_seconds: i64 },
    DateRelative { value: String },
    DateRange { value: PowerSearchRangeProp },
    Enum { value: String },
    EnumList { value: Vec<String> },
    EntityList { value: Vec<PowerSearchEntityProp> },
    Nested { value: Vec<PowerSearchFilterProp> },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PowerSearchEntityProp {
    id: String,
    label: String,
    photo: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PowerSearchRangeProp {
    start: PowerSearchDayProp,
    end: PowerSearchDayProp,
}

/// Astryx's `DateTimeRangePart`.
#[derive(Deserialize)]
#[serde(
    tag = "type",
    rename_all = "UPPERCASE",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
enum PowerSearchDayProp {
    Now,
    Absolute { unix_seconds: i64 },
    Relative { back_value: u64, unit: String },
}

/// How the dates of a case's filters are read: Astryx writes them all as
/// instants, and its config says which stand for a day.
struct PowerSearchDates {
    zone: jiff::tz::TimeZone,
    /// The operators, by field, whose dates have a time.
    timed: Vec<(String, String)>,
}

impl PowerSearchDates {
    fn day(&self, unix_seconds: i64) -> Result<Date, String> {
        jiff::Timestamp::from_second(unix_seconds)
            .map(|at| self.zone.to_datetime(at).date())
            .map_err(|e| e.to_string())
    }

    fn range_day(&self, day: &PowerSearchDayProp) -> Result<PowerSearchDay, String> {
        Ok(match day {
            PowerSearchDayProp::Now => PowerSearchDay::Now,
            PowerSearchDayProp::Absolute { unix_seconds } => {
                PowerSearchDay::Date(self.day(*unix_seconds)?)
            }
            PowerSearchDayProp::Relative { back_value, unit } => {
                let seconds = match unit.as_str() {
                    "hour" => 3600,
                    "day" => 86_400,
                    "week" => 7 * 86_400,
                    _ => return Err(format!("unit {unit:?} is not mapped")),
                };
                PowerSearchDay::Ago(std::time::Duration::from_secs(back_value * seconds))
            }
        })
    }
}

/// Astryx's relative dates: `3d_ago`, `1w_from_now`.
fn relative_date(text: &str) -> Option<PowerSearchRelativeDate> {
    let (span, direction) = text.split_once('_')?;
    let (amount, unit) = span.split_at(span.len().checked_sub(1)?);
    let unit = match unit {
        "d" => PowerSearchDateUnit::Day,
        "w" => PowerSearchDateUnit::Week,
        "m" => PowerSearchDateUnit::Month,
        _ => return None,
    };
    let amount = amount.parse().ok()?;
    match direction {
        "ago" => Some(PowerSearchRelativeDate::ago(amount, unit)),
        "from_now" => Some(PowerSearchRelativeDate::from_now(amount, unit)),
        _ => None,
    }
}

impl PowerSearchFilterProp {
    fn build(self, dates: &PowerSearchDates) -> Result<PowerSearchFilter, String> {
        use PowerSearchValueProp as Prop;
        let texts = |texts: Vec<String>| texts.into_iter().map(Into::into).collect();
        let value = match self.value {
            Prop::Empty => PowerSearchValue::Empty,
            Prop::String { value } => PowerSearchValue::String(value.into()),
            Prop::StringList { value } => PowerSearchValue::StringList(texts(value)),
            Prop::Integer { value } => PowerSearchValue::Integer(value),
            Prop::Float { value } => PowerSearchValue::Float(value),
            Prop::Time { value } => PowerSearchValue::Time(value.0),
            Prop::DateAbsolute { unix_seconds } => {
                let is_timed = dates
                    .timed
                    .iter()
                    .any(|(field, operator)| *field == self.field && *operator == self.operator);
                if is_timed {
                    PowerSearchValue::DateTime(epoch_millis(unix_seconds * 1000))
                } else {
                    PowerSearchValue::Date(dates.day(unix_seconds)?)
                }
            }
            Prop::DateRelative { value } => PowerSearchValue::RelativeDate(
                relative_date(&value).ok_or_else(|| format!("relative date {value:?}"))?,
            ),
            Prop::DateRange { value } => PowerSearchValue::DateRange {
                start: dates.range_day(&value.start)?,
                end: dates.range_day(&value.end)?,
            },
            Prop::Enum { value } => PowerSearchValue::Enum(value.into()),
            Prop::EnumList { value } => PowerSearchValue::EnumList(texts(value)),
            Prop::EntityList { value } => PowerSearchValue::EntityList(
                value
                    .into_iter()
                    .map(|entity| {
                        let named = PowerSearchEntity::new(entity.id, entity.label);
                        match entity.photo {
                            Some(photo) => named.photo(photo),
                            None => named,
                        }
                    })
                    .collect(),
            ),
            Prop::Nested { value } => PowerSearchValue::Nested(
                value
                    .into_iter()
                    .map(|filter| filter.build(dates))
                    .collect::<Result<_, _>>()?,
            ),
        };
        Ok(PowerSearchFilter::new(self.field, self.operator, value).read_only(self.is_read_only))
    }
}

pub(super) fn power_search(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: PowerSearchProps = parse(props)?;
    let mut timed = Vec::new();
    for field in &p.config.fields {
        for operator in &field.operators {
            if let PowerSearchInputProp::DateAbsolute {
                is_date_only: Some(false),
            } = operator.value
            {
                timed.push((field.key.clone(), operator.key.clone()));
            }
        }
    }
    let zone = match &p.timezone_id {
        Some(zone) => jiff::tz::TimeZone::get(zone).map_err(|e| e.to_string())?,
        None => jiff::tz::TimeZone::UTC,
    };
    let dates = PowerSearchDates { zone, timed };
    let filters = p
        .filters
        .into_iter()
        .map(|filter| filter.build(&dates))
        .collect::<Result<Vec<_>, _>>()?;
    let fields = p
        .config
        .fields
        .into_iter()
        .map(|field| field.build(&id))
        .collect::<Result<Vec<_>, _>>()?;
    let config = match p.config.content_search_field_key {
        Some(key) => PowerSearchConfig::new(fields).content_search_field(key),
        None => PowerSearchConfig::new(fields),
    };
    let end = p.end_content.map(|end| end.build(&id, "end")).transpose()?;
    Ok(PowerSearch::new(id, config)
        .filters(filters)
        .autofocus(p.has_auto_focus)
        .read_only(p.is_read_only)
        .disabled(p.is_disabled)
        .when_some(p.label, PowerSearch::label)
        .when_some(p.is_label_hidden, PowerSearch::label_hidden)
        .when_some(p.placeholder, PowerSearch::placeholder)
        .when_some(p.has_clear, PowerSearch::has_clear)
        .when_some(p.disabled_message, PowerSearch::disabled_message)
        .when_some(p.status, |field, status| field.status(status.status()))
        .when_some(p.status_variant, |field, v| field.status_variant(v.0))
        .when_some(p.start_icon, |field, name| field.start_icon_named(&name))
        .when_some(p.max_token_length, PowerSearch::max_token_length)
        .when_some(
            p.max_operator_menu_items,
            PowerSearch::max_operator_menu_items,
        )
        .when_some(p.max_search_results, PowerSearch::max_search_results)
        .when_some(p.menu_width, |field, width| field.menu_width(px(width)))
        .when_some(p.popover_save_button_label, PowerSearch::save_button_label)
        .when_some(p.timezone_id, PowerSearch::timezone)
        .when_some(end, PowerSearch::end_content)
        .when_some(p.result_count, |field, count| match count {
            ResultCountProp::Count(count) => field.result_count(count),
            ResultCountProp::Text(text) => {
                field.result_count(PowerSearchResultCount::Text(text.into()))
            }
        })
        .when_some(p.size, |field, size| field.size(size.0))
        .when_some(p.token_overflow_behavior, |field, v| {
            field.token_overflow_behavior(v.0)
        })
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SearchItemProp {
    id: String,
    label: String,
    group: Option<String>,
    #[serde(default)]
    keywords: Vec<String>,
}

pub(super) fn command_palette(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: CommandPaletteProps = parse(props)?;
    let source = p.search_source.build();
    let input = p
        .input
        .map(|input| match input.component.as_str() {
            "CommandPaletteInput" => typed_command_palette_input(
                &input.props,
                ElementId::Name(format!("{id}-input").into()),
            ),
            other => Err(format!("input: {other} is no CommandPaletteInput")),
        })
        .transpose()?;
    let footer = p
        .footer
        .map(|footer| match footer.component.as_str() {
            "CommandPaletteFooter" => typed_command_palette_footer(
                &mut Children {
                    value: footer.children.as_ref(),
                    used: false,
                },
                &id,
            ),
            other => Err(format!("footer: {other} is no CommandPaletteFooter")),
        })
        .transpose()?;
    let rows = p
        .render_item
        .map(|rows| search_rows(rows, &id))
        .transpose()?;
    let parent = id.clone();
    Ok(CommandPalette::new(id, source)
        .open(p.is_open)
        .inline(p.is_inline)
        .when(p.on_open_change == Some(true), |palette| {
            palette.on_open_change(|_, _, _| {})
        })
        .when_some(input, CommandPalette::input)
        .when_some(footer, CommandPalette::footer)
        .when_some(rows, |palette, rows| {
            palette.render_item(move |item, _, _, _| search_row(&rows, item, &parent))
        })
        .when_some(p.empty_search_text, CommandPalette::empty_search_text)
        .when_some(p.empty_bootstrap_text, CommandPalette::empty_bootstrap_text)
        .when_some(p.value, CommandPalette::value)
        .when_some(p.label, CommandPalette::label)
        .when_some(p.width, |palette, width| palette.width(px(width)))
        .when_some(p.max_height, |palette, height| {
            palette.max_height(px(height))
        })
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct CommandPaletteInputProps {
    value: Option<String>,
    placeholder: Option<String>,
    label: Option<String>,
    has_auto_focus: Option<bool>,
    end_content: Option<ElementProp>,
    style: Option<WidthStyle>,
}

fn typed_command_palette_input(
    props: &Map<String, Value>,
    id: ElementId,
) -> Result<CommandPaletteInput, String> {
    let p: CommandPaletteInputProps = parse(props)?;
    let end = p.end_content.map(|e| e.build(&id, "end")).transpose()?;
    Ok(CommandPaletteInput::new(id)
        .when_some(p.value, CommandPaletteInput::value)
        .when_some(p.placeholder, CommandPaletteInput::placeholder)
        .when_some(p.label, CommandPaletteInput::label)
        .when_some(p.has_auto_focus, CommandPaletteInput::autofocus)
        .when_some(end, CommandPaletteInput::end_content)
        .when_some(p.style, |input, style| input.w(px(style.width))))
}

pub(super) fn command_palette_input(
    props: &Map<String, Value>,
    _: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    typed_command_palette_input(props, id).map(IntoElement::into_any_element)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CommandPaletteListProps {
    label: Option<String>,
}

pub(super) fn command_palette_list(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: CommandPaletteListProps = parse(props)?;
    Ok(CommandPaletteList::new(id.clone())
        .when_some(p.label, CommandPaletteList::label)
        .children(children.elements(&id)?)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CommandPaletteGroupProps {
    heading: String,
}

pub(super) fn command_palette_group(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: CommandPaletteGroupProps = parse(props)?;
    Ok(CommandPaletteGroup::new(p.heading)
        .children(children.elements(&id)?)
        .into_any_element())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct CommandPaletteItemProps {
    value: String,
    on_select: Option<bool>,
    #[serde(default)]
    is_highlighted: bool,
    #[serde(default)]
    is_selected: bool,
    #[serde(default)]
    is_disabled: bool,
}

pub(super) fn command_palette_item(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let p: CommandPaletteItemProps = parse(props)?;
    Ok(CommandPaletteItem::new(p.value)
        .highlighted(p.is_highlighted)
        .selected(p.is_selected)
        .disabled(p.is_disabled)
        .when(p.on_select == Some(true), |item| {
            item.on_select(|_, _, _| {})
        })
        .children(children.text_or_elements(&id)?)
        .into_any_element())
}

/// The props of a component whose mapping reads its children alone.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct NoProps {}

pub(super) fn command_palette_empty(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let NoProps {} = parse(props)?;
    Ok(CommandPaletteEmpty::new()
        .children(children.text_or_elements(&id)?)
        .into_any_element())
}

fn typed_command_palette_footer(
    children: &mut Children<'_>,
    id: &ElementId,
) -> Result<CommandPaletteFooter, String> {
    Ok(CommandPaletteFooter::new().children(children.text_or_elements(id)?))
}

pub(super) fn command_palette_footer(
    props: &Map<String, Value>,
    children: &mut Children<'_>,
    id: ElementId,
) -> Result<AnyElement, String> {
    let NoProps {} = parse(props)?;
    typed_command_palette_footer(children, &id).map(IntoElement::into_any_element)
}
