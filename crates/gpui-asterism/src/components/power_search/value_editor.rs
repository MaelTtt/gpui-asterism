//! The field a filter's value is entered in, as Astryx's
//! `PowerSearch/PowerSearchValueEditor.tsx`.

use std::{
    rc::Rc,
    time::{Duration, SystemTime},
};

use gpui::{
    AnyElement, App, ElementId, IntoElement, ParentElement as _, SharedString, Styled as _, Window,
    prelude::FluentBuilder as _, px,
};
use jiff::{
    civil::{Date, Time},
    tz::TimeZone,
};

use super::{
    super::{
        DateInput, DateRange, DateRangeInput, EntryErrorBehavior, NumberInput, SearchSource,
        SearchableItem, Selector, SelectorOption, TextInput, TimeInput, Tokenizer, Typeahead,
        search_list::RenderItem, selector_field::named,
    },
    config::{
        PowerSearchCustomField, PowerSearchDateUnit, PowerSearchEntity, PowerSearchInput,
        PowerSearchNumbers, PowerSearchOption, PowerSearchRelativeDate, PowerSearchValue,
    },
    draft::Draft,
    text::{option_label, resolved_day, wall_time},
};
use crate::{i18n::translate, mirror::div, theme::ActiveTheme as _};

/// How long a field waits for more typing before it asks a source.
const SOURCE_DELAY: Duration = Duration::from_millis(150);

/// Changes the filter a field belongs to, and adds the filter at once if
/// asked to.
pub(super) type Edit = Rc<dyn Fn(&dyn Fn(&mut Draft), bool, &mut Window, &mut App)>;

/// The field for the value of one filter.
pub(super) struct ValueEditor<'a> {
    pub(super) id: ElementId,
    pub(super) input: &'a PowerSearchInput,
    pub(super) draft: &'a Draft,
    /// The text a field that searches opens with.
    pub(super) opening_query: SharedString,
    pub(super) zone: Option<TimeZone>,
    pub(super) max_items: usize,
    pub(super) edit: Edit,
}

fn text(key: &str, cx: &App) -> SharedString {
    translate(cx, &format!("@astryx.powersearch.valueEditor.{key}"), &[])
}

fn items(texts: &[SharedString]) -> Vec<SearchableItem> {
    let texts = texts.iter();
    texts
        .map(|text| SearchableItem::new(text.clone(), text.clone()))
        .collect()
}

/// A `Tokenizer` for a list of values.
struct ListEditor {
    label: &'static str,
    placeholder: &'static str,
    source: SearchSource,
    held: Vec<SearchableItem>,
    has_create: bool,
    render_item: Option<RenderItem>,
    /// How a source is asked, or a closed list shown whole.
    is_closed: bool,
    is_searched: bool,
    value: fn(&[SearchableItem]) -> PowerSearchValue,
}

impl ValueEditor<'_> {
    /// What holds `value` in the filter.
    fn writer(&self, saves: bool) -> impl Fn(PowerSearchValue, &mut Window, &mut App) + 'static {
        let edit = self.edit.clone();
        move |value, window, cx| {
            let write = |draft: &mut Draft| draft.value = Some(value.clone());
            edit(&write, saves, window, cx);
        }
    }

    /// What notes whether the field rejects the text in it.
    fn rejection<E>(&self) -> impl Fn(&Option<E>, &mut Window, &mut App) + 'static {
        let edit = self.edit.clone();
        move |error, window, cx| {
            let is_rejected = error.is_some();
            edit(&|draft| draft.is_rejected = is_rejected, false, window, cx);
        }
    }

    pub(super) fn render(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let value = self.draft.value.as_ref();
        match self.input {
            PowerSearchInput::Empty | PowerSearchInput::Nested => gpui::Empty.into_any_element(),
            PowerSearchInput::String { source: None } => {
                let write = self.writer(false);
                let held = match value {
                    Some(PowerSearchValue::String(text)) => text.clone(),
                    _ => SharedString::default(),
                };
                TextInput::new(self.id, text("value", cx))
                    .label_hidden(true)
                    .placeholder(text("enterValuePlaceholder", cx))
                    .value(held)
                    .on_change(move |text, window, cx| {
                        write(PowerSearchValue::String(text.clone()), window, cx);
                    })
                    .into_any_element()
            }
            PowerSearchInput::String {
                source: Some(source),
            } => self.searched_text(source.clone(), cx),
            PowerSearchInput::StringList { source, has_create } => {
                let held = match value {
                    Some(PowerSearchValue::StringList(texts)) => items(texts),
                    _ => Vec::new(),
                };
                let list = ListEditor {
                    label: "values",
                    placeholder: "addValuesPlaceholder",
                    held,
                    has_create: *has_create || source.is_none(),
                    render_item: None,
                    is_closed: false,
                    is_searched: source.is_some(),
                    source: source.clone().unwrap_or_else(|| SearchSource::new([])),
                    value: |items| {
                        PowerSearchValue::StringList(
                            items.iter().map(|i| i.label.clone()).collect(),
                        )
                    },
                };
                self.list(list, cx)
            }
            PowerSearchInput::EntityList {
                source,
                render_item,
            } => {
                let held = match value {
                    Some(PowerSearchValue::EntityList(entities)) => {
                        entities.iter().map(PowerSearchEntity::item).collect()
                    }
                    _ => Vec::new(),
                };
                let list = ListEditor {
                    label: "entities",
                    placeholder: "searchPlaceholder",
                    held,
                    has_create: false,
                    render_item: render_item.as_ref().map(|render| render.0.clone()),
                    is_closed: false,
                    is_searched: true,
                    source: source.clone(),
                    value: |items| {
                        PowerSearchValue::EntityList(
                            items.iter().map(PowerSearchEntity::of).collect(),
                        )
                    },
                };
                self.list(list, cx)
            }
            PowerSearchInput::EnumList(options) => {
                let held = match value {
                    Some(PowerSearchValue::EnumList(values)) => values
                        .iter()
                        .map(|v| SearchableItem::new(v.clone(), option_label(options, v)))
                        .collect(),
                    _ => Vec::new(),
                };
                let all = options.iter();
                let all = all.map(|o| SearchableItem::new(o.value.clone(), o.label.clone()));
                let list = ListEditor {
                    label: "values",
                    placeholder: "selectValuesPlaceholder",
                    held,
                    has_create: false,
                    render_item: None,
                    is_closed: true,
                    is_searched: false,
                    source: SearchSource::new(all),
                    value: |items| {
                        PowerSearchValue::EnumList(items.iter().map(|i| i.id.clone()).collect())
                    },
                };
                let max = options.len();
                Self {
                    max_items: max,
                    ..self
                }
                .list(list, cx)
            }
            PowerSearchInput::Enum(options) => self.one_of(options, cx),
            PowerSearchInput::Integer(numbers) => self.number(numbers, true, cx),
            PowerSearchInput::Float(numbers) => self.number(numbers, false, cx),
            PowerSearchInput::Time { min, max } => {
                let held = match value {
                    Some(PowerSearchValue::Time(time)) => Some(*time),
                    _ => None,
                };
                let write = self.writer(false);
                self.time_input(self.id.clone(), held, cx)
                    .min(*min)
                    .max(*max)
                    .on_change(move |time, window, cx| {
                        if let Some(time) = time {
                            write(PowerSearchValue::Time(*time), window, cx);
                        }
                    })
                    .into_any_element()
            }
            PowerSearchInput::Date => {
                let held = match value {
                    Some(PowerSearchValue::Date(date)) => Some(*date),
                    _ => None,
                };
                let write = self.writer(false);
                self.date_input(self.id.clone(), held, cx)
                    .on_change(move |date, window, cx| {
                        if let Some(date) = date {
                            write(PowerSearchValue::Date(*date), window, cx);
                        }
                    })
                    .into_any_element()
            }
            PowerSearchInput::DateTime => self.date_time(cx),
            PowerSearchInput::RelativeDate {
                has_past,
                has_future,
            } => self.relative_date(*has_past, *has_future, cx),
            PowerSearchInput::DateRange => {
                let held = match value {
                    Some(PowerSearchValue::DateRange { start, end }) => Some(DateRange {
                        start: resolved_day(*start, self.zone.as_ref(), cx),
                        end: resolved_day(*end, self.zone.as_ref(), cx),
                    }),
                    _ => None,
                };
                let write = self.writer(false);
                DateRangeInput::new(self.id, text("dateRange", cx))
                    .label_hidden(true)
                    .has_clear(false)
                    .value(held)
                    .on_change(move |range, window, cx| {
                        if let Some(range) = range {
                            write((*range).into(), window, cx);
                        }
                    })
                    .into_any_element()
            }
            PowerSearchInput::Custom(custom) => {
                let held = match value {
                    Some(PowerSearchValue::Custom(value)) => Some(value.clone()),
                    _ => None,
                };
                let (write, save) = (self.writer(false), self.writer(true));
                let field = PowerSearchCustomField {
                    id: self.id.clone(),
                    value: held,
                    placeholder: text("enterValuePlaceholder", cx),
                    is_disabled: false,
                    on_change: Rc::new(move |value, window, cx| {
                        write(PowerSearchValue::Custom(value.clone()), window, cx);
                    }),
                    on_save: Rc::new(move |value, window, cx| {
                        save(PowerSearchValue::Custom(value.clone()), window, cx);
                    }),
                };
                (custom.render)(field, window, cx)
            }
        }
    }

    fn searched_text(self, source: SearchSource, cx: &App) -> AnyElement {
        let held = match &self.draft.value {
            Some(PowerSearchValue::String(text)) if !text.is_empty() => {
                Some(SearchableItem::new(text.clone(), text.clone()))
            }
            _ => None,
        };
        let (write, save) = (self.writer(false), self.writer(true));
        Typeahead::new(self.id, text("value", cx), source)
            .label_hidden(true)
            .placeholder(text("searchPlaceholder", cx))
            .debounce(SOURCE_DELAY)
            .max_menu_items(self.max_items)
            .opening_query(self.opening_query)
            .value(held)
            .on_change(move |item, window, cx| match item {
                Some(item) => save(PowerSearchValue::String(item.label.clone()), window, cx),
                None => write(PowerSearchValue::String("".into()), window, cx),
            })
            .into_any_element()
    }

    fn list(self, list: ListEditor, cx: &App) -> AnyElement {
        let write = self.writer(false);
        let value = list.value;
        let field = Tokenizer::new(self.id, text(list.label, cx), list.source)
            .label_hidden(true)
            .placeholder(text(list.placeholder, cx))
            .debounce(if list.is_searched {
                SOURCE_DELAY
            } else {
                Duration::ZERO
            })
            .has_entries_on_focus(list.is_closed)
            .has_create(list.has_create)
            .max_menu_items(self.max_items)
            .opening_query(self.opening_query)
            .value(list.held)
            .on_change(move |change, window, cx| write(value(&change.items), window, cx));
        match list.render_item {
            Some(render) => field
                .render_item(move |item, window, cx| render(item, window, cx))
                .into_any_element(),
            None => field.into_any_element(),
        }
    }

    fn one_of(self, options: &[PowerSearchOption], cx: &App) -> AnyElement {
        let held = match &self.draft.value {
            Some(PowerSearchValue::Enum(value)) => Some(value.clone()),
            _ => None,
        };
        let save = self.writer(true);
        let options = options.iter();
        Selector::new(self.id, text("value", cx))
            .label_hidden(true)
            .options(options.map(|o| SelectorOption::new(o.value.clone(), o.label.clone())))
            .when_some(held, Selector::value)
            .on_change(move |value, window, cx| {
                save(PowerSearchValue::Enum(value.clone()), window, cx);
            })
            .into_any_element()
    }

    fn relative_date(self, has_past: bool, has_future: bool, cx: &App) -> AnyElement {
        let dates: Rc<[_]> = relative_dates(has_past, has_future).into();
        let held = match &self.draft.value {
            Some(PowerSearchValue::RelativeDate(held)) => {
                dates.iter().position(|date| date == held)
            }
            _ => None,
        };
        let save = self.writer(true);
        let options: Vec<_> = dates
            .iter()
            .enumerate()
            .map(|(i, date)| SelectorOption::new(i.to_string(), date.label(cx)))
            .collect();
        Selector::new(self.id, text("relativeDate", cx))
            .label_hidden(true)
            .options(options)
            .when_some(held, |this, held| this.value(held.to_string()))
            .on_change(move |value, window, cx| {
                let date = value.parse().ok().and_then(|i: usize| dates.get(i));
                if let Some(date) = date {
                    save(PowerSearchValue::RelativeDate(*date), window, cx);
                }
            })
            .into_any_element()
    }

    fn number(self, numbers: &PowerSearchNumbers, is_integer: bool, cx: &App) -> AnyElement {
        let held = match &self.draft.value {
            Some(PowerSearchValue::Integer(n)) => Some(*n as f64),
            Some(PowerSearchValue::Float(n)) => Some(*n),
            _ => None,
        };
        let write = self.writer(false);
        let rejection = self.rejection();
        let edit = self.edit.clone();
        NumberInput::new(self.id, text("value", cx))
            .label_hidden(true)
            .placeholder(text("enterNumberPlaceholder", cx))
            .integer_only(is_integer)
            .min(numbers.min)
            .max(numbers.max)
            .when_some(numbers.units.clone(), NumberInput::units)
            .value(held)
            .on_entry_error_change(rejection)
            .on_blank_change(move |is_blank, window, cx| {
                edit(&|draft| draft.is_blank = is_blank, false, window, cx);
            })
            .on_change(move |number, window, cx| {
                let Some(number) = *number else {
                    return;
                };
                let value = if is_integer {
                    PowerSearchValue::Integer(number as i64)
                } else {
                    PowerSearchValue::Float(number)
                };
                write(value, window, cx);
            })
            .into_any_element()
    }

    fn date_input(&self, id: ElementId, held: Option<Date>, cx: &App) -> DateInput {
        DateInput::new(id, text("date", cx))
            .label_hidden(true)
            .entry_error_behavior(EntryErrorBehavior::Complete)
            .on_entry_error_change(self.rejection())
            .value(held)
    }

    fn time_input(&self, id: ElementId, held: Option<Time>, cx: &App) -> TimeInput {
        TimeInput::new(id, text("time", cx))
            .label_hidden(true)
            .entry_error_behavior(EntryErrorBehavior::Complete)
            .on_entry_error_change(self.rejection())
            .value(held)
    }

    /// A date and a time, whose instant is known once both are.
    fn date_time(self, cx: &App) -> AnyElement {
        let zone = self.zone.clone().unwrap_or_else(TimeZone::system);
        let held = match &self.draft.value {
            Some(PowerSearchValue::DateTime(instant)) => Some(wall_time(*instant, &zone)),
            _ => None,
        };
        let date = held.map(|held| held.date()).or(self.draft.date);
        let time = held.map(|held| held.time()).or(self.draft.time);
        let write: Rc<dyn Fn(Option<Date>, Option<Time>, &mut Window, &mut App)> = {
            let edit = self.edit.clone();
            Rc::new(move |date, time, window, cx| {
                let instant = date.zip(time).and_then(|(date, time)| {
                    let instant = zone.to_timestamp(date.to_datetime(time)).ok()?;
                    SystemTime::try_from(instant).ok()
                });
                let write = |draft: &mut Draft| {
                    (draft.date, draft.time) = (date, time);
                    if let Some(instant) = instant {
                        draft.value = Some(PowerSearchValue::DateTime(instant));
                    }
                };
                edit(&write, false, window, cx);
            })
        };
        let gap = px(cx.tokens().space.s2);
        let on_date = write.clone();
        div()
            .flex()
            .flex_wrap()
            .gap(gap)
            .child(
                self.date_input(named(&self.id, "date"), date, cx)
                    .on_change(move |date, window, cx| {
                        if date.is_some() {
                            on_date(*date, time, window, cx);
                        }
                    }),
            )
            .child(
                self.time_input(named(&self.id, "time"), time, cx)
                    .on_change(move |time, window, cx| {
                        if time.is_some() {
                            write(date, *time, window, cx);
                        }
                    }),
            )
            .into_any_element()
    }
}

/// The dates offered (Astryx's `relativeDateOptions.ts`).
fn relative_dates(has_past: bool, has_future: bool) -> Vec<PowerSearchRelativeDate> {
    use PowerSearchDateUnit as Unit;
    let amounts: [(Unit, &[u32]); 3] = [
        (Unit::Day, &[1, 3, 7, 14, 30]),
        (Unit::Week, &[1, 2, 4]),
        (Unit::Month, &[1, 3, 6, 12]),
    ];
    let amounts = amounts.into_iter();
    amounts
        .flat_map(|(unit, amounts)| amounts.iter().map(move |amount| (*amount, unit)))
        .flat_map(|(amount, unit)| {
            let past = has_past.then(|| PowerSearchRelativeDate::ago(amount, unit));
            let ahead = has_future.then(|| PowerSearchRelativeDate::from_now(amount, unit));
            past.into_iter().chain(ahead)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_dates_go_back_or_forward() {
        assert_eq!(relative_dates(true, false).len(), 12);
        let both = relative_dates(true, true);
        assert_eq!(both.len(), 24);
        let day = PowerSearchDateUnit::Day;
        assert_eq!(both[0], PowerSearchRelativeDate::ago(1, day));
        assert_eq!(both[1], PowerSearchRelativeDate::from_now(1, day));
        assert!(relative_dates(false, false).is_empty());
    }
}
