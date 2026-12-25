//! What a `PowerSearch` can filter by, and the filters it holds, as
//! Astryx's `PowerSearch/types.ts` and `usePowerSearchConfig.ts`.

use std::{
    fmt,
    rc::Rc,
    time::{Duration, SystemTime},
};

use gpui::{AnyElement, App, ElementId, IntoElement, SharedString, Window};
use jiff::civil::{Date, Time};

use super::super::{DateRange, SearchSource, SearchableItem, search_list::RenderItem};
use crate::i18n::translate;

/// The value of a [`PowerSearchFilter`], of the kind its operator takes
/// ([`PowerSearchInput`]).
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum PowerSearchValue {
    /// Of an operator that says it all, such as "is true".
    Empty,
    String(SharedString),
    StringList(Vec<SharedString>),
    Integer(i64),
    Float(f64),
    Time(Time),
    Date(Date),
    DateTime(SystemTime),
    RelativeDate(PowerSearchRelativeDate),
    DateRange {
        start: PowerSearchDay,
        end: PowerSearchDay,
    },
    /// The [value](PowerSearchOption::value) of an option.
    Enum(SharedString),
    EnumList(Vec<SharedString>),
    EntityList(Vec<PowerSearchEntity>),
    Custom(SharedString),
    /// The filters of a group.
    Nested(Vec<PowerSearchFilter>),
}

impl From<DateRange> for PowerSearchValue {
    fn from(range: DateRange) -> Self {
        Self::DateRange {
            start: PowerSearchDay::Date(range.start),
            end: PowerSearchDay::Date(range.end),
        }
    }
}

/// The first or last day of a [`PowerSearchValue::DateRange`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PowerSearchDay {
    /// The day it is.
    Now,
    Date(Date),
    /// The day it was that long ago.
    Ago(Duration),
}

/// A unit of a [`PowerSearchRelativeDate`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PowerSearchDateUnit {
    Day,
    Week,
    Month,
}

/// A date that moves with the day it is: "3 days ago".
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PowerSearchRelativeDate {
    pub amount: u32,
    pub unit: PowerSearchDateUnit,
    /// Whether it is ahead, rather than past.
    pub is_future: bool,
}

impl PowerSearchRelativeDate {
    /// `amount` units ago.
    pub fn ago(amount: u32, unit: PowerSearchDateUnit) -> Self {
        Self {
            amount,
            unit,
            is_future: false,
        }
    }

    /// `amount` units from now.
    pub fn from_now(amount: u32, unit: PowerSearchDateUnit) -> Self {
        Self {
            is_future: true,
            ..Self::ago(amount, unit)
        }
    }

    pub(super) fn label(self, cx: &App) -> SharedString {
        use PowerSearchDateUnit as Unit;
        let key = match (self.unit, self.is_future) {
            (Unit::Day, false) => "@astryx.powersearch.sheet.relativeDaysAgo",
            (Unit::Day, true) => "@astryx.powersearch.sheet.relativeDaysFromNow",
            (Unit::Week, false) => "@astryx.powersearch.sheet.relativeWeeksAgo",
            (Unit::Week, true) => "@astryx.powersearch.sheet.relativeWeeksFromNow",
            (Unit::Month, false) => "@astryx.powersearch.sheet.relativeMonthsAgo",
            (Unit::Month, true) => "@astryx.powersearch.sheet.relativeMonthsFromNow",
        };
        translate(cx, key, &[("count", i64::from(self.amount).into())])
    }
}

/// Someone or something an entity filter names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PowerSearchEntity {
    pub id: SharedString,
    pub label: SharedString,
    /// The picture its token shows when the filter names it alone: a URL or
    /// a path, as [`Avatar::src`](crate::Avatar::src).
    pub photo: Option<SharedString>,
}

impl PowerSearchEntity {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            photo: None,
        }
    }

    #[must_use]
    pub fn photo(mut self, photo: impl Into<SharedString>) -> Self {
        self.photo = Some(photo.into());
        self
    }

    pub(super) fn of(item: &SearchableItem) -> Self {
        Self {
            id: item.id.clone(),
            label: item.label.clone(),
            photo: item.photo.clone(),
        }
    }

    pub(super) fn item(&self) -> SearchableItem {
        let item = SearchableItem::new(self.id.clone(), self.label.clone());
        match &self.photo {
            Some(photo) => item.photo(photo.clone()),
            None => item,
        }
    }
}

/// One filter: a field, an operator of that field, and what it compares
/// with.
#[derive(Clone, Debug, PartialEq)]
pub struct PowerSearchFilter {
    /// The [key](PowerSearchField::key) of its field.
    pub field: SharedString,
    /// The [key](PowerSearchOperator::key) of its operator.
    pub operator: SharedString,
    pub value: PowerSearchValue,
    /// Whether a person can neither edit nor remove it.
    pub is_read_only: bool,
}

impl PowerSearchFilter {
    pub fn new(
        field: impl Into<SharedString>,
        operator: impl Into<SharedString>,
        value: impl Into<PowerSearchValue>,
    ) -> Self {
        Self {
            field: field.into(),
            operator: operator.into(),
            value: value.into(),
            is_read_only: false,
        }
    }

    /// Keeps a person from editing and removing it.
    #[must_use]
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.is_read_only = read_only;
        self
    }
}

/// One of the values an operator offers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PowerSearchOption {
    pub value: SharedString,
    pub label: SharedString,
}

impl PowerSearchOption {
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
        }
    }
}

impl<V: Into<SharedString>, L: Into<SharedString>> From<(V, L)> for PowerSearchOption {
    fn from((value, label): (V, L)) -> Self {
        Self::new(value, label)
    }
}

/// Which numbers an operator takes, and the unit shown after them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PowerSearchNumbers {
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub units: Option<SharedString>,
}

/// What an operator compares with, which decides the field its value is
/// entered in and the kind of [`PowerSearchValue`] it gives.
#[derive(Clone)]
#[non_exhaustive]
pub enum PowerSearchInput {
    /// Nothing: picking the operator adds the filter.
    Empty,
    /// A text, or one a source finds.
    String {
        source: Option<SearchSource>,
    },
    /// Several texts: any, those a source finds, or both.
    StringList {
        source: Option<SearchSource>,
        /// Whether a text its source does not find can be entered.
        has_create: bool,
    },
    Integer(PowerSearchNumbers),
    Float(PowerSearchNumbers),
    Time {
        min: Option<Time>,
        max: Option<Time>,
    },
    Date,
    /// A date and a time, in the [time
    /// zone](crate::PowerSearch::timezone) of the field.
    DateTime,
    /// A date such as "3 days ago".
    RelativeDate {
        has_past: bool,
        has_future: bool,
    },
    DateRange,
    /// One of these.
    Enum(Rc<[PowerSearchOption]>),
    /// Any of these.
    EnumList(Rc<[PowerSearchOption]>),
    /// People or things a source finds.
    EntityList {
        source: SearchSource,
        render_item: Option<PowerSearchRenderItem>,
    },
    /// A value of your own.
    Custom(PowerSearchCustomInput),
    /// Filters of the same fields, as a group.
    Nested,
}

/// Draws an item of an entity list ([`PowerSearchInput::entities`]).
#[derive(Clone)]
pub struct PowerSearchRenderItem(pub(super) RenderItem);

impl PowerSearchInput {
    /// Any text.
    pub fn string() -> Self {
        Self::String { source: None }
    }

    /// A text `source` finds.
    pub fn string_from(source: impl Into<SearchSource>) -> Self {
        Self::String {
            source: Some(source.into()),
        }
    }

    /// Any texts.
    pub fn string_list() -> Self {
        Self::StringList {
            source: None,
            has_create: true,
        }
    }

    /// Texts `source` finds.
    pub fn string_list_from(source: impl Into<SearchSource>) -> Self {
        Self::StringList {
            source: Some(source.into()),
            has_create: false,
        }
    }

    /// One of `options`.
    pub fn one_of<O: Into<PowerSearchOption>>(options: impl IntoIterator<Item = O>) -> Self {
        Self::Enum(options.into_iter().map(Into::into).collect())
    }

    /// Any of `options`.
    pub fn any_of<O: Into<PowerSearchOption>>(options: impl IntoIterator<Item = O>) -> Self {
        Self::EnumList(options.into_iter().map(Into::into).collect())
    }

    /// People or things `source` finds.
    pub fn entities(source: impl Into<SearchSource>) -> Self {
        Self::EntityList {
            source: source.into(),
            render_item: None,
        }
    }

    /// [`entities`](Self::entities) whose list draws each item with `render`,
    /// such as a [`TypeaheadItem`](crate::TypeaheadItem) with an avatar.
    pub fn entities_drawn<E: IntoElement>(
        source: impl Into<SearchSource>,
        render: impl Fn(&SearchableItem, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        let render: RenderItem =
            Rc::new(move |item, window, cx| render(item, window, cx).into_any_element());
        Self::EntityList {
            source: source.into(),
            render_item: Some(PowerSearchRenderItem(render)),
        }
    }

    /// Whether an operator of this kind takes a value the other's does.
    pub(super) fn is_same_kind(&self, other: &Self) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }
}

/// An input of your own for [`PowerSearchInput::Custom`], and how its values
/// read in a token. A value is a text in whatever form suits you.
#[derive(Clone)]
pub struct PowerSearchCustomInput {
    pub(super) render: RenderCustom,
    pub(super) describe: Rc<dyn Fn(&str) -> SharedString>,
}

type RenderCustom = Rc<dyn Fn(PowerSearchCustomField, &mut Window, &mut App) -> AnyElement>;
type Report = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

impl PowerSearchCustomInput {
    /// `render` draws the input; `describe` says what a value reads as.
    pub fn new<E: IntoElement>(
        render: impl Fn(PowerSearchCustomField, &mut Window, &mut App) -> E + 'static,
        describe: impl Fn(&str) -> SharedString + 'static,
    ) -> Self {
        Self {
            render: Rc::new(move |field, window, cx| render(field, window, cx).into_any_element()),
            describe: Rc::new(describe),
        }
    }
}

/// What a [`PowerSearchCustomInput`] is drawn from.
#[derive(Clone)]
#[non_exhaustive]
pub struct PowerSearchCustomField {
    /// An id for your input.
    pub id: ElementId,
    pub value: Option<SharedString>,
    pub placeholder: SharedString,
    pub is_disabled: bool,
    /// Holds a value, which the Apply button then adds.
    pub on_change: Report,
    /// Adds the filter with this value at once.
    pub on_save: Report,
}

#[derive(Clone)]
enum OperatorLabel {
    Text(SharedString),
    /// The key of a message.
    Message(SharedString),
}

/// One way a field can be compared: "contains", "is after".
#[derive(Clone)]
pub struct PowerSearchOperator {
    pub(super) key: SharedString,
    label: OperatorLabel,
    pub(super) input: PowerSearchInput,
    pub(super) matches_value_only: bool,
}

impl PowerSearchOperator {
    /// `key` tells it from the other operators of its field.
    pub fn new(
        key: impl Into<SharedString>,
        label: impl Into<SharedString>,
        input: PowerSearchInput,
    ) -> Self {
        Self {
            key: key.into(),
            label: OperatorLabel::Text(label.into()),
            input,
            matches_value_only: false,
        }
    }

    /// An operator labeled by the message `message` of
    /// [`i18n`](crate::i18n), in the app's language.
    pub fn translated(
        key: impl Into<SharedString>,
        message: impl Into<SharedString>,
        input: PowerSearchInput,
    ) -> Self {
        Self {
            label: OperatorLabel::Message(message.into()),
            ..Self::new(key, "", input)
        }
    }

    /// Suggests this operator for a value typed without its field: "urg" for
    /// "Priority is Urgent".
    #[must_use]
    pub fn value_only_match(mut self, matches: bool) -> Self {
        self.matches_value_only = matches;
        self
    }

    pub fn key(&self) -> &SharedString {
        &self.key
    }

    pub(super) fn label(&self, cx: &App) -> SharedString {
        match &self.label {
            OperatorLabel::Text(text) => text.clone(),
            OperatorLabel::Message(key) => translate(cx, key, &[]),
        }
    }
}

type RenderIcon = Rc<dyn Fn() -> AnyElement>;

/// Something to filter by: a column, a property.
#[derive(Clone)]
pub struct PowerSearchField {
    pub(super) key: SharedString,
    pub(super) label: SharedString,
    pub(super) operators: Vec<PowerSearchOperator>,
    pub(super) icon: Option<RenderIcon>,
    default_operator: Option<SharedString>,
    pub(super) group: Option<SharedString>,
    pub(super) description: Option<SharedString>,
    pub(super) aliases: Vec<SharedString>,
    pub(super) min_query_length: Option<usize>,
    pub(super) matches_values: bool,
}

/// Ready-made operators, by key, with the end of the key of their message.
type ReadyMade = [(&'static str, &'static str)];

const STRING: &ReadyMade = &[
    ("contains", "contains"),
    ("not_contains", "notContains"),
    ("starts_with", "startsWith"),
    ("not_starts_with", "notStartsWith"),
    ("ends_with", "endsWith"),
    ("not_ends_with", "notEndsWith"),
    ("is", "is"),
    ("is_not", "isNot"),
];
const NUMBER: &ReadyMade = &[
    ("equals", "equals"),
    ("not_equals", "notEquals"),
    ("greater_than", "greaterThan"),
    ("less_than", "lessThan"),
    ("greater_than_or_equal", "greaterThanOrEqual"),
    ("less_than_or_equal", "lessThanOrEqual"),
];
const ONE: &ReadyMade = &[("is", "is"), ("is_not", "isNot")];
const ANY: &ReadyMade = &[("is_any_of", "isAnyOf"), ("is_none_of", "isNoneOf")];

fn ready_made(
    operators: &ReadyMade,
    input: impl Fn() -> PowerSearchInput,
) -> Vec<PowerSearchOperator> {
    operators
        .iter()
        .map(|(key, message)| {
            let message = format!("@astryx.powersearch.operator.{message}");
            PowerSearchOperator::translated(*key, message, input())
        })
        .collect()
}

impl PowerSearchField {
    /// A field with operators of its own; `key` tells it from the others,
    /// and picking the field starts with the first operator unless
    /// [`default_operator`](Self::default_operator) says otherwise.
    pub fn new(
        key: impl Into<SharedString>,
        label: impl Into<SharedString>,
        operators: impl IntoIterator<Item = PowerSearchOperator>,
    ) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            operators: operators.into_iter().collect(),
            icon: None,
            default_operator: None,
            group: None,
            description: None,
            aliases: Vec::new(),
            min_query_length: None,
            matches_values: true,
        }
    }

    /// A text, compared with `contains`, `not_contains`, `starts_with`,
    /// `not_starts_with`, `ends_with`, `not_ends_with`, `is` and `is_not`.
    pub fn string(key: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self::new(key, label, ready_made(STRING, PowerSearchInput::string))
    }

    /// A number, compared with `equals`, `not_equals`, `greater_than`,
    /// `less_than`, `greater_than_or_equal` and `less_than_or_equal`.
    pub fn number(key: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        let input = || PowerSearchInput::Float(PowerSearchNumbers::default());
        Self::new(key, label, ready_made(NUMBER, input))
    }

    /// Something that is or is not so: `is_true` and `is_false`.
    pub fn boolean(key: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        let operators: &ReadyMade = &[("is_true", "isTrue"), ("is_false", "isFalse")];
        Self::new(
            key,
            label,
            ready_made(operators, || PowerSearchInput::Empty),
        )
    }

    /// A date, compared with `before`, `after` (the default) and `between`.
    pub fn date(key: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        let days: &ReadyMade = &[("before", "before"), ("after", "after")];
        let mut operators = ready_made(days, || PowerSearchInput::Date);
        operators.extend(ready_made(&[("between", "between")], || {
            PowerSearchInput::DateRange
        }));
        Self::new(key, label, operators).default_operator("after")
    }

    /// One of `options`, compared with `is`, `is_not`, `is_any_of` and
    /// `is_none_of`.
    pub fn options<O: Into<PowerSearchOption>>(
        key: impl Into<SharedString>,
        label: impl Into<SharedString>,
        options: impl IntoIterator<Item = O>,
    ) -> Self {
        let options: Rc<[_]> = options.into_iter().map(Into::into).collect();
        let mut operators = ready_made(ONE, || PowerSearchInput::Enum(options.clone()));
        operators.extend(ready_made(ANY, || {
            PowerSearchInput::EnumList(options.clone())
        }));
        Self::new(key, label, operators)
    }

    /// Several of `options`, compared with `is_any_of` and `is_none_of`.
    pub fn option_list<O: Into<PowerSearchOption>>(
        key: impl Into<SharedString>,
        label: impl Into<SharedString>,
        options: impl IntoIterator<Item = O>,
    ) -> Self {
        let options: Rc<[_]> = options.into_iter().map(Into::into).collect();
        let input = || PowerSearchInput::EnumList(options.clone());
        Self::new(key, label, ready_made(ANY, input))
    }

    /// Several texts, such as tags, compared with `is_any_of` and
    /// `is_none_of`.
    pub fn string_list(key: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self::new(key, label, ready_made(ANY, PowerSearchInput::string_list))
    }

    /// Drawn before the field's rows in the list, in place of the icon for
    /// what its operator takes.
    #[must_use]
    pub fn icon<E: IntoElement>(mut self, icon: impl Fn() -> E + 'static) -> Self {
        self.icon = Some(Rc::new(move || icon().into_any_element()));
        self
    }

    /// The key of the operator picking the field starts with.
    #[must_use]
    pub fn default_operator(mut self, key: impl Into<SharedString>) -> Self {
        self.default_operator = Some(key.into());
        self
    }

    /// The heading the field is listed under.
    #[must_use]
    pub fn group(mut self, group: impl Into<SharedString>) -> Self {
        self.group = Some(group.into());
        self
    }

    /// A second line under the field's rows in the list.
    #[must_use]
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// More words that find the field.
    #[must_use]
    pub fn aliases<S: Into<SharedString>>(mut self, aliases: impl IntoIterator<Item = S>) -> Self {
        self.aliases = aliases.into_iter().map(Into::into).collect();
        self
    }

    /// How many characters it takes to suggest the field.
    #[must_use]
    pub fn min_query_length(mut self, length: usize) -> Self {
        self.min_query_length = Some(length);
        self
    }

    /// Whether a typed value is suggested with the field, as it is by
    /// default: "Status is open".
    #[must_use]
    pub fn value_match(mut self, matches: bool) -> Self {
        self.matches_values = matches;
        self
    }

    /// Suggests the operators `keys` for a value typed without the field
    /// ([`PowerSearchOperator::value_only_match`]).
    #[must_use]
    pub fn value_only_match<'a>(mut self, keys: impl IntoIterator<Item = &'a str>) -> Self {
        for key in keys {
            for operator in self.operators.iter_mut().filter(|o| *o.key == *key) {
                operator.matches_value_only = true;
            }
        }
        self
    }

    pub fn key(&self) -> &SharedString {
        &self.key
    }

    pub(super) fn operator(&self, key: &str) -> Option<&PowerSearchOperator> {
        self.operators.iter().find(|operator| *operator.key == *key)
    }

    pub(super) fn starting_operator(&self) -> Option<&PowerSearchOperator> {
        match &self.default_operator {
            Some(key) => self.operator(key),
            None => self.operators.first(),
        }
    }
}

/// What a [`PowerSearch`](crate::PowerSearch) can filter by.
#[derive(Clone)]
pub struct PowerSearchConfig {
    pub(super) fields: Vec<PowerSearchField>,
    pub(super) content_field: Option<SharedString>,
}

impl PowerSearchConfig {
    pub fn new(fields: impl IntoIterator<Item = PowerSearchField>) -> Self {
        Self {
            fields: fields.into_iter().collect(),
            content_field: None,
        }
    }

    /// The key of the field any text typed can be searched in: the list then
    /// starts with a row for the text itself.
    #[must_use]
    pub fn content_search_field(mut self, key: impl Into<SharedString>) -> Self {
        self.content_field = Some(key.into());
        self
    }

    pub(super) fn field(&self, key: &str) -> Option<&PowerSearchField> {
        self.fields.iter().find(|field| *field.key == *key)
    }

    pub(super) fn operator(&self, field: &str, operator: &str) -> Option<&PowerSearchOperator> {
        self.field(field)?.operator(operator)
    }
}

impl<const N: usize> From<[PowerSearchField; N]> for PowerSearchConfig {
    fn from(fields: [PowerSearchField; N]) -> Self {
        Self::new(fields)
    }
}

impl fmt::Debug for PowerSearchConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let fields = self.fields.iter().map(|field| {
            let operators: Vec<_> = field.operators.iter().map(|o| o.key.clone()).collect();
            (field.key.clone(), operators)
        });
        f.debug_map().entries(fields).finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ready_made_fields_follow_astryx() {
        let keys = |field: &PowerSearchField| -> Vec<String> {
            let operators = field.operators.iter();
            operators.map(|o| o.key.to_string()).collect()
        };
        let starts = |field: &PowerSearchField| field.starting_operator().unwrap().key.to_string();
        let title = PowerSearchField::string("title", "Title");
        assert_eq!(keys(&title).len(), 8);
        assert_eq!(starts(&title), "contains");
        let due = PowerSearchField::date("due", "Due");
        assert_eq!(keys(&due), ["before", "after", "between"]);
        assert_eq!(starts(&due), "after");
        assert!(matches!(
            due.operator("between").unwrap().input,
            PowerSearchInput::DateRange
        ));
        let status = PowerSearchField::options("status", "Status", [("open", "Open")])
            .value_only_match(["is"]);
        assert_eq!(keys(&status), ["is", "is_not", "is_any_of", "is_none_of"]);
        assert!(status.operator("is").unwrap().matches_value_only);
        assert!(!status.operator("is_not").unwrap().matches_value_only);
        assert_eq!(keys(&PowerSearchField::boolean("done", "Done")).len(), 2);
        assert_eq!(starts(&PowerSearchField::number("size", "Size")), "equals");
        assert_eq!(
            keys(&PowerSearchField::string_list("tags", "Tags")).len(),
            2
        );
    }

    #[test]
    fn a_missing_default_operator_starts_with_none() {
        let field = PowerSearchField::string("title", "Title").default_operator("nope");
        assert!(field.starting_operator().is_none());
    }
}
