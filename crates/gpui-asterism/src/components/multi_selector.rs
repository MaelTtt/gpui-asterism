//! Astryx's `MultiSelector`: a labeled dropdown field for choosing any
//! number of options from a list, with optional select-all, search and
//! creation of new options.

use std::{collections::HashSet, rc::Rc};

use asterism_tokens::{Color, Component};
use gpui::{
    AnyElement, App, ElementId, FontWeight, InteractiveElement as _, IntoElement, KeyDownEvent,
    MouseButton, ParentElement as _, Pixels, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window,
    accesskit::HasPopup,
    base::{CheckboxState, actions::Confirm},
    prelude::FluentBuilder as _,
    px,
};

use crate::{
    aria::Aria,
    mirror::{div, is_rtl},
};

use super::{
    AstryxValue as _, Badge, ControlSize, ElementSize, InputStatus, PopoverAlignment,
    PopoverPlacement, SelectorEntry, SelectorIndicatorPosition, SelectorOption, SelectorVariant,
    astryx_values, checkbox,
    field::{Field, FieldStatusVariant, LabelPress, Optionality, clear_button, described_by},
    focus::{ControlFocus, on_own_keys},
    icon::{Glyph, current_color_icon},
    popover::{anchor, place},
    selector::RenderOption,
    selector_field::{
        FlatOption, ListSurface, Motion, OpenChangeHandler, OpenMode, Opening, SelectorState,
        Targets, TriggerBox, TriggerContent, divider_row, empty_row, field, flatten_options,
        hold_closed, matches_query, named, resolve_status_variant, search_results, search_row,
        section_group, step_highlight, track_open, trailing_icon, trigger_text,
        trigger_theme_props, typeahead_match,
    },
    tooltip::entrance,
    truncate::truncated_line,
    type_to_select::printable_char,
    wrapped_text::runs_right_to_left,
};
use crate::{
    AsterismStyled as _,
    components::copied::announcement,
    container::current_size,
    fade::Fade,
    i18n::{join_list_as, locale, translate},
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _},
};

const TARGETS: Targets = Targets {
    root: Component::MultiSelector,
    popup: Component::MultiSelectorPopup,
    search: Component::MultiSelectorSearch,
    empty_state: Component::MultiSelectorEmptyState,
    section_heading: Component::MultiSelectorSectionHeading,
    indicator_icon: Component::MultiSelectorIndicatorIcon,
};

/// The labels `triggerDisplay="labels"` shows before it counts the rest
/// (`MultiSelector.tsx`).
const MAX_LABELS: usize = 3;

/// How a [`MultiSelector`]'s trigger shows what is selected.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MultiSelectorTriggerDisplay {
    /// "3 selected".
    #[default]
    Count,
    /// The first three labels, then how many more.
    Labels,
    /// The first labels as badges, then how many more; see
    /// [`MultiSelector::max_badges`].
    Badges,
}

astryx_values!(MultiSelectorTriggerDisplay {
    Count => "count",
    Labels => "labels",
    Badges => "badges",
});

/// A selected value and its option's label, as
/// [`MultiSelector::format_value`] receives them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MultiSelectorItem {
    pub value: SharedString,
    /// The value itself when no option has it.
    pub label: SharedString,
}

type ValuesHandler = Rc<dyn Fn(&[SharedString], &mut Window, &mut App)>;
type CreateHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
type FormatValue = Rc<dyn Fn(&[MultiSelectorItem]) -> SharedString>;
type RenderTrigger = Box<dyn FnOnce(bool, &mut Window, &mut App) -> AnyElement>;

/// Astryx's `MultiSelector`: a labeled dropdown field for picking any number
/// of options from a list of checkboxes.
///
/// Controlled: pass the selected values with [`value`](Self::value) and
/// listen with [`on_change`](Self::on_change), which gets the whole next
/// selection. The list stays open while options are toggled, and shows the
/// options that were selected when it opened first in their group. Clicking
/// the trigger, or pressing Enter, Space, Down or Up on it, opens the list;
/// arrow keys, Home, End and typed letters move through it, Enter or Space
/// toggles, and Escape, Tab or a click outside closes it.
///
/// ```no_run
/// # use gpui_asterism::*;
/// MultiSelector::new("teams", "Teams")
///     .value(["design"])
///     .options([
///         SelectorOption::new("design", "Design"),
///         SelectorOption::new("web", "Web"),
///     ])
///     .has_select_all(true)
///     .on_change(|values, _, _| println!("now {values:?}"));
/// ```
#[derive(IntoElement)]
pub struct MultiSelector {
    id: ElementId,
    label: SharedString,
    label_hidden: bool,
    description: Option<SharedString>,
    label_tooltip: Option<SharedString>,
    optional: bool,
    required: bool,
    disabled: bool,
    read_only: bool,
    loading: bool,
    entries: Vec<SelectorEntry>,
    value: Vec<SharedString>,
    on_change: Option<ValuesHandler>,
    has_clear: bool,
    placeholder: Option<SharedString>,
    size: Option<ElementSize>,
    variant: SelectorVariant,
    status: Option<InputStatus>,
    status_variant: Option<FieldStatusVariant>,
    width: Option<Pixels>,
    start_icon: Option<AnyElement>,
    start_glyph: Option<Glyph>,
    disabled_message: Option<SharedString>,
    trigger_display: MultiSelectorTriggerDisplay,
    max_badges: usize,
    format_value: Option<FormatValue>,
    indicator_position: SelectorIndicatorPosition,
    render_option: Option<RenderOption>,
    render_trigger: Option<RenderTrigger>,
    has_select_all: bool,
    select_all_label: Option<SharedString>,
    has_search: bool,
    search_placeholder: Option<SharedString>,
    empty_text: Option<SharedString>,
    empty_search_text: Option<SharedString>,
    has_create: bool,
    on_create: Option<CreateHandler>,
    open: Option<bool>,
    default_open: bool,
    on_open_change: Option<OpenChangeHandler>,
}

impl MultiSelector {
    /// A multi-selector; `label` is shown above it and names it.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            label_hidden: false,
            description: None,
            label_tooltip: None,
            optional: false,
            required: false,
            disabled: false,
            read_only: false,
            loading: false,
            entries: Vec::new(),
            value: Vec::new(),
            on_change: None,
            has_clear: false,
            placeholder: None,
            size: None,
            variant: SelectorVariant::default(),
            status: None,
            status_variant: None,
            width: None,
            start_icon: None,
            start_glyph: None,
            disabled_message: None,
            trigger_display: MultiSelectorTriggerDisplay::default(),
            max_badges: 3,
            format_value: None,
            indicator_position: SelectorIndicatorPosition::Start,
            render_option: None,
            render_trigger: None,
            has_select_all: false,
            select_all_label: None,
            has_search: false,
            search_placeholder: None,
            empty_text: None,
            empty_search_text: None,
            has_create: false,
            on_create: None,
            open: None,
            default_open: false,
            on_open_change: None,
        }
    }

    #[must_use]
    pub fn option(mut self, entry: impl Into<SelectorEntry>) -> Self {
        self.entries.push(entry.into());
        self
    }

    /// Adds options, sections and dividers. A row shows its option's label;
    /// once any option has an icon, a description or end content, every row
    /// shows what [`Selector`](crate::Selector)'s would.
    #[must_use]
    pub fn options<E: Into<SelectorEntry>>(mut self, entries: impl IntoIterator<Item = E>) -> Self {
        self.entries.extend(entries.into_iter().map(Into::into));
        self
    }

    /// The selected options' values, in the order they were selected.
    #[must_use]
    pub fn value<V: Into<SharedString>>(mut self, values: impl IntoIterator<Item = V>) -> Self {
        self.value = values.into_iter().map(Into::into).collect();
        self
    }

    /// Called with the whole next selection when an option is toggled, all
    /// are, or the selection is cleared.
    #[must_use]
    pub fn on_change(
        mut self,
        handler: impl Fn(&[SharedString], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Show a clear (×) button while anything is selected. Delete and
    /// Backspace on the closed trigger then clear the selection too.
    #[must_use]
    pub fn has_clear(mut self, has_clear: bool) -> Self {
        self.has_clear = has_clear;
        self
    }

    #[must_use]
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    #[must_use]
    pub fn size(mut self, size: ElementSize) -> Self {
        self.size = Some(size);
        self
    }

    #[must_use]
    pub fn variant(mut self, variant: SelectorVariant) -> Self {
        self.variant = variant;
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    #[must_use]
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    /// Show a spinner in the trigger. An empty list then says nothing, as
    /// its options have not arrived yet.
    #[must_use]
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    #[must_use]
    pub fn label_hidden(mut self, hidden: bool) -> Self {
        self.label_hidden = hidden;
        self
    }

    #[must_use]
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Help for an [`InfoTip`](crate::InfoTip) after the label, named
    /// "About {label}" (`labelTooltip`).
    #[must_use]
    pub fn label_tooltip(mut self, help: impl Into<SharedString>) -> Self {
        self.label_tooltip = Some(help.into());
        self
    }

    #[must_use]
    pub fn optional(mut self, optional: bool) -> Self {
        self.optional = optional;
        self
    }

    #[must_use]
    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    #[must_use]
    pub fn status(mut self, status: InputStatus) -> Self {
        self.status = Some(status);
        self
    }

    /// How the status message sits below the control. Defaults to
    /// [`FieldStatusVariant::Attached`] for [`SelectorVariant::Input`] and
    /// [`FieldStatusVariant::Detached`] for `Secondary` and `Ghost`.
    #[must_use]
    pub fn status_variant(mut self, variant: FieldStatusVariant) -> Self {
        self.status_variant = Some(variant);
        self
    }

    #[must_use]
    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    /// Drawn at the trigger's start in the secondary icon color.
    #[must_use]
    pub fn start_icon(mut self, icon: impl IntoElement) -> Self {
        self.start_icon = Some(icon.into_any_element());
        self.start_glyph = None;
        self
    }

    #[doc(hidden)]
    #[must_use]
    pub fn start_icon_named(mut self, name: &str) -> Self {
        self.start_glyph = Glyph::by_name(name);
        self.start_icon = None;
        self
    }

    /// Why a disabled multi-selector is disabled, shown in a tooltip above
    /// the trigger while the pointer is over it.
    #[must_use]
    pub fn disabled_message(mut self, message: impl Into<SharedString>) -> Self {
        self.disabled_message = Some(message.into());
        self
    }

    #[must_use]
    pub fn trigger_display(mut self, display: MultiSelectorTriggerDisplay) -> Self {
        self.trigger_display = display;
        self
    }

    /// How many badges [`MultiSelectorTriggerDisplay::Badges`] shows before
    /// it counts the rest; 3 by default.
    #[must_use]
    pub fn max_badges(mut self, max: usize) -> Self {
        self.max_badges = max;
        self
    }

    /// Writes the trigger's text for the selected items, in place of the
    /// count or the labels.
    #[must_use]
    pub fn format_value(
        mut self,
        format: impl Fn(&[MultiSelectorItem]) -> SharedString + 'static,
    ) -> Self {
        self.format_value = Some(Rc::new(format));
        self
    }

    /// Which edge of the option rows has the checkbox; the start by default.
    #[must_use]
    pub fn indicator_position(mut self, position: SelectorIndicatorPosition) -> Self {
        self.indicator_position = position;
        self
    }

    /// Draws each option's row, beside its checkbox, in place of its label.
    /// The option still brings the name read out, searched and typed to; the
    /// select-all and create rows keep their own look.
    #[must_use]
    pub fn render_option<E: IntoElement>(
        mut self,
        render: impl Fn(&SelectorOption, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.render_option = Some(Rc::new(move |option, window, cx| {
            render(option, window, cx).into_any_element()
        }));
        self
    }

    /// Opens the list from a control of the app's own, such as an icon
    /// button, a chip or a glyph in a row, in place of the field. The control
    /// is handed whether the list is open, to show it. Clicking it opens and
    /// closes the list, and while it has focus so do Enter, Space, the arrow
    /// keys and typed letters.
    ///
    /// None of the field is drawn: not the label, which names the list, nor
    /// the description, the status or the clear button. A disabled or
    /// read-only selector leaves its control to show that it is.
    ///
    /// ```no_run
    /// # use gpui_asterism::*;
    /// MultiSelector::new("labels", "Labels")
    ///     .options(["Bug", "Docs"])
    ///     .render_trigger(|open, _, _| {
    ///         IconButton::new("labels-button", "Labels", Icon::new(IconName::Menu)).selected(open)
    ///     });
    /// ```
    #[must_use]
    pub fn render_trigger<E: IntoElement>(
        mut self,
        render: impl FnOnce(bool, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.render_trigger = Some(Box::new(move |open, window, cx| {
            render(open, window, cx).into_any_element()
        }));
        self
    }

    /// Show a row above the options that selects all of them, or none. While
    /// searching it covers the options found.
    #[must_use]
    pub fn has_select_all(mut self, has_select_all: bool) -> Self {
        self.has_select_all = has_select_all;
        self
    }

    #[must_use]
    pub fn select_all_label(mut self, label: impl Into<SharedString>) -> Self {
        self.select_all_label = Some(label.into());
        self
    }

    /// Show a search input at the top of the option list to filter options.
    #[must_use]
    pub fn has_search(mut self, has_search: bool) -> Self {
        self.has_search = has_search;
        self
    }

    #[must_use]
    pub fn search_placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.search_placeholder = Some(placeholder.into());
        self
    }

    #[must_use]
    pub fn empty_text(mut self, text: impl Into<SharedString>) -> Self {
        self.empty_text = Some(text.into());
        self
    }

    #[must_use]
    pub fn empty_search_text(mut self, text: impl Into<SharedString>) -> Self {
        self.empty_search_text = Some(text.into());
        self
    }

    /// Offer a "Create" row while the searched text is no option's label.
    /// It needs [`has_search`](Self::has_search). Choosing it calls
    /// [`on_create`](Self::on_create), then [`on_change`](Self::on_change)
    /// with the text added to the selection.
    #[must_use]
    pub fn has_create(mut self, has_create: bool) -> Self {
        self.has_create = has_create;
        self
    }

    /// Called with the text the user wants as a new option, for the app to
    /// add with that text as its value.
    #[must_use]
    pub fn on_create(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_create = Some(Rc::new(handler));
        self
    }

    /// Control the list's open state; report requests with
    /// [`on_open_change`](Self::on_open_change).
    #[must_use]
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    /// Start with the list open on first mount (uncontrolled).
    #[must_use]
    pub fn default_open(mut self, default_open: bool) -> Self {
        self.default_open = default_open;
        self
    }

    #[must_use]
    pub fn on_open_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }
}

/// Puts the options selected as the list opened first in each run of
/// options and each section, keeping their order otherwise.
fn selected_first(entries: Vec<SelectorEntry>, selected: &HashSet<SharedString>) -> Vec<Group> {
    let sort = |options: &mut Vec<SelectorOption>| {
        options.sort_by_key(|option| !selected.contains(&option.value));
    };
    let mut groups: Vec<Group> = Vec::new();
    for entry in entries {
        match entry {
            SelectorEntry::Option(option) => match groups.last_mut() {
                Some(Group::Options(options)) => options.push(option),
                _ => groups.push(Group::Options(vec![option])),
            },
            SelectorEntry::Section(section) => groups.push(Group::Section {
                title: section.title,
                options: section.options,
            }),
            SelectorEntry::Divider => groups.push(Group::Divider),
        }
    }
    for group in &mut groups {
        if let Group::Options(options) | Group::Section { options, .. } = group {
            sort(options);
        }
    }
    groups
}

/// A part of the list: consecutive options, a section, or a divider.
enum Group {
    Options(Vec<SelectorOption>),
    Section {
        title: Option<SharedString>,
        options: Vec<SelectorOption>,
    },
    Divider,
}

impl Group {
    fn options(&self) -> &[SelectorOption] {
        match self {
            Self::Options(options) | Self::Section { options, .. } => options,
            Self::Divider => &[],
        }
    }

    fn retain(&mut self, keep: impl Fn(&SelectorOption) -> bool) {
        if let Self::Options(options) | Self::Section { options, .. } = self {
            options.retain(keep);
        }
    }
}

/// What choosing a row of the list does.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Action {
    Create(SharedString),
    /// Selects or clears these, the enabled options shown.
    ToggleAll(Rc<[SharedString]>),
    Toggle(SharedString),
}

/// The selection after `action`, in the order values were selected.
fn next_value(current: &[SharedString], action: &Action) -> Vec<SharedString> {
    let mut next = current.to_vec();
    match action {
        Action::Create(value) => {
            if !next.contains(value) {
                next.push(value.clone());
            }
        }
        Action::Toggle(value) => match next.iter().position(|v| v == value) {
            Some(_) => next.retain(|v| v != value),
            None => next.push(value.clone()),
        },
        Action::ToggleAll(options) => {
            if select_all_state(current, options) == CheckboxState::Checked {
                next.retain(|v| !options.contains(v));
            } else {
                for option in options.iter() {
                    if !next.contains(option) {
                        next.push(option.clone());
                    }
                }
            }
        }
    }
    next
}

/// Whether all, some or none of the enabled `options` are selected.
fn select_all_state(selected: &[SharedString], options: &[SharedString]) -> CheckboxState {
    let count = options.iter().filter(|o| selected.contains(o)).count();
    match count {
        0 => CheckboxState::Unchecked,
        n if n == options.len() => CheckboxState::Checked,
        _ => CheckboxState::Indeterminate,
    }
}

/// What a change of the selection to `selected` says, counted over all the
/// `options`, disabled ones too.
fn said_selection(selected: &[SharedString], options: &[SharedString], cx: &App) -> SharedString {
    let count = options.iter().filter(|o| selected.contains(o)).count();
    if count == 0 {
        translate(cx, "@astryx.multiSelector.selectionCleared", &[])
    } else if count == options.len() {
        translate(cx, "@astryx.multiSelector.allSelected", &[])
    } else {
        translate(
            cx,
            "@astryx.multiSelector.selectionCount",
            &[("count", count.into()), ("total", options.len().into())],
        )
    }
}

/// The text to offer as a new option: the query, when it is no option's
/// label.
fn create_query(query: &str, options: &[FlatOption]) -> Option<SharedString> {
    let query = query.trim();
    let lower = query.to_lowercase();
    (!query.is_empty()
        && options
            .iter()
            .all(|option| option.label_lower.trim() != lower))
    .then(|| query.to_owned().into())
}

/// The highlight after `motion`, where Up with nothing highlighted goes to
/// the first row as Down does.
fn step(items: &[FlatOption], current: Option<usize>, motion: Motion) -> Option<usize> {
    let motion = match (current, motion) {
        (None, Motion::Previous) => Motion::First,
        (_, motion) => motion,
    };
    step_highlight(items, current, motion)
}

impl RenderOnce for MultiSelector {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id;
        let disabled = self.disabled;
        let read_only = self.read_only && !disabled;
        let can_open = !disabled && !read_only;
        let Opening {
            open,
            default_open,
            state,
            request,
            ..
        } = track_open(
            &id,
            self.open,
            self.default_open,
            can_open,
            self.on_open_change,
            window,
            cx,
        )
        .closed_by_read_only(read_only, window, cx);
        let value: Rc<[SharedString]> = self.value.into();
        // The selection as the list opened, which orders its rows until it
        // closes so that a toggled row stays under the pointer.
        let selected_at_open = window
            .use_keyed_state(named(&id, "selected-at-open"), cx, |_, _| {
                None::<Rc<HashSet<SharedString>>>
            })
            .update(cx, |snapshot, _| {
                let current = || Rc::new(value.iter().cloned().collect::<HashSet<_>>());
                if open {
                    snapshot.get_or_insert_with(current).clone()
                } else {
                    *snapshot = None;
                    current()
                }
            });

        let base = cx.tokens();
        let status_type = self.status.as_ref().map(InputStatus::status_type);
        let status_variant = resolve_status_variant(self.variant, self.status_variant);
        let size = self.size.or_else(|| current_size(cx)).unwrap_or_default();
        let theme_props = trigger_theme_props(self.variant, size, status_type, disabled, read_only);
        let scoped = scoped_tokens(&base, TARGETS.root, &theme_props, cx);
        let t = scoped.clone().unwrap_or_else(|| base.clone());
        let themed = base.component(TARGETS.root, &theme_props);
        let icons = cx.theme().astryx().icons;
        let rem = f32::from(window.rem_size());

        let all = flatten_options(&self.entries);
        let has_value = !value.is_empty();
        let mut said_value = None;
        let mut said_placeholder = None;
        let content: TriggerContent = if has_value {
            let items: Vec<MultiSelectorItem> = value
                .iter()
                .map(|value| MultiSelectorItem {
                    value: value.clone(),
                    label: all
                        .iter()
                        .find(|option| option.value == *value)
                        .map_or_else(|| value.clone(), |option| option.label.clone()),
                })
                .collect();
            let (display, max_badges, format) =
                (self.trigger_display, self.max_badges, self.format_value);
            said_value = Some(match (display, &format) {
                (
                    MultiSelectorTriggerDisplay::Count | MultiSelectorTriggerDisplay::Labels,
                    Some(format),
                ) => format(&items),
                (MultiSelectorTriggerDisplay::Count, None) => translate(
                    cx,
                    "@astryx.multiSelector.selectedCount",
                    &[("count", items.len().into())],
                ),
                (MultiSelectorTriggerDisplay::Labels | MultiSelectorTriggerDisplay::Badges, _) => {
                    let labels: Vec<_> = items.iter().map(|item| item.label.clone()).collect();
                    join_list_as(locale(cx), &labels, SharedString::clone).into()
                }
            });
            Box::new(move |fade, cx| {
                trigger_value(&items, display, max_badges, format.as_ref(), fade, cx)
            })
        } else {
            let placeholder = self
                .placeholder
                .unwrap_or_else(|| translate(cx, "@astryx.multiSelector.selectPlaceholder", &[]));
            said_placeholder = Some(placeholder.clone());
            Box::new(move |_, _| trigger_text(placeholder))
        };

        // The rows shown: the create row, select-all, then the options that
        // match the query. The highlight counts them all.
        let has_search = self.has_search;
        let query = if has_search {
            state.query.borrow().clone()
        } else {
            SharedString::default()
        };
        let query_lower = query.to_lowercase();
        let searching = !query_lower.is_empty();
        let rich = self.entries.iter().any(|entry| match entry {
            SelectorEntry::Option(option) => option.is_rich(),
            SelectorEntry::Section(section) => section.options.iter().any(SelectorOption::is_rich),
            SelectorEntry::Divider => false,
        });
        let mut groups = selected_first(self.entries, &selected_at_open);
        for group in &mut groups {
            group.retain(|option| matches_query(&option.label.to_lowercase(), &query_lower));
        }
        let shown: Vec<FlatOption> = groups
            .iter()
            .flat_map(Group::options)
            .map(FlatOption::from)
            .collect();
        let has_options = !shown.is_empty();
        let mut items: Vec<FlatOption> = Vec::with_capacity(shown.len() + 2);
        let mut actions: Vec<Action> = Vec::with_capacity(shown.len() + 2);
        let mut lead = |label: SharedString, action: Action| {
            items.push(FlatOption {
                value: SharedString::default(),
                label_lower: label.to_lowercase(),
                label,
                disabled: false,
            });
            actions.push(action);
        };
        if self.has_create
            && has_search
            && !self.loading
            && let Some(text) = create_query(&query, &all)
        {
            let label = translate(
                cx,
                "@astryx.multiSelector.createOption",
                &[("query", text.clone().into())],
            );
            lead(label, Action::Create(text));
        }
        if self.has_select_all && has_options {
            let label = self
                .select_all_label
                .unwrap_or_else(|| translate(cx, "@astryx.multiSelector.selectAll", &[]));
            let enabled = shown
                .iter()
                .filter(|option| !option.disabled)
                .map(|option| option.value.clone())
                .collect();
            lead(label, Action::ToggleAll(enabled));
        }
        let lead_count = items.len();
        actions.extend(shown.iter().map(|o| Action::Toggle(o.value.clone())));
        items.extend(shown);
        let items = Rc::new(items);
        let offers_create = matches!(actions.first(), Some(Action::Create(_)));
        let actions: Rc<[Action]> = actions.into();

        let values: Vec<SharedString> = all.iter().map(|option| option.value.clone()).collect();
        let on_change = self.on_change;
        let choose: Rc<dyn Fn(usize, &mut Window, &mut App)> = {
            let (state, items, actions, value, on_change, on_create) = (
                state.clone(),
                items.clone(),
                actions.clone(),
                value.clone(),
                on_change.clone(),
                self.on_create,
            );
            Rc::new(move |index, window, cx| {
                let Some(action) = actions.get(index).filter(|_| !items[index].disabled) else {
                    return;
                };
                if let Action::Create(text) = action {
                    if let Some(on_create) = &on_create {
                        on_create(text, window, cx);
                    }
                    *state.query.borrow_mut() = SharedString::default();
                    state.highlighted.set(None);
                }
                let next = next_value(&value, action);
                *state.said.borrow_mut() = Some(match action {
                    Action::Create(text) => translate(
                        cx,
                        "@astryx.multiSelector.optionCreated",
                        &[("label", text.clone().into())],
                    ),
                    Action::Toggle(_) | Action::ToggleAll(_) => said_selection(&next, &values, cx),
                });
                if let Some(on_change) = &on_change {
                    on_change(&next, window, cx);
                }
                window.refresh();
            })
        };
        let clear: Rc<dyn Fn(&mut Window, &mut App)> = {
            let state = state.clone();
            Rc::new(move |window, cx| {
                *state.said.borrow_mut() = Some(said_selection(&[], &[], cx));
                if let Some(on_change) = &on_change {
                    on_change(&[], window, cx);
                }
                window.refresh();
            })
        };
        let highlight: Rc<dyn Fn(Option<usize>, &mut Window)> = {
            let state = state.clone();
            Rc::new(move |index, window| {
                state.highlighted.set(index);
                state.keyboard_highlight.set(true);
                window.refresh();
            })
        };

        let trigger_focus = ControlFocus::new(&named(&id, "trigger"), false, window, cx);
        let trigger_handle = trigger_focus.handle.clone();
        let can_clear = self.has_clear && has_value && can_open;

        // The closed trigger opens and clears; without a search field it
        // also keeps focus, and so the keys, while the list is open.
        let trigger_keys = {
            let (state, request, items, choose, clear, highlight) = (
                state.clone(),
                request.clone(),
                items.clone(),
                choose.clone(),
                clear.clone(),
                highlight.clone(),
            );
            Rc::new(
                move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                    let key = event.keystroke.key.as_str();
                    let modifiers = &event.keystroke.modifiers;
                    let modified = modifiers.control || modifiers.alt || modifiers.platform;
                    if !can_open || modified || on_own_keys(window) {
                        return;
                    }
                    if open {
                        match key {
                            "escape" => {
                                request(&false, window, cx);
                                cx.stop_propagation();
                            }
                            _ if has_search => {}
                            "enter" | "space" => {
                                if let Some(index) = state.highlighted.get() {
                                    choose(index, window, cx);
                                }
                                cx.stop_propagation();
                            }
                            _ => {
                                let current = state.highlighted.get();
                                let next = match key {
                                    "down" => step(&items, current, Motion::Next),
                                    "up" => step(&items, current, Motion::Previous),
                                    "home" | "pageup" => step(&items, current, Motion::First),
                                    "end" | "pagedown" => step(&items, current, Motion::Last),
                                    _ => {
                                        let Some(index) = printable_char(event).and_then(|typed| {
                                            typeahead_match(&items, current, &state, typed)
                                        }) else {
                                            return;
                                        };
                                        Some(index)
                                    }
                                };
                                highlight(next, window);
                                cx.stop_propagation();
                            }
                        }
                        return;
                    }
                    let mode = match key {
                        "down" => OpenMode::KeyboardFirst,
                        "up" => OpenMode::KeyboardLast,
                        "backspace" | "delete" if can_clear && !has_search => {
                            state.typed.clear();
                            clear(window, cx);
                            cx.stop_propagation();
                            return;
                        }
                        _ if has_search => return,
                        _ => {
                            let Some(index) = printable_char(event)
                                .and_then(|typed| typeahead_match(&items, None, &state, typed))
                            else {
                                return;
                            };
                            OpenMode::KeyboardAt(index)
                        }
                    };
                    state.open_mode.set(Some(mode));
                    request(&true, window, cx);
                    cx.stop_propagation();
                },
            )
        };
        let list_keys = trigger_keys.clone();
        let trigger_confirm = {
            let (state, choose) = (state.clone(), choose.clone());
            move |_: &Confirm, window: &mut Window, cx: &mut App| {
                if !can_open {
                    return;
                }
                if !open {
                    // The press goes on to the button, which opens the list.
                    // A search field starts with no row highlighted.
                    state.open_mode.set(Some(if has_search {
                        OpenMode::Pointer
                    } else {
                        OpenMode::KeyboardFirst
                    }));
                } else if !has_search {
                    if let Some(index) = state.highlighted.get() {
                        choose(index, window, cx);
                    }
                    cx.stop_propagation();
                }
            }
        };
        let label_press = LabelPress::focus(trigger_handle.clone()).opens(open, {
            let (state, request) = (state.clone(), request.clone());
            move |window, cx| {
                state.open_mode.set(Some(OpenMode::Pointer));
                request(&true, window, cx);
            }
        });
        let trigger_pointer = {
            let state = state.clone();
            move |_: &gpui::MouseDownEvent, _: &mut Window, _: &mut App| {
                state.open_mode.set(Some(OpenMode::Pointer));
            }
        };

        let clear_button = can_clear.then(|| {
            let label = translate(
                cx,
                "@astryx.multiSelector.clearAll",
                &[("label", self.label.clone().into())],
            );
            let (state, clear, trigger_handle) =
                (state.clone(), clear.clone(), trigger_handle.clone());
            clear_button(
                named(&id, "clear"),
                label,
                move |window, cx| {
                    state.typed.clear();
                    clear(window, cx);
                    // The button goes with the selection, and a key's focus
                    // with it; a press moved no focus.
                    if window.last_input_was_keyboard() {
                        window.focus(&trigger_handle, cx);
                    }
                },
                &t,
                window,
                cx,
            )
        });
        let trailing = trailing_icon(
            &id,
            TARGETS.indicator_icon,
            self.status.as_ref(),
            status_variant,
            open,
            read_only,
            &t,
            window,
            cx,
        );
        let leading = self.start_icon.or_else(|| {
            self.start_glyph
                .map(|glyph| current_color_icon(glyph.of(icons), rem, 0.0).into_any_element())
        });

        let gap = base.space.s1;
        let placed = place(
            &id,
            PopoverPlacement::Below,
            PopoverAlignment::Start,
            gap,
            window,
            cx,
        );
        let boundary = placed.boundary;
        let measure_trigger = placed.clone();
        // An app's own control keeps its focus to itself, so the open list
        // takes focus, and the keys with it, and gives it back as it closes.
        let own_trigger = self.render_trigger.map(|render| {
            let said = state.said.borrow().clone();
            div()
                .flex()
                .children(said.map(|said| announcement(named(&id, "said"), said)))
                .child(render(open, window, cx))
                .into_any_element()
        });
        let is_own = own_trigger.is_some();
        let list_focus = window
            .use_keyed_state(named(&id, "listbox"), cx, |_, cx| {
                cx.focus_handle().tab_stop(false)
            })
            .read(cx)
            .clone();
        let keys_focus = if is_own {
            list_focus.clone()
        } else {
            trigger_handle.clone()
        };
        let trigger_box = own_trigger.unwrap_or_else(|| {
            TriggerBox {
                id: &id,
                label: self.label.clone(),
                popup: HasPopup::Listbox,
                description: described_by([
                    self.description.as_ref(),
                    self.status.as_ref().and_then(InputStatus::message_text),
                    self.disabled_message.as_ref().filter(|_| disabled),
                ]),
                variant: self.variant,
                size,
                fixed_height: true,
                plain_frame: false,
                status: status_type,
                disabled,
                can_open,
                value: said_value,
                loading: self.loading,
                said: state.said.borrow().clone(),
                open,
                required: self.required && !self.optional,
                leading,
                placeholder: said_placeholder,
                content,
                clear: clear_button,
                trailing,
                themed: &themed,
                focus: &trigger_focus,
            }
            .render(&t, window, cx)
        });
        if !open {
            entrance(id.clone(), false, gap, window, cx);
        }

        let list = List {
            id: id.clone(),
            size,
            indicator_position: self.indicator_position,
            rich,
            render: self.render_option,
            value,
            items: items.clone(),
            actions,
            choose: choose.clone(),
            state: state.clone(),
        };
        let popup_id = id.clone();
        let label = self.label.clone();
        let loading = self.loading;
        let fills = self.variant != SelectorVariant::Ghost && !is_own;
        let search_placeholder = self
            .search_placeholder
            .unwrap_or_else(|| translate(cx, "@astryx.multiSelector.searchPlaceholder", &[]));
        let empty_message = if searching {
            self.empty_search_text
                .unwrap_or_else(|| translate(cx, "@astryx.multiSelector.emptySearchResults", &[]))
        } else {
            self.empty_text
                .unwrap_or_else(|| translate(cx, "@astryx.multiSelector.empty", &[]))
        };
        let shown = state.clone();
        let close_unfocused = request.clone();
        let popover = gpui::base::Popover::new(id.clone())
            .anchor(anchor(PopoverPlacement::Below, PopoverAlignment::Start))
            .offset(px(gap))
            .when_some(boundary, gpui::base::Popover::boundary)
            .default_open(default_open)
            .open(open)
            .when(!has_search, |p| p.track_focus(&keys_focus))
            .on_open_change(move |next, window, cx| request(next, window, cx))
            .trigger_with(move |is_open, _, _| {
                if !is_open {
                    shown.shown.set(false);
                }
                hold_closed(div(), can_open)
                    .relative()
                    .flex()
                    .flex_col()
                    .when(fills, |this| this.w_full())
                    .capture_key_down(move |event, window, cx| trigger_keys(event, window, cx))
                    .capture_action(trigger_confirm)
                    .capture_any_mouse_down(trigger_pointer)
                    .child(trigger_box)
                    .child(measure_trigger.measure_trigger(is_open))
                    .into_any_element()
            })
            .content(move |_, window, cx| {
                let opened_by = (!state.shown.replace(true)).then(|| state.open_mode.take());
                if let Some(mode) = opened_by {
                    state.highlighted.set(match mode {
                        Some(OpenMode::KeyboardFirst) => step(&items, None, Motion::First),
                        Some(OpenMode::KeyboardLast) => step(&items, None, Motion::Last),
                        Some(OpenMode::KeyboardAt(index)) => Some(index),
                        Some(OpenMode::Pointer) if !has_search => step(&items, None, Motion::First),
                        Some(OpenMode::Pointer) | None => None,
                    });
                    state
                        .keyboard_highlight
                        .set(!matches!(mode, Some(OpenMode::Pointer) | None));
                }
                if let Some(index) = state.highlighted.get()
                    && items.get(index).is_none_or(|item| item.disabled)
                {
                    state.highlighted.set(None);
                }

                let base = cx.tokens();
                let popup_scoped = scoped_tokens(&base, TARGETS.popup, &[], cx);
                let t = popup_scoped.clone().unwrap_or(base);
                let search = has_search.then(|| {
                    let label = translate(cx, "@astryx.multiSelector.searchOptions", &[]);
                    search_row(
                        &list.id,
                        TARGETS,
                        label,
                        search_placeholder,
                        t.space.s1,
                        &state,
                        &t,
                        window,
                        cx,
                    )
                });
                let (search_focus, search) = search.unzip();
                let inside = list_focus.contains_focused(window, cx)
                    || search_focus.as_ref().is_some_and(|f| f.is_focused(window));
                state.follow_focus(
                    inside,
                    has_search,
                    &trigger_handle,
                    &close_unfocused,
                    window,
                    cx,
                );
                if opened_by.is_some()
                    && let Some(target) = search_focus
                {
                    window.defer(cx, move |window, cx| window.focus(&target, cx));
                }

                let said_results = (searching && !loading).then(|| {
                    let key = "@astryx.multiSelector.resultCount";
                    // The row that offers to create an option is a result.
                    let nothing = if offers_create {
                        &items[0].label
                    } else {
                        &empty_message
                    };
                    search_results(key, &items[lead_count..], nothing, cx)
                });
                let said_option = state.key_highlight(&items);
                let mut rows: Vec<AnyElement> = (0..lead_count)
                    .map(|index| list.lead_row(index).into_any_element())
                    .collect();
                if !has_options {
                    if !loading && lead_count == 0 {
                        rows.push(empty_row(TARGETS, empty_message, &t, cx));
                    }
                } else {
                    let mut index = lead_count;
                    let mut option_rows = |options: Vec<SelectorOption>| -> Vec<AnyElement> {
                        options
                            .into_iter()
                            .map(|option| {
                                let row = list.option_row(index, option);
                                index += 1;
                                row.into_any_element()
                            })
                            .collect()
                    };
                    for (position, group) in groups.into_iter().enumerate() {
                        match group {
                            Group::Divider if searching => {}
                            Group::Divider => rows.push(divider_row(&t)),
                            Group::Options(options) => rows.extend(option_rows(options)),
                            Group::Section { options, .. } if options.is_empty() => {}
                            Group::Section { title, options } => rows.push(section_group(
                                named(&list.id, &format!("section-{position}")),
                                TARGETS,
                                title,
                                option_rows(options),
                                &t,
                                cx,
                            )),
                        }
                    }
                }

                let on_move = {
                    let (state, items) = (state.clone(), items.clone());
                    move |motion: Motion, window: &mut Window, _: &mut App| {
                        highlight(step(&items, state.highlighted.get(), motion), window);
                    }
                };
                let on_key = move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                    if !has_search {
                        list_keys(event, window, cx);
                    } else if event.keystroke.key == "enter" {
                        // With nothing highlighted, Enter creates what was
                        // typed.
                        let index = state.highlighted.get().or_else(|| {
                            matches!(list.actions.first(), Some(Action::Create(_))).then_some(0)
                        });
                        if let Some(index) = index {
                            choose(index, window, cx);
                        }
                        cx.stop_propagation();
                    }
                };
                ListSurface {
                    id: popup_id,
                    label,
                    search,
                    rows,
                    results: said_results,
                    highlighted: said_option,
                    pad_inline: t.space.s1,
                    focus: list_focus,
                    placed,
                    gap,
                    on_move: Rc::new(on_move),
                    on_key: Rc::new(on_key),
                }
                .render(&t, popup_scoped, window, cx)
            });

        if is_own {
            return popover.into_any_element();
        }
        let wrapper = Field {
            description: self.description,
            label_tooltip: self
                .label_tooltip
                .map(|help| (named(&id, "label-tooltip"), help)),
            label_hidden: self.label_hidden,
            disabled,
            optionality: Optionality::new(self.optional, self.required),
            width: self.width.map(Into::into),
            sizes_column: true,
            label_press: Some(label_press),
            ..Field::new(self.label)
        };
        let wrapped = field(
            &id,
            wrapper,
            popover.into_any_element(),
            size,
            self.status,
            status_variant,
            self.disabled_message.filter(|_| disabled),
            &t,
            window,
            cx,
        );
        scope(scoped, wrapped).into_any_element()
    }
}

/// The trigger's text or badges for the selected `items`.
fn trigger_value(
    items: &[MultiSelectorItem],
    display: MultiSelectorTriggerDisplay,
    max_badges: usize,
    format: Option<&FormatValue>,
    fade: Option<(Fade, Color)>,
    cx: &App,
) -> AnyElement {
    let count = |key: &str, count: usize| translate(cx, key, &[("count", count.into())]);
    let limit = match display {
        MultiSelectorTriggerDisplay::Badges => max_badges,
        MultiSelectorTriggerDisplay::Count | MultiSelectorTriggerDisplay::Labels => MAX_LABELS,
    };
    let labels = items.iter().take(limit).map(|item| item.label.clone());
    let more = (items.len() > limit)
        .then(|| count("@astryx.multiSelector.overflowCount", items.len() - limit));
    match display {
        MultiSelectorTriggerDisplay::Badges => {
            let t = cx.tokens();
            let more_color = t.color.text_secondary;
            let more_color = fade.map_or(more_color, |(fade, under)| fade.over(more_color, under));
            div()
                .flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .overflow_hidden()
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(t.space.s1))
                        .children(labels.map(|label| Badge::new(label).faded(fade)))
                        .when_some(more, |this, more| {
                            this.child(
                                div()
                                    .flex_none()
                                    .type_style(&t.text.label)
                                    .font_weight(FontWeight(t.font.weight.medium))
                                    .text_color(more_color.hsla())
                                    .child(more),
                            )
                        }),
                )
                .into_any_element()
        }
        _ if let Some(format) = format => trigger_text(format(items)),
        MultiSelectorTriggerDisplay::Count => {
            trigger_text(count("@astryx.multiSelector.selectedCount", items.len()))
        }
        MultiSelectorTriggerDisplay::Labels => {
            let parts: Vec<SharedString> = labels.chain(more).collect();
            trigger_text(join_list_as(locale(cx), &parts, isolated).into())
        }
    }
}

/// One label of a list, kept apart from its neighbours where the page runs
/// right to left (Astryx's `isolatedText`): they follow each other from the
/// right, and one without right-to-left letters reads left to right.
fn isolated(label: &SharedString) -> SharedString {
    if !is_rtl() {
        label.clone()
    } else if runs_right_to_left(label) {
        format!("\u{200f}{label}\u{200f}").into()
    } else {
        format!("\u{200f}\u{200e}{label}\u{200e}\u{200f}").into()
    }
}

/// What the rows of an open list share.
struct List {
    id: ElementId,
    size: ElementSize,
    indicator_position: SelectorIndicatorPosition,
    rich: bool,
    render: Option<RenderOption>,
    value: Rc<[SharedString]>,
    items: Rc<Vec<FlatOption>>,
    actions: Rc<[Action]>,
    choose: Rc<dyn Fn(usize, &mut Window, &mut App)>,
    state: Rc<SelectorState>,
}

impl List {
    /// The create or select-all row.
    fn lead_row(&self, index: usize) -> Row {
        let checked = match &self.actions[index] {
            Action::ToggleAll(options) => Some(select_all_state(&self.value, options)),
            Action::Create(_) | Action::Toggle(_) => None,
        };
        self.row(index, checked, checked.is_some(), None)
    }

    fn option_row(&self, index: usize, option: SelectorOption) -> Row {
        let checked = if self.value.contains(&option.value) {
            CheckboxState::Checked
        } else {
            CheckboxState::Unchecked
        };
        let shows_option = self.rich || self.render.is_some();
        Row {
            render: self.render.clone(),
            ..self.row(index, Some(checked), false, shows_option.then_some(option))
        }
    }

    fn row(
        &self,
        index: usize,
        checked: Option<CheckboxState>,
        select_all: bool,
        rich: Option<SelectorOption>,
    ) -> Row {
        let highlighted = self.state.highlighted.get() == Some(index);
        Row {
            id: named(&self.id, &format!("opt-{index}")),
            index,
            label: self.items[index].label.clone(),
            disabled: self.items[index].disabled,
            checked,
            select_all,
            rich,
            render: None,
            size: self.size,
            indicator_position: self.indicator_position,
            highlighted,
            ring: highlighted && self.state.keyboard_highlight.get(),
            choose: self.choose.clone(),
            state: self.state.clone(),
        }
    }
}

/// One row of the list: a checkbox and a label.
#[derive(IntoElement)]
struct Row {
    id: ElementId,
    index: usize,
    label: SharedString,
    disabled: bool,
    /// None for the create row, which has no checkbox.
    checked: Option<CheckboxState>,
    select_all: bool,
    /// The option, when rows show more than its label.
    rich: Option<SelectorOption>,
    /// Draws the option in place of its own content.
    render: Option<RenderOption>,
    size: ElementSize,
    indicator_position: SelectorIndicatorPosition,
    highlighted: bool,
    /// Whether the highlight came from the keyboard, which draws a ring.
    ring: bool,
    choose: Rc<dyn Fn(usize, &mut Window, &mut App)>,
    state: Rc<SelectorState>,
}

impl RenderOnce for Row {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let base = cx.tokens();
        let selected = self.checked == Some(CheckboxState::Checked);
        let mut props = vec![("size", self.size.astryx_name())];
        for (applies, name) in [
            (self.select_all, "select-all"),
            (self.highlighted, "highlighted"),
            (selected, "selected"),
            (self.disabled, "disabled"),
        ] {
            if applies {
                props.push((name, name));
            }
        }
        let scoped = scoped_tokens(&base, Component::MultiSelectorOption, &props, cx);
        let t = scoped.unwrap_or(base);
        let icons = &cx.theme().astryx().icons;
        let rem = f32::from(window.rem_size());
        let Self {
            index,
            disabled,
            highlighted,
            choose,
            state,
            ..
        } = self;
        // `itemSizeStyles` and `selectAllSizeStyles`.
        let (inline, block) = match (self.size, self.select_all) {
            (ElementSize::Sm, false) => (t.space.s1, t.space.s1),
            (ElementSize::Sm, true) => (t.space.s1, t.space.s0_5),
            (ElementSize::Md, false) => (t.space.s2, t.space.s1_5),
            (ElementSize::Lg, false) => (t.space.s2, t.space.s2),
            (ElementSize::Md | ElementSize::Lg, true) => (t.space.s2, t.space.s1),
        };
        let radius = t.radius.element;
        // Astryx fades a disabled row as a whole. GPUI fades each element
        // on its own, so the checkbox, whose layers overlap, paints its
        // faded look itself: its own disabled opacity within the row's.
        let fade = disabled.then(|| Fade::new(0.5 * 0.5, cx));
        let mark = self.checked.map(|checked| {
            let size = if self.size == ElementSize::Sm {
                ControlSize::Sm
            } else {
                ControlSize::Md
            };
            checkbox::indicator(
                size,
                checked,
                disabled,
                false,
                fade,
                None,
                // The box neither hovers nor presses with its row.
                "multi-selector-mark".into(),
                cx,
            )
        });
        let accessible_name = if self.checked == Some(CheckboxState::Indeterminate) {
            translate(
                cx,
                "@astryx.multiSelector.selectAllPartiallySelected",
                &[("label", self.label.clone().into())],
            )
        } else {
            self.label.clone()
        };
        let content = match (self.rich, self.render) {
            (Some(option), Some(render)) => div()
                .flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .child(render(&option, window, cx)),
            (Some(option), None) => option.content(t.font.weight.medium, &t, icons, rem),
            (None, _) => div()
                .min_w_0()
                .overflow_hidden()
                .whitespace_nowrap()
                .child(truncated_line(self.label)),
        }
        .when(disabled, |this| this.opacity(0.5));
        let text_color = if disabled {
            t.color.text_disabled
        } else {
            t.color.text_primary
        };
        let ring = self.ring.then(|| {
            div()
                .absolute()
                .inset_0()
                .rounded(px(radius))
                .border(px(t.focus.outline_width))
                .border_color(t.focus.outline_color.hsla())
        });
        div()
            .id(self.id)
            .role(Role::ListBoxOption)
            .aria_label(accessible_name)
            .aria_selected(selected)
            .when(disabled, Aria::aria_disabled)
            .relative()
            .flex()
            .items_center()
            .gap(px(t.space.s2))
            .w_full()
            .px(px(inline))
            .py(px(block))
            .rounded(px(radius))
            .font_stack(cx.theme().body_font())
            .type_style(&t.text.label)
            .font_weight(FontWeight(t.font.weight.medium))
            .text_color(text_color.hsla())
            .when(highlighted, |this| this.bg(t.color.overlay_hover.hsla()))
            // A press keeps focus where the keys are read.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .when(!disabled, |this| {
                let point = move |window: &mut Window| {
                    if state.highlighted.get() != Some(index) || state.keyboard_highlight.get() {
                        state.highlighted.set(Some(index));
                        state.keyboard_highlight.set(false);
                        window.refresh();
                    }
                };
                let hover = point.clone();
                this.cursor_pointer()
                    .on_mouse_move(move |_, window, _| hover(window))
                    .on_click(move |_, window, cx| {
                        point(window);
                        choose(index, window, cx);
                    })
            })
            .map(|this| match self.indicator_position {
                SelectorIndicatorPosition::Start => this.children(mark).child(content),
                SelectorIndicatorPosition::End => this
                    .child(content)
                    .children(mark.map(|mark| mark.ml_auto())),
            })
            .children(ring)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{SelectorDivider, SelectorSection};

    fn strings(values: &[&'static str]) -> Vec<SharedString> {
        values.iter().map(|v| SharedString::from(*v)).collect()
    }

    #[test]
    fn multi_selector_builder() {
        let selector = MultiSelector::new("teams", "Teams")
            .value(["design", "web"])
            .placeholder("Pick some")
            .description("Who sees it")
            .label_tooltip("Help")
            .label_hidden(true)
            .size(ElementSize::Lg)
            .variant(SelectorVariant::Ghost)
            .disabled(true)
            .disabled_message("Ask an admin")
            .read_only(true)
            .loading(true)
            .optional(true)
            .required(true)
            .status(InputStatus::error("Required"))
            .status_variant(FieldStatusVariant::Tooltip)
            .width(px(220.0))
            .start_icon("T")
            .trigger_display(MultiSelectorTriggerDisplay::Badges)
            .max_badges(2)
            .format_value(|items| format!("{}", items.len()).into())
            .indicator_position(SelectorIndicatorPosition::End)
            .has_clear(true)
            .has_select_all(true)
            .select_all_label("All teams")
            .has_search(true)
            .search_placeholder("Find")
            .empty_text("None")
            .empty_search_text("No match")
            .has_create(true)
            .open(false)
            .default_open(true)
            .option("design")
            .options([SelectorOption::new("web", "Web")])
            .option(SelectorDivider::new())
            .on_change(|_, _, _| {})
            .on_create(|_, _, _| {})
            .on_open_change(|_, _, _| {});
        assert_eq!(selector.value, strings(&["design", "web"]));
        assert_eq!(selector.entries.len(), 3);
        assert_eq!(selector.max_badges, 2);
        assert!(selector.has_select_all && selector.has_search && selector.has_create);
        assert!(selector.has_clear && selector.default_open && selector.open == Some(false));
        let selector = selector.start_icon_named("search");
        assert!(selector.start_icon.is_none() && selector.start_glyph == Some(Glyph::Search));
        let plain = MultiSelector::new("a", "A");
        assert_eq!(plain.max_badges, 3);
        assert_eq!(plain.indicator_position, SelectorIndicatorPosition::Start);
        assert_eq!(plain.trigger_display, MultiSelectorTriggerDisplay::Count);
    }

    #[test]
    fn toggling_keeps_the_order_values_were_selected_in() {
        let value = strings(&["b", "gone"]);
        let toggle = |v: &'static str| next_value(&value, &Action::Toggle(v.into()));
        assert_eq!(toggle("a"), strings(&["b", "gone", "a"]));
        assert_eq!(toggle("b"), strings(&["gone"]));
        let create = |v: &'static str| next_value(&value, &Action::Create(v.into()));
        assert_eq!(create("new"), strings(&["b", "gone", "new"]));
        assert_eq!(create("b"), value);
    }

    #[test]
    fn select_all_covers_the_enabled_options_shown() {
        let options: Rc<[SharedString]> = strings(&["a", "b"]).into();
        let all = Action::ToggleAll(options.clone());
        // "locked" is a selected option that is disabled or filtered out.
        let some = strings(&["locked", "b"]);
        assert_eq!(
            select_all_state(&some, &options),
            CheckboxState::Indeterminate
        );
        let full = next_value(&some, &all);
        assert_eq!(full, strings(&["locked", "b", "a"]));
        assert_eq!(select_all_state(&full, &options), CheckboxState::Checked);
        assert_eq!(next_value(&full, &all), strings(&["locked"]));
        assert_eq!(select_all_state(&[], &[]), CheckboxState::Unchecked);
    }

    #[test]
    fn options_selected_at_open_come_first_in_their_group() {
        let entries = vec![
            SelectorEntry::from("a"),
            "b".into(),
            SelectorSection::new()
                .title("More")
                .options(["c", "d", "e"])
                .into(),
            "f".into(),
            SelectorDivider::new().into(),
            "g".into(),
            "h".into(),
        ];
        let selected = strings(&["h", "e", "b"]).into_iter().collect();
        let order: Vec<String> = selected_first(entries, &selected)
            .iter()
            .flat_map(Group::options)
            .map(|option| option.value.to_string())
            .collect();
        assert_eq!(order, ["b", "a", "e", "c", "d", "f", "h", "g"]);
    }

    #[test]
    fn only_a_new_label_can_be_created() {
        let options = flatten_options(&[SelectorOption::new("web", "Web team").into()]);
        assert_eq!(create_query("  ", &options), None);
        assert_eq!(create_query("web TEAM ", &options), None);
        assert_eq!(create_query(" web ", &options).as_deref(), Some("web"));
    }

    #[test]
    fn up_with_no_highlight_starts_at_the_first_row() {
        let items = flatten_options(&[
            SelectorOption::new("a", "A").disabled(true).into(),
            "b".into(),
            "c".into(),
        ]);
        assert_eq!(step(&items, None, Motion::Previous), Some(1));
        assert_eq!(step(&items, None, Motion::Next), Some(1));
        assert_eq!(step(&items, Some(1), Motion::Next), Some(2));
        assert_eq!(step(&items, Some(2), Motion::Next), Some(2));
    }
}
