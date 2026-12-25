//! The rows a `PowerSearch` suggests for a text, as Astryx's
//! `PowerSearch/usePowerSearchSource.ts` and `valueOnlyMatches.ts`.

use std::{collections::HashSet, time::Duration};

use gpui::{App, SharedString};
use icu_normalizer::{ComposingNormalizerBorrowed, DecomposingNormalizerBorrowed};
use regex::Regex;
use unicode_segmentation::UnicodeSegmentation as _;

use super::{
    super::{SearchSource, SearchableItem},
    config::{
        PowerSearchConfig, PowerSearchEntity, PowerSearchField, PowerSearchInput,
        PowerSearchOperator, PowerSearchOption, PowerSearchValue,
    },
};
use crate::i18n::translate;

/// How many characters a value typed without its field takes to be looked
/// for.
const VALUE_ONLY_MIN_LENGTH: usize = 2;
/// How many rows a field gets for such a value, before "More".
const VALUE_ONLY_ROWS: usize = 3;
/// How long typing pauses before sources are asked for such a value.
pub(super) const VALUE_ONLY_DELAY: Duration = Duration::from_millis(150);

/// One suggestion, and the filter picking it starts or adds.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Row {
    pub(super) id: SharedString,
    pub(super) label: SharedString,
    pub(super) field: SharedString,
    pub(super) operator: Option<SharedString>,
    /// What the filter picking it adds compares with.
    pub(super) value: Option<PowerSearchValue>,
    /// The text its editor opens with.
    pub(super) opening_query: Option<SharedString>,
    pub(super) group: Option<SharedString>,
}

impl Row {
    fn new(
        id: impl Into<SharedString>,
        label: impl Into<SharedString>,
        field: &PowerSearchField,
        operator: Option<&PowerSearchOperator>,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            field: field.key.clone(),
            operator: operator.map(|operator| operator.key.clone()),
            value: None,
            opening_query: None,
            group: None,
        }
    }

    fn valued(self, value: PowerSearchValue) -> Self {
        Self {
            value: Some(value),
            ..self
        }
    }

    pub(super) fn item(&self) -> SearchableItem {
        let item = SearchableItem::new(self.id.clone(), self.label.clone());
        match &self.group {
            Some(group) => item.group(group.clone()),
            None => item,
        }
    }
}

/// Every field, to start a filter from.
pub(super) fn field_rows(config: &PowerSearchConfig) -> Vec<Row> {
    let fields = config.fields.iter();
    fields
        .map(|field| Row {
            group: field.group.clone(),
            ..Row::new(
                field.key.clone(),
                field.label.clone(),
                field,
                field.starting_operator(),
            )
        })
        .collect()
}

/// The text after `prefix`, which `lower` starts with, as `query` has it.
fn remainder<'a>(query: &'a str, lower: &str, prefix: &str) -> Option<&'a str> {
    lower.strip_prefix(prefix).filter(|rest| !rest.is_empty())?;
    let start = query.trim_start();
    let at = start.char_indices().nth(prefix.chars().count());
    at.map(|(at, _)| &start[at..])
}

/// The filters `operator` makes of a typed value, with how each reads.
fn typed_values(operator: &PowerSearchOperator, text: &str) -> Vec<(String, PowerSearchValue)> {
    let matching = |options: &[PowerSearchOption]| -> Vec<PowerSearchOption> {
        let lower = text.to_lowercase();
        let options = options.iter();
        options
            .filter(|option| option.label.to_lowercase().contains(&lower))
            .cloned()
            .collect()
    };
    let shared = SharedString::from(text.to_owned());
    match &operator.input {
        PowerSearchInput::String { .. } => {
            vec![(format!("\"{text}\""), PowerSearchValue::String(shared))]
        }
        PowerSearchInput::StringList { .. } => {
            let value = PowerSearchValue::StringList(vec![shared]);
            vec![(format!("\"{text}\""), value)]
        }
        PowerSearchInput::Enum(options) => matching(options)
            .into_iter()
            .map(|o| (o.label.to_string(), PowerSearchValue::Enum(o.value)))
            .collect(),
        PowerSearchInput::EnumList(options) => matching(options)
            .into_iter()
            .map(|o| {
                (
                    o.label.to_string(),
                    PowerSearchValue::EnumList(vec![o.value]),
                )
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// What `query` suggests by the fields' names, at most `max` rows, and
/// whether they start with the one that searches the text itself.
pub(super) fn typed_rows(
    config: &PowerSearchConfig,
    query: &str,
    max: usize,
    cx: &App,
) -> (Vec<Row>, bool) {
    let lower = query.trim().to_lowercase();
    let mut rows: Vec<Row> = Vec::new();
    let mut seen = HashSet::new();
    let mut add = |rows: &mut Vec<Row>, row: Row| {
        if seen.insert(row.id.clone()) {
            rows.push(row);
        }
    };
    let mut is_exact = false;
    for field in &config.fields {
        let label = field.label.to_lowercase();
        is_exact |= label == lower;
        let hidden = field
            .min_query_length
            .is_some_and(|min| lower.chars().count() < min);
        let mut aliases = field.aliases.iter();
        if !hidden
            && (label.contains(&lower)
                || aliases.any(|alias| alias.to_lowercase().contains(&lower)))
        {
            let start = field.starting_operator();
            let row = Row::new(field.key.clone(), field.label.clone(), field, start);
            add(&mut rows, row);
        }
        for operator in &field.operators {
            let label = format!("{} {}", field.label, operator.label(cx));
            let folded = label.to_lowercase();
            is_exact |= folded == lower;
            if !hidden && folded.contains(&lower) {
                let id = format!("{}:{}", field.key, operator.key);
                add(&mut rows, Row::new(id, label, field, Some(operator)));
            }
        }
    }
    for field in config.fields.iter().filter(|field| field.matches_values) {
        let value_rows = |operator: &PowerSearchOperator, text: &str| -> Vec<Row> {
            let compares = operator.label(cx);
            let values = typed_values(operator, text).into_iter();
            values
                .map(|(shown, value)| {
                    let named = shown.trim_matches('"');
                    let id = format!("{}:{}:value:{named}", field.key, operator.key);
                    let label = format!("{} {compares} {shown}", field.label);
                    Row::new(id, label, field, Some(operator)).valued(value)
                })
                .collect()
        };
        let label = field.label.to_lowercase();
        let mut names_operator = false;
        for operator in &field.operators {
            let prefix = format!("{label} {} ", operator.label(cx).to_lowercase());
            if let Some(text) = remainder(query, &lower, &prefix) {
                let found = value_rows(operator, text);
                names_operator |= !found.is_empty();
                found.into_iter().for_each(|row| add(&mut rows, row));
            }
        }
        let prefix = format!("{label} ");
        let text = remainder(query, &lower, &prefix).filter(|_| !names_operator);
        if let Some(text) = text {
            // It may be the start of an operator's name.
            let rest = &lower[prefix.len()..];
            let names_one = |o: &PowerSearchOperator| o.label(cx).to_lowercase().starts_with(rest);
            if !field.operators.iter().any(names_one) {
                for operator in &field.operators {
                    let found = value_rows(operator, text);
                    found.into_iter().for_each(|row| add(&mut rows, row));
                }
            }
        }
    }
    let content = config.content_field.as_ref().filter(|_| !is_exact);
    let content = content.and_then(|key| {
        let field = config.field(key)?;
        Some((field, field.starting_operator()?))
    });
    if let Some((field, operator)) = content {
        let text = SharedString::from(query.to_owned());
        let id = format!("\0content:{query}");
        let row = Row::new(id, format!("\"{query}\""), field, Some(operator));
        rows.insert(0, row.valued(PowerSearchValue::String(text)));
    }
    rows.truncate(max);
    (rows, content.is_some())
}

/// `text` in one comparable form: lower case, without accents or strokes
/// (`foldForTypeahead` in Astryx's `utils/typeaheadMatch.ts`).
fn fold(text: &str) -> String {
    let bare: String = DecomposingNormalizerBorrowed::new_nfd()
        .normalize_iter(text.chars())
        .filter(|c| !matches!(c, '\u{300}'..='\u{36f}'))
        .map(|c| match c {
            'đ' => 'd',
            'Đ' => 'D',
            'ł' => 'l',
            'Ł' => 'L',
            'ø' => 'o',
            'Ø' => 'O',
            'ħ' => 'h',
            'Ħ' => 'H',
            'ŧ' => 't',
            'Ŧ' => 'T',
            'ƀ' => 'b',
            'Ƀ' => 'B',
            'ı' => 'i',
            _ => c,
        })
        .collect();
    ComposingNormalizerBorrowed::new_nfc()
        .normalize(&bare)
        .to_lowercase()
}

/// The `options` that read `text`, then those that start with it, then those
/// with another word that does.
fn matching_options<'a>(
    options: &'a [PowerSearchOption],
    text: &str,
) -> Vec<&'a PowerSearchOption> {
    let text = fold(text);
    let word = format!(r"[\s\p{{P}}]{}", regex::escape(&text));
    let Some(word) = Regex::new(&word).ok().filter(|_| !text.is_empty()) else {
        return Vec::new();
    };
    let mut ranked: Vec<_> = options
        .iter()
        .filter_map(|option| {
            let label = fold(option.label.trim());
            let rank = if label == text {
                0
            } else if label.starts_with(&text) {
                1
            } else if word.is_match(&label) {
                2
            } else {
                return None;
            };
            Some((rank, option))
        })
        .collect();
    ranked.sort_by_key(|(rank, _)| *rank);
    ranked.into_iter().map(|(_, option)| option).collect()
}

/// What one operator suggests for a value typed without its field.
struct OperatorPlan {
    operator: PowerSearchOperator,
    /// Whether the text itself is a value.
    has_text: bool,
    options: Vec<PowerSearchOption>,
    /// Which of the plan's sources it takes values from.
    source: Option<usize>,
}

/// What one field suggests for a value typed without it.
pub(super) struct FieldPlan {
    field: PowerSearchField,
    operators: Vec<OperatorPlan>,
}

impl FieldPlan {
    /// The sources its rows wait for.
    pub(super) fn sources(&self) -> impl Iterator<Item = usize> {
        self.operators.iter().filter_map(|plan| plan.source)
    }

    /// Its rows for `query`, once `answers` holds what its sources found.
    pub(super) fn rows(
        &self,
        query: &str,
        answers: &[Vec<SearchableItem>],
        max_items: usize,
        cx: &App,
    ) -> Vec<Row> {
        let field = &self.field;
        let mut rows = Vec::new();
        for plan in &self.operators {
            let operator = &plan.operator;
            let compares = operator.label(cx);
            let mut add = |message: &str, id: &str, shown: SharedString, value| {
                let args = [
                    ("field", field.label.clone().into()),
                    ("operator", compares.clone().into()),
                    ("value", shown.into()),
                ];
                let label = translate(cx, message, &args);
                let id = format!("\0value:{}:{}:{id}", field.key, operator.key);
                rows.push(Row::new(id, label, field, Some(operator)).valued(value));
            };
            let is_list = matches!(operator.input, PowerSearchInput::StringList { .. });
            let text_value = |text: SharedString| {
                if is_list {
                    PowerSearchValue::StringList(vec![text])
                } else {
                    PowerSearchValue::String(text)
                }
            };
            if plan.has_text {
                let text = SharedString::from(query.to_owned());
                let message = "@astryx.powersearch.valueOnlyMatch.text";
                add(message, "text", text.clone(), text_value(text));
            }
            let message = "@astryx.powersearch.valueOnlyMatch.value";
            for option in &plan.options {
                let value = option.value.clone();
                let id = format!("value:{value}");
                let value = match operator.input {
                    PowerSearchInput::EnumList(_) => PowerSearchValue::EnumList(vec![value]),
                    _ => PowerSearchValue::Enum(value),
                };
                add(message, &id, option.label.clone(), value);
            }
            let found = plan.source.and_then(|source| answers.get(source));
            for item in found.into_iter().flatten().take(max_items) {
                let value = match operator.input {
                    PowerSearchInput::EntityList { .. } => {
                        PowerSearchValue::EntityList(vec![PowerSearchEntity::of(item)])
                    }
                    _ => text_value(item.label.clone()),
                };
                add(
                    message,
                    &format!("item:{}", item.id),
                    item.label.clone(),
                    value,
                );
            }
        }
        if let Some(hidden) = rows.get(VALUE_ONLY_ROWS) {
            let text = SharedString::from(query.trim().to_owned());
            let args = [
                ("field", field.label.clone().into()),
                ("text", text.clone().into()),
            ];
            let more = Row {
                id: format!("\0value:{}:more", field.key).into(),
                label: translate(cx, "@astryx.powersearch.valueOnlyMatch.more", &args),
                value: None,
                opening_query: Some(text),
                ..hidden.clone()
            };
            rows.truncate(VALUE_ONLY_ROWS);
            rows.push(more);
        }
        rows
    }
}

/// What the fields suggest for a value typed without its field: those that
/// know at once, then those that ask a source, and the sources asked.
#[derive(Default)]
pub(super) struct ValueOnlyPlan {
    pub(super) fields: Vec<FieldPlan>,
    pub(super) sources: Vec<SearchSource>,
}

pub(super) fn value_only_plan(
    config: &PowerSearchConfig,
    query: &str,
    has_content_row: bool,
) -> ValueOnlyPlan {
    let text = query.trim();
    let lower = text.to_lowercase();
    let names_field = |field: &PowerSearchField| {
        let label = field.label.to_lowercase();
        lower == label || lower.starts_with(&format!("{label} "))
    };
    let mut plan = ValueOnlyPlan::default();
    if text.is_empty() || config.fields.iter().any(names_field) {
        return plan;
    }
    let content = config.content_field.as_ref().filter(|_| has_content_row);
    let length = text.graphemes(true).count();
    for field in config.fields.iter().filter(|field| {
        field.matches_values && length >= field.min_query_length.unwrap_or(VALUE_ONLY_MIN_LENGTH)
    }) {
        let searched = field.starting_operator().map(|operator| &operator.key);
        let mut operators = Vec::new();
        for operator in field.operators.iter().filter(|o| o.matches_value_only) {
            // The row of the text itself says it already.
            if content == Some(&field.key) && searched == Some(&operator.key) {
                continue;
            }
            let (mut has_text, mut options, mut source) = (false, Vec::new(), None);
            match &operator.input {
                PowerSearchInput::String { source: from } => {
                    has_text = from.is_none();
                    source = from.as_ref();
                }
                PowerSearchInput::StringList {
                    source: from,
                    has_create,
                } => {
                    has_text = from.is_none() || *has_create;
                    source = from.as_ref();
                }
                PowerSearchInput::EntityList { source: from, .. } => source = Some(from),
                PowerSearchInput::Enum(all) | PowerSearchInput::EnumList(all) => {
                    options = matching_options(all, text).into_iter().cloned().collect();
                }
                _ => {}
            }
            let source = source.map(|source| {
                let sources = &mut plan.sources;
                let known = sources.iter().position(|known| known.is_same(source));
                known.unwrap_or_else(|| {
                    sources.push(source.clone());
                    sources.len() - 1
                })
            });
            if has_text || !options.is_empty() || source.is_some() {
                operators.push(OperatorPlan {
                    operator: operator.clone(),
                    has_text,
                    options,
                    source,
                });
            }
        }
        if !operators.is_empty() {
            let field = field.clone();
            plan.fields.push(FieldPlan { field, operators });
        }
    }
    plan.fields
        .sort_by_key(|field| field.sources().next().is_some());
    plan
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;

    fn config() -> PowerSearchConfig {
        PowerSearchConfig::new([
            PowerSearchField::string("title", "Title"),
            PowerSearchField::options("status", "Status", [("open", "Open"), ("done", "All done")])
                .aliases(["state"]),
            PowerSearchField::number("size", "Size").min_query_length(3),
        ])
    }

    fn labels(rows: &[Row]) -> Vec<&str> {
        rows.iter().map(|row| row.label.as_ref()).collect()
    }

    fn typed(config: &PowerSearchConfig, query: &str, cx: &App) -> Vec<String> {
        let rows = typed_rows(config, query, 10, cx).0;
        labels(&rows).into_iter().map(str::to_owned).collect()
    }

    #[gpui::test]
    fn fields_match_by_name_alias_and_operator(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let config = config();
            let found = typed(&config, "state", cx);
            assert_eq!(found, ["Status"]);
            let found = typed(&config, " STATUS is", cx);
            assert_eq!(
                found,
                [
                    "Status is",
                    "Status is not",
                    "Status is any of",
                    "Status is none of"
                ]
            );
            assert!(!typed(&config, "si", cx).contains(&"Size".to_owned()));
            assert!(typed(&config, "siz", cx).contains(&"Size".to_owned()));
        });
    }

    #[gpui::test]
    fn a_value_follows_its_field_and_operator(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let config = config();
            assert_eq!(
                typed(&config, "status is not op", cx),
                ["Status is not Open"]
            );
            assert_eq!(
                typed(&config, "status open", cx),
                [
                    "Status is Open",
                    "Status is not Open",
                    "Status is any of Open",
                    "Status is none of Open"
                ]
            );
            // The value keeps its case.
            let (rows, _) = typed_rows(&config, "title contains Big Fix", 10, cx);
            assert_eq!(labels(&rows), ["Title contains \"Big Fix\""]);
            assert_eq!(
                rows[0].value,
                Some(PowerSearchValue::String("Big Fix".into()))
            );
            let quiet = PowerSearchConfig::new([
                PowerSearchField::string("title", "Title").value_match(false)
            ]);
            assert!(typed(&quiet, "title contains x", cx).is_empty());
        });
    }

    #[gpui::test]
    fn the_text_itself_comes_first(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let config = config().content_search_field("title");
            let (rows, has_content) = typed_rows(&config, "stat", 2, cx);
            assert_eq!(labels(&rows), ["\"stat\"", "Status"]);
            assert!(has_content);
            assert!(!typed_rows(&config, "status", 9, cx).1);
        });
    }

    fn value_only(config: &PowerSearchConfig, query: &str, cx: &App) -> Vec<String> {
        let plan = value_only_plan(config, query, false);
        let rows = plan.fields.iter().flat_map(|f| f.rows(query, &[], 10, cx));
        rows.map(|row| row.label.to_string()).collect()
    }

    #[gpui::test]
    fn a_value_alone_finds_its_field(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let options = [
                ("a", "Done"),
                ("b", "Not done"),
                ("c", "Undone"),
                ("d", "Dónal"),
                ("e", "Well-done"),
            ];
            let config = PowerSearchConfig::new([
                PowerSearchField::options("status", "Status", options).value_only_match(["is"]),
                PowerSearchField::string("title", "Title").value_only_match(["contains"]),
            ]);
            assert_eq!(
                value_only(&config, "done", cx),
                [
                    "Status is Done",
                    "Status is Not done",
                    "Status is Well-done",
                    "Title contains \"done\"",
                ]
            );
            assert_eq!(
                value_only(&config, "don", cx),
                [
                    "Status is Done",
                    "Status is Dónal",
                    "Status is Not done",
                    "More Status matching 'don'",
                    "Title contains \"don\"",
                ]
            );
            assert!(value_only(&config, "d", cx).is_empty());
            assert!(value_only(&config, "status done", cx).is_empty());
        });
    }

    #[gpui::test]
    fn a_source_is_asked_once(cx: &mut TestAppContext) {
        cx.update(|cx| {
            let people = SearchSource::new([SearchableItem::new("ada", "Ada")]);
            let entities = || PowerSearchInput::entities(people.clone());
            let field = |key: &'static str| {
                let is = PowerSearchOperator::new("is", "is", entities());
                PowerSearchField::new(key, key, [is.value_only_match(true)])
            };
            let config = PowerSearchConfig::new([
                field("author"),
                field("owner"),
                PowerSearchField::string("title", "Title").value_only_match(["is"]),
            ]);
            let plan = value_only_plan(&config, "ada", false);
            assert_eq!(plan.sources.len(), 1);
            let order: Vec<_> = plan.fields.iter().map(|f| f.field.key.as_ref()).collect();
            assert_eq!(order, ["title", "author", "owner"]);
            let answers = [vec![SearchableItem::new("ada", "Ada").photo("ada.png")]];
            let rows = plan.fields[1].rows("ada", &answers, 10, cx);
            assert_eq!(labels(&rows), ["author is Ada"]);
            let ada = PowerSearchEntity::new("ada", "Ada").photo("ada.png");
            assert_eq!(rows[0].value, Some(PowerSearchValue::EntityList(vec![ada])));
        });
    }
}
