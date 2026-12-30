//! Astryx's `CommandPalette`: a dialog that searches a list of commands as
//! you type and runs the one picked, and the parts it is made of.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
    time::Duration,
};

use asterism_tokens::Component;
use gpui::{
    AnyElement, App, Bounds, ElementId, InteractiveElement as _, IntoElement, KeyBinding,
    KeyDownEvent, MouseButton, ParentElement, Pixels, Refineable as _, RenderOnce, Role,
    ScrollHandle, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, Task,
    Window,
    base::{
        TestSupportExt as _,
        actions::{SelectDown, SelectFirst, SelectLast, SelectUp},
        input::{Input, InputState},
    },
    canvas, point,
    prelude::FluentBuilder as _,
    px,
};

use crate::{aria::Aria, mirror::div};

use super::{
    Dialog, EnterKeyHint, Kbd, Layout, LayoutContent, LayoutFooter, LayoutHeader, SpacingStep,
    Spinner, SpinnerSize,
    copied::announcement,
    focus::outline,
    icon::{Glyph, icon},
    scroll_chain::{ContainScroll as _, scroll_handle},
    search_source::{SearchSource, SearchableItem, Source, matching, narrowed, ready},
    text_field::{
        EditorSlot, EngineConfig, EnterHandler, Handlers, Sync, TextEntryTraits, editor_style,
        input_box,
    },
    wrapped_text::{wrapped_content, wrapped_text},
};
use crate::{
    AsterismStyled as _,
    i18n::translate,
    theme::{ActiveTheme as _, ColorExt as _},
};

const CONTEXT: &str = "CommandPalette";

/// Astryx's default `width` and `maxHeight`, in pixels
/// (`CommandPalette.tsx`).
const WIDTH: f32 = 640.0;
const MAX_HEIGHT: f32 = 480.0;

/// How long a search runs before its spinner shows (`styles.spinner` in
/// `CommandPaletteInput.tsx`).
const SPINNER_DELAY: Duration = Duration::from_millis(150);

/// A disabled item's opacity (`styles.itemDisabled` in
/// `CommandPaletteItem.tsx`).
const DISABLED_OPACITY: f32 = 0.5;

pub(crate) fn init(cx: &mut App) {
    // Home and End stay with the caret.
    cx.bind_keys([
        KeyBinding::new("up", SelectUp, Some(CONTEXT)),
        KeyBinding::new("down", SelectDown, Some(CONTEXT)),
        KeyBinding::new("pageup", SelectFirst, Some(CONTEXT)),
        KeyBinding::new("pagedown", SelectLast, Some(CONTEXT)),
    ]);
}

type OpenChange = Rc<dyn Fn(&bool, &mut Window, &mut App)>;
type ValueChange = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type RenderItem = Rc<dyn Fn(&SearchableItem, bool, &mut Window, &mut App) -> AnyElement>;

/// A dialog that searches commands, as Astryx's `CommandPalette`: a search
/// field over the results, with the keys that work in it along the bottom.
///
/// The palette is controlled: it shows while [`open`](Self::open) says so.
/// Up and Down move through the results, Page Up and Page Down jump to the
/// first and the last, and Enter or a click picks one: it is reported to
/// [`on_value_change`](Self::on_value_change), then
/// [`on_open_change`](Self::on_open_change) reports `false`. Escape and a
/// click beside the palette close it without picking.
///
/// ```no_run
/// # use gpui_asterism::*;
/// let commands = [
///     SearchableItem::new("new-file", "New file").group("File"),
///     SearchableItem::new("settings", "Open settings").keywords(["preferences"]),
/// ];
/// CommandPalette::new("commands", commands)
///     .open(true)
///     .on_value_change(|command, _, _| println!("run {command}"))
///     .on_open_change(|open, _, _| println!("open: {open}"));
/// ```
#[derive(IntoElement)]
pub struct CommandPalette {
    id: ElementId,
    source: SearchSource,
    open: bool,
    inline: bool,
    highlight_first: bool,
    on_open_change: Option<OpenChange>,
    value: Option<SharedString>,
    on_value_change: Option<ValueChange>,
    input: Option<CommandPaletteInput>,
    footer: Option<CommandPaletteFooter>,
    render_item: Option<RenderItem>,
    empty_search: Option<AnyElement>,
    empty_bootstrap: Option<AnyElement>,
    label: Option<SharedString>,
    width: Pixels,
    max_height: Pixels,
}

impl CommandPalette {
    /// A palette over `source`: a list of items, or a [`SearchSource`].
    pub fn new(id: impl Into<ElementId>, source: impl Into<SearchSource>) -> Self {
        Self {
            id: id.into(),
            source: source.into(),
            open: false,
            inline: false,
            highlight_first: false,
            on_open_change: None,
            value: None,
            on_value_change: None,
            input: None,
            footer: None,
            render_item: None,
            empty_search: None,
            empty_bootstrap: None,
            label: None,
            width: px(WIDTH),
            max_height: px(MAX_HEIGHT),
        }
    }

    /// Shows the palette while `open`.
    #[must_use]
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Called with `false` when an item is picked or the user asks to close
    /// the palette, by reference so `cx.listener` fits.
    #[must_use]
    pub fn on_open_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }

    /// The id of the item already chosen, for a palette that picks a value:
    /// it is marked, and highlighted as the palette opens.
    #[must_use]
    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = Some(value.into()).filter(|value| !value.is_empty());
        self
    }

    /// Called with the id of the item picked, before the palette closes.
    #[must_use]
    pub fn on_value_change(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_value_change = Some(Rc::new(handler));
        self
    }

    /// The search field, to change its texts or add to its end. The palette
    /// keeps its value.
    #[must_use]
    pub fn input(mut self, input: CommandPaletteInput) -> Self {
        self.input = Some(input);
        self
    }

    /// The footer, in place of the key hints.
    #[must_use]
    pub fn footer(mut self, footer: CommandPaletteFooter) -> Self {
        self.footer = Some(footer);
        self
    }

    /// Draws an item's content, given whether it is the chosen
    /// [`value`](Self::value), in place of its label: an icon, a
    /// description, a shortcut, but no control of its own.
    #[must_use]
    pub fn render_item<E: IntoElement>(
        mut self,
        render: impl Fn(&SearchableItem, bool, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.render_item = Some(Rc::new(move |item, selected, window, cx| {
            render(item, selected, window, cx).into_any_element()
        }));
        self
    }

    /// What shows when a search finds nothing, "No results" by default.
    #[must_use]
    pub fn empty_search_text(mut self, content: impl IntoElement) -> Self {
        self.empty_search = Some(content.into_any_element());
        self
    }

    /// What shows when there is nothing to list before a search, "Type to
    /// search" by default.
    #[must_use]
    pub fn empty_bootstrap_text(mut self, content: impl IntoElement) -> Self {
        self.empty_bootstrap = Some(content.into_any_element());
        self
    }

    /// The palette's accessible name, "Command palette" by default.
    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// The palette's width, 640 pixels by default.
    #[must_use]
    pub fn width(mut self, width: impl Into<Pixels>) -> Self {
        self.width = width.into();
        self
    }

    /// The most the palette grows to, 480 pixels by default; its results
    /// scroll past it.
    #[must_use]
    pub fn max_height(mut self, max_height: impl Into<Pixels>) -> Self {
        self.max_height = max_height.into();
        self
    }

    /// Draws the open palette where it is written, without taking focus, as
    /// [`Dialog::inline`]: for previews in documentation or a gallery.
    #[must_use]
    pub fn inline(mut self, inline: bool) -> Self {
        self.inline = inline;
        self
    }

    /// Highlights the first result as the palette opens and after each
    /// search, so Enter picks it. Astryx has no such option: by default no
    /// command is picked until an arrow key moves to it.
    #[must_use]
    pub fn highlight_first(mut self, highlight: bool) -> Self {
        self.highlight_first = highlight;
        self
    }
}

/// What a palette remembers between frames.
#[derive(Default)]
struct PaletteState {
    was_open: Cell<bool>,
    /// The text in the field.
    query: RefCell<SharedString>,
    /// The text the `results` answer.
    answered: RefCell<SharedString>,
    results: RefCell<Vec<SearchableItem>>,
    /// The highlighted item. It is kept by id, so results that arrive while
    /// it is highlighted never move the highlight to another command.
    highlighted: RefCell<Option<SharedString>>,
    /// Whether the pointer put the highlight there.
    pointed: Cell<bool>,
    /// Whether to scroll to the highlighted item once it is placed.
    reveal: Cell<bool>,
    scroll: ScrollHandle,
    /// The search that runs, dropped to cancel it.
    pending: RefCell<Option<Task<()>>>,
    /// Shows the spinner of a search that takes long.
    spinner_delay: RefCell<Option<Task<()>>>,
    spinner: Cell<bool>,
    /// The version of the source last searched.
    version: Cell<Option<u64>>,
}

impl PaletteState {
    fn clear(&self) {
        *self.query.borrow_mut() = SharedString::default();
        *self.answered.borrow_mut() = SharedString::default();
        self.results.borrow_mut().clear();
        self.scroll.set_offset(point(px(0.0), px(0.0)));
        self.search_again();
    }

    /// Asks for a search of what is typed. The highlight belongs to the
    /// results of the last one.
    fn search_again(&self) {
        self.end_search();
        self.highlight(None, false);
        self.version.set(None);
    }

    fn end_search(&self) {
        drop(self.pending.take());
        drop(self.spinner_delay.take());
        self.spinner.set(false);
    }

    fn highlight(&self, id: Option<SharedString>, reveal: bool) {
        *self.highlighted.borrow_mut() = id;
        self.pointed.set(false);
        self.reveal.set(reveal);
    }

    fn busy(&self) -> bool {
        self.pending.borrow().is_some()
    }

    fn answer(&self, query: SharedString, items: Vec<SearchableItem>, start: &Start) {
        // The chosen item is highlighted once the first list is there.
        if query.is_empty()
            && let Some(value) = &start.value
            && items.iter().any(|item| &item.id == value)
        {
            self.highlight(Some(value.clone()), !start.inline);
        }
        *self.answered.borrow_mut() = query;
        *self.results.borrow_mut() = items;
    }

    /// The items to list for what is typed.
    fn shown(&self) -> Vec<SearchableItem> {
        let (query, results) = (self.query.borrow(), self.results.borrow());
        if self.busy() && !query.is_empty() {
            narrowed(&results, &query)
        } else {
            results.clone()
        }
    }

    /// Scrolls the results just enough to show a highlighted row drawn at
    /// `row`, when a key put the highlight there.
    fn reveal(&self, row: Bounds<Pixels>, window: &Window) {
        if !self.reveal.replace(false) {
            return;
        }
        let view = self.scroll.bounds();
        let by = if row.top() < view.top() {
            view.top() - row.top()
        } else if row.bottom() > view.bottom() {
            view.bottom() - row.bottom()
        } else {
            return;
        };
        let offset = self.scroll.offset();
        self.scroll.set_offset(point(offset.x, offset.y + by));
        // `refresh` is ignored while the window draws.
        window.request_animation_frame();
    }
}

/// What the first list is opened with.
#[derive(Clone)]
struct Start {
    value: Option<SharedString>,
    inline: bool,
}

/// Brings the results up to date with what is typed, starting a search when
/// it takes one.
fn update_results(
    state: &Rc<PaletteState>,
    source: &SearchSource,
    start: &Start,
    window: &mut Window,
    cx: &mut App,
) {
    let query = state.query.borrow().clone();
    let (search, version) = match &source.0 {
        // Read again each time, so a changed list shows at once.
        Source::Fixed(items) => {
            let items = matching(items, &query);
            if state.version.replace(Some(0)).is_none() {
                state.answer(query, items, start);
            } else {
                *state.results.borrow_mut() = items;
            }
            return;
        }
        Source::Search { search, version } => (search, *version),
        Source::Staged { .. } => return,
    };
    if state.version.get() == Some(version) {
        return;
    }
    state.search_again();
    state.version.set(Some(version));
    let mut task = search(&query, window, cx);
    if let Some(items) = ready(&mut task) {
        state.answer(query, items, start);
        return;
    }
    let (weak, start) = (Rc::downgrade(state), start.clone());
    let pending = window.spawn(cx, async move |cx| {
        let items = task.await;
        let _ = cx.update(|window, _| {
            if let Some(state) = weak.upgrade() {
                state.end_search();
                state.answer(query, items, &start);
                window.refresh();
            }
        });
    });
    *state.pending.borrow_mut() = Some(pending);
    let weak = Rc::downgrade(state);
    let delay = window.spawn(cx, async move |cx| {
        cx.background_executor().timer(SPINNER_DELAY).await;
        let _ = cx.update(|window, _| {
            if let Some(state) = weak.upgrade() {
                state.spinner.set(true);
                window.refresh();
            }
        });
    });
    *state.spinner_delay.borrow_mut() = Some(delay);
}

/// `items` in the order they are listed: by group, the groups in the order
/// they first appear, then the items without one.
pub(super) fn grouped(
    items: Vec<SearchableItem>,
) -> Vec<(Option<SharedString>, Vec<SearchableItem>)> {
    let mut groups: Vec<(Option<SharedString>, Vec<SearchableItem>)> = Vec::new();
    let mut ungrouped = Vec::new();
    for item in items {
        if item.group.is_none() {
            ungrouped.push(item);
        } else if let Some((_, items)) = groups.iter_mut().find(|(name, _)| *name == item.group) {
            items.push(item);
        } else {
            groups.push((item.group.clone(), vec![item]));
        }
    }
    if !ungrouped.is_empty() {
        groups.push((None, ungrouped));
    }
    groups
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Motion {
    Next,
    Previous,
    First,
    Last,
}

/// Where `motion` takes the highlight among `count` items. It stops at the
/// ends; with nothing highlighted, both arrows start at the first item, as
/// Astryx's `useCombobox` has it.
fn step(current: Option<usize>, motion: Motion, count: usize) -> Option<usize> {
    let last = count.checked_sub(1)?;
    Some(match (motion, current) {
        (Motion::Next, Some(at)) => (at + 1).min(last),
        (Motion::Previous, Some(at)) => at.saturating_sub(1),
        (Motion::Next | Motion::Previous, None) | (Motion::First, _) => 0,
        (Motion::Last, _) => last,
    })
}

type Close = Rc<dyn Fn(&mut Window, &mut App)>;

impl RenderOnce for CommandPalette {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window
            .use_keyed_state((self.id.clone(), "palette"), cx, |_, _| {
                Rc::new(PaletteState::default())
            })
            .read(cx)
            .clone();
        if state.was_open.replace(self.open) && !self.open {
            state.clear();
        }
        let label = self
            .label
            .unwrap_or_else(|| translate(cx, "@astryx.commandPalette.label", &[]));
        let close: Close = {
            let (state, on_open_change) = (state.clone(), self.on_open_change);
            Rc::new(move |window, cx| {
                state.clear();
                if let Some(on_open_change) = &on_open_change {
                    on_open_change(&false, window, cx);
                }
                window.refresh();
            })
        };
        let dismiss = close.clone();
        Dialog::new(self.id.clone())
            .open(self.open)
            .inline(self.inline)
            .width(self.width)
            .max_height(self.max_height)
            .aria_label(label)
            .on_open_change(move |open, window, cx| {
                if !open {
                    dismiss(window, cx);
                }
            })
            .when(self.open, |dialog| {
                dialog.child(Contents {
                    id: self.id,
                    source: self.source,
                    inline: self.inline,
                    highlight_first: self.highlight_first,
                    value: self.value,
                    on_value_change: self.on_value_change,
                    input: self.input,
                    footer: self.footer,
                    render_item: self.render_item,
                    empty_search: self.empty_search,
                    empty_bootstrap: self.empty_bootstrap,
                    state,
                    close,
                })
            })
    }
}

/// What an open palette shows, drawn inside its dialog so it reads the
/// dialog's theme rules.
#[derive(IntoElement)]
struct Contents {
    id: ElementId,
    source: SearchSource,
    inline: bool,
    highlight_first: bool,
    value: Option<SharedString>,
    on_value_change: Option<ValueChange>,
    input: Option<CommandPaletteInput>,
    footer: Option<CommandPaletteFooter>,
    render_item: Option<RenderItem>,
    empty_search: Option<AnyElement>,
    empty_bootstrap: Option<AnyElement>,
    state: Rc<PaletteState>,
    close: Close,
}

impl RenderOnce for Contents {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = self.state;
        let start = Start {
            value: self.value.clone(),
            inline: self.inline,
        };
        update_results(&state, &self.source, &start, window, cx);

        let query = state.query.borrow().clone();
        let busy = state.busy();
        let groups = grouped(state.shown());
        let order: Rc<[SharedString]> = groups
            .iter()
            .flat_map(|(_, items)| items.iter().map(|item| item.id.clone()))
            .collect();
        let count = order.len();
        if self.highlight_first && !busy {
            let listed = state
                .highlighted
                .borrow()
                .as_ref()
                .is_some_and(|id| order.contains(id));
            if !listed && let Some(first) = order.first() {
                state.highlight(Some(first.clone()), !self.inline);
            }
        }
        let highlighted = state.highlighted.borrow().clone();

        let choose: ValueChange = {
            let (on_value_change, close) = (self.on_value_change, self.close.clone());
            Rc::new(move |value, window, cx| {
                if let Some(on_value_change) = &on_value_change {
                    on_value_change(value, window, cx);
                }
                close(window, cx);
            })
        };

        let status = if busy {
            // Not for a search that answers at once.
            state
                .spinner
                .get()
                .then(|| translate(cx, "@astryx.commandPalette.loading", &[]))
        } else if query.is_empty() {
            None
        } else if count == 0 {
            Some(translate(cx, "@astryx.commandPalette.emptySearch", &[]))
        } else {
            Some(translate(
                cx,
                "@astryx.commandPalette.resultCount",
                &[("count", count.into())],
            ))
        };

        // Focus stays in the input, so the item the keys are on is read out.
        let option = groups
            .iter()
            .flat_map(|(_, items)| items)
            .find(|item| Some(&item.id) == highlighted.as_ref() && !state.pointed.get())
            .map(|item| item.label.clone());
        let mut rows: Vec<AnyElement> = Vec::new();
        if count == 0 {
            let empty = if query.is_empty() {
                self.empty_bootstrap.unwrap_or_else(|| {
                    translate(cx, "@astryx.commandPalette.emptyBootstrap", &[]).into_any_element()
                })
            } else if state.answered.borrow().is_empty() {
                // Room for one line while the first search runs, so the
                // palette does not jump.
                "\u{a0}".into_any_element()
            } else {
                self.empty_search.unwrap_or_else(|| {
                    translate(cx, "@astryx.commandPalette.emptySearch", &[]).into_any_element()
                })
            };
            rows.push(CommandPaletteEmpty::new().child(empty).into_any_element());
        }
        for (group, items) in groups {
            let mut listed = Vec::with_capacity(items.len());
            for item in items {
                let selected = self.value.as_ref() == Some(&item.id);
                let is_highlighted = highlighted.as_ref() == Some(&item.id);
                let content = match &self.render_item {
                    Some(render) => render(&item, selected, window, cx),
                    None => div()
                        .min_w_0()
                        .child(wrapped_text(item.label.clone()))
                        .into_any_element(),
                };
                let choose = choose.clone();
                let mut row = CommandPaletteItem::new(item.id)
                    .aria_label(item.label)
                    .selected(selected)
                    .highlighted(is_highlighted)
                    .on_select(move |value, window, cx| choose(value, window, cx))
                    .child(content);
                row.palette = Some(state.clone());
                listed.push(row.into_any_element());
            }
            match group {
                Some(heading) => rows.push(
                    CommandPaletteGroup::new(heading)
                        .children(listed)
                        .into_any_element(),
                ),
                None => rows.extend(listed),
            }
        }

        let mut input = self
            .input
            .unwrap_or_else(|| CommandPaletteInput::new((self.id.clone(), "input")));
        input.autofocus &= !self.inline;
        input.palette = Some(InputPalette {
            state: state.clone(),
            order,
            choose,
            escape: self.inline.then_some(self.close),
        });
        let mut list = CommandPaletteList::new((self.id.clone(), "list")).children(rows);
        list.in_palette = true;
        list.has_options = count > 0;

        Layout::new()
            .default_has_dividers(true)
            .header(
                LayoutHeader::new()
                    .has_divider(true)
                    .padding(SpacingStep::S0)
                    .child(input)
                    .children(
                        status.map(|text| announcement((self.id.clone(), "status").into(), text)),
                    )
                    .children(
                        option.map(|text| announcement((self.id.clone(), "option").into(), text)),
                    ),
            )
            .content(
                LayoutContent::new()
                    .id((self.id, "results"))
                    .padding(SpacingStep::S0)
                    .track_scroll(&state.scroll)
                    .child(list),
            )
            .footer(
                LayoutFooter::new()
                    .has_divider(true)
                    .padding(SpacingStep::S0)
                    .child(self.footer.unwrap_or_default()),
            )
    }
}

/// What a palette gives its input.
struct InputPalette {
    state: Rc<PaletteState>,
    /// The ids of the items, in the order they are listed.
    order: Rc<[SharedString]>,
    choose: ValueChange,
    /// Closes an inline palette on Escape; a modal one leaves that to its
    /// dialog.
    escape: Option<Close>,
}

impl InputPalette {
    fn step(&self, motion: Motion, window: &mut Window) {
        let highlighted = self.state.highlighted.borrow().clone();
        let current = self
            .order
            .iter()
            .position(|id| Some(id) == highlighted.as_ref());
        if let Some(at) = step(current, motion, self.order.len()) {
            self.state.highlight(Some(self.order[at].clone()), true);
            window.refresh();
        }
    }

    fn enter(&self, window: &mut Window, cx: &mut App) {
        let highlighted = self.state.highlighted.borrow().clone();
        if let Some(id) = highlighted.filter(|id| self.order.contains(id)) {
            (self.choose)(&id, window, cx);
        }
    }
}

/// The search field of a [`CommandPalette`], as Astryx's
/// `CommandPaletteInput`: a search icon, the text, a spinner while a search
/// runs, and content of your own at the end.
///
/// Give one to [`CommandPalette::input`] to change its texts. On its own it
/// is a controlled field.
#[derive(IntoElement)]
pub struct CommandPaletteInput {
    id: ElementId,
    value: SharedString,
    on_value_change: Option<ValueChange>,
    placeholder: Option<SharedString>,
    label: Option<SharedString>,
    autofocus: bool,
    end_content: Option<AnyElement>,
    palette: Option<InputPalette>,
    style: StyleRefinement,
}

impl CommandPaletteInput {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            value: SharedString::default(),
            on_value_change: None,
            placeholder: None,
            label: None,
            autofocus: true,
            end_content: None,
            palette: None,
            style: StyleRefinement::default(),
        }
    }

    /// The text in the field. In a [`CommandPalette`], which keeps the text
    /// itself, this has no effect.
    #[must_use]
    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = value.into();
        self
    }

    /// Called with the text after each edit.
    #[must_use]
    pub fn on_value_change(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_value_change = Some(Rc::new(handler));
        self
    }

    /// Text shown while the field is empty, "Search…" by default.
    #[must_use]
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    /// The field's accessible name, "Search commands" by default.
    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Whether the field takes focus when it first shows, as it does by
    /// default, except in an inline palette.
    #[must_use]
    pub fn autofocus(mut self, autofocus: bool) -> Self {
        self.autofocus = autofocus;
        self
    }

    /// Content after the text and the spinner, such as a shortcut.
    #[must_use]
    pub fn end_content(mut self, content: impl IntoElement) -> Self {
        self.end_content = Some(content.into_any_element());
        self
    }
}

impl Styled for CommandPaletteInput {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for CommandPaletteInput {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        let _ = t.component(Component::CommandPaletteInput, &[]);
        let palette = self.palette.map(Rc::new);
        let traits = || TextEntryTraits {
            enter_key_hint: Some(EnterKeyHint::Search),
            auto_correct: Some(false),
            ..Default::default()
        };
        let slot = window.use_keyed_state((self.id.clone(), "slot"), cx, |window, cx| {
            EditorSlot::<InputState>::new(traits(), window, cx)
        });
        let on_value_change = self.on_value_change;
        let changed = palette.clone();
        let enter = palette.clone().map(|palette| -> EnterHandler {
            Rc::new(move |_, window, cx| palette.enter(window, cx))
        });
        let has_options = palette.as_ref().map(|p| !p.order.is_empty());
        let sync = Sync {
            config: EngineConfig {
                placeholder: self.placeholder.unwrap_or_else(|| {
                    translate(cx, "@astryx.commandPalette.input.placeholder", &[])
                }),
                label: self
                    .label
                    .unwrap_or_else(|| translate(cx, "@astryx.commandPalette.input.label", &[])),
                disabled: false,
                read_only: false,
                masked: false,
                rows: 1,
                search: Some(has_options),
                right_to_left: crate::mirror::is_rtl(),
            },
            style: editor_style(&t),
            paddings: Default::default(),
            value: palette
                .as_ref()
                .map_or(self.value, |palette| palette.state.query.borrow().clone()),
            handlers: Handlers {
                change: Some(Rc::new(move |next, window, cx| {
                    if let Some(palette) = &changed {
                        *palette.state.query.borrow_mut() = next.clone();
                        palette.state.search_again();
                        window.refresh();
                    }
                    if let Some(on_value_change) = &on_value_change {
                        on_value_change(next, window, cx);
                    }
                })),
                enter,
                ..Handlers::default()
            },
            traits: traits(),
            autofocus: self.autofocus,
        };
        slot.update(cx, |slot, cx| slot.sync(sync, window, cx));
        let editor = slot.read(cx).editor.clone();
        // Focus that a key gave shows its ring until it leaves; typing after
        // a click does not bring one up (`isKeyboardFocus` in
        // `CommandPaletteInput.tsx`).
        let ring = window
            .use_keyed_state((self.id.clone(), "ring"), cx, |_, _| {
                Rc::new(Cell::new(None::<bool>))
            })
            .read(cx)
            .clone();
        let focused = slot.read(cx).has_focus(window, cx);
        ring.set(focused.then(|| ring.get().unwrap_or(window.last_input_was_keyboard())));
        let ringed = ring.get() == Some(true);

        let rem = f32::from(window.rem_size());
        let search_icon = icon(
            Glyph::Search.of(cx.theme().astryx().icons),
            rem,
            t.color.text_secondary.hsla(),
        );
        // It keeps its room before it shows (`styles.spinner`).
        let spinner = palette
            .as_ref()
            .filter(|palette| palette.state.busy())
            .map(|palette| {
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .when(!palette.state.spinner.get(), |this| this.opacity(0.0))
                    .child(
                        Spinner::new((self.id.clone(), "spinner"))
                            .size(SpinnerSize::Sm)
                            .decorative(),
                    )
            });
        let has_end = spinner.is_some() || self.end_content.is_some();
        div()
            .id((self.id, "row"))
            .when_some(palette, |this, palette| {
                let moves = |motion| {
                    let palette = palette.clone();
                    move |window: &mut Window| palette.step(motion, window)
                };
                let (next, previous) = (moves(Motion::Next), moves(Motion::Previous));
                let (first, last) = (moves(Motion::First), moves(Motion::Last));
                this.key_context(CONTEXT)
                    .on_action(move |_: &SelectDown, window, _| next(window))
                    .on_action(move |_: &SelectUp, window, _| previous(window))
                    .on_action(move |_: &SelectFirst, window, _| first(window))
                    .on_action(move |_: &SelectLast, window, _| last(window))
                    .when_some(palette.escape.clone(), |this, close| {
                        this.on_key_down(move |event: &KeyDownEvent, window, cx| {
                            if event.keystroke.key == "escape" {
                                cx.stop_propagation();
                                close(window, cx);
                            }
                        })
                    })
            })
            .flex()
            .flex_none()
            .items_center()
            .gap(px(t.space.s2))
            .px(px(t.space.s4))
            .py(px(t.space.s3))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .size(px(rem))
                    .child(search_icon),
            )
            .child(
                input_box(t.text.body.size, window, cx)
                    .relative()
                    .font_stack(cx.theme().body_font())
                    .type_style(&t.text.body)
                    .child(slot.read(cx).with_menu(Input::new(&editor)))
                    .when(ringed, |this| {
                        this.child(outline(
                            &t,
                            t.focus.outline_color,
                            [0.0; 4],
                            [0.0; 4],
                            t.focus.outline_offset,
                        ))
                    }),
            )
            .when(has_end, |this| {
                this.child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .gap(px(t.space.s1))
                        .children(spinner)
                        .children(self.end_content),
                )
            })
            .map(|mut this| {
                this.style().refine(&self.style);
                this
            })
    }
}

/// The results of a [`CommandPalette`], as Astryx's `CommandPaletteList`:
/// a scrolling column of [`CommandPaletteItem`]s and
/// [`CommandPaletteGroup`]s. A palette draws its own; use one directly for a
/// list outside a palette.
#[derive(IntoElement)]
pub struct CommandPaletteList {
    id: ElementId,
    label: Option<SharedString>,
    children: Vec<AnyElement>,
    /// Whether a palette draws it, which scrolls it.
    in_palette: bool,
    /// Whether it holds options, or a message in their place.
    has_options: bool,
}

impl CommandPaletteList {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: None,
            children: Vec::new(),
            in_palette: false,
            has_options: true,
        }
    }

    /// The list's accessible name, "Commands" by default.
    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
}

impl ParentElement for CommandPaletteList {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for CommandPaletteList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scroll = scroll_handle(&self.id, window, cx);
        let t = cx.tokens();
        let _ = t.component(Component::CommandPaletteList, &[]);
        let label = self
            .label
            .unwrap_or_else(|| translate(cx, "@astryx.commandPalette.list.label", &[]));
        div()
            .id(self.id)
            .when(self.has_options, |this| {
                this.role(Role::ListBox).aria_label(label)
            })
            .map(|this| {
                if self.in_palette {
                    // A press on a row leaves focus in the input.
                    this.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                } else {
                    this.w_full()
                        .max_h_full()
                        .overflow_y_scroll()
                        .track_scroll(&scroll)
                        .contain_scroll(&scroll)
                }
            })
            .flex()
            .flex_col()
            .gap(px(t.space.s0_5))
            .p(px(t.space.s1))
            .children(self.children)
            .show_scrollbar(&scroll)
    }
}

/// Items of a [`CommandPaletteList`] under a heading, as Astryx's
/// `CommandPaletteGroup`. A palette makes one for each
/// [`group`](SearchableItem::group) of its items.
#[derive(IntoElement)]
pub struct CommandPaletteGroup {
    heading: SharedString,
    children: Vec<AnyElement>,
}

impl CommandPaletteGroup {
    /// A group under `heading`, which is unique in its list.
    pub fn new(heading: impl Into<SharedString>) -> Self {
        Self {
            heading: heading.into(),
            children: Vec::new(),
        }
    }
}

impl ParentElement for CommandPaletteGroup {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for CommandPaletteGroup {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        let _ = t.component(Component::CommandPaletteGroup, &[]);
        let _ = t.component(Component::CommandPaletteGroupHeading, &[]);
        let id = ElementId::NamedChild(
            Arc::new("command-palette-group".into()),
            self.heading.clone(),
        );
        div()
            .id(id)
            .role(Role::Group)
            .aria_label(self.heading.clone())
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(t.space.s0_5))
            .py(px(t.space.s1))
            .child(
                div()
                    .px(px(t.space.s3))
                    .py(px(t.space.s1))
                    .font_stack(cx.theme().body_font())
                    .type_style(&t.text.supporting)
                    .text_color(t.color.text_secondary.hsla())
                    .child(wrapped_text(self.heading)),
            )
            .children(self.children)
    }
}

/// A command in a [`CommandPaletteList`], as Astryx's `CommandPaletteItem`.
/// A palette makes one for each item it finds. On its own it takes clicks,
/// and shows the states it is given; the keys are the palette's.
#[derive(IntoElement)]
pub struct CommandPaletteItem {
    value: SharedString,
    aria_label: Option<SharedString>,
    on_select: Option<ValueChange>,
    highlighted: bool,
    selected: bool,
    disabled: bool,
    children: Vec<AnyElement>,
    /// The palette that draws it, whose highlight follows the pointer.
    palette: Option<Rc<PaletteState>>,
}

impl CommandPaletteItem {
    /// An item; `value` is its id, unique in its list.
    pub fn new(value: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            aria_label: None,
            on_select: None,
            highlighted: false,
            selected: false,
            disabled: false,
            children: Vec::new(),
            palette: None,
        }
    }

    /// The item's accessible name, which GPUI does not read from its
    /// content.
    #[must_use]
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.aria_label = Some(label.into());
        self
    }

    /// Called with the item's value when it is clicked.
    #[must_use]
    pub fn on_select(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_select = Some(Rc::new(handler));
        self
    }

    /// Shows the item as the one the keys are on.
    #[must_use]
    pub fn highlighted(mut self, highlighted: bool) -> Self {
        self.highlighted = highlighted;
        self
    }

    /// Shows the item as the one already chosen.
    #[must_use]
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Dims the item and ignores clicks on it.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl ParentElement for CommandPaletteItem {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for CommandPaletteItem {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        let mut props = Vec::new();
        if self.highlighted {
            props.push(("highlighted", "highlighted"));
        }
        if self.selected {
            props.push(("selected", "selected"));
        }
        if self.disabled {
            props.push(("disabled", "disabled"));
        }
        let _ = t.component(Component::CommandPaletteItem, &props);
        let (hover, pressed) = (t.color.overlay_hover.hsla(), t.color.overlay_pressed.hsla());
        let fill = if self.selected {
            Some(t.color.accent_muted.hsla())
        } else {
            self.highlighted.then_some(hover)
        };
        let (value, on_select) = (self.value.clone(), self.on_select);
        let enabled = !self.disabled;
        let revealed = self.palette.clone().filter(|_| self.highlighted);
        let id = self.value;
        div()
            .id(ElementId::Name(id.clone()))
            .test_support()
            .role(Role::ListBoxOption)
            .aria_selected(self.selected)
            .when(self.disabled, Aria::aria_disabled)
            .when_some(self.aria_label, |this, label| this.aria_label(label))
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(t.space.s2))
            .w_full()
            .px(px(t.space.s3))
            .py(px(t.space.s2))
            .rounded(px(t.radius.inner))
            .font_stack(cx.theme().body_font())
            .text_size(px(t.text.label.size))
            .line_height(px(t.text.label.line_height()))
            .text_color(t.color.text_primary.hsla())
            .when_some(fill, |this, fill| this.bg(fill))
            .when(self.disabled, |this| this.opacity(DISABLED_OPACITY))
            .when(enabled, |this| {
                this.cursor_pointer()
                    .when(fill.is_none(), |this| {
                        this.hover(|s| s.bg(hover)).active(|s| s.bg(pressed))
                    })
                    .when_some(self.palette, |this, palette| {
                        // Only as the pointer moves: a row that scrolls under
                        // a resting pointer does not take the highlight.
                        this.on_mouse_move(move |_, window, _| {
                            if palette.highlighted.borrow().as_ref() != Some(&id) {
                                palette.highlight(Some(id.clone()), false);
                                palette.pointed.set(true);
                                window.refresh();
                            }
                        })
                    })
                    .when_some(on_select, |this, on_select| {
                        this.on_click(move |_, window, cx| on_select(&value, window, cx))
                    })
            })
            .children(self.children)
            .children(revealed.map(|palette| {
                canvas(
                    move |bounds, window, _| palette.reveal(bounds, window),
                    |_, (), _, _| {},
                )
                .absolute()
                .inset_0()
            }))
    }
}

/// The message a [`CommandPalette`] shows when it has nothing to list, as
/// Astryx's `CommandPaletteEmpty`.
#[derive(Default, IntoElement)]
pub struct CommandPaletteEmpty {
    children: Vec<AnyElement>,
}

impl CommandPaletteEmpty {
    pub fn new() -> Self {
        Self::default()
    }
}

impl ParentElement for CommandPaletteEmpty {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for CommandPaletteEmpty {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        let _ = t.component(Component::CommandPaletteEmpty, &[]);
        div()
            .flex()
            .flex_col()
            .flex_none()
            .items_center()
            .px(px(t.space.s4))
            .py(px(t.space.s8))
            .font_stack(cx.theme().body_font())
            .type_style(&t.text.supporting)
            .text_color(t.color.text_secondary.hsla())
            .text_center()
            .children(
                self.children
                    .into_iter()
                    .map(|child| div().max_w_full().child(wrapped_content(child))),
            )
    }
}

/// The bottom row of a [`CommandPalette`], as Astryx's
/// `CommandPaletteFooter`: the keys that work in it, or children of your
/// own in their place.
#[derive(Default, IntoElement)]
pub struct CommandPaletteFooter {
    children: Vec<AnyElement>,
}

impl CommandPaletteFooter {
    pub fn new() -> Self {
        Self::default()
    }
}

impl ParentElement for CommandPaletteFooter {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for CommandPaletteFooter {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        let _ = t.component(Component::CommandPaletteFooter, &[]);
        let children: Vec<AnyElement> = if self.children.is_empty() {
            [
                (
                    &["up", "down"][..],
                    "@astryx.commandPalette.footer.navigate",
                ),
                (&["enter"], "@astryx.commandPalette.footer.select"),
                (&["escape"], "@astryx.commandPalette.footer.close"),
            ]
            .into_iter()
            .map(|(keys, text)| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(t.space.s1))
                    .children(keys.iter().map(|key| Kbd::new(*key)))
                    .child(translate(cx, text, &[]))
                    .into_any_element()
            })
            .collect()
        } else {
            self.children.into_iter().map(wrapped_content).collect()
        };
        div()
            .flex()
            .flex_wrap()
            .flex_none()
            .items_center()
            .gap(px(t.space.s4))
            .px(px(t.space.s4))
            .py(px(t.space.s2))
            .font_stack(cx.theme().body_font())
            .type_style(&t.text.supporting)
            .text_color(t.color.text_secondary.hsla())
            .children(children)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_palette_builder() {
        let palette = CommandPalette::new("commands", [SearchableItem::new("home", "Home")])
            .open(true)
            .inline(true)
            .highlight_first(true)
            .value("home")
            .label("Go to")
            .width(px(480.0))
            .max_height(px(320.0))
            .empty_search_text("Nothing")
            .empty_bootstrap_text("Type away")
            .input(CommandPaletteInput::new("input"))
            .footer(CommandPaletteFooter::new().child("Tips"))
            .render_item(|item, _, _, _| item.label().clone())
            .on_value_change(|_, _, _| {})
            .on_open_change(|_, _, _| {});
        assert!(palette.open && palette.inline && palette.highlight_first);
        assert_eq!(palette.value.as_deref(), Some("home"));
        assert_eq!(palette.label.as_deref(), Some("Go to"));
        assert_eq!((palette.width, palette.max_height), (px(480.0), px(320.0)));
        assert!(palette.empty_search.is_some() && palette.empty_bootstrap.is_some());
        assert!(palette.input.is_some() && palette.render_item.is_some());
        assert_eq!(palette.footer.map(|footer| footer.children.len()), Some(1));
        assert!(palette.on_value_change.is_some() && palette.on_open_change.is_some());
        let plain = CommandPalette::new("commands", []).value("");
        assert_eq!((plain.width, plain.max_height), (px(640.0), px(480.0)));
        assert_eq!(plain.value, None);
        assert!(!plain.highlight_first);
    }

    #[test]
    fn command_palette_part_builders() {
        let input = CommandPaletteInput::new("input")
            .value("set")
            .placeholder("Find…")
            .label("Find")
            .autofocus(false)
            .end_content("Esc")
            .on_value_change(|_, _, _| {});
        assert_eq!(input.value.as_ref(), "set");
        assert_eq!(input.placeholder.as_deref(), Some("Find…"));
        assert_eq!(input.label.as_deref(), Some("Find"));
        assert!(!input.autofocus && CommandPaletteInput::new("input").autofocus);
        assert!(input.end_content.is_some() && input.on_value_change.is_some());

        let item = CommandPaletteItem::new("home")
            .aria_label("Home")
            .highlighted(true)
            .selected(true)
            .disabled(true)
            .on_select(|_, _, _| {})
            .child("Home");
        assert!(item.highlighted && item.selected && item.disabled);
        assert_eq!(item.aria_label.as_deref(), Some("Home"));
        assert_eq!(item.children.len(), 1);
        let group = CommandPaletteGroup::new("Go to").child(item);
        assert_eq!((group.heading.as_ref(), group.children.len()), ("Go to", 1));
        let list = CommandPaletteList::new("list").label("Pages").child(group);
        assert_eq!(list.label.as_deref(), Some("Pages"));
        assert!(list.has_options && !list.in_palette);
        assert_eq!(CommandPaletteEmpty::new().child("None").children.len(), 1);
    }

    #[test]
    fn items_are_listed_by_group() {
        let item = |id: &'static str, group: Option<&'static str>| {
            let item = SearchableItem::new(id, id);
            match group {
                Some(group) => item.group(group),
                None => item,
            }
        };
        let groups = grouped(vec![
            item("a", None),
            item("b", Some("Two")),
            item("c", Some("One")),
            item("d", Some("Two")),
        ]);
        let ids: Vec<(Option<&str>, Vec<&str>)> = groups
            .iter()
            .map(|(name, items)| {
                (
                    name.as_deref(),
                    items.iter().map(|item| item.id.as_ref()).collect(),
                )
            })
            .collect();
        assert_eq!(
            ids,
            [
                (Some("Two"), vec!["b", "d"]),
                (Some("One"), vec!["c"]),
                (None, vec!["a"]),
            ]
        );
    }

    #[test]
    fn the_highlight_stops_at_the_ends() {
        assert_eq!(step(None, Motion::Next, 3), Some(0));
        assert_eq!(step(None, Motion::Previous, 3), Some(0));
        assert_eq!(step(Some(2), Motion::Next, 3), Some(2));
        assert_eq!(step(Some(0), Motion::Previous, 3), Some(0));
        assert_eq!(step(Some(1), Motion::First, 3), Some(0));
        assert_eq!(step(None, Motion::Last, 3), Some(2));
        assert_eq!(step(Some(1), Motion::Next, 0), None);
    }
}
