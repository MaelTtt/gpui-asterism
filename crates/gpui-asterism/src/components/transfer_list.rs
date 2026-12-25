//! Astryx's `TransferList`: two lists side by side, the options chosen and
//! those left, and buttons that move an option from one to the other.

use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    rc::Rc,
    sync::Arc,
};

use asterism_tokens::{Component, Icon, IconPaint, StrokeCap, StrokeJoin};
use gpui::{
    AnyElement, App, ElementId, Entity, FocusHandle, InteractiveElement as _, IntoElement,
    ParentElement as _, Refineable as _, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, base::ScrollbarAxis, canvas,
    prelude::FluentBuilder as _, px, relative,
};

use super::{
    ButtonVariant, ElementSize, IconButton, Link, List, ListDensity, ListItem, ReorderMove,
    Reorderable, Text, TextColor, TextInput, TextJustify, TextRole, TextWeight,
    copied::announcement,
    focus::ControlFocus,
    icon::{Glyph, current_color_icon},
    scroll_bar::ScrollBar,
    scroll_chain::{ContainScroll as _, scroll_handle},
};
use crate::{
    aria::ControlStates,
    i18n::translate,
    mirror::{self, Div, div},
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _},
};

/// `PlusIcon` in `TransferList.tsx`.
static PLUS: Icon = Icon {
    view_box: 24.0,
    paint: IconPaint::Stroke {
        width: 1.5,
        cap: StrokeCap::Round,
        join: StrokeJoin::Round,
    },
    paths: &["M5 12h14", "M12 5v14"],
};

/// The width in rems up to which the lists stand one over the other
/// (`NARROW`).
const NARROW: f32 = 40.0;
/// A list's least and greatest heights in rems
/// (`--transfer-list-panel-min-block-size` and `-max-block-size`).
const MIN_HEIGHT: f32 = 12.0;
const MAX_HEIGHT: f32 = 20.0;
/// The room a list keeps for its scrollbar whether it scrolls or not
/// (`scrollbar-gutter: stable`), as wide as Chrome's scrollbar on Linux and
/// Windows.
const GUTTER: f32 = 15.0;

type ChangeHandler = Rc<dyn Fn(&[SharedString], &mut Window, &mut App)>;
type RenderOption = Rc<dyn Fn(&TransferListOption, &mut Window, &mut App) -> AnyElement>;
/// What to say of a transfer once this many options are selected.
type Message = Rc<dyn Fn(usize, &App) -> SharedString>;

/// An option of a [`TransferList`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransferListOption {
    value: SharedString,
    label: SharedString,
    description: Option<SharedString>,
    group: Option<SharedString>,
    transfer_disabled: bool,
    disabled_message: Option<SharedString>,
}

impl TransferListOption {
    /// An option shown as `label`; `value` is what the list reports, and is
    /// one option's only.
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            description: None,
            group: None,
            transfer_disabled: false,
            disabled_message: None,
        }
    }

    /// Words the search finds it by too. The list does not show them.
    #[must_use]
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// The heading it stands under among the available options.
    #[must_use]
    pub fn group(mut self, group: impl Into<SharedString>) -> Self {
        self.group = Some(group.into());
        self
    }

    /// Keeps it in the list it is in.
    #[must_use]
    pub fn transfer_disabled(mut self, disabled: bool) -> Self {
        self.transfer_disabled = disabled;
        self
    }

    /// Why it stays where it is, in its button's tooltip.
    #[must_use]
    pub fn disabled_message(mut self, message: impl Into<SharedString>) -> Self {
        self.disabled_message = Some(message.into());
        self
    }

    pub fn value(&self) -> &SharedString {
        &self.value
    }

    pub fn label(&self) -> &SharedString {
        &self.label
    }

    /// Whether `query`, trimmed and in lower case, is in its words.
    fn matches(&self, query: &str) -> bool {
        query.is_empty()
            || [
                Some(&self.label),
                self.description.as_ref(),
                self.group.as_ref(),
            ]
            .into_iter()
            .flatten()
            .any(|text| text.to_lowercase().contains(query))
    }
}

/// One of the two lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Side {
    Selected,
    Available,
}

impl Side {
    fn name(self) -> &'static str {
        match self {
            Self::Selected => "selected",
            Self::Available => "available",
        }
    }
}

/// A transfer the list asked for, said once its owner's value shows it.
struct Pending {
    values: Vec<SharedString>,
    adds: bool,
    /// The value when the list asked.
    from: Vec<SharedString>,
    message: Message,
}

/// What a list keeps between frames.
struct State {
    query: SharedString,
    pending: Option<Pending>,
    said: Option<SharedString>,
    /// The value as the last change left it, which the next one starts from.
    current: Vec<SharedString>,
    /// The value the last frame drew, and the options whose button could
    /// take focus in it, on each side.
    drawn: Vec<SharedString>,
    actions: [Vec<SharedString>; 2],
    handles: HashMap<(Side, SharedString), FocusHandle>,
    panels: [FocusHandle; 2],
    search: Rc<RefCell<Option<FocusHandle>>>,
    /// Zero until it is measured.
    width: f32,
}

impl State {
    fn new(cx: &App) -> Self {
        Self {
            query: SharedString::default(),
            pending: None,
            said: None,
            current: Vec::new(),
            drawn: Vec::new(),
            actions: [Vec::new(), Vec::new()],
            handles: HashMap::new(),
            panels: [cx.focus_handle(), cx.focus_handle()],
            search: Rc::default(),
            width: 0.0,
        }
    }

    /// Says a transfer once `value` shows it, and forgets one the owner
    /// answered otherwise.
    fn answer(&mut self, value: &[SharedString], cx: &App) {
        let Some(pending) = self.pending.take() else {
            return;
        };
        let shows = |item| value.contains(item) == pending.adds;
        if pending.values.iter().all(shows) {
            self.said = Some((pending.message)(value.len(), cx));
        } else if pending.from == value {
            self.pending = Some(pending);
        }
    }

    /// Where focus goes when the change to `value` takes the focused button
    /// away: the button in its place, else the search, else the list.
    fn focus_after(
        &self,
        value: &[SharedString],
        actions: &[Vec<SharedString>; 2],
        has_search: bool,
        window: &Window,
    ) -> Option<FocusHandle> {
        if self.drawn == value {
            return None;
        }
        [Side::Selected, Side::Available]
            .into_iter()
            .zip(&self.actions)
            .enumerate()
            .find_map(|(side_index, (side, drawn))| {
                let handle = |option: &SharedString| self.handles.get(&(side, option.clone()));
                let index = drawn
                    .iter()
                    .position(|option| handle(option).is_some_and(|h| h.is_focused(window)))?;
                let left = &actions[side_index];
                if left.contains(&drawn[index]) {
                    return None;
                }
                left.get(index)
                    .or(left.last())
                    .and_then(handle)
                    .cloned()
                    .or_else(|| has_search.then(|| self.search.borrow().clone()).flatten())
                    .or_else(|| Some(self.panels[side_index].clone()))
            })
    }
}

/// `value` once the shown row `step.key` has moved to `step.to` among the
/// `shown` ones: these take their new order in the places they held, and a
/// value no option has keeps its own. The place the moved value lands at.
fn moved_to(value: &[SharedString], shown: &[SharedString], step: &ReorderMove) -> Option<usize> {
    let from = shown.iter().position(|item| *item == step.key)?;
    if from == step.to || step.to >= shown.len() {
        return None;
    }
    value
        .iter()
        .enumerate()
        .filter(|(_, item)| shown.contains(item))
        .nth(step.to)
        .map(|(index, _)| index)
}

/// The available options under their headings, those without one first.
fn grouped(
    options: Vec<TransferListOption>,
) -> Vec<(Option<SharedString>, Vec<TransferListOption>)> {
    let mut groups: Vec<(Option<SharedString>, Vec<TransferListOption>)> = Vec::new();
    for option in options {
        let heading = option.group.clone().filter(|group| !group.is_empty());
        match groups.iter_mut().find(|(group, _)| *group == heading) {
            Some((_, options)) => options.push(option),
            None if heading.is_none() => groups.insert(0, (None, vec![option])),
            None => groups.push((heading, vec![option])),
        }
    }
    groups
}

/// An Astryx transfer list, for choosing options from many and seeing those
/// chosen: the selected ones on one side, the available ones on the other,
/// each with a button that moves it across. The lists stand one over the
/// other where there is little width.
///
/// Controlled: `on_change` reports the values selected next, in order.
///
/// ```no_run
/// # use gpui_asterism::*;
/// # struct Columns { shown: Vec<SharedString> }
/// # impl Render for Columns {
/// # fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
/// TransferList::new("columns", "Table columns")
///     .options([
///         TransferListOption::new("name", "Name"),
///         TransferListOption::new("status", "Status"),
///         TransferListOption::new("owner", "Owner").group("People"),
///     ])
///     .value(self.shown.clone())
///     .on_change(cx.listener(|this, shown: &[SharedString], _, cx| {
///         this.shown = shown.to_vec();
///         cx.notify();
///     }))
/// # }
/// # }
/// ```
#[derive(IntoElement)]
pub struct TransferList {
    id: ElementId,
    label: SharedString,
    label_hidden: bool,
    description: Option<SharedString>,
    options: Vec<TransferListOption>,
    value: Vec<SharedString>,
    on_change: Option<ChangeHandler>,
    selected_label: Option<SharedString>,
    available_label: Option<SharedString>,
    has_search: bool,
    search_label: Option<SharedString>,
    search_placeholder: Option<SharedString>,
    reorderable: Option<Reorderable>,
    has_select_all: bool,
    has_clear: bool,
    render_option: Option<RenderOption>,
    selected_empty_text: Option<SharedString>,
    available_empty_text: Option<SharedString>,
    empty_search_text: Option<SharedString>,
    disabled: bool,
    busy: bool,
    corners: f32,
    style: StyleRefinement,
}

impl TransferList {
    /// Ignores its buttons and handles, which stay as they are and keep
    /// focus (`TransferListBusyContext`).
    pub(super) fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }

    /// The radius of the surface it fills. GPUI does not clip to one, so a
    /// heading with a fill of its own at its top takes it.
    pub(super) fn corners(mut self, radius: f32) -> Self {
        self.corners = radius;
        self
    }

    /// A transfer list; `label` is shown above it and names it.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            label_hidden: false,
            description: None,
            options: Vec::new(),
            value: Vec::new(),
            on_change: None,
            selected_label: None,
            available_label: None,
            has_search: false,
            search_label: None,
            search_placeholder: None,
            reorderable: None,
            has_select_all: false,
            has_clear: false,
            render_option: None,
            selected_empty_text: None,
            available_empty_text: None,
            empty_search_text: None,
            disabled: false,
            busy: false,
            corners: 0.0,
            style: StyleRefinement::default(),
        }
    }

    /// Keeps the label as the accessible name without drawing it.
    #[must_use]
    pub fn label_hidden(mut self, hidden: bool) -> Self {
        self.label_hidden = hidden;
        self
    }

    /// Supporting text under the label.
    #[must_use]
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// All the options, those selected included.
    #[must_use]
    pub fn options(mut self, options: impl IntoIterator<Item = TransferListOption>) -> Self {
        self.options = options.into_iter().collect();
        self
    }

    /// The values selected, in the order they show.
    #[must_use]
    pub fn value(mut self, value: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.value = value.into_iter().map(Into::into).collect();
        self
    }

    /// Called with the values to select next, as options are moved.
    #[must_use]
    pub fn on_change(
        mut self,
        handler: impl Fn(&[SharedString], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// The heading of the selected options, "Selected" by default.
    #[must_use]
    pub fn selected_label(mut self, label: impl Into<SharedString>) -> Self {
        self.selected_label = Some(label.into());
        self
    }

    /// The heading of the available options, "Available" by default.
    #[must_use]
    pub fn available_label(mut self, label: impl Into<SharedString>) -> Self {
        self.available_label = Some(label.into());
        self
    }

    /// Shows a field that searches both lists.
    #[must_use]
    pub fn has_search(mut self, has_search: bool) -> Self {
        self.has_search = has_search;
        self
    }

    /// The search field's accessible name, "Search {label}" by default.
    #[must_use]
    pub fn search_label(mut self, label: impl Into<SharedString>) -> Self {
        self.search_label = Some(label.into());
        self
    }

    #[must_use]
    pub fn search_placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.search_placeholder = Some(placeholder.into());
        self
    }

    /// Lets a person put the selected options in order, each by a handle on
    /// its row. A move is reported to `reorderable`, by the option's value
    /// and its place in [`value`](Self::value) after the move, not to
    /// [`on_change`](Self::on_change). It pauses while a search filters the
    /// list.
    #[must_use]
    pub fn reorderable(mut self, reorderable: Reorderable) -> Self {
        self.reorderable = Some(reorderable);
        self
    }

    /// Shows a button that selects every option that can move.
    #[must_use]
    pub fn has_select_all(mut self, has_select_all: bool) -> Self {
        self.has_select_all = has_select_all;
        self
    }

    /// Shows a button that removes every selected option that can move.
    #[must_use]
    pub fn has_clear(mut self, has_clear: bool) -> Self {
        self.has_clear = has_clear;
        self
    }

    /// Draws an option's row, beside its button, in place of its label.
    #[must_use]
    pub fn render_option<E: IntoElement>(
        mut self,
        render: impl Fn(&TransferListOption, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.render_option = Some(Rc::new(move |option, window, cx| {
            render(option, window, cx).into_any_element()
        }));
        self
    }

    /// Shown while no option is selected.
    #[must_use]
    pub fn selected_empty_text(mut self, text: impl Into<SharedString>) -> Self {
        self.selected_empty_text = Some(text.into());
        self
    }

    /// Shown once every option is selected.
    #[must_use]
    pub fn available_empty_text(mut self, text: impl Into<SharedString>) -> Self {
        self.available_empty_text = Some(text.into());
        self
    }

    /// Shown in a list the search finds nothing in.
    #[must_use]
    pub fn empty_search_text(mut self, text: impl Into<SharedString>) -> Self {
        self.empty_search_text = Some(text.into());
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl Styled for TransferList {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Asks the list's owner for the values selected next.
#[derive(Clone)]
struct Requests {
    busy: bool,
    state: Entity<State>,
    on_change: Option<ChangeHandler>,
}

impl Requests {
    /// What a button says while its presses are ignored: all are disabled,
    /// and those that `can_act` otherwise are busy.
    fn states(&self, can_act: bool) -> ControlStates {
        ControlStates {
            disabled: self.busy,
            busy: self.busy && can_act,
            ..ControlStates::default()
        }
    }

    fn add(&self, options: Vec<SharedString>, message: Message, window: &mut Window, cx: &mut App) {
        let mut next = self.state.read(cx).current.clone();
        let added: Vec<_> = options.into_iter().filter(|v| !next.contains(v)).collect();
        next.extend(added.iter().cloned());
        self.send(added, true, next, message, window, cx);
    }

    fn remove(
        &self,
        options: Vec<SharedString>,
        message: Message,
        window: &mut Window,
        cx: &mut App,
    ) {
        let current = self.state.read(cx).current.clone();
        let (removed, next) = current.into_iter().partition(|v| options.contains(v));
        self.send(removed, false, next, message, window, cx);
    }

    fn send(
        &self,
        values: Vec<SharedString>,
        adds: bool,
        next: Vec<SharedString>,
        message: Message,
        window: &mut Window,
        cx: &mut App,
    ) {
        if self.busy || values.is_empty() {
            return;
        }
        self.state.update(cx, |state, cx| {
            state.pending = Some(Pending {
                values,
                adds,
                from: state.drawn.clone(),
                message,
            });
            state.current.clone_from(&next);
            cx.notify();
        });
        if let Some(on_change) = &self.on_change {
            on_change(&next, window, cx);
        }
    }
}

fn counted(key: &'static str, count: usize) -> Message {
    Rc::new(move |_, cx| translate(cx, key, &[("count", count.into())]))
}

impl RenderOnce for TransferList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let base = cx.tokens();
        let scoped = scoped_tokens(&base, Component::TransferList, &[], cx);
        let t = scoped.clone().unwrap_or(base);
        let id = self.id;
        let named =
            |name: &str| ElementId::NamedChild(Arc::new(id.clone()), name.to_owned().into());
        let text = |given: Option<SharedString>, key: &str, cx: &App| {
            given.unwrap_or_else(|| translate(cx, key, &[]))
        };
        let selected_label = text(
            self.selected_label,
            "@astryx.transferList.selectedLabel",
            cx,
        );
        let available_label = text(
            self.available_label,
            "@astryx.transferList.availableLabel",
            cx,
        );
        let selected_empty = text(
            self.selected_empty_text,
            "@astryx.transferList.selectedEmpty",
            cx,
        );
        let available_empty = text(
            self.available_empty_text,
            "@astryx.transferList.availableEmpty",
            cx,
        );
        let no_results = text(self.empty_search_text, "@astryx.transferList.noResults", cx);

        let state = window.use_keyed_state(named("state"), cx, |_, cx| State::new(cx));
        let disabled = self.disabled;
        let value = self.value;
        let mut options = self.options;
        if disabled {
            // An option's own reason does not hold for the whole list.
            for option in &mut options {
                option.transfer_disabled = true;
                option.disabled_message = None;
            }
        }
        let query = state.read(cx).query.clone();
        let needle = query.trim().to_lowercase();
        let searching = !needle.is_empty();
        let by_value: HashMap<&SharedString, &TransferListOption> =
            options.iter().map(|o| (&o.value, o)).collect();
        let selected: Vec<TransferListOption> = value
            .iter()
            .filter_map(|v| by_value.get(v).copied())
            .filter(|option| option.matches(&needle))
            .cloned()
            .collect();
        let taken: HashSet<&SharedString> = value.iter().collect();
        let available: Vec<TransferListOption> = options
            .iter()
            .filter(|option| !taken.contains(&option.value) && option.matches(&needle))
            .cloned()
            .collect();
        let groups = grouped(available);
        let addable: Vec<SharedString> = options
            .iter()
            .filter(|option| !option.transfer_disabled && !taken.contains(&option.value))
            .map(|option| option.value.clone())
            .collect();
        let removable: Vec<SharedString> = value
            .iter()
            .filter(|v| by_value.get(v).is_some_and(|o| !o.transfer_disabled))
            .cloned()
            .collect();

        let movable = |option: &&TransferListOption| !option.transfer_disabled;
        let values = |option: &TransferListOption| option.value.clone();
        let actions: [Vec<SharedString>; 2] = [
            selected.iter().filter(movable).map(values).collect(),
            groups
                .iter()
                .flat_map(|(_, options)| options)
                .filter(movable)
                .map(values)
                .collect(),
        ];
        let nothing_found = searching && selected.is_empty() && groups.is_empty();
        let refocus = state.update(cx, |state, cx| {
            state.answer(&value, cx);
            for (side, options) in [Side::Selected, Side::Available].into_iter().zip(&actions) {
                for option in options {
                    state
                        .handles
                        .entry((side, option.clone()))
                        .or_insert_with(|| cx.focus_handle());
                }
            }
            let refocus = state.focus_after(&value, &actions, self.has_search, window);
            state.handles.retain(|(side, option), _| {
                let index = usize::from(*side == Side::Available);
                actions[index].contains(option)
            });
            state.current.clone_from(&value);
            state.drawn.clone_from(&value);
            state.actions = actions;
            if nothing_found {
                state.said = Some(no_results.clone());
            }
            refocus
        });
        if let Some(handle) = refocus {
            // The button it goes to is drawn by the end of this frame.
            window.on_next_frame(move |window, cx| handle.focus(window, cx));
        }

        let measured = state.read(cx).width;
        let narrow = measured > 0.0 && measured <= NARROW * f32::from(window.rem_size());
        let busy = self.busy;
        let requests = Requests {
            busy,
            state: state.clone(),
            on_change: self.on_change,
        };
        let row = Row {
            id: &id,
            requests: &requests,
            render_option: self.render_option.as_ref(),
            disabled,
            // The handle's grip, which a row without one leaves room for
            // when others have theirs (`clearsShownHandleAtEnd`).
            grip: f32::from(window.rem_size()),
            padding: t.space.s3,
        };

        let reorder = self.reorderable.as_ref().filter(|_| !searching);
        let mut selected_rows = Vec::with_capacity(selected.len());
        for option in &selected {
            let moves = reorder.map(|reorderable| reorderable.can_move(&option.value));
            selected_rows.push(row.draw(option, Side::Selected, moves, window, cx));
        }
        let shown: Vec<SharedString> = selected.iter().map(values).collect();
        let reorder = reorder.map(|owner| {
            let (owner, checks) = (owner.clone(), owner.clone());
            let state = state.clone();
            Reorderable::new(move |step, window, cx| {
                if busy {
                    return;
                }
                if let Some(to) = moved_to(&state.read(cx).current, &shown, step) {
                    let key = step.key.clone();
                    owner.report(&ReorderMove { key, to }, window, cx);
                }
            })
            .is_reorderable(move |key| checks.can_move(key))
        });

        let mut available_rows = Vec::new();
        let has_headings = groups.len() > 1 || groups.iter().any(|(group, _)| group.is_some());
        for (index, (group, options)) in groups.iter().enumerate() {
            if has_headings {
                let heading = group
                    .clone()
                    .unwrap_or_else(|| translate(cx, "@astryx.transferList.ungroupedLabel", &[]));
                available_rows.push(ListItem::heading(
                    index,
                    div()
                        .py(px(t.space.s1))
                        .px(px(t.space.s3))
                        .when(index > 0, |this| this.mt(px(t.space.s1)))
                        .child(Text::new(heading).weight(TextWeight::Bold)),
                ));
            }
            for option in options {
                available_rows.push(row.draw(option, Side::Available, None, window, cx));
            }
        }

        let clear = self.has_clear.then(|| {
            let requests = requests.clone();
            let enabled = !removable.is_empty();
            Link::new(
                named("clear"),
                translate(cx, "@astryx.transferList.clear", &[]),
            )
            .disabled(!enabled)
            .announces(requests.states(enabled))
            .on_click(move |_, window, cx| {
                let message = counted("@astryx.transferList.announceBulkRemoved", removable.len());
                requests.remove(removable.clone(), message, window, cx);
            })
        });
        let add_all = self.has_select_all.then(|| {
            let requests = requests.clone();
            let enabled = !addable.is_empty();
            Link::new(
                named("add-all"),
                translate(cx, "@astryx.transferList.addAll", &[]),
            )
            .disabled(!enabled)
            .announces(requests.states(enabled))
            .on_click(move |_, window, cx| {
                let message = counted("@astryx.transferList.announceBulkAdded", addable.len());
                requests.add(addable.clone(), message, window, cx);
            })
        });

        let empty_text = |empty: SharedString| if searching { no_results.clone() } else { empty };
        let selected_panel = Panel {
            id: named("selected"),
            side: Side::Selected,
            focus: state.read(cx).panels[0].clone(),
            label: selected_label,
            action: clear,
            rows: selected_rows,
            reorder,
            empty: empty_text(selected_empty),
            narrow,
            corners: if self.has_search || !self.label_hidden || self.description.is_some() {
                0.0
            } else {
                self.corners
            },
        }
        .draw(window, cx);
        let available_panel = Panel {
            id: named("available"),
            side: Side::Available,
            focus: state.read(cx).panels[1].clone(),
            label: available_label,
            action: add_all,
            rows: available_rows,
            reorder: None,
            empty: empty_text(available_empty),
            narrow,
            corners: 0.0,
        }
        .draw(window, cx);

        let search = self.has_search.then(|| {
            let label = self.search_label.unwrap_or_else(|| {
                translate(
                    cx,
                    "@astryx.transferList.searchLabel",
                    &[("label", self.label.clone().into())],
                )
            });
            let placeholder = text(
                self.search_placeholder,
                "@astryx.transferList.searchPlaceholder",
                cx,
            );
            let found = state.clone();
            div().flex().flex_col().p(px(t.space.s3)).child(
                TextInput::new(named("search"), label)
                    .label_hidden(true)
                    .fits_content()
                    .placeholder(placeholder)
                    .start_icon_named("search")
                    .has_clear(true)
                    .disabled(disabled)
                    .value(query)
                    .text_focus(state.read(cx).search.clone())
                    .on_change(move |query, _, cx| {
                        let needle = query.trim().to_lowercase();
                        let count = options.iter().filter(|o| o.matches(&needle)).count();
                        let said = (!needle.is_empty() && count > 0).then(|| {
                            translate(
                                cx,
                                "@astryx.transferList.announceSearchResults",
                                &[("count", count.into())],
                            )
                        });
                        found.update(cx, |state, cx| {
                            state.query = query.clone();
                            state.said = said;
                            cx.notify();
                        });
                    }),
            )
        });

        let said = state.read(cx).said.clone();
        let description = self.description;
        let label = self.label;
        let measure = canvas(
            move |bounds, window, cx| {
                let now = f32::from(bounds.size.width);
                state.update(cx, |state, _| {
                    if std::mem::replace(&mut state.width, now) != now {
                        window.request_animation_frame();
                    }
                });
            },
            |_, (), _, _| {},
        )
        .absolute()
        .inset_0();
        let style = self.style;
        let list = div()
            .id(id.clone())
            .role(Role::Group)
            .aria_label(label.clone())
            .when_some(description.clone(), |this, description| {
                this.aria_description(description)
            })
            .relative()
            .flex()
            .flex_col()
            .min_w_0()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(t.space.s1))
                    .px(px(t.space.s3))
                    .when(!self.label_hidden, |this| {
                        this.child(Text::new(label).role(TextRole::Label))
                    })
                    .children(description.map(|text| Text::new(text).role(TextRole::Supporting))),
            )
            .children(search)
            .child(
                div()
                    .flex()
                    .min_w_0()
                    .when(narrow, Styled::flex_col)
                    .child(selected_panel)
                    .child(available_panel),
            )
            .children(said.map(|said| announcement(named("said"), said)))
            .child(measure)
            .map(|mut this| {
                this.style().refine(&style);
                this
            });
        scope(scoped, list)
    }
}

/// What the rows of both lists share.
struct Row<'a> {
    id: &'a ElementId,
    requests: &'a Requests,
    render_option: Option<&'a RenderOption>,
    disabled: bool,
    grip: f32,
    padding: f32,
}

impl Row<'_> {
    /// `option`'s row. `moves` is whether it has a reorder handle, in a list
    /// whose rows can.
    fn draw(
        &self,
        option: &TransferListOption,
        side: Side,
        moves: Option<bool>,
        window: &mut Window,
        cx: &mut App,
    ) -> ListItem {
        let named = |key, cx: &App| translate(cx, key, &[("label", option.label.clone().into())]);
        let adds = side == Side::Available;
        let (name, said, icon) = if adds {
            (
                named("@astryx.transferList.addOption", cx),
                "@astryx.transferList.announceAdded",
                &PLUS,
            )
        } else {
            (
                named("@astryx.transferList.removeOption", cx),
                "@astryx.transferList.announceRemoved",
                Glyph::Close.of(cx.theme().astryx().icons),
            )
        };
        let stays = option.transfer_disabled;
        let row_id = ElementId::NamedChild(
            Arc::new(self.id.clone()),
            format!("{}-{}", side.name(), option.value).into(),
        );
        let focus = self
            .requests
            .state
            .read(cx)
            .handles
            .get(&(side, option.value.clone()))
            .cloned();
        let (requests, value, label) = (
            self.requests.clone(),
            option.value.clone(),
            option.label.clone(),
        );
        let action = IconButton::new(
            ElementId::NamedChild(Arc::new(row_id.clone()), "move".into()),
            name,
            current_color_icon(icon, f32::from(window.rem_size()), 0.0),
        )
        .size(ElementSize::Sm)
        .variant(ButtonVariant::Ghost)
        .disabled(stays)
        .when(stays, |this| {
            this.tooltip(
                option
                    .disabled_message
                    .clone()
                    .unwrap_or_else(|| named("@astryx.transferList.transferDisabled", cx)),
            )
        })
        .when_some(focus, IconButton::focus_handle)
        // The row dims all it holds.
        .undimmed(self.disabled && !adds)
        .announces(self.requests.states(!stays))
        .when(moves == Some(false), |this| this.mr(px(self.grip)))
        .on_click(move |_, window, cx| {
            let label = label.clone();
            let message: Message = Rc::new(move |count, cx| {
                translate(
                    cx,
                    said,
                    &[("label", label.clone().into()), ("count", count.into())],
                )
            });
            let values = vec![value.clone()];
            if adds {
                requests.add(values, message, window, cx);
            } else {
                requests.remove(values, message, window, cx);
            }
        });
        let mut props = vec![
            ("side", side.name()),
            ("state", if stays { "disabled" } else { "enabled" }),
        ];
        props.extend(moves.map(|moves| ("reorder", if moves { "movable" } else { "fixed" })));
        ListItem::new(row_id, option.label.clone())
            .themed_as(Component::TransferListItem, props)
            .item_key(option.value.clone())
            .padding_inline(self.padding)
            .disabled(self.disabled && !adds)
            .end_content(action)
            .when_some(self.render_option, |this, render| {
                this.content(render(option, window, cx))
            })
            .when(self.disabled && moves == Some(true), |this| {
                this.handle_tooltip(named("@astryx.transferList.reorderDisabled", cx))
            })
    }
}

/// One of the two lists, under its heading.
struct Panel {
    id: ElementId,
    side: Side,
    focus: FocusHandle,
    label: SharedString,
    action: Option<Link>,
    rows: Vec<ListItem>,
    reorder: Option<Reorderable>,
    empty: SharedString,
    narrow: bool,
    /// The radius of its heading's top corners, when that has a fill.
    corners: f32,
}

impl Panel {
    fn draw(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let base = cx.tokens();
        let props = [("side", self.side.name())];
        let scoped = scoped_tokens(&base, Component::TransferListPanel, &props, cx);
        let t = scoped.clone().unwrap_or(base);
        let narrow = self.narrow;
        let rem = f32::from(window.rem_size());
        let border = px(t.size.border_width);
        let color = t.color.border.hsla();
        let named =
            |name: &'static str| ElementId::NamedChild(Arc::new(self.id.clone()), name.into());
        let focus = ControlFocus::with_handle(self.focus, false, window);
        let header = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .gap(px(t.space.s2))
            .when(narrow, |this| {
                this.bg(t.color.background_body.hsla())
                    .rounded_t(px(self.corners))
            })
            .py(px(t.space.s2))
            .px(px(t.space.s3))
            .border_b(border)
            .border_color(color)
            .child(
                Text::new(self.label.clone())
                    .role(TextRole::Label)
                    .color(TextColor::Secondary),
            )
            .children(
                self.action
                    .map(|action| action.min_height(ElementSize::Sm.element(&t))),
            );
        let content = if self.rows.is_empty() {
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .when(!narrow, |this| this.min_h(px(MIN_HEIGHT * rem)))
                .p(px(t.space.s4))
                .child(
                    Text::new(self.empty)
                        .role(TextRole::Supporting)
                        .color(TextColor::Secondary)
                        .justify(TextJustify::Center),
                )
        } else {
            div().flex().flex_none().flex_col().child(
                List::new(named("list"))
                    .density(ListDensity::Compact)
                    .hidden_header(self.label.clone())
                    .items(self.rows)
                    .when_some(self.reorder, List::reorderable),
            )
        };
        let body_id = named("body");
        let body = if narrow {
            content.into_any_element()
        } else {
            let handle = scroll_handle(&body_id, window, cx);
            div()
                .id(body_id)
                .flex()
                .flex_col()
                .min_h(px(MIN_HEIGHT * rem))
                .max_h(px(MAX_HEIGHT * rem))
                .pr(px(GUTTER))
                .overflow_y_scroll()
                .track_scroll(&handle)
                .contain_scroll(&handle)
                .child(content)
                .child(
                    ScrollBar::new(&handle, ScrollbarAxis::Vertical, mirror::is_rtl())
                        .thumb(t.color.neutral),
                )
                .into_any_element()
        };
        let divided = self.side == Side::Available;
        let panel = div()
            .id(self.id)
            .role(Role::Group)
            .aria_label(self.label)
            .track_focus(&focus.handle.clone().tab_stop(false))
            .relative()
            .flex()
            .flex_col()
            .min_w_0()
            .when(!narrow, |this: gpui::Stateful<Div>| {
                // `flex_1` would give the divided one half its border more.
                this.w(relative(0.5)).flex_none().overflow_hidden()
            })
            .when(divided, |this| {
                if narrow {
                    this.border_t(border)
                } else {
                    this.border_l(border)
                }
                .border_color(color)
            })
            .child(header)
            .child(body)
            .children(focus.inset_ring(&t, t.focus.outline_color, 0.0));
        scope(scoped, panel).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn values(names: &[&str]) -> Vec<SharedString> {
        names.iter().map(|&name| name.to_owned().into()).collect()
    }

    #[test]
    fn transfer_list_builder() {
        let list = TransferList::new("columns", "Columns")
            .label_hidden(true)
            .description("Shown in this order")
            .options([TransferListOption::new("name", "Name")
                .description("Full name")
                .group("People")
                .transfer_disabled(true)
                .disabled_message("Always shown")])
            .value(["name"])
            .on_change(|_, _, _| {})
            .selected_label("Shown")
            .available_label("Hidden")
            .has_search(true)
            .search_label("Find a column")
            .search_placeholder("Column")
            .reorderable(Reorderable::new(|_, _, _| {}))
            .has_select_all(true)
            .has_clear(true)
            .render_option(|option, _, _| option.label().clone())
            .selected_empty_text("None shown")
            .available_empty_text("All shown")
            .empty_search_text("No such column")
            .disabled(true);
        assert_eq!(list.label.as_ref(), "Columns");
        assert!(list.label_hidden && list.has_search && list.disabled);
        assert!(list.has_select_all && list.has_clear);
        assert_eq!(list.description.as_deref(), Some("Shown in this order"));
        assert_eq!(list.value, values(&["name"]));
        assert!(list.on_change.is_some() && list.render_option.is_some());
        assert!(list.reorderable.is_some());
        assert_eq!(list.selected_label.as_deref(), Some("Shown"));
        assert_eq!(list.available_label.as_deref(), Some("Hidden"));
        assert_eq!(list.search_label.as_deref(), Some("Find a column"));
        assert_eq!(list.search_placeholder.as_deref(), Some("Column"));
        assert_eq!(list.selected_empty_text.as_deref(), Some("None shown"));
        assert_eq!(list.available_empty_text.as_deref(), Some("All shown"));
        assert_eq!(list.empty_search_text.as_deref(), Some("No such column"));
        let option = &list.options[0];
        assert_eq!(option.value().as_ref(), "name");
        assert!(option.transfer_disabled);
        assert_eq!(option.disabled_message.as_deref(), Some("Always shown"));
        for query in ["na", "full", "people"] {
            assert!(option.matches(query), "{query}");
        }
        assert!(!option.matches("status"));
    }

    #[test]
    fn a_move_lands_among_all_the_values() {
        // `gone` is a value no option has: it is not shown, and stays.
        let value = values(&["a", "gone", "b", "c"]);
        let shown = values(&["a", "b", "c"]);
        let to = |key: &str, to| {
            let key = key.to_owned().into();
            moved_to(&value, &shown, &ReorderMove { key, to })
        };
        assert_eq!(to("a", 1), Some(2));
        assert_eq!(to("c", 0), Some(0));
        assert_eq!(to("a", 0), None);
        assert_eq!(to("a", 3), None);
        assert_eq!(to("gone", 0), None);
    }

    #[test]
    fn options_without_a_group_come_first() {
        let option = |name: &str, group: &str| {
            TransferListOption::new(name.to_owned(), name.to_owned()).group(group.to_owned())
        };
        let groups = grouped(vec![
            option("a", "One"),
            option("b", ""),
            option("c", "Two"),
            option("d", "One"),
        ]);
        let names: Vec<_> = groups
            .iter()
            .map(|(group, options)| {
                let options: Vec<_> = options.iter().map(|o| o.label.as_ref()).collect();
                (group.as_deref(), options)
            })
            .collect();
        assert_eq!(
            names,
            [
                (None, vec!["b"]),
                (Some("One"), vec!["a", "d"]),
                (Some("Two"), vec!["c"]),
            ]
        );
    }
}
