//! Astryx's `Selector` and `SelectorOption`: a labeled dropdown field for
//! choosing one option from a list, with optional sections, dividers, search
//! and a clear button.

use std::{rc::Rc, sync::Arc};

use asterism_tokens::{Component, Icons, Tokens};
use gpui::{
    AnyElement, App, ElementId, FontWeight, InteractiveElement as _, IntoElement, KeyDownEvent,
    MouseButton, ParentElement as _, Pixels, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, accesskit::HasPopup,
    base::actions::Confirm, prelude::FluentBuilder as _, px,
};

use crate::{
    aria::Aria,
    mirror::{Div, div},
};

use super::{
    AstryxValue as _, ElementSize, InputStatus, PopoverAlignment, PopoverPlacement, astryx_values,
    field::{Field, FieldStatusVariant, LabelPress, Optionality, clear_button, described_by},
    focus::{ControlFocus, on_own_keys},
    icon::{Glyph, current_color_icon, icon},
    popover::{anchor, place},
    selector_field::{
        ClearHandler, FlatOption, ListSurface, Motion, OpenChangeHandler, OpenMode, Opening,
        SelectorState, Targets, TriggerBox, divider_row, empty_row, field, find_opening_index,
        flatten_options, hold_closed, matches_query, named, resolve_status_variant, search_results,
        search_row, section_group, step_highlight, track_open, trailing_icon, trigger_text,
        trigger_theme_props, typeahead_match,
    },
    tooltip::entrance,
    type_to_select::printable_char,
    wrapped_text::wrapped_text,
};
use crate::{
    AsterismStyled as _,
    container::current_size,
    i18n::translate,
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _},
};

/// Visual treatment of a [`Selector`]'s trigger.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SelectorVariant {
    /// Bordered form field trigger.
    #[default]
    Input,
    /// Borderless neutral-filled trigger matching secondary buttons.
    Secondary,
    /// Borderless transparent trigger matching ghost buttons.
    Ghost,
}

astryx_values!(SelectorVariant {
    Input => "input",
    Secondary => "secondary",
    Ghost => "ghost",
});

/// Which edge of a [`Selector`] option row shows the selection checkmark.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SelectorIndicatorPosition {
    Start,
    #[default]
    End,
}

astryx_values!(SelectorIndicatorPosition {
    Start => "start",
    End => "end",
});

/// How a [`SelectorOption`]'s label and description sit together.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SelectorOptionLayout {
    /// Description on its own line below the label.
    #[default]
    Stacked,
    /// Label and description on one line.
    Inline,
}

astryx_values!(SelectorOptionLayout {
    Stacked => "stacked",
    Inline => "inline",
});

type SelectHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
pub(super) type RenderOption = Rc<dyn Fn(&SelectorOption, &mut Window, &mut App) -> AnyElement>;

/// One selectable option in a [`Selector`].
pub struct SelectorOption {
    pub(super) value: SharedString,
    pub(super) label: SharedString,
    pub(super) description: Option<SharedString>,
    pub(super) disabled: bool,
    pub(super) icon: Option<AnyElement>,
    pub(super) glyph: Option<Glyph>,
    pub(super) end_content: Option<AnyElement>,
    pub(super) layout: SelectorOptionLayout,
}

impl SelectorOption {
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            description: None,
            disabled: false,
            icon: None,
            glyph: None,
            end_content: None,
            layout: SelectorOptionLayout::default(),
        }
    }

    #[must_use]
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Drawn before the label in a 1rem box, in the secondary icon color;
    /// the trigger shows the selected option's icon. While the list is
    /// open the option's row draws the element, so the trigger shows none.
    #[must_use]
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self.glyph = None;
        self
    }

    #[doc(hidden)]
    #[must_use]
    pub fn icon_named(mut self, name: &str) -> Self {
        self.glyph = Glyph::by_name(name);
        self.icon = None;
        self
    }

    /// The option's icon, which leaves it: an element, or a named glyph in
    /// the current text color.
    fn take_icon(&mut self, icons: &'static Icons, rem: f32) -> Option<AnyElement> {
        self.icon.take().or_else(|| {
            self.glyph
                .take()
                .map(|glyph| current_color_icon(glyph.of(icons), rem, 0.0).into_any_element())
        })
    }

    #[must_use]
    pub fn end_content(mut self, content: impl IntoElement) -> Self {
        self.end_content = Some(content.into_any_element());
        self
    }

    #[must_use]
    pub fn layout(mut self, layout: SelectorOptionLayout) -> Self {
        self.layout = layout;
        self
    }

    /// Whether a row shows more than the option's label.
    pub(super) fn is_rich(&self) -> bool {
        self.icon.is_some()
            || self.glyph.is_some()
            || self.description.is_some()
            || self.end_content.is_some()
    }

    /// The option as its row shows it: icon, label, description and end
    /// content, its text at the row's `weight`.
    pub(super) fn content(
        mut self,
        weight: f32,
        t: &Tokens,
        icons: &'static Icons,
        rem: f32,
    ) -> Div {
        let option_icon = self.take_icon(icons, rem);
        let text_block = match self.layout {
            SelectorOptionLayout::Stacked => div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .type_style(&t.text.body)
                        .font_weight(FontWeight(weight))
                        .text_color(t.color.text_primary.hsla())
                        .child(wrapped_text(self.label)),
                )
                .when_some(self.description, |this, desc| {
                    this.child(
                        div()
                            .type_style(&t.text.supporting)
                            .font_weight(FontWeight(weight))
                            .text_color(t.color.text_secondary.hsla())
                            .child(wrapped_text(desc)),
                    )
                }),
            SelectorOptionLayout::Inline => div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(t.space.s1))
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .flex_none()
                        .type_style(&t.text.body)
                        .font_weight(FontWeight(weight))
                        .text_color(t.color.text_primary.hsla())
                        .child(wrapped_text(self.label)),
                )
                .when_some(self.description, |this, desc| {
                    this.child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .type_style(&t.text.supporting)
                            .font_weight(FontWeight(weight))
                            .text_color(t.color.text_secondary.hsla())
                            .child(desc),
                    )
                }),
        };

        // Astryx's option is an `Item` the row does not stretch, so end
        // content follows the text and the mark takes the row's end.
        div()
            .flex()
            .flex_initial()
            .min_w_0()
            .items_center()
            .gap(px(t.space.s2))
            .when_some(option_icon, |this, icon_el| {
                this.child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size(px(rem))
                        .text_color(t.color.icon_secondary.hsla())
                        .child(icon_el),
                )
            })
            .child(text_block)
            .when_some(self.end_content, |this, end| {
                this.child(div().flex().flex_none().items_center().child(end))
            })
    }

    pub fn value(&self) -> &SharedString {
        &self.value
    }

    pub fn label(&self) -> &SharedString {
        &self.label
    }
}

impl gpui::prelude::FluentBuilder for SelectorOption {}

impl From<&str> for SelectorOption {
    fn from(value: &str) -> Self {
        Self::new(value.to_string(), value.to_string())
    }
}

impl From<String> for SelectorOption {
    fn from(value: String) -> Self {
        Self::new(value.clone(), value)
    }
}

impl From<SharedString> for SelectorOption {
    fn from(value: SharedString) -> Self {
        Self::new(value.clone(), value)
    }
}

/// A titled section of options in a [`Selector`].
#[derive(Default)]
pub struct SelectorSection {
    pub(super) title: Option<SharedString>,
    pub(super) options: Vec<SelectorOption>,
}

impl SelectorSection {
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into()).filter(|t: &SharedString| !t.is_empty());
        self
    }

    #[must_use]
    pub fn option(mut self, option: impl Into<SelectorOption>) -> Self {
        self.options.push(option.into());
        self
    }

    #[must_use]
    pub fn options<O: Into<SelectorOption>>(
        mut self,
        options: impl IntoIterator<Item = O>,
    ) -> Self {
        self.options.extend(options.into_iter().map(Into::into));
        self
    }
}

impl gpui::prelude::FluentBuilder for SelectorSection {}

/// A divider rule between [`Selector`] options.
#[derive(Clone, Copy, Debug, Default)]
pub struct SelectorDivider;

impl SelectorDivider {
    pub fn new() -> Self {
        Self
    }
}

/// Anything a [`Selector`]'s option list holds: an option, a section, or a divider.
pub enum SelectorEntry {
    Option(SelectorOption),
    Section(SelectorSection),
    Divider,
}

impl From<SelectorOption> for SelectorEntry {
    fn from(option: SelectorOption) -> Self {
        Self::Option(option)
    }
}

impl From<SelectorSection> for SelectorEntry {
    fn from(section: SelectorSection) -> Self {
        Self::Section(section)
    }
}

impl From<SelectorDivider> for SelectorEntry {
    fn from(_: SelectorDivider) -> Self {
        Self::Divider
    }
}

impl From<&str> for SelectorEntry {
    fn from(value: &str) -> Self {
        Self::Option(SelectorOption::from(value))
    }
}

impl From<String> for SelectorEntry {
    fn from(value: String) -> Self {
        Self::Option(SelectorOption::from(value))
    }
}

impl From<SharedString> for SelectorEntry {
    fn from(value: SharedString) -> Self {
        Self::Option(SelectorOption::from(value))
    }
}

/// Astryx's `Selector`: a labeled dropdown field for picking one option from
/// a list.
///
/// Controlled: pass the current value with [`value`](Self::value) and listen
/// for picks with [`on_change`](Self::on_change). Clicking the trigger, or
/// pressing Enter, Space, Down or Up on it, opens the option list; arrow keys,
/// Home, End and typeahead (or live search with [`has_search`](Self::has_search))
/// move through options, and Escape, Tab or a click outside closes it and
/// returns focus to the trigger.
///
/// ```no_run
/// # use gpui_asterism::*;
/// Selector::new("fruit", "Fruit")
///     .value("Apple")
///     .options(["Apple", "Banana", "Orange"])
///     .on_change(|value, _, _| println!("picked {value}"));
/// ```
#[derive(IntoElement)]
pub struct Selector {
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
    value: Option<SharedString>,
    on_change: Option<SelectHandler>,
    has_clear: bool,
    on_clear: Option<ClearHandler>,
    placeholder: Option<SharedString>,
    size: Option<ElementSize>,
    variant: SelectorVariant,
    status: Option<InputStatus>,
    status_variant: Option<FieldStatusVariant>,
    width: Option<Pixels>,
    start_icon: Option<AnyElement>,
    start_glyph: Option<Glyph>,
    disabled_message: Option<SharedString>,
    indicator_position: SelectorIndicatorPosition,
    render_option: Option<RenderOption>,
    render_value: Option<RenderOption>,
    has_search: bool,
    search_placeholder: Option<SharedString>,
    empty_text: Option<SharedString>,
    empty_search_text: Option<SharedString>,
    placement: Option<PopoverPlacement>,
    open: Option<bool>,
    default_open: bool,
    on_open_change: Option<OpenChangeHandler>,
}

impl Selector {
    /// A selector; `label` is shown above it and names it.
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
            value: None,
            on_change: None,
            has_clear: false,
            on_clear: None,
            placeholder: None,
            size: None,
            variant: SelectorVariant::default(),
            status: None,
            status_variant: None,
            width: None,
            start_icon: None,
            start_glyph: None,
            disabled_message: None,
            indicator_position: SelectorIndicatorPosition::default(),
            render_option: None,
            render_value: None,
            has_search: false,
            search_placeholder: None,
            empty_text: None,
            empty_search_text: None,
            placement: None,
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

    #[must_use]
    pub fn options<E: Into<SelectorEntry>>(mut self, entries: impl IntoIterator<Item = E>) -> Self {
        self.entries.extend(entries.into_iter().map(Into::into));
        self
    }

    /// The currently selected option's value. Omit for the placeholder.
    #[must_use]
    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = Some(value.into());
        self
    }

    /// Called with the chosen option's value, by reference so `cx.listener` fits.
    #[must_use]
    pub fn on_change(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Show a clear (×) button while a value is selected.
    #[must_use]
    pub fn has_clear(mut self, has_clear: bool) -> Self {
        self.has_clear = has_clear;
        self
    }

    /// Called when the user clears the selection (via the clear button or
    /// Delete/Backspace on the closed trigger).
    #[must_use]
    pub fn on_clear(mut self, handler: impl Fn(&(), &mut Window, &mut App) + 'static) -> Self {
        self.on_clear = Some(Rc::new(handler));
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

    /// Drawn at the trigger's start in the secondary icon color, in place
    /// of the selected option's icon.
    #[must_use]
    pub fn start_icon(mut self, icon: impl IntoElement) -> Self {
        self.start_icon = Some(icon.into_any_element());
        self.start_glyph = None;
        self
    }

    /// Why a disabled selector is disabled, shown in a tooltip above the
    /// trigger while the pointer is over it.
    #[must_use]
    pub fn disabled_message(mut self, message: impl Into<SharedString>) -> Self {
        self.disabled_message = Some(message.into());
        self
    }

    #[doc(hidden)]
    #[must_use]
    pub fn start_icon_named(mut self, name: &str) -> Self {
        self.start_glyph = Glyph::by_name(name);
        self.start_icon = None;
        self
    }

    #[must_use]
    pub fn indicator_position(mut self, position: SelectorIndicatorPosition) -> Self {
        self.indicator_position = position;
        self
    }

    /// Draws each option's row, beside its check mark, in place of its icon,
    /// label, description and end content. The option still brings the name
    /// read out, searched and typed to.
    ///
    /// ```no_run
    /// # use gpui_asterism::*;
    /// Selector::new("assignee", "Assignee")
    ///     .options(["Ada", "Grace"])
    ///     .render_option(|option, _, _| {
    ///         HStack::new()
    ///             .gap(SpacingStep::S2)
    ///             .child(Avatar::new(option.value().clone()).name(option.label().clone()))
    ///             .child(Text::new(option.label().clone()))
    ///     });
    /// ```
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

    /// Draws the selected option in the trigger, in place of its icon and
    /// label. The trigger grows with content taller than a line; the
    /// placeholder stays as it is.
    #[must_use]
    pub fn render_value<E: IntoElement>(
        mut self,
        render: impl Fn(&SelectorOption, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.render_value = Some(Rc::new(move |option, window, cx| {
            render(option, window, cx).into_any_element()
        }));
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

    #[must_use]
    pub fn placement(mut self, placement: PopoverPlacement) -> Self {
        self.placement = Some(placement);
        self
    }

    /// Control the popup's open state; report requests with
    /// [`on_open_change`](Self::on_open_change).
    #[must_use]
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    /// Start with the popup open on first mount (uncontrolled).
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

const TARGETS: Targets = Targets {
    root: Component::Selector,
    popup: Component::SelectorPopup,
    search: Component::SelectorSearch,
    empty_state: Component::SelectorEmptyState,
    section_heading: Component::SelectorSectionHeading,
    indicator_icon: Component::SelectorIndicatorIcon,
};

impl RenderOnce for Selector {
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

        let flat = Rc::new(flatten_options(&self.entries));
        let selected_index = self
            .value
            .as_ref()
            .and_then(|val| flat.iter().position(|item| &item.value == val));
        let selected_label = selected_index.map(|i| flat[i].label.clone());
        let has_value = selected_label.is_some();
        let placeholder = self
            .placeholder
            .unwrap_or_else(|| translate(cx, "@astryx.selector.placeholder", &[]));
        let display_text = selected_label.clone().unwrap_or(placeholder);

        let trigger_focus = ControlFocus::new(&named(&id, "trigger"), false, window, cx);
        let trigger_handle = trigger_focus.handle.clone();
        let show_clear = self.has_clear && has_value && can_open;

        let mut entries = self.entries;
        let drawn_value = self.render_value.and_then(|render| {
            let value = self.value.as_ref()?;
            let option = entries
                .iter()
                .flat_map(|entry| match entry {
                    SelectorEntry::Option(option) => std::slice::from_ref(option),
                    SelectorEntry::Section(section) => &section.options,
                    SelectorEntry::Divider => &[],
                })
                .find(|option| &option.value == value)?;
            Some(render(option, window, cx))
        });

        // Icon from selected option when closed and no explicit start_icon.
        let start_icon = self.start_icon.or_else(|| {
            self.start_glyph
                .map(|glyph| current_color_icon(glyph.of(icons), rem, 0.0).into_any_element())
        });
        // The trigger shows the selected option's icon, open or closed. An
        // element can be drawn once, so while the list shows it too, only a
        // named glyph reaches the trigger.
        let trigger_icon = |opt: &mut SelectorOption| {
            if open {
                opt.glyph
                    .map(|glyph| current_color_icon(glyph.of(icons), rem, 0.0).into_any_element())
            } else {
                opt.take_icon(icons, rem)
            }
        };
        let selected_icon = if start_icon.is_none() && drawn_value.is_none() {
            self.value.as_ref().and_then(|val| {
                for entry in &mut entries {
                    match entry {
                        SelectorEntry::Option(opt) if &opt.value == val => {
                            return trigger_icon(opt);
                        }
                        SelectorEntry::Section(sec) => {
                            for opt in &mut sec.options {
                                if &opt.value == val {
                                    return trigger_icon(opt);
                                }
                            }
                        }
                        _ => {}
                    }
                }
                None
            })
        } else {
            None
        };
        let leading_icon = start_icon.or(selected_icon);

        let on_change = self.on_change;
        let on_clear = self.on_clear;
        let has_clear = self.has_clear;
        let has_search = self.has_search;
        let current_value = self.value.clone();

        // Trigger keyboard handling: closed opens/clears/typeaheads, and open
        // without search keeps focus on the trigger (Astryx's combobox model).
        let trigger_keys = {
            let (state, request, flat, on_change, on_clear, current_value) = (
                state.clone(),
                request.clone(),
                flat.clone(),
                on_change.clone(),
                on_clear.clone(),
                current_value.clone(),
            );
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                if !can_open || on_own_keys(window) {
                    return;
                }
                let ks = &event.keystroke;
                if ks.key.as_str() == "escape" && open {
                    request(&false, window, cx);
                    cx.stop_propagation();
                    return;
                }
                if ks.modifiers.control || ks.modifiers.alt || ks.modifiers.platform {
                    return;
                }
                if open && !has_search {
                    match ks.key.as_str() {
                        "down" => {
                            let next = step_highlight(&flat, state.highlighted.get(), Motion::Next);
                            state.highlighted.set(next);
                            state.keyboard_highlight.set(true);
                            window.refresh();
                            cx.stop_propagation();
                        }
                        "up" => {
                            let next =
                                step_highlight(&flat, state.highlighted.get(), Motion::Previous);
                            state.highlighted.set(next);
                            state.keyboard_highlight.set(true);
                            window.refresh();
                            cx.stop_propagation();
                        }
                        "home" | "pageup" => {
                            let next =
                                step_highlight(&flat, state.highlighted.get(), Motion::First);
                            state.highlighted.set(next);
                            state.keyboard_highlight.set(true);
                            window.refresh();
                            cx.stop_propagation();
                        }
                        "end" | "pagedown" => {
                            let next = step_highlight(&flat, state.highlighted.get(), Motion::Last);
                            state.highlighted.set(next);
                            state.keyboard_highlight.set(true);
                            window.refresh();
                            cx.stop_propagation();
                        }
                        "enter" | "space" => {
                            if let Some(idx) = state.highlighted.get()
                                && let Some(item) = flat.get(idx)
                                && !item.disabled
                                && let Some(on_change) = &on_change
                            {
                                on_change(&item.value, window, cx);
                            }
                            request(&false, window, cx);
                            cx.stop_propagation();
                        }
                        _ => {
                            if let Some(ch) = printable_char(event)
                                && let Some(idx) =
                                    typeahead_match(&flat, state.highlighted.get(), &state, ch)
                            {
                                state.highlighted.set(Some(idx));
                                state.keyboard_highlight.set(true);
                                window.refresh();
                                cx.stop_propagation();
                            }
                        }
                    }
                    return;
                }
                if open {
                    return;
                }
                match ks.key.as_str() {
                    "down" => {
                        state.open_mode.set(Some(OpenMode::KeyboardFirst));
                        request(&true, window, cx);
                        cx.stop_propagation();
                    }
                    "up" => {
                        state.open_mode.set(Some(OpenMode::KeyboardLast));
                        request(&true, window, cx);
                        cx.stop_propagation();
                    }
                    "backspace" | "delete" if has_clear && current_value.is_some() => {
                        state.typed.clear();
                        if let Some(on_clear) = &on_clear {
                            on_clear(&(), window, cx);
                        }
                        cx.stop_propagation();
                    }
                    _ => {
                        if let Some(ch) = printable_char(event) {
                            if has_search {
                                let mut q = state.query.borrow_mut();
                                let mut next = q.to_string();
                                next.push_str(ch);
                                *q = next.into();
                                drop(q);
                                state.open_mode.set(Some(OpenMode::KeyboardFirst));
                                request(&true, window, cx);
                                cx.stop_propagation();
                            } else if let Some(idx) =
                                typeahead_match(&flat, selected_index, &state, ch)
                            {
                                let next = &flat[idx].value;
                                if current_value.as_ref() != Some(next)
                                    && let Some(on_change) = &on_change
                                {
                                    on_change(next, window, cx);
                                    *state.said.borrow_mut() = Some(flat[idx].label.clone());
                                    window.refresh();
                                }
                                cx.stop_propagation();
                            }
                        }
                    }
                }
            }
        };

        let trigger_confirm = {
            let (state, flat, on_change, request) = (
                state.clone(),
                flat.clone(),
                on_change.clone(),
                request.clone(),
            );
            move |_: &Confirm, window: &mut Window, cx: &mut App| {
                if can_open && !open {
                    state.open_mode.set(Some(OpenMode::KeyboardFirst));
                } else if open && !has_search {
                    if let Some(idx) = state.highlighted.get()
                        && let Some(item) = flat.get(idx)
                        && !item.disabled
                        && let Some(on_change) = &on_change
                    {
                        on_change(&item.value, window, cx);
                    }
                    request(&false, window, cx);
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

        let clear_button = show_clear.then(|| {
            let clear_label = translate(
                cx,
                "@astryx.selector.clearLabel",
                &[("label", self.label.as_ref().into())],
            );
            let on_clear = on_clear.clone();
            let trigger_handle = trigger_handle.clone();
            let state = state.clone();
            clear_button(
                named(&id, "clear"),
                clear_label,
                move |window, cx| {
                    state.typed.clear();
                    if let Some(on_clear) = &on_clear {
                        on_clear(&(), window, cx);
                    }
                    // The button goes with the value, and a key's focus with
                    // it; a press moved no focus.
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

        let placement = self.placement.unwrap_or(PopoverPlacement::Below);
        let gap = cx.tokens().space.s1;
        let placed = place(&id, placement, PopoverAlignment::Start, gap, window, cx);
        let boundary = placed.boundary;
        let measure_trigger = placed.clone();

        let trigger_box = TriggerBox {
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
            fixed_height: false,
            plain_frame: false,
            status: status_type,
            disabled,
            can_open,
            value: selected_label,
            loading: self.loading,
            said: state.said.borrow().clone(),
            open,
            required: self.required && !self.optional,
            leading: leading_icon,
            placeholder: Some(display_text.clone()),
            content: Box::new(move |fade, _| match drawn_value {
                Some(value) => div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .when(fade.is_some(), |this| this.opacity(0.5))
                    .child(value)
                    .into_any_element(),
                None => trigger_text(display_text),
            }),
            clear: clear_button,
            trailing,
            themed: &themed,
            focus: &trigger_focus,
        }
        .render(&t, window, cx);

        if !open {
            entrance(id.clone(), false, gap, window, cx);
        }

        let popup_id = id.clone();
        let selector_label = self.label.clone();
        let variant = self.variant;
        let indicator_position = self.indicator_position;
        let render_option = self.render_option;
        let loading = self.loading;
        let search_placeholder = self
            .search_placeholder
            .unwrap_or_else(|| translate(cx, "@astryx.selector.searchPlaceholder", &[]));
        let empty_text = self
            .empty_text
            .unwrap_or_else(|| translate(cx, "@astryx.selector.empty", &[]));
        let empty_search_text = self
            .empty_search_text
            .unwrap_or_else(|| translate(cx, "@astryx.selector.emptySearchResults", &[]));
        let shown = state.clone();
        let close_unfocused = request.clone();

        let popover = gpui::base::Popover::new(id.clone())
            .anchor(anchor(placement, PopoverAlignment::Start))
            .offset(px(gap))
            .when_some(boundary, gpui::base::Popover::boundary)
            .default_open(default_open)
            .open(open)
            .when(!has_search, |p| p.track_focus(&trigger_handle))
            .on_open_change({
                let request = request.clone();
                move |next, window, cx| request(next, window, cx)
            })
            .trigger_with(move |is_open, _, _| {
                if !is_open {
                    shown.shown.set(false);
                }
                hold_closed(div(), can_open)
                    .relative()
                    .flex()
                    .flex_col()
                    .when(variant == SelectorVariant::Input, |this| this.w_full())
                    .capture_key_down(trigger_keys)
                    .capture_action(trigger_confirm)
                    .capture_any_mouse_down(trigger_pointer)
                    .child(trigger_box)
                    .child(measure_trigger.measure_trigger(is_open))
                    .into_any_element()
            })
            .content(move |_, window, cx| {
                let opening = !state.shown.replace(true);
                let list_focus = window
                    .use_keyed_state(named(&popup_id, "listbox"), cx, |_, cx| {
                        cx.focus_handle().tab_stop(false)
                    })
                    .read(cx)
                    .clone();

                let query_str = state.query.borrow().clone();
                let query_lower = if has_search {
                    query_str.to_lowercase()
                } else {
                    String::new()
                };
                let filtered: Vec<FlatOption> = flat
                    .iter()
                    .filter(|item| matches_query(&item.label_lower, &query_lower))
                    .cloned()
                    .collect();
                let filtered_rc = Rc::new(filtered);

                if opening {
                    let mode = state.open_mode.take();
                    match mode {
                        Some(OpenMode::KeyboardFirst | OpenMode::KeyboardLast) => {
                            let from_end = mode == Some(OpenMode::KeyboardLast);
                            state.highlighted.set(find_opening_index(
                                &filtered_rc,
                                current_value.as_ref(),
                                from_end,
                            ));
                            state.keyboard_highlight.set(true);
                        }
                        Some(OpenMode::Pointer) if !has_search => {
                            state.highlighted.set(find_opening_index(
                                &filtered_rc,
                                current_value.as_ref(),
                                false,
                            ));
                            state.keyboard_highlight.set(false);
                        }
                        _ => {
                            state.highlighted.set(None);
                            state.keyboard_highlight.set(false);
                        }
                    }
                }

                // Keep highlight valid across filter changes.
                if let Some(hi) = state.highlighted.get()
                    && (hi >= filtered_rc.len() || filtered_rc[hi].disabled)
                {
                    state.highlighted.set(None);
                }

                let base = cx.tokens();
                let popup_scoped = scoped_tokens(&base, TARGETS.popup, &[], cx);
                let t = popup_scoped.clone().unwrap_or(base);
                let pad_inline = if variant == SelectorVariant::Input {
                    t.space.s1 + t.size.border_width
                } else {
                    t.space.s1
                };
                let search = has_search.then(|| {
                    let label = translate(cx, "@astryx.selector.searchOptions", &[]);
                    search_row(
                        &popup_id,
                        TARGETS,
                        label,
                        search_placeholder,
                        pad_inline,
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
                if opening && let Some(target) = search_focus {
                    window.defer(cx, move |window, cx| window.focus(&target, cx));
                }

                let highlighted = state.highlighted.get();
                let kb_highlight = state.keyboard_highlight.get();
                let is_searching = has_search && !query_lower.is_empty();
                let said_results = (is_searching && !loading).then(|| {
                    let key = "@astryx.selector.resultCount";
                    search_results(key, &filtered_rc, &empty_search_text, cx)
                });
                let said_option = state.key_highlight(&filtered_rc);
                let mut list_children: Vec<AnyElement> = Vec::new();
                if filtered_rc.is_empty() && !loading {
                    let message = if is_searching {
                        empty_search_text
                    } else {
                        empty_text
                    };
                    list_children.push(empty_row(TARGETS, message, &t, cx));
                } else {
                    let mut flat_idx = 0usize;
                    let mut group_idx = 0usize;
                    let make_row = |opt: SelectorOption,
                                    idx: usize,
                                    popup_id: &ElementId,
                                    on_change: &Option<SelectHandler>,
                                    request: &OpenChangeHandler,
                                    state: &Rc<SelectorState>| {
                        let selected = current_value.as_ref() == Some(&opt.value);
                        let is_hl = highlighted == Some(idx);
                        let is_kb_hl = is_hl && kb_highlight;
                        let val = opt.value.clone();
                        let opt_disabled = opt.disabled;
                        let on_change = on_change.clone();
                        let request = request.clone();
                        let state_hover = state.clone();
                        OptionRow {
                            id: ElementId::NamedChild(
                                Arc::new(popup_id.clone()),
                                format!("opt-{idx}").into(),
                            ),
                            option: opt,
                            render: render_option.clone(),
                            size,
                            indicator_position,
                            selected,
                            highlighted: is_hl,
                            keyboard_highlighted: is_kb_hl,
                            on_select: Rc::new(move |window, cx| {
                                if opt_disabled {
                                    return;
                                }
                                if let Some(on_change) = &on_change {
                                    on_change(&val, window, cx);
                                }
                                request(&false, window, cx);
                            }),
                            on_hover: Rc::new(move |window, _| {
                                if !opt_disabled
                                    && (state_hover.highlighted.get() != Some(idx)
                                        || state_hover.keyboard_highlight.get())
                                {
                                    state_hover.highlighted.set(Some(idx));
                                    state_hover.keyboard_highlight.set(false);
                                    window.refresh();
                                }
                            }),
                        }
                        .into_any_element()
                    };

                    for entry in entries {
                        match entry {
                            SelectorEntry::Divider => {
                                if !is_searching {
                                    list_children.push(divider_row(&t));
                                }
                            }
                            SelectorEntry::Section(section) => {
                                let mut rows = Vec::new();
                                for opt in section.options {
                                    if is_searching
                                        && !matches_query(&opt.label.to_lowercase(), &query_lower)
                                    {
                                        continue;
                                    }
                                    rows.push(make_row(
                                        opt, flat_idx, &popup_id, &on_change, &request, &state,
                                    ));
                                    flat_idx += 1;
                                }
                                if !rows.is_empty() {
                                    group_idx += 1;
                                    list_children.push(section_group(
                                        named(&popup_id, &format!("section-{group_idx}")),
                                        TARGETS,
                                        section.title,
                                        rows,
                                        &t,
                                        cx,
                                    ));
                                }
                            }
                            SelectorEntry::Option(opt) => {
                                if is_searching
                                    && !matches_query(&opt.label.to_lowercase(), &query_lower)
                                {
                                    continue;
                                }
                                list_children.push(make_row(
                                    opt, flat_idx, &popup_id, &on_change, &request, &state,
                                ));
                                flat_idx += 1;
                            }
                        }
                    }
                }

                // Keyboard actions inside the popup.
                let on_move = {
                    let (state, items) = (state.clone(), filtered_rc.clone());
                    move |motion: Motion, window: &mut Window, _: &mut App| {
                        let next = step_highlight(&items, state.highlighted.get(), motion);
                        state.highlighted.set(next);
                        state.keyboard_highlight.set(true);
                        window.refresh();
                    }
                };
                let select_hl = {
                    let (state, items, on_change, request) = (
                        state.clone(),
                        filtered_rc.clone(),
                        on_change.clone(),
                        request.clone(),
                    );
                    move |window: &mut Window, cx: &mut App| {
                        if let Some(idx) = state.highlighted.get()
                            && let Some(item) = items.get(idx)
                            && !item.disabled
                        {
                            if let Some(on_change) = &on_change {
                                on_change(&item.value, window, cx);
                            }
                            request(&false, window, cx);
                        }
                    }
                };
                let popup_keys = {
                    let (state, items, select_hl) = (state.clone(), filtered_rc, select_hl);
                    move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                        let key = event.keystroke.key.as_str();
                        if key == "enter" || (!has_search && key == "space") {
                            select_hl(window, cx);
                            cx.stop_propagation();
                            return;
                        }
                        if !has_search
                            && let Some(ch) = printable_char(event)
                            && let Some(idx) =
                                typeahead_match(&items, state.highlighted.get(), &state, ch)
                        {
                            state.highlighted.set(Some(idx));
                            state.keyboard_highlight.set(true);
                            window.refresh();
                            cx.stop_propagation();
                        }
                    }
                };

                ListSurface {
                    id: popup_id,
                    label: selector_label,
                    search,
                    rows: list_children,
                    results: said_results,
                    highlighted: said_option,
                    pad_inline,
                    focus: list_focus,
                    placed,
                    gap,
                    on_move: Rc::new(on_move),
                    on_key: Rc::new(popup_keys),
                }
                .render(&t, popup_scoped, window, cx)
            });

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
        scope(scoped, wrapped)
    }
}

#[derive(IntoElement)]
struct OptionRow {
    id: ElementId,
    option: SelectorOption,
    /// Draws the option in place of its own content.
    render: Option<RenderOption>,
    size: ElementSize,
    indicator_position: SelectorIndicatorPosition,
    selected: bool,
    highlighted: bool,
    keyboard_highlighted: bool,
    on_select: Rc<dyn Fn(&mut Window, &mut App)>,
    on_hover: Rc<dyn Fn(&mut Window, &mut App)>,
}

impl RenderOnce for OptionRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let base = cx.tokens();
        let mut props = vec![("size", self.size.astryx_name())];
        if self.highlighted {
            props.push(("highlighted", "highlighted"));
        }
        if self.selected {
            props.push(("selected", "selected"));
        }
        if self.option.disabled {
            props.push(("disabled", "disabled"));
        }
        let t = scoped_tokens(&base, Component::SelectorOptionRow, &props, cx)
            .unwrap_or_else(|| base.clone());
        let _ = base.component(Component::SelectorOption, &[]);
        let _ = base.component(Component::SelectorCheck, &[]);
        let icons = &cx.theme().astryx().icons;
        let rem = f32::from(window.rem_size());
        let block = match self.size {
            ElementSize::Sm => t.space.s1,
            ElementSize::Md => t.space.s1_5,
            ElementSize::Lg => t.space.s2,
        };
        let radius = t.radius.element;
        let disabled = self.option.disabled;
        let on_select = self.on_select;
        let on_hover = self.on_hover;

        let mark = self.selected.then(|| {
            let check_color = if disabled {
                t.color.icon_disabled
            } else {
                t.color.accent
            };
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .min_w(px(rem))
                .child(icon(Glyph::Check.of(icons), rem, check_color.hsla()))
        });

        let weight = if self.selected {
            t.font.weight.medium
        } else {
            t.font.weight.normal
        };
        let label = self.option.label.clone();
        let description = self.option.description.clone();
        let content = match self.render {
            Some(render) => div()
                .flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap(px(t.space.s2))
                .type_style(&t.text.label)
                .font_weight(FontWeight(weight))
                .text_color(t.color.text_primary.hsla())
                .child(render(&self.option, window, cx)),
            None => self.option.content(weight, &t, icons, rem),
        };

        let ring = self.keyboard_highlighted.then(|| {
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
            .aria_label(label)
            .when_some(description, |this, description| {
                this.aria_description(description)
            })
            .aria_selected(self.selected)
            .when(disabled, Aria::aria_disabled)
            .relative()
            .flex()
            .items_center()
            .gap(px(t.space.s2))
            .w_full()
            .py(px(block))
            .px(px(t.space.s2))
            .rounded(px(radius))
            .font_stack(cx.theme().body_font())
            .when(self.highlighted, |this| {
                this.bg(t.color.overlay_hover.hsla())
            })
            .when(disabled, |this| this.opacity(0.5))
            .when(!disabled, |this| {
                this.cursor_pointer()
                    .on_mouse_move(move |_, window, cx| on_hover(window, cx))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(move |_, window, cx| on_select(window, cx))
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

    #[test]
    fn selector_builder() {
        let selector = Selector::new("fruit", "Fruit")
            .value("apple")
            .placeholder("Pick one")
            .description("Your favorite")
            .size(ElementSize::Lg)
            .variant(SelectorVariant::Secondary)
            .disabled(true)
            .read_only(true)
            .loading(true)
            .label_hidden(true)
            .optional(true)
            .required(true)
            .status(InputStatus::error("Required"))
            .status_variant(FieldStatusVariant::Detached)
            .width(px(220.0))
            .start_icon("F")
            .has_clear(true)
            .has_search(true)
            .search_placeholder("Filter...")
            .empty_text("Nothing")
            .empty_search_text("No match")
            .indicator_position(SelectorIndicatorPosition::Start)
            .placement(PopoverPlacement::Above)
            .open(true)
            .default_open(true)
            .option(
                SelectorOption::new("apple", "Apple")
                    .description("Sweet")
                    .disabled(false)
                    .layout(SelectorOptionLayout::Inline)
                    .end_content("A"),
            )
            .option(SelectorDivider::new())
            .option(SelectorSection::new().title("More").option("Banana"))
            .on_change(|_, _, _| {})
            .on_clear(|_, _, _| {})
            .on_open_change(|_, _, _| {});
        assert_eq!(selector.value.as_deref(), Some("apple"));
        assert_eq!(selector.size, Some(ElementSize::Lg));
        assert_eq!(selector.variant, SelectorVariant::Secondary);
        assert!(selector.disabled && selector.read_only && selector.loading);
        assert!(selector.has_clear && selector.has_search && selector.default_open);
        assert_eq!(selector.entries.len(), 3);
        assert_eq!(
            selector.indicator_position,
            SelectorIndicatorPosition::Start
        );
    }

    #[test]
    fn named_icons_replace_elements() {
        let selector = Selector::new("view", "View")
            .start_icon("F")
            .start_icon_named("search");
        assert!(selector.start_icon.is_none());
        assert_eq!(selector.start_glyph, Some(Glyph::Search));
        let option = SelectorOption::new("list", "List").icon_named("funnel");
        assert_eq!(option.glyph, Some(Glyph::Funnel));
        let option = option.icon("L");
        assert!(option.glyph.is_none() && option.icon.is_some());
    }
}
