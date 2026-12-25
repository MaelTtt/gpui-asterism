//! What searches as you type and lists what it finds under the field, as
//! Astryx's `BaseTypeahead`: the search and its delay, the highlight and its
//! keys, and the popup. The field around it is the caller's.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

use asterism_tokens::{Component, Tokens};
use gpui::{
    AnyElement, App, ElementId, Entity, InteractiveElement, IntoElement, ParentElement as _,
    Pixels, Role, ScrollHandle, SharedString, StatefulInteractiveElement as _, Styled as _, Task,
    Window,
    base::{
        TestSupportExt as _,
        input::{
            Enter, Escape, IndentInline, InputState, MoveDown, MoveEnd, MoveHome, MoveUp,
            OutdentInline,
        },
    },
    point,
    prelude::FluentBuilder as _,
    px,
};

use crate::mirror::div;
use unicode_segmentation::UnicodeSegmentation as _;

use super::{
    AstryxValue as _, ElementSize, TypeaheadItem,
    command_palette::grouped,
    icon::{Glyph, icon},
    option_layer::{OptionLayer, option_group, reveals},
    popover::Placed,
    search_source::{Found, SearchSource, SearchableItem, Source, StagedSearch, matching, ready},
    selector_field::Motion,
    text_field::ChangeHandler,
    wrapped_text::wrapped_content,
};
use crate::{
    AsterismStyled as _,
    i18n::translate,
    theme::{ActiveTheme as _, ColorExt as _},
};

/// The popup's `maxHeight` (`DROPDOWN_MAX_HEIGHT` in `BaseTypeahead.tsx`).
const MAX_HEIGHT: f32 = 300.0;

pub(super) type OpenChange = Rc<dyn Fn(&bool, &mut Window, &mut App)>;
pub(super) type RenderItem = Rc<dyn Fn(&SearchableItem, &mut Window, &mut App) -> AnyElement>;
pub(super) type Pick = Rc<dyn Fn(&SearchableItem, &mut Window, &mut App)>;
/// Handles an Escape the list has no use for; whether it did.
type OnEscape = Rc<dyn Fn(&mut Window, &mut App) -> bool>;

/// What a render asks of the search.
#[derive(Clone)]
pub(super) struct SearchProps {
    pub(super) source: SearchSource,
    pub(super) debounce: Duration,
    /// How many characters a text takes to be searched.
    pub(super) min_query_length: usize,
    pub(super) max_items: usize,
    /// Whether the list shows before anything is typed.
    pub(super) entries_on_focus: bool,
    pub(super) disabled: bool,
    /// What a field that holds several items has picked.
    pub(super) choices: Option<Choices>,
    pub(super) on_change_query: Option<ChangeHandler>,
    pub(super) on_open_change: Option<OpenChange>,
}

impl SearchProps {
    /// Whether the field takes no more items.
    fn is_full(&self) -> bool {
        self.choices.as_ref().is_some_and(|choices| choices.full)
    }

    fn holds(&self, item: &SearchableItem) -> bool {
        self.choices
            .as_ref()
            .is_some_and(|choices| choices.held.iter().any(|held| held.id == item.id))
    }
}

/// The items a field holds, which its list leaves out.
#[derive(Clone)]
pub(super) struct Choices {
    pub(super) held: Vec<SearchableItem>,
    /// Whether it takes no more of them.
    pub(super) full: bool,
    /// Whether the text itself can be picked, from a row after the results.
    pub(super) creates: bool,
}

impl Choices {
    fn same_items(&self, other: &Self) -> bool {
        let ids = |choices: &Self| -> Vec<SharedString> {
            choices.held.iter().map(|item| item.id.clone()).collect()
        };
        ids(self) == ids(other)
    }

    /// What picking the text `query` adds, unless it is held or `found`
    /// already.
    fn created(&self, query: &str, found: &[SearchableItem]) -> Option<SharedString> {
        let text = query.trim();
        let named = |item: &SearchableItem| item.label.to_lowercase() == text.to_lowercase();
        let offered = self.creates
            && !self.full
            && !text.is_empty()
            && !self
                .held
                .iter()
                .any(|item| *item.id == *text || named(item))
            && !found.iter().any(named);
        offered.then(|| text.to_owned().into())
    }
}

/// The id of the row that picks the text typed, which no item of an app has.
const CREATED: &str = "\0created";

/// The search of one field, kept across frames.
pub(super) struct SearchList {
    props: RefCell<Rc<SearchProps>>,
    query: RefCell<SharedString>,
    /// The text the `rows` answer; none once they are out of date.
    answered: RefCell<Option<SharedString>>,
    /// In the order they are listed.
    rows: RefCell<Vec<SearchableItem>>,
    /// The text the last row picks, if it is the one that picks the text.
    created: RefCell<Option<SharedString>>,
    /// The items picked since the list was kept open for more.
    kept: RefCell<Vec<SharedString>>,
    /// The highlighted row, by id, so that it stays on its item when the
    /// list changes around it.
    highlighted: RefCell<Option<SharedString>>,
    /// Whether the pointer put the highlight there.
    pointed: Cell<bool>,
    /// Whether to scroll to the highlighted row once it is placed.
    reveal: Cell<bool>,
    scroll: ScrollHandle,
    open: Cell<bool>,
    /// The wait before a search or the search itself, dropped to cancel it.
    pending: RefCell<Option<Task<()>>>,
    busy: Cell<bool>,
    /// The outcome of the last search, for assistive technology.
    said: RefCell<Option<SharedString>>,
    /// What the field said of the change the list reloads for.
    told: RefCell<Option<SharedString>>,
}

impl SearchList {
    pub(super) fn new(props: SearchProps) -> Self {
        Self {
            props: RefCell::new(Rc::new(props)),
            query: RefCell::default(),
            answered: RefCell::default(),
            rows: RefCell::default(),
            created: RefCell::default(),
            kept: RefCell::default(),
            highlighted: RefCell::default(),
            pointed: Cell::default(),
            reveal: Cell::default(),
            scroll: ScrollHandle::new(),
            open: Cell::default(),
            pending: RefCell::default(),
            busy: Cell::default(),
            said: RefCell::default(),
            told: RefCell::default(),
        }
    }

    /// A list whose field opens with the text `query`.
    pub(super) fn opened_with(self, query: SharedString) -> Self {
        *self.query.borrow_mut() = query;
        self
    }

    fn props(&self) -> Rc<SearchProps> {
        self.props.borrow().clone()
    }

    pub(super) fn query(&self) -> SharedString {
        self.query.borrow().clone()
    }

    pub(super) fn is_open(&self) -> bool {
        self.open.get()
    }

    /// Whether a search runs, which its delay does not count as.
    pub(super) fn is_busy(&self) -> bool {
        self.busy.get()
    }

    pub(super) fn said(&self) -> Option<SharedString> {
        self.said.borrow().clone()
    }

    pub(super) fn say(&self, text: SharedString) {
        *self.told.borrow_mut() = Some(text.clone());
        *self.said.borrow_mut() = Some(text);
    }

    /// Takes this render's props. What they change that reaches the app's
    /// handlers waits until the render is over.
    pub(super) fn sync(self: &Rc<Self>, props: SearchProps, window: &Window, cx: &mut App) {
        let next = Rc::new(props);
        let last = self.props.replace(next.clone());
        if next.disabled {
            if !last.disabled {
                self.cancel();
                *self.answered.borrow_mut() = None;
            }
            if self.is_open() {
                let this = self.clone();
                window.defer(cx, move |window, cx| this.close(window, cx));
            }
            return;
        }
        let same_choices = match (&last.choices, &next.choices) {
            (Some(last), Some(next)) => last.full == next.full && last.same_items(next),
            _ => true,
        };
        if !same_choices {
            // Items taken away since would be missing from the answer.
            let was_answered = self.answered.borrow().is_some();
            self.rows.borrow_mut().retain(|item| !next.holds(item));
            let this = self.clone();
            window.defer(cx, move |window, cx| this.reload(was_answered, window, cx));
        }
        match (&last.source.0, &next.source.0) {
            (last, next) if next.continues(last) => {}
            // Read again at each frame, so a changed list shows at once.
            (_, Source::Fixed(_)) if self.is_open() => {
                if let Some(answered) = self.answered.borrow().clone() {
                    self.refill(&answered, &next);
                }
            }
            (_, Source::Fixed(_)) => {}
            _ => {
                let again = same_choices && (self.is_open() || self.is_busy());
                self.cancel();
                *self.answered.borrow_mut() = None;
                if again {
                    let this = self.clone();
                    window.defer(cx, move |window, cx| this.search(window, cx));
                }
            }
        }
    }

    /// Brings the list up to date once the app holds other items than
    /// before. A closed list stays closed.
    fn reload(self: &Rc<Self>, was_answered: bool, window: &mut Window, cx: &mut App) {
        let (props, query) = (self.props(), self.query());
        let kept = self.kept.take();
        let told = self.told.take();
        let waits = self.pending.borrow().is_some();
        if props.is_full() || (!self.is_open() && !waits) {
            self.close(window, cx);
            *self.answered.borrow_mut() = None;
        } else if !kept.is_empty() {
            let is_held = |id: &SharedString| {
                let choices = props.choices.as_ref();
                choices.is_some_and(|choices| choices.held.iter().any(|item| item.id == *id))
            };
            if self.rows.borrow().is_empty() || !kept.iter().any(is_held) {
                self.close(window, cx);
            }
            window.refresh();
        } else if query.is_empty() && was_answered && !waits && self.rows.borrow().is_empty() {
            self.close(window, cx);
        } else if Self::searches(&query, &props) {
            self.search(window, cx);
            // An answer that comes at once is said after the change, as
            // Astryx joins what it announces in one frame.
            let mut said = self.said.borrow_mut();
            *said = match (told, said.take()) {
                (Some(told), Some(count)) if told != count => {
                    Some(format!("{told} {count}").into())
                }
                (told, said) => said.or(told),
            };
        } else {
            self.offer_created(window, cx);
        }
    }

    /// Lists what a fixed source finds for `query` now.
    fn refill(&self, query: &str, props: &SearchProps) {
        if let Source::Fixed(items) = &props.source.0 {
            let found = if Self::searches(query, props) {
                matching(items, query)
            } else {
                Vec::new()
            };
            self.fill(found, query, props);
        }
    }

    /// Lists the `found` items the field does not hold, then the row that
    /// picks `query` itself; how many there are, those over the most the list
    /// shows included.
    fn fill(&self, mut found: Vec<SearchableItem>, query: &str, props: &SearchProps) -> usize {
        found.retain(|item| !props.holds(item));
        let mut count = found.len();
        let mut rows = listed(found, props.max_items);
        let choices = props.choices.as_ref();
        let created = choices.and_then(|choices| choices.created(query, &rows));
        if created.is_some() {
            count += 1;
            // Its label is translated where it is drawn.
            rows.push(SearchableItem::new(CREATED, query.trim().to_owned()));
        }
        *self.created.borrow_mut() = created;
        *self.rows.borrow_mut() = rows;
        count
    }

    /// Opens the list on the row that picks the text alone, for a text too
    /// short to search; closes it without one.
    fn offer_created(&self, window: &mut Window, cx: &mut App) {
        let query = self.query();
        if self.fill(Vec::new(), &query, &self.props()) == 0 {
            self.forget();
            self.close(window, cx);
            return;
        }
        *self.answered.borrow_mut() = Some(query);
        self.highlight_first();
        self.show(window, cx);
    }

    /// The text `item` adds, if it is the row that picks the text.
    pub(super) fn creates(&self, item: &SearchableItem) -> Option<SharedString> {
        let created = self.created.borrow().clone();
        created.filter(|_| *item.id == *CREATED)
    }

    /// Keeps the list open for another pick after `item`, with the highlight
    /// on the row after it, or before it at the end. Only a list that shows
    /// before anything is typed stays, and only with another row left.
    pub(super) fn keep(&self, item: &SearchableItem) -> bool {
        let settled = self.is_open()
            && self.is_answered()
            && self.query.borrow().is_empty()
            && self.pending.borrow().is_none()
            && !self.props().is_full();
        let rows = self.rows.borrow();
        let at = rows.iter().position(|row| row.id == item.id);
        let next = at.filter(|_| settled).and_then(|at| {
            let before = at.checked_sub(1).and_then(|at| rows.get(at));
            rows.get(at + 1).or(before)
        });
        let Some(next) = next else {
            return false;
        };
        *self.highlighted.borrow_mut() = Some(next.id.clone());
        self.reveal.set(true);
        self.kept.borrow_mut().push(item.id.clone());
        true
    }

    /// Whether `query` is one to search. Below the least length no search
    /// runs, so the list does not say that nothing matches a text nobody
    /// looked for.
    fn searches(query: &str, props: &SearchProps) -> bool {
        if props.is_full() {
            false
        } else if query.is_empty() {
            props.entries_on_focus
        } else {
            query.graphemes(true).count() >= props.min_query_length
        }
    }

    fn is_answered(&self) -> bool {
        self.answered.borrow().as_ref() == Some(&*self.query.borrow())
    }

    /// Takes the text typed, and searches it after the delay.
    pub(super) fn edit(self: &Rc<Self>, query: &SharedString, window: &mut Window, cx: &mut App) {
        let props = self.props();
        *self.query.borrow_mut() = query.clone();
        *self.said.borrow_mut() = None;
        *self.told.borrow_mut() = None;
        self.kept.borrow_mut().clear();
        self.cancel();
        if let Some(handler) = &props.on_change_query {
            handler(query, window, cx);
        }
        if !Self::searches(query, &props) {
            self.offer_created(window, cx);
        } else if props.debounce.is_zero() {
            self.search(window, cx);
        } else {
            let weak = Rc::downgrade(self);
            let wait = window.spawn(cx, async move |cx| {
                cx.background_executor().timer(props.debounce).await;
                let _ = cx.update(|window, cx| {
                    if let Some(this) = weak.upgrade() {
                        this.search(window, cx);
                    }
                });
            });
            *self.pending.borrow_mut() = Some(wait);
        }
        window.refresh();
    }

    /// Searches the text now.
    fn search(self: &Rc<Self>, window: &mut Window, cx: &mut App) {
        self.cancel();
        let (props, query) = (self.props(), self.query());
        let search = match &props.source.0 {
            Source::Fixed(items) => {
                self.answer(query.clone(), matching(items, &query), window, cx);
                return;
            }
            Source::Search { search, .. } => search,
            Source::Staged { search, .. } => {
                self.search_in_stages(&query, search.clone(), window, cx);
                return;
            }
        };
        let mut task = search(&query, window, cx);
        if let Some(items) = ready(&mut task) {
            self.answer(query, items, window, cx);
            return;
        }
        self.busy.set(true);
        let weak = Rc::downgrade(self);
        let pending = window.spawn(cx, async move |cx| {
            let items = task.await;
            let _ = cx.update(|window, cx| {
                if let Some(this) = weak.upgrade() {
                    this.cancel();
                    this.answer(query, items, window, cx);
                }
            });
        });
        *self.pending.borrow_mut() = Some(pending);
        window.refresh();
    }

    /// Lists what the source knows of `query` at once, then what it finds
    /// later after that, where the highlight stays.
    fn search_in_stages(
        self: &Rc<Self>,
        query: &SharedString,
        search: StagedSearch,
        window: &mut Window,
        cx: &mut App,
    ) {
        let found: Rc<RefCell<Vec<SearchableItem>>> = Rc::default();
        let add: Found = {
            let (weak, found, query) = (Rc::downgrade(self), found.clone(), query.clone());
            Rc::new(move |items, window, cx| {
                let Some(this) = weak.upgrade().filter(|_| !items.is_empty()) else {
                    return;
                };
                let is_first = found.borrow().is_empty();
                found.borrow_mut().extend(items);
                this.fill(found.borrow().clone(), &query, &this.props());
                *this.answered.borrow_mut() = Some(query.clone());
                if is_first {
                    this.highlight_first();
                }
                this.show(window, cx);
            })
        };
        let (items, rest) = search(query, add, window, cx);
        let Some(rest) = rest else {
            self.answer(query.clone(), items, window, cx);
            return;
        };
        self.busy.set(true);
        if !items.is_empty() {
            found.borrow_mut().clone_from(&items);
            self.answer(query.clone(), items, window, cx);
            *self.said.borrow_mut() = None;
        }
        let (weak, query) = (Rc::downgrade(self), query.clone());
        let pending = window.spawn(cx, async move |cx| {
            rest.await;
            let _ = cx.update(|window, cx| {
                let Some(this) = weak.upgrade() else {
                    return;
                };
                this.cancel();
                let found = found.take();
                if found.is_empty() {
                    this.answer(query, found, window, cx);
                } else {
                    let count = this.fill(found, &query, &this.props());
                    this.say_count(count, cx);
                    window.refresh();
                }
            });
        });
        *self.pending.borrow_mut() = Some(pending);
        window.refresh();
    }

    fn say_count(&self, found: usize, cx: &App) {
        let count = i64::try_from(found).unwrap_or(i64::MAX);
        *self.said.borrow_mut() = (found > 0).then(|| {
            let count = &[("count", count.into())];
            translate(cx, "@astryx.typeahead.resultCount", count)
        });
    }

    fn answer(
        &self,
        query: SharedString,
        items: Vec<SearchableItem>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let found = self.fill(items, &query, &self.props());
        let typed = !query.is_empty();
        *self.answered.borrow_mut() = Some(query);
        self.highlight_first();
        self.scroll.set_offset(point(px(0.0), px(0.0)));
        // What a field said of a pick stays while the list behind it reloads.
        if typed {
            self.say_count(found, cx);
        }
        if typed || found > 0 {
            self.show(window, cx);
        } else {
            self.close(window, cx);
        }
    }

    fn cancel(&self) {
        drop(self.pending.take());
        self.busy.set(false);
    }

    fn forget(&self) {
        self.rows.borrow_mut().clear();
        *self.created.borrow_mut() = None;
        *self.answered.borrow_mut() = None;
    }

    fn show(&self, window: &mut Window, cx: &mut App) {
        self.set_open(true, window, cx);
    }

    /// Closes the list, and drops a search that would open it again. The
    /// next opening searches the text it was for.
    pub(super) fn close(&self, window: &mut Window, cx: &mut App) {
        self.cancel();
        *self.highlighted.borrow_mut() = None;
        self.kept.borrow_mut().clear();
        self.set_open(false, window, cx);
    }

    fn set_open(&self, open: bool, window: &mut Window, cx: &mut App) {
        window.refresh();
        if self.open.replace(open) == open {
            return;
        }
        if let Some(handler) = &self.props().on_open_change {
            handler(&open, window, cx);
        }
    }

    /// Opens the list with what it already found for the text, or finds it.
    pub(super) fn reopen(
        self: &Rc<Self>,
        highlight_first: bool,
        window: &mut Window,
        cx: &mut App,
    ) {
        let (props, query) = (self.props(), self.query());
        if props.disabled || self.is_open() || self.is_busy() {
            return;
        }
        if !Self::searches(&query, &props) {
            self.offer_created(window, cx);
            return;
        }
        if self.is_answered() {
            self.refill(&query, &props);
            if !self.rows.borrow().is_empty() {
                if highlight_first {
                    self.highlight_first();
                }
                self.show(window, cx);
                return;
            }
            // Focus alone does not bring back that nothing matched.
            if !highlight_first {
                return;
            }
        }
        self.search(window, cx);
    }

    /// Opens the list as the field takes focus, or on a press in one that
    /// has it. A search still waiting for its delay opens it by itself.
    pub(super) fn focus(self: &Rc<Self>, window: &mut Window, cx: &mut App) {
        if self.pending.borrow().is_none() {
            self.reopen(false, window, cx);
        }
    }

    /// Empties the text and the list. `report` says whether the app hears of
    /// it, if there was a text.
    pub(super) fn clear(&self, report: bool, window: &mut Window, cx: &mut App) {
        let had_text = !self.query.take().is_empty();
        self.forget();
        if report
            && had_text
            && let Some(handler) = &self.props().on_change_query
        {
            handler(&SharedString::default(), window, cx);
        }
        self.close(window, cx);
    }

    fn highlight_first(&self) {
        let first = self.rows.borrow().first().map(|item| item.id.clone());
        *self.highlighted.borrow_mut() = first;
        self.pointed.set(false);
        self.reveal.set(false);
    }

    /// The row Enter picks, to read out as it changes: focus stays in the
    /// field. The pointer's moves say nothing.
    pub(super) fn said_option(&self) -> Option<SharedString> {
        let quiet = self.pointed.get() || !self.is_open();
        self.choice().filter(|_| !quiet).map(|item| item.label)
    }

    /// Where the highlight is in the list.
    fn highlighted(&self) -> Option<usize> {
        let id = self.highlighted.borrow();
        let id = id.as_ref()?;
        self.rows.borrow().iter().position(|item| item.id == *id)
    }

    fn step(&self, motion: Motion) {
        let rows = self.rows.borrow();
        if let Some(at) = step(self.highlighted(), motion, rows.len()) {
            *self.highlighted.borrow_mut() = Some(rows[at].id.clone());
            self.pointed.set(false);
            self.reveal.set(true);
        }
    }

    /// The row Enter picks: none while the list still answers an earlier
    /// text.
    fn choice(&self) -> Option<SearchableItem> {
        let at = self.highlighted().filter(|_| self.is_answered())?;
        self.rows.borrow().get(at).cloned()
    }

    /// Whether the list says that nothing matches: a newer text keeps it
    /// quiet until it is answered.
    pub(super) fn found_nothing(&self) -> bool {
        self.rows.borrow().is_empty()
            && !self.is_busy()
            && !self.query.borrow().is_empty()
            && self.is_answered()
    }

    /// The keys of the list, on an element around the field's `editor`,
    /// which they reach first.
    pub(super) fn keys<E: InteractiveElement>(
        self: &Rc<Self>,
        element: E,
        editor: &Entity<InputState>,
        on_pick: Pick,
        on_escape: OnEscape,
    ) -> E {
        // An input method moves through its own candidates with these keys.
        let list = {
            let (this, editor) = (self.clone(), editor.clone());
            move |cx: &App| (!editor.read(cx).is_composing()).then(|| this.clone())
        };
        let moves = |motion: Motion| {
            let list = list.clone();
            move |window: &mut Window, cx: &mut App| {
                if let Some(list) = list(cx).filter(|list| list.is_open()) {
                    list.step(motion);
                    cx.stop_propagation();
                    window.refresh();
                }
            }
        };
        let (next, previous) = (moves(Motion::Next), moves(Motion::Previous));
        let (first, last) = (moves(Motion::First), moves(Motion::Last));
        let (down, enter, escape) = (list.clone(), list.clone(), list);
        let (tab, tab_back) = (self.clone(), self.clone());
        element
            .capture_action(move |_: &MoveDown, window, cx| {
                next(window, cx);
                if let Some(list) = down(cx).filter(|list| !list.is_open()) {
                    list.reopen(true, window, cx);
                    cx.stop_propagation();
                }
            })
            .capture_action(move |_: &MoveUp, window, cx| previous(window, cx))
            .capture_action(move |_: &MoveHome, window, cx| first(window, cx))
            .capture_action(move |_: &MoveEnd, window, cx| last(window, cx))
            .capture_action(move |_: &Enter, window, cx| {
                if let Some(list) = enter(cx).filter(|list| list.is_open()) {
                    cx.stop_propagation();
                    if let Some(item) = list.choice() {
                        on_pick(&item, window, cx);
                    }
                }
            })
            .capture_action(move |_: &Escape, window, cx| {
                let Some(list) = escape(cx) else {
                    return;
                };
                if list.is_open() {
                    list.close(window, cx);
                    cx.stop_propagation();
                } else if on_escape(window, cx) {
                    cx.stop_propagation();
                } else {
                    list.cancel();
                    window.refresh();
                }
            })
            .capture_action(move |_: &IndentInline, window, cx| tab.close(window, cx))
            .capture_action(move |_: &OutdentInline, window, cx| tab_back.close(window, cx))
    }
}

/// The `items` a list shows, at most `max`, in the order it shows them:
/// those without a group first, then group by group.
fn listed(mut items: Vec<SearchableItem>, max: usize) -> Vec<SearchableItem> {
    items.truncate(max);
    if items.iter().all(|item| item.group.is_none()) {
        return items;
    }
    let mut groups = grouped(items);
    if groups.last().is_some_and(|(name, _)| name.is_none()) {
        groups.rotate_right(1);
    }
    groups.into_iter().flat_map(|(_, items)| items).collect()
}

/// Where `motion` takes the highlight among `count` rows, around at the
/// ends.
fn step(current: Option<usize>, motion: Motion, count: usize) -> Option<usize> {
    let last = count.checked_sub(1)?;
    Some(match (motion, current) {
        (Motion::Next, Some(at)) if at < last => at + 1,
        (Motion::Previous, Some(at)) if at > 0 => at - 1,
        (Motion::Next | Motion::First, _) => 0,
        (Motion::Previous | Motion::Last, _) => last,
    })
}

/// What `content` says, when it is a plain text.
pub(super) fn plain_text(content: &mut AnyElement) -> Option<SharedString> {
    if let Some(text) = content.downcast_mut::<SharedString>() {
        return Some(text.clone());
    }
    content
        .downcast_mut::<&'static str>()
        .map(|text| (*text).into())
}

/// What one frame of the popup is drawn from.
pub(super) struct SearchPopup {
    pub(super) id: ElementId,
    pub(super) size: ElementSize,
    /// The chosen item's id.
    pub(super) value: Option<SharedString>,
    pub(super) render_item: Option<RenderItem>,
    pub(super) empty: Option<AnyElement>,
    pub(super) placed: Placed,
    pub(super) gap: f32,
    /// How wide it is, if it does not follow its rows; no less than the
    /// field.
    pub(super) width: Option<Pixels>,
    pub(super) on_pick: Pick,
}

impl SearchPopup {
    /// The popup under the field, while `list` is open.
    pub(super) fn render(
        mut self,
        list: &Rc<SearchList>,
        t: &Rc<Tokens>,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        for part in [
            Component::TypeaheadPopup,
            Component::TypeaheadDropdown,
            Component::TypeaheadEmptyState,
        ] {
            let _ = t.component(part, &[]);
        }
        // One whose last item was just picked closes after this frame.
        let emptied = list.query.borrow().is_empty() && list.rows.borrow().is_empty();
        if !list.is_open() || emptied {
            return None;
        }
        let rows = if list.found_nothing() {
            let text = self.empty.take().unwrap_or_else(|| {
                translate(cx, "@astryx.typeahead.emptySearchResults", &[]).into_any_element()
            });
            vec![
                div()
                    .p(px(t.space.s3))
                    .text_center()
                    .type_style(&t.text.supporting)
                    .text_color(t.color.text_secondary.hsla())
                    .child(wrapped_content(text))
                    .into_any_element(),
            ]
        } else {
            self.rows(list, t, window, cx)
        };
        let trigger = self.placed.geometry.read(cx).trigger.unwrap_or_default();
        let closes = list.clone();
        let layer = OptionLayer {
            id: self.id,
            label: translate(cx, "@astryx.typeahead.searchResults", &[]),
            placed: self.placed,
            gap: self.gap,
            waits_at: trigger.origin,
            min_width: trigger.size.width,
            width: self.width,
            max_height: px(MAX_HEIGHT),
            scroll: list.scroll.clone(),
            rows,
            on_press_out: Rc::new(move |event, window, cx| {
                if !trigger.contains(&event.position) {
                    closes.close(window, cx);
                }
            }),
        };
        Some(layer.render(t, window, cx))
    }

    /// The rows, each group of them under its heading.
    fn rows(
        &self,
        list: &Rc<SearchList>,
        t: &Tokens,
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<AnyElement> {
        let mut items = list.rows.borrow().clone();
        if let Some(last) = items.last_mut().filter(|item| *item.id == *CREATED) {
            let value = &[("value", last.label.clone().into())];
            last.label = translate(cx, "@astryx.tokenizer.create", value);
        }
        let highlighted = list.highlighted();
        let mut out = Vec::new();
        let mut at = 0;
        for group in items.chunk_by(|a, b| a.group == b.group) {
            let rows: Vec<_> = group
                .iter()
                .enumerate()
                .map(|(ix, item)| self.row(item, highlighted == Some(at + ix), list, t, window, cx))
                .collect();
            at += group.len();
            match &group[0].group {
                Some(heading) => out.push(option_group(&self.id, heading.clone(), rows, t)),
                None => out.extend(rows),
            }
        }
        out
    }

    fn row(
        &self,
        item: &SearchableItem,
        highlighted: bool,
        list: &Rc<SearchList>,
        t: &Tokens,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let selected = self.value.as_ref() == Some(&item.id);
        let mut props = vec![("size", self.size.astryx_name())];
        if highlighted {
            props.push(("highlighted", "highlighted"));
        }
        if selected {
            props.push(("selected", "selected"));
        }
        let _ = t.component(Component::TypeaheadOption, &props);
        let content = match &self.render_item {
            Some(render) => render(item, window, cx),
            None => TypeaheadItem::filling(item).into_any_element(),
        };
        let weight = if selected {
            t.font.weight.medium
        } else {
            t.text.body.weight
        };
        let check = selected.then(|| {
            let icons = cx.theme().astryx().icons;
            div().flex_none().child(icon(
                Glyph::Check.of(icons),
                f32::from(window.rem_size()),
                t.color.icon_primary.hsla(),
            ))
        });
        let (pick, picked) = (self.on_pick.clone(), item.clone());
        let (hover, hovered) = (list.clone(), item.id.clone());
        div()
            .id((self.id.clone(), item.id.clone()))
            .test_support()
            .role(Role::ListBoxOption)
            .aria_label(item.label.clone())
            .aria_selected(selected)
            .relative()
            .flex()
            .items_center()
            .w_full()
            .px(px(t.space.s2))
            .py(px(match self.size {
                ElementSize::Sm => t.space.s1,
                ElementSize::Md => t.space.s1_5,
                ElementSize::Lg => t.space.s2,
            }))
            .rounded(px(t.radius.element))
            .cursor_pointer()
            .type_style(&t.text.body)
            .font_weight(gpui::FontWeight(weight))
            .text_color(t.color.text_primary.hsla())
            .when(highlighted, |this| this.bg(t.color.overlay_hover.hsla()))
            .on_click(move |_, window, cx| pick(&picked, window, cx))
            // A list that opens under a resting pointer keeps the highlight
            // the keys gave it.
            .on_mouse_move(move |_, window, _| {
                let id = Some(hovered.clone());
                if *hover.highlighted.borrow() != id {
                    *hover.highlighted.borrow_mut() = id;
                    hover.pointed.set(true);
                    window.refresh();
                }
                hover.reveal.set(false);
            })
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .child(content),
            )
            .children(check)
            .when(highlighted && list.reveal.take(), |this| {
                this.child(reveals(&list.scroll))
            })
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_shows_items_without_a_group_first() {
        let items = [
            SearchableItem::new("a", "A").group("One"),
            SearchableItem::new("b", "B").group("Two"),
            SearchableItem::new("c", "C"),
            SearchableItem::new("d", "D").group("One"),
            SearchableItem::new("e", "E"),
        ];
        let ids = |max| -> Vec<SharedString> {
            let rows = listed(items.to_vec(), max);
            rows.into_iter().map(|item| item.id).collect()
        };
        assert_eq!(ids(10), ["c", "e", "a", "d", "b"]);
        // The first items found are kept, not the first listed.
        assert_eq!(ids(3), ["c", "a", "b"]);
    }

    #[test]
    fn the_highlight_goes_around() {
        assert_eq!(step(None, Motion::Next, 0), None);
        assert_eq!(step(None, Motion::Next, 3), Some(0));
        assert_eq!(step(None, Motion::Previous, 3), Some(2));
        assert_eq!(step(Some(2), Motion::Next, 3), Some(0));
        assert_eq!(step(Some(0), Motion::Previous, 3), Some(2));
        assert_eq!(step(Some(1), Motion::First, 3), Some(0));
        assert_eq!(step(Some(1), Motion::Last, 3), Some(2));
    }

    #[test]
    fn a_text_is_searched_from_its_least_length() {
        let props = |min_query_length, entries_on_focus| SearchProps {
            source: SearchSource::new([]),
            debounce: Duration::ZERO,
            min_query_length,
            max_items: 10,
            entries_on_focus,
            disabled: false,
            choices: None,
            on_change_query: None,
            on_open_change: None,
        };
        assert!(!SearchList::searches("", &props(1, false)));
        assert!(SearchList::searches("", &props(3, true)));
        assert!(!SearchList::searches("ab", &props(3, true)));
        assert!(SearchList::searches("abc", &props(3, false)));
        // One character on screen counts once.
        assert!(!SearchList::searches("👩‍👩‍👧", &props(2, false)));
    }
}
