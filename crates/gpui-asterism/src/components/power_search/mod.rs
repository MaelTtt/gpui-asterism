//! `PowerSearch`: a search field whose tokens are filters.

use std::{
    cell::RefCell,
    collections::{HashMap, hash_map::DefaultHasher},
    hash::{Hash as _, Hasher as _},
    rc::Rc,
    time::Duration,
};

use gpui::{
    AnyElement, App, ElementId, FocusHandle, FontWeight, IntoElement, Length, ParentElement as _,
    Pixels, RenderOnce, SharedString, Styled as _, Window, base::Popup,
    prelude::FluentBuilder as _, px,
};

mod config;
mod draft;
mod editor;
mod matches;
mod text;
mod value_editor;

pub use config::{
    PowerSearchConfig, PowerSearchCustomField, PowerSearchCustomInput, PowerSearchDateUnit,
    PowerSearchDay, PowerSearchEntity, PowerSearchField, PowerSearchFilter, PowerSearchInput,
    PowerSearchNumbers, PowerSearchOperator, PowerSearchOption, PowerSearchRelativeDate,
    PowerSearchRenderItem, PowerSearchValue,
};

use self::{
    editor::{Editor, EditorState},
    matches::{Row, VALUE_ONLY_DELAY, field_rows, typed_rows, value_only_plan},
    text::{TokenText, keeps_parts},
};
use super::{
    Avatar, ElementSize, FieldStatusVariant, InputStatus, PopoverAlignment, SearchSource,
    SearchableItem, Token, Tokenizer, TokenizerChange, TokenizerChangeKind,
    TokenizerOverflowBehavior, TypeaheadItem,
    copied::announcement,
    icon::{Glyph, icon},
    popover::{anchor, place},
    selector_field::named,
    text_field::FocusChangeHandler,
    timestamp::resolve_zone,
    tokenizer::DISABLED_OPACITY,
    wrapped_text::exact_line,
};
use crate::{
    AsterismStyled as _,
    i18n::translate,
    mirror::div,
    theme::{ActiveTheme as _, ColorExt as _},
};

pub(super) fn init(cx: &mut App) {
    editor::init(cx);
}

/// What a person did to the filters of a [`PowerSearch`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PowerSearchChangeKind {
    Add,
    Edit,
    Remove,
}

/// The filters a [`PowerSearch`] asks for.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct PowerSearchChange {
    pub filters: Vec<PowerSearchFilter>,
    pub kind: PowerSearchChangeKind,
    /// Which filter changed: where it was, for one removed, and the first of
    /// them if several were.
    pub index: usize,
}

/// How many results a [`PowerSearch`] says its filters find.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PowerSearchResultCount {
    /// "12 results", in the app's language.
    Count(usize),
    Text(SharedString),
}

impl From<usize> for PowerSearchResultCount {
    fn from(count: usize) -> Self {
        Self::Count(count)
    }
}

impl From<&'static str> for PowerSearchResultCount {
    fn from(text: &'static str) -> Self {
        Self::Text(text.into())
    }
}

impl From<String> for PowerSearchResultCount {
    fn from(text: String) -> Self {
        Self::Text(text.into())
    }
}

impl From<SharedString> for PowerSearchResultCount {
    fn from(text: SharedString) -> Self {
        Self::Text(text)
    }
}

/// Moves focus to and from the text of a [`PowerSearch`].
#[derive(Clone, Default)]
pub struct PowerSearchHandle(Rc<RefCell<Option<FocusHandle>>>);

impl PowerSearchHandle {
    pub fn new() -> Self {
        Self::default()
    }

    /// Focuses the text, which lists the fields. Does nothing before the
    /// field is first drawn.
    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        let text = self.0.borrow().clone();
        if let Some(text) = text {
            window.focus(&text, cx);
        }
    }

    /// Takes focus from the text, if it has it.
    pub fn blur(&self, window: &mut Window, cx: &mut App) {
        let text = self.0.borrow().clone();
        if text.is_some_and(|text| text.is_focused(window)) {
            window.blur(cx);
        }
    }
}

type FilterHandler = Rc<dyn Fn(&PowerSearchChange, &mut Window, &mut App)>;

/// A search field that builds structured filters, as Astryx's `PowerSearch`:
/// "Status: is Open", "Due: is after Mar 3".
///
/// Its list offers the fields of its [`PowerSearchConfig`], then the
/// operators and values that match what is typed. A field that still needs a
/// value opens an editor under the search, and a click on a filter's token
/// edits it. Backspace in the empty text removes the last filter.
///
/// Controlled: [`on_change`](Self::on_change) reports the next filters, to
/// store, apply to your data, and pass back through
/// [`filters`](Self::filters).
///
/// ```no_run
/// # use gpui_asterism::*;
/// let config = PowerSearchConfig::new([
///     PowerSearchField::string("title", "Title"),
///     PowerSearchField::options("status", "Status", [("open", "Open"), ("done", "Done")])
///         .value_only_match(["is"]),
///     PowerSearchField::date("due", "Due"),
/// ])
/// .content_search_field("title");
/// PowerSearch::new("search", config)
///     .filters([PowerSearchFilter::new(
///         "status",
///         "is",
///         PowerSearchValue::Enum("open".into()),
///     )])
///     .result_count(12)
///     .on_change(|change, _, _| println!("{:?}", change.filters));
/// ```
#[derive(IntoElement)]
pub struct PowerSearch {
    id: ElementId,
    config: PowerSearchConfig,
    filters: Vec<PowerSearchFilter>,
    on_change: Option<FilterHandler>,
    label: Option<SharedString>,
    label_hidden: bool,
    placeholder: Option<SharedString>,
    autofocus: bool,
    has_clear: bool,
    read_only: bool,
    disabled: bool,
    disabled_message: Option<SharedString>,
    status: Option<InputStatus>,
    status_variant: FieldStatusVariant,
    start_icon: Option<AnyElement>,
    start_icon_named: Option<SharedString>,
    max_token_length: usize,
    max_operator_menu_items: usize,
    max_search_results: usize,
    menu_width: Option<Pixels>,
    width: Option<Length>,
    save_button_label: Option<SharedString>,
    timezone: Option<SharedString>,
    handle: Option<PowerSearchHandle>,
    end_content: Option<AnyElement>,
    result_count: Option<PowerSearchResultCount>,
    size: Option<ElementSize>,
    overflow: TokenizerOverflowBehavior,
    on_focus: Option<FocusChangeHandler>,
    on_blur: Option<FocusChangeHandler>,
}

impl PowerSearch {
    /// A search over the fields of `config`.
    pub fn new(id: impl Into<ElementId>, config: impl Into<PowerSearchConfig>) -> Self {
        Self {
            id: id.into(),
            config: config.into(),
            filters: Vec::new(),
            on_change: None,
            label: None,
            label_hidden: true,
            placeholder: None,
            autofocus: false,
            has_clear: true,
            read_only: false,
            disabled: false,
            disabled_message: None,
            status: None,
            status_variant: FieldStatusVariant::default(),
            start_icon: None,
            start_icon_named: None,
            max_token_length: 40,
            max_operator_menu_items: 10,
            max_search_results: 10,
            menu_width: None,
            width: None,
            save_button_label: None,
            timezone: None,
            handle: None,
            end_content: None,
            result_count: None,
            size: None,
            overflow: TokenizerOverflowBehavior::default(),
            on_focus: None,
            on_blur: None,
        }
    }

    /// The filters it holds, each a token.
    #[must_use]
    pub fn filters(mut self, filters: impl IntoIterator<Item = PowerSearchFilter>) -> Self {
        self.filters = filters.into_iter().collect();
        self
    }

    /// Called with the next filters, and what changed, as one is added,
    /// edited or removed.
    #[must_use]
    pub fn on_change(
        mut self,
        handler: impl Fn(&PowerSearchChange, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// What names it, "Search" by default.
    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Whether the label only names it for assistive technology, as it does
    /// by default, or shows above it.
    #[must_use]
    pub fn label_hidden(mut self, hidden: bool) -> Self {
        self.label_hidden = hidden;
        self
    }

    /// Text shown while there is no filter, "Search…" by default.
    #[must_use]
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    /// Focuses the text as it first shows.
    #[must_use]
    pub fn autofocus(mut self, autofocus: bool) -> Self {
        self.autofocus = autofocus;
        self
    }

    /// Whether it has a button that removes every filter that can be. It
    /// does by default.
    #[must_use]
    pub fn has_clear(mut self, has_clear: bool) -> Self {
        self.has_clear = has_clear;
        self
    }

    /// Shows the filters without a way to change them.
    #[must_use]
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Why it is disabled, shown on hover and focus.
    #[must_use]
    pub fn disabled_message(mut self, message: impl Into<SharedString>) -> Self {
        self.disabled_message = Some(message.into());
        self
    }

    #[must_use]
    pub fn status(mut self, status: InputStatus) -> Self {
        self.status = Some(status);
        self
    }

    /// Where the status message goes.
    #[must_use]
    pub fn status_variant(mut self, variant: FieldStatusVariant) -> Self {
        self.status_variant = variant;
        self
    }

    /// An icon before the filters.
    #[must_use]
    pub fn start_icon(mut self, icon: impl IntoElement) -> Self {
        self.start_icon = Some(icon.into_any_element());
        self
    }

    /// The theme's icon `name`, such as `"search"`, before the filters.
    #[must_use]
    pub fn start_icon_named(mut self, name: &str) -> Self {
        self.start_icon_named = Some(name.to_owned().into());
        self
    }

    /// How many characters a token shows before it cuts its value, 40 by
    /// default.
    #[must_use]
    pub fn max_token_length(mut self, length: usize) -> Self {
        self.max_token_length = length;
        self
    }

    /// How many items the lists of its editor show, and how many a source
    /// adds to the list of the search, 10 by default.
    #[must_use]
    pub fn max_operator_menu_items(mut self, max: usize) -> Self {
        self.max_operator_menu_items = max;
        self
    }

    /// How many fields and operators the list shows for a typed text, 10 by
    /// default.
    #[must_use]
    pub fn max_search_results(mut self, max: usize) -> Self {
        self.max_search_results = max;
        self
    }

    /// The width of the list, which fits its items by default.
    #[must_use]
    pub fn menu_width(mut self, width: Pixels) -> Self {
        self.menu_width = Some(width);
        self
    }

    #[must_use]
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = Some(width.into());
        self
    }

    /// What the button that adds or changes a filter says, "Apply" by
    /// default.
    #[must_use]
    pub fn save_button_label(mut self, label: impl Into<SharedString>) -> Self {
        self.save_button_label = Some(label.into());
        self
    }

    /// The time zone dates and times are read and entered in, by its IANA
    /// name: `"Europe/Paris"`. By default, a time is the system's and a
    /// range that moves with the day follows UTC.
    #[must_use]
    pub fn timezone(mut self, id: impl Into<SharedString>) -> Self {
        self.timezone = Some(id.into());
        self
    }

    /// Lets `handle` move focus to its text.
    #[must_use]
    pub fn handle(mut self, handle: &PowerSearchHandle) -> Self {
        self.handle = Some(handle.clone());
        self
    }

    /// Content at its end, such as a button.
    #[must_use]
    pub fn end_content(mut self, content: impl IntoElement) -> Self {
        self.end_content = Some(content.into_any_element());
        self
    }

    /// How many results the filters find, shown at its end and said as it
    /// changes: a number, or a text of your own.
    #[must_use]
    pub fn result_count(mut self, count: impl Into<PowerSearchResultCount>) -> Self {
        self.result_count = Some(count.into());
        self
    }

    #[must_use]
    pub fn size(mut self, size: ElementSize) -> Self {
        self.size = Some(size);
        self
    }

    /// What it does with filters that do not fit on a line.
    #[must_use]
    pub fn token_overflow_behavior(mut self, overflow: TokenizerOverflowBehavior) -> Self {
        self.overflow = overflow;
        self
    }

    #[must_use]
    pub fn on_focus(mut self, handler: impl Fn(&(), &mut Window, &mut App) + 'static) -> Self {
        self.on_focus = Some(Rc::new(move |window, cx| handler(&(), window, cx)));
        self
    }

    /// Called as focus leaves the field, also for the editor of a filter.
    #[must_use]
    pub fn on_blur(mut self, handler: impl Fn(&(), &mut Window, &mut App) + 'static) -> Self {
        self.on_blur = Some(Rc::new(move |window, cx| handler(&(), window, cx)));
        self
    }
}

/// What the rows of the list stand for, by their id.
type Rows = Rc<RefCell<HashMap<SharedString, Row>>>;

/// How many rows the list can show (`MAX_BROWSE_MENU_ITEMS`).
const MAX_ROWS: usize = 1000;

/// Finds the rows of the list: the fields, then what matches a text.
fn source(
    config: Rc<PowerSearchConfig>,
    rows: Rows,
    max_results: usize,
    max_source_items: usize,
) -> SearchSource {
    let version = fingerprint(&config);
    let search = move |query: &str,
                       found: super::search_source::Found,
                       window: &mut Window,
                       cx: &mut App| {
        let note = |rows: &Rows, new: Vec<Row>| -> Vec<SearchableItem> {
            let items = new.iter().map(Row::item).collect();
            let new = new.into_iter().map(|row| (row.id.clone(), row));
            rows.borrow_mut().extend(new);
            items
        };
        rows.borrow_mut().clear();
        let text = query.trim().to_owned();
        if text.is_empty() {
            return (note(&rows, field_rows(&config)), None);
        }
        let (mut new, has_content_row) = typed_rows(&config, query, max_results, cx);
        let plan = value_only_plan(&config, query, has_content_row);
        let is_known = |field: &&matches::FieldPlan| field.sources().next().is_none();
        for field in plan.fields.iter().filter(is_known) {
            new.extend(field.rows(&text, &[], max_source_items, cx));
        }
        let items = note(&rows, new);
        if plan.sources.is_empty() {
            return (items, None);
        }
        let rows = rows.clone();
        let task = window.spawn(cx, async move |cx| {
            cx.background_executor().timer(VALUE_ONLY_DELAY).await;
            let asked = cx.update(|window, cx| {
                let sources = plan.sources.iter();
                let tasks = sources.map(|source| Some(source.find(&text, window, cx)));
                tasks.collect::<Vec<_>>()
            });
            let Ok(mut asked) = asked else {
                return;
            };
            let mut answers = vec![Vec::new(); asked.len()];
            for field in plan.fields.iter().filter(|field| !is_known(field)) {
                for source in field.sources() {
                    if let Some(task) = asked[source].take() {
                        answers[source] = task.await;
                    }
                }
                let shown = cx.update(|window, cx| {
                    let new = field.rows(&text, &answers, max_source_items, cx);
                    found(note(&rows, new), window, cx);
                });
                if shown.is_err() {
                    return;
                }
            }
        });
        (items, Some(task))
    };
    SearchSource::staged(search, version)
}

/// Changes when the list may find other rows in the config.
fn fingerprint(config: &PowerSearchConfig) -> u64 {
    let mut hasher = DefaultHasher::new();
    config.content_field.hash(&mut hasher);
    for field in &config.fields {
        (&field.key, &field.label, &field.group, &field.description).hash(&mut hasher);
        for operator in &field.operators {
            operator.key.hash(&mut hasher);
            if let PowerSearchInput::Enum(options) | PowerSearchInput::EnumList(options) =
                &operator.input
            {
                for option in options.iter() {
                    (&option.value, &option.label).hash(&mut hasher);
                }
            }
        }
    }
    hasher.finish()
}

/// The icon of a field without one of its own.
fn glyph(input: Option<&PowerSearchInput>) -> Glyph {
    match input {
        Some(
            PowerSearchInput::Date
            | PowerSearchInput::DateTime
            | PowerSearchInput::RelativeDate { .. }
            | PowerSearchInput::DateRange,
        ) => Glyph::Calendar,
        Some(PowerSearchInput::Time { .. }) => Glyph::Clock,
        Some(PowerSearchInput::Enum(_) | PowerSearchInput::EnumList(_)) => Glyph::Menu,
        _ => Glyph::Search,
    }
}

fn row_element(
    item: &SearchableItem,
    rows: &Rows,
    config: &PowerSearchConfig,
    window: &Window,
    cx: &App,
) -> TypeaheadItem {
    let element = TypeaheadItem::new(item);
    let rows = rows.borrow();
    let Some((row, field)) = rows
        .get(item.id())
        .and_then(|row| Some((row, config.field(&row.field)?)))
    else {
        return element;
    };
    let icon = match &field.icon {
        Some(render) => render(),
        None => {
            let operator = row.operator.as_ref().and_then(|key| field.operator(key));
            let glyph = glyph(operator.map(|operator| &operator.input));
            let color = cx.tokens().color.icon_secondary.hsla();
            let glyph = glyph.of(cx.theme().astryx().icons);
            icon(glyph, f32::from(window.rem_size()), color).into_any_element()
        }
    };
    element
        .icon(icon)
        .when_some(field.description.clone(), TypeaheadItem::description)
}

/// What the handlers of one render share.
struct Current {
    filters: Vec<PowerSearchFilter>,
    /// The ids of the tokens, in the order of the filters.
    ids: Vec<SharedString>,
    config: Rc<PowerSearchConfig>,
    on_change: Option<FilterHandler>,
}

impl Current {
    fn report(
        &self,
        filters: Vec<PowerSearchFilter>,
        kind: PowerSearchChangeKind,
        index: usize,
        window: &mut Window,
        cx: &mut App,
    ) {
        if let Some(handler) = &self.on_change {
            let change = PowerSearchChange {
                filters,
                kind,
                index,
            };
            handler(&change, window, cx);
        }
    }

    fn add(&self, filter: PowerSearchFilter, window: &mut Window, cx: &mut App) {
        let mut filters = self.filters.clone();
        filters.push(filter);
        let index = self.filters.len();
        self.report(filters, PowerSearchChangeKind::Add, index, window, cx);
    }

    fn replace(&self, index: usize, filter: PowerSearchFilter, window: &mut Window, cx: &mut App) {
        let mut filters = self.filters.clone();
        if let Some(place) = filters.get_mut(index) {
            *place = filter;
            self.report(filters, PowerSearchChangeKind::Edit, index, window, cx);
        }
    }

    fn retain(&self, keeps: impl Fn(usize) -> bool, window: &mut Window, cx: &mut App) {
        let first = (0..self.filters.len()).find(|index| !keeps(*index));
        if let Some(first) = first {
            let filters = self.filters.iter().enumerate();
            let filters = filters
                .filter(|(index, _)| keeps(*index))
                .map(|(_, filter)| filter.clone())
                .collect();
            self.report(filters, PowerSearchChangeKind::Remove, first, window, cx);
        }
    }

    /// Whether `filter` says it all by its operator, and so has no editor.
    fn is_whole(&self, field: &str, operator: Option<&str>) -> bool {
        let operator = operator.and_then(|operator| self.config.operator(field, operator));
        operator.is_some_and(|o| matches!(o.input, PowerSearchInput::Empty))
    }

    /// Adds the filter `row` stands for, or opens its editor.
    fn pick(&self, row: &Row, editor: &Editor, window: &mut Window, cx: &mut App) {
        let operator = row.operator.as_ref();
        let value = match &row.value {
            Some(value) => Some(value.clone()),
            None => self
                .is_whole(&row.field, operator.map(|key| &**key))
                .then_some(PowerSearchValue::Empty),
        };
        if let Some((operator, value)) = operator.zip(value) {
            let filter = PowerSearchFilter::new(row.field.clone(), operator.clone(), value);
            self.add(filter, window, cx);
        } else {
            let query = row.opening_query.clone().unwrap_or_default();
            editor.add(&row.field, operator.map(|key| &**key), query, cx);
        }
    }
}

/// How many results were last said, to say only what changes.
#[derive(Default)]
struct SaidCount {
    shown: Option<SharedString>,
    says: bool,
}

impl RenderOnce for PowerSearch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        let config = Rc::new(self.config);
        let zone = resolve_zone(self.timezone.as_deref()).map(|(_, zone)| zone);
        let is_fixed = self.disabled || self.read_only;

        let texts: Vec<_> = self
            .filters
            .iter()
            .map(|filter| TokenText::of(filter, &config, self.max_token_length, zone.as_ref(), cx))
            .collect();
        let ids: Vec<SharedString> = self
            .filters
            .iter()
            .enumerate()
            .map(|(i, f)| format!("filter-{i}-{}-{}", f.field, f.operator).into())
            .collect();
        let current = Rc::new(Current {
            filters: self.filters,
            ids,
            config: config.clone(),
            on_change: self.on_change,
        });

        let handle = {
            let kept = window.use_keyed_state(named(&self.id, "handle"), cx, |_, _| {
                PowerSearchHandle::default()
            });
            self.handle.unwrap_or_else(|| kept.read(cx).clone())
        };
        let rows: Rows = window
            .use_keyed_state(named(&self.id, "rows"), cx, |_, _| Rows::default())
            .read(cx)
            .clone();
        let state = window.use_keyed_state(named(&self.id, "editor-state"), cx, |_, cx| {
            EditorState::new(cx)
        });
        let editor = Editor {
            id: named(&self.id, "editor"),
            state: state.clone(),
            config: config.clone(),
            on_save: {
                let current = current.clone();
                Rc::new(move |index, filter, window, cx| match (index, filter) {
                    (None, Some(filter)) => current.add(filter, window, cx),
                    (Some(index), Some(filter)) => current.replace(index, filter, window, cx),
                    (Some(index), None) => current.retain(|other| other != index, window, cx),
                    (None, None) => {}
                })
            },
            on_close: {
                let handle = handle.clone();
                Rc::new(move |window, cx| handle.focus(window, cx))
            },
            save_label: self
                .save_button_label
                .unwrap_or_else(|| translate(cx, "@astryx.powersearch.editor.apply", &[])),
            max_items: self.max_operator_menu_items,
            zone,
        };
        let edited = state.read(cx).edited();
        if state.read(cx).is_open()
            && (is_fixed || edited.is_some_and(|index| index >= current.filters.len()))
        {
            state.update(cx, |state, _| state.shut());
        }

        let count = self.result_count.map(|count| match count {
            PowerSearchResultCount::Text(text) => text,
            PowerSearchResultCount::Count(count) => {
                let count = i64::try_from(count).unwrap_or(i64::MAX);
                translate(
                    cx,
                    "@astryx.powersearch.resultCount",
                    &[("count", count.into())],
                )
            }
        });
        let said = {
            let shown = count.clone();
            let said = window.use_keyed_state(named(&self.id, "said"), cx, move |_, _| SaidCount {
                shown,
                says: false,
            });
            said.update(cx, |said, _| {
                if said.shown != count {
                    said.shown.clone_from(&count);
                    said.says = true;
                }
                said.shown.clone().filter(|_| said.says)
            })
        };
        let end_content = (count.is_some() || self.end_content.is_some()).then(|| {
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(t.space.s2))
                .children(count.map(|count| {
                    div()
                        .flex_none()
                        .type_style(&t.text.supporting)
                        .text_color(t.color.text_secondary.hsla())
                        .child(exact_line(count).read(window, cx))
                }))
                .children(self.end_content)
        });

        let items: Vec<_> = current
            .ids
            .iter()
            .zip(&texts)
            .map(|(id, text)| SearchableItem::new(id.clone(), text.full.clone()))
            .collect();
        let source = if is_fixed {
            SearchSource::new([])
        } else {
            source(
                config.clone(),
                rows.clone(),
                self.max_search_results,
                self.max_operator_menu_items,
            )
        };
        let label = self
            .label
            .unwrap_or_else(|| translate(cx, "@astryx.powersearch.label", &[]));
        let placeholder = self
            .placeholder
            .unwrap_or_else(|| translate(cx, "@astryx.powersearch.placeholder", &[]));
        let cleared = if current.filters.iter().any(|filter| filter.is_read_only) {
            "@astryx.powersearch.editableFiltersRemoved"
        } else {
            "@astryx.powersearch.allFiltersRemoved"
        };
        let removable = {
            let current = current.clone();
            let read_only = self.read_only;
            move |item: &SearchableItem| {
                let index = current.ids.iter().position(|id| id == item.id());
                let filter = index.and_then(|index| current.filters.get(index));
                !read_only && filter.is_none_or(|filter| !filter.is_read_only)
            }
        };
        let on_change = {
            let (current, editor, rows) = (current.clone(), editor.clone(), rows.clone());
            move |change: &TokenizerChange, window: &mut Window, cx: &mut App| {
                if change.kind == TokenizerChangeKind::Remove {
                    let kept = |index: usize| {
                        let id = &current.ids[index];
                        change.items.iter().any(|item| item.id() == id)
                    };
                    current.retain(kept, window, cx);
                } else {
                    let row = rows.borrow().get(change.item.id()).cloned();
                    if let Some(row) = row {
                        current.pick(&row, &editor, window, cx);
                    }
                }
            }
        };
        let render_token = {
            let (current, editor) = (current.clone(), editor.clone());
            let (size, disabled) = (self.size, self.disabled);
            let texts = Rc::new(texts);
            move |item: &SearchableItem,
                  remove: Rc<dyn Fn(&mut Window, &mut App)>,
                  _: &mut Window,
                  cx: &mut App| {
                let index = current.ids.iter().position(|id| id == item.id());
                let index = index.unwrap_or_default();
                let filter = &current.filters[index];
                let style = TokenStyle {
                    size,
                    disabled,
                    is_fixed: is_fixed || filter.is_read_only,
                    is_edited: edited == Some(index),
                };
                token(
                    item.id(),
                    index,
                    &texts[index],
                    style,
                    &current,
                    &editor,
                    remove,
                    cx,
                )
            }
        };
        let field = Tokenizer::new(self.id.clone(), label, source)
            .label_hidden(self.label_hidden)
            .placeholder(placeholder)
            .value(items)
            .has_entries_on_focus(!is_fixed)
            .debounce(Duration::ZERO)
            .max_menu_items(MAX_ROWS)
            .has_clear(self.has_clear && !self.read_only)
            .token_overflow_behavior(self.overflow)
            .status_variant(self.status_variant)
            .disabled(self.disabled)
            .autofocus(self.autofocus)
            .text_focus(handle.0)
            .removable(removable, translate(cx, cleared, &[]))
            .on_change(on_change)
            .render_token(render_token)
            .render_item({
                let config = config.clone();
                move |item, window, cx| row_element(item, &rows, &config, window, cx)
            })
            .when_some(self.size, Tokenizer::size)
            .when_some(self.status, Tokenizer::status)
            .when_some(self.disabled_message, Tokenizer::disabled_message)
            .when_some(self.menu_width, Tokenizer::menu_width)
            .when_some(self.width, Tokenizer::width)
            .when_some(self.start_icon, Tokenizer::start_icon)
            .when_some(self.start_icon_named, |this, name| {
                this.start_icon_named(&name)
            })
            .when_some(end_content, Tokenizer::end_content)
            .when_some(self.on_focus, |this, handler| {
                this.on_focus(move |(), window, cx| handler(window, cx))
            })
            .when_some(self.on_blur, |this, handler| {
                this.on_blur(move |(), window, cx| handler(window, cx))
            });

        let popup = named(&self.id, "popup-place");
        let gap = t.space.s1;
        let placed = place(
            &popup,
            editor::SIDE,
            PopoverAlignment::Start,
            gap,
            window,
            cx,
        );
        let name = edited.and_then(|index| {
            let filter = current.filters.get(index)?;
            Some(
                TokenText::of(
                    filter,
                    &config,
                    self.max_token_length,
                    editor.zone.as_ref(),
                    cx,
                )
                .full,
            )
        });
        let surface = editor.surface(&placed, gap, name, window, cx);
        let is_open = surface.is_some();
        let frame = div()
            .relative()
            .child(field)
            .child(placed.measure_trigger(is_open))
            .children(said.map(|text| announcement(named(&self.id, "count"), text)));
        Popup::new(popup, frame)
            .anchor(anchor(editor::SIDE, PopoverAlignment::Start))
            .offset(px(gap))
            .when_some(placed.boundary, Popup::boundary)
            .when_some(surface, Popup::content)
    }
}

#[derive(Clone, Copy)]
struct TokenStyle {
    size: Option<ElementSize>,
    disabled: bool,
    /// Whether it can be neither edited nor removed.
    is_fixed: bool,
    /// Whether its filter is in the editor.
    is_edited: bool,
}

/// The token of the filter at `index`.
fn token(
    id: &SharedString,
    index: usize,
    text: &TokenText,
    style: TokenStyle,
    current: &Rc<Current>,
    editor: &Editor,
    remove: Rc<dyn Fn(&mut Window, &mut App)>,
    cx: &App,
) -> Token {
    let filter = &current.filters[index];
    let is_whole = current.is_whole(&filter.field, Some(&filter.operator));
    let parts = keeps_parts(cx);
    let label = if parts { &text.label } else { &text.full };
    let value = text.value.clone().filter(|_| parts);
    let photo = match &filter.value {
        PowerSearchValue::EntityList(entities) => match &entities[..] {
            [only] => only.photo.clone().zip(Some(only.label.clone())),
            _ => None,
        },
        _ => None,
    };
    let weight = cx.tokens().font.weight.bold;
    let token = Token::new(editor_token_id(editor, id), label.clone())
        .disabled(style.disabled)
        .faded_by(DISABLED_OPACITY)
        .named(text.full.clone())
        .remove_named(text.full.clone())
        .flex_none()
        .max_w_full()
        .when_some(style.size, Token::size)
        .when_some(photo, |token, (photo, name)| {
            let id = named(&editor_token_id(editor, id), "photo");
            token.icon(Avatar::new(id).src(photo).name(name).size_px(16.0))
        })
        .when_some(value, |token, value| {
            token.end_content(
                div()
                    .flex_none()
                    .font_weight(FontWeight(weight))
                    .child(exact_line(value)),
            )
        });
    if style.is_fixed {
        return token;
    }
    let (current, editor) = (current.clone(), editor.clone());
    token
        .when(!is_whole, |token| token.opens_dialog(style.is_edited))
        .on_click(move |_, window, cx| {
            let filter = &current.filters[index];
            if is_whole {
                let empty = PowerSearchValue::Empty;
                let filter =
                    PowerSearchFilter::new(filter.field.clone(), filter.operator.clone(), empty);
                current.replace(index, filter, window, cx);
            } else {
                editor.edit(index, filter.clone(), cx);
            }
        })
        .on_remove(move |_, window, cx| remove(window, cx))
}

fn editor_token_id(editor: &Editor, id: &SharedString) -> ElementId {
    ElementId::from((editor.id.clone(), id.clone()))
}
