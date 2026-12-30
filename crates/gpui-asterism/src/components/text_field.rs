//! What Astryx's text fields share: the editing engine a field keeps across
//! frames, and the bordered frame, focus ring and status icon drawn around it
//! (`Field/inputStyles.stylex.ts`).

use std::{cell::RefCell, rc::Rc, sync::Arc};

use asterism_tokens::{Color, ComponentStyle, Icons, Property, Tokens};
use gpui::{
    AnyElement, App, AppContext as _, Autocapitalize, BoxShadow, Context, Edges, ElementId, Entity,
    EventEmitter, FocusHandle, Focusable, Hsla, InteractiveElement as _, IntoElement, Length,
    ParentElement as _, Pixels, SharedString, Stateful, StatefulInteractiveElement as _,
    StyleRefinement, Styled as _, Subscription, TextAlign, TextInputAction, Window,
    base::input::{
        InputAccessibility, InputContextMenuCapabilities, InputEditorStyle, InputEvent, InputState,
        TextareaState,
    },
    point,
    prelude::FluentBuilder as _,
    px,
};

use crate::{
    aria::{Aria as _, ControlStates},
    mirror::{Div, div, is_rtl},
};

use super::{
    AstryxValue as _, ElementSize, GroupMember, InputStatus, RowLayer, RowLayers, Tooltip,
    astryx_values,
    field::{
        Field, FieldStatusVariant, LabelPress, Optionality, STATUS_RING_OFFSET, described_by,
        status_button,
    },
    focus::{self, is_focus_visible},
    focus_within::{FocusWithin, focus_within},
    icon::{Glyph, icon},
    text_input::InputStatusType,
    text_menu::TextMenu,
};
use crate::{
    container::current_size,
    theme::{ActiveTheme as _, ColorExt as _, shadows},
};

/// Hides every field's caret, as parity's web captures do
/// (`caret-color: transparent`), so a capture never depends on a blink.
struct HiddenCaret;

impl gpui::Global for HiddenCaret {}

#[doc(hidden)]
pub fn hide_carets(cx: &mut App) {
    cx.set_global(HiddenCaret);
}

/// The caret's color, `color` unless carets are hidden.
pub(super) fn caret(color: Color, cx: &App) -> Hsla {
    if cx.has_global::<HiddenCaret>() {
        ink(Color::rgba(0))
    } else {
        ink(color)
    }
}

pub(super) type ChangeHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
pub(super) type EnterHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;
pub(super) type FocusChangeHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// What the Return key of a touch keyboard says, as Astryx's
/// `EnterKeyHint`. It only labels the key: what Enter does stays with the
/// field's own handlers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EnterKeyHint {
    Enter,
    Done,
    Go,
    Next,
    Previous,
    Search,
    Send,
}

astryx_values!(EnterKeyHint {
    Enter => "enter", Done => "done", Go => "go", Next => "next",
    Previous => "previous", Search => "search", Send => "send",
});

impl EnterKeyHint {
    fn action(self) -> TextInputAction {
        match self {
            Self::Enter => TextInputAction::Enter,
            Self::Done => TextInputAction::Done,
            Self::Go => TextInputAction::Go,
            Self::Next => TextInputAction::Next,
            Self::Previous => TextInputAction::Previous,
            Self::Search => TextInputAction::Search,
            Self::Send => TextInputAction::Send,
        }
    }
}

/// When a touch keyboard capitalizes as you type, as Astryx's
/// `AutoCapitalize`: `Off` and `None` never, `On` and `Sentences` at the
/// start of each sentence (HTML names both states twice), `Words` at the
/// start of each word, `Characters` every letter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AutoCapitalize {
    Off,
    None,
    On,
    Sentences,
    Words,
    Characters,
}

astryx_values!(AutoCapitalize {
    Off => "off", None => "none", On => "on", Sentences => "sentences",
    Words => "words", Characters => "characters",
});

impl AutoCapitalize {
    fn platform(self) -> Autocapitalize {
        match self {
            Self::Off | Self::None => Autocapitalize::None,
            Self::On | Self::Sentences => Autocapitalize::Sentences,
            Self::Words => Autocapitalize::Words,
            Self::Characters => Autocapitalize::Characters,
        }
    }
}

/// What a field tells a touch keyboard (Astryx's `TextEntryTraitProps`).
/// An unset trait keeps the engine's default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct TextEntryTraits {
    pub(super) enter_key_hint: Option<EnterKeyHint>,
    pub(super) auto_capitalize: Option<AutoCapitalize>,
    pub(super) auto_correct: Option<bool>,
}

/// The engine settings that notify when set, so they are pushed only when
/// they change.
#[derive(Clone, PartialEq)]
pub(super) struct EngineConfig {
    pub(super) placeholder: SharedString,
    pub(super) label: SharedString,
    pub(super) disabled: bool,
    pub(super) read_only: bool,
    /// One-line fields only: hide the text behind bullets.
    pub(super) masked: bool,
    /// Multi-line fields only: the visible rows.
    pub(super) rows: usize,
    /// One-line fields only: that it searches, or, with a list of options
    /// or a calendar under it, whether that shows.
    pub(super) search: Option<Option<bool>>,
    pub(super) right_to_left: bool,
}

/// The props Astryx's text fields share, and what a field builds from them.
pub(super) struct FieldProps {
    pub(super) id: ElementId,
    pub(super) label: SharedString,
    pub(super) label_hidden: bool,
    pub(super) description: Option<SharedString>,
    pub(super) label_tooltip: Option<SharedString>,
    pub(super) label_icon: Option<gpui::AnyElement>,
    pub(super) value: SharedString,
    pub(super) placeholder: SharedString,
    pub(super) size: ElementSize,
    /// Whether the caller set `size`, over the size around the field.
    pub(super) size_set: bool,
    pub(super) disabled: bool,
    pub(super) read_only: bool,
    pub(super) optional: bool,
    pub(super) required: bool,
    pub(super) status: Option<InputStatus>,
    pub(super) width: Option<Length>,
    pub(super) on_change: Option<ChangeHandler>,
    pub(super) traits: TextEntryTraits,
    pub(super) autofocus: bool,
}

impl FieldProps {
    pub(super) fn new(id: ElementId, label: SharedString) -> Self {
        Self {
            id,
            label,
            label_hidden: false,
            description: None,
            label_tooltip: None,
            label_icon: None,
            value: SharedString::default(),
            placeholder: SharedString::default(),
            size: ElementSize::default(),
            size_set: false,
            disabled: false,
            read_only: false,
            optional: false,
            required: false,
            status: None,
            width: None,
            on_change: None,
            traits: TextEntryTraits::default(),
            autofocus: false,
        }
    }

    /// Takes the field's place in an [`InputGroup`](crate::InputGroup)
    /// around it, if any: the group's disabled state disables the field.
    /// A field that sets no size takes the size around it (Astryx's
    /// `useSize`), which a group sets.
    pub(super) fn join(&mut self, cx: &App) -> Option<GroupMember> {
        let member = GroupMember::take(cx);
        self.inherit_size(cx);
        self.disabled |= member.is_some_and(|m| m.disabled);
        member
    }

    /// Takes the size around the field, if it sets none.
    pub(super) fn inherit_size(&mut self, cx: &App) {
        if !self.size_set
            && let Some(size) = current_size(cx)
        {
            self.size = size;
        }
    }

    /// The props the field's theme rules match on.
    pub(super) fn theme_props(&self) -> Vec<(&'static str, &'static str)> {
        let mut props = vec![("size", self.size.astryx_name())];
        if let Some(status) = self.status_type() {
            props.push(("status", status.astryx_name()));
        }
        if self.disabled {
            props.push(("disabled", "disabled"));
        }
        if self.read_only {
            props.push(("readonly", "readonly"));
        }
        props
    }

    pub(super) fn status_type(&self) -> Option<InputStatusType> {
        self.status.as_ref().map(InputStatus::status_type)
    }

    /// The engine settings; `masked` is a one-line field's, `rows` a
    /// multi-line field's.
    pub(super) fn engine_config(&self, masked: bool, rows: usize) -> EngineConfig {
        EngineConfig {
            placeholder: self.placeholder.clone(),
            label: self.label.clone(),
            disabled: self.disabled,
            read_only: self.read_only,
            masked,
            rows,
            search: None,
            right_to_left: is_rtl(),
        }
    }

    /// The label and description above `control` and the status under it
    /// as `variant` shows it (Astryx's `Field`), at the field's width.
    pub(super) fn wrap(
        self,
        control: impl IntoElement,
        label_press: LabelPress,
        variant: FieldStatusVariant,
        t: &Tokens,
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        let overlap = self.size.element(t) / 2.0;
        let label_tooltip = self
            .label_tooltip
            .map(|help| ((self.id.clone(), "label-tooltip").into(), help));
        Field {
            description: self.description,
            label_tooltip,
            label_icon: self.label_icon,
            label_hidden: self.label_hidden,
            disabled: self.disabled,
            optionality: Optionality::new(self.optional, self.required),
            said: self
                .status
                .as_ref()
                .and_then(|status| status.said(&self.id)),
            status: self.status.and_then(|status| match variant {
                FieldStatusVariant::Attached => status.attached(overlap),
                FieldStatusVariant::Detached => status.detached(),
                FieldStatusVariant::Tooltip => None,
            }),
            width: self.width,
            sizes_column: true,
            label_press: Some(label_press),
            ..Field::new(self.label)
        }
        .render(&self.id, control, window, cx)
    }

    /// The status icon after a field's text, with the message in a tooltip
    /// when `variant` puts it there. Its size is Icon's `md`, 1.25rem
    /// (`Icon/IconSize.stylex.ts`). A detached status shows its icon in its
    /// own box instead, and a group's status shows under the group.
    pub(super) fn trailing_status(
        &self,
        variant: FieldStatusVariant,
        member: Option<GroupMember>,
        faded: bool,
        t: &Tokens,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        let status = self
            .status_type()
            .filter(|_| member.is_none() && variant != FieldStatusVariant::Detached)?;
        let icon = status_icon(status, t, cx.theme().astryx().icons, 20.0, faded);
        let message = self.status.as_ref().and_then(InputStatus::message_text);
        Some(match message {
            Some(message) if variant == FieldStatusVariant::Tooltip => status_button(
                self.named("status-tooltip"),
                icon,
                status,
                message,
                [t.radius.full, STATUS_RING_OFFSET],
                window,
                cx,
            ),
            _ => icon.into_any_element(),
        })
    }

    /// The id of a part of the field.
    pub(super) fn named(&self, name: &'static str) -> ElementId {
        ElementId::NamedChild(Arc::new(self.id.clone()), name.into())
    }

    /// `control` with a disabled field's reason in a tooltip above it.
    pub(super) fn explain_disabled(
        &self,
        control: AnyElement,
        message: Option<SharedString>,
        member: Option<GroupMember>,
    ) -> AnyElement {
        match message.filter(|_| self.disabled) {
            Some(message) => Tooltip::new(self.named("disabled-message"), control)
                .content(message)
                .trigger_style(match member {
                    Some(_) => StyleRefinement::default().flex_col().flex_1().min_w_0(),
                    None => StyleRefinement::default().flex_col(),
                })
                .into_any_element(),
            None => control,
        }
    }

    /// `control` in the group that [`explain_editor`](Self::explain_editor)
    /// describes it by.
    pub(super) fn described_group(
        &self,
        control: AnyElement,
        member: Option<GroupMember>,
    ) -> Stateful<Div> {
        div()
            .id(self.named("described"))
            .flex()
            .map(|this| match member {
                Some(_) => this.flex_1().min_w_0(),
                None => this.flex_col(),
            })
            .child(control)
    }

    /// `control`, which holds the field's editor, with a disabled field's
    /// reason in a tooltip above it and, for screen readers, in a group that
    /// says what the editor cannot: its help text, status message, disabled
    /// reason and states. The kit's editor makes its own accessibility node,
    /// which takes none of these.
    ///
    /// The texts are the group's name, as screen readers say the name of a
    /// group when focus enters it and not all of them its description.
    pub(super) fn explain_editor(
        &self,
        control: impl IntoElement,
        message: Option<SharedString>,
        member: Option<GroupMember>,
        busy: bool,
        window: &Window,
        cx: &App,
    ) -> AnyElement {
        let reason = message.clone().filter(|_| self.disabled);
        let control = self.explain_disabled(control.into_any_element(), message, member);
        // Always there, or the field would lose its place in the tree, and
        // an open list or calendar its own, as a screen reader starts or as
        // there comes to be something to say.
        let group = self.described_group(control, member);
        if !window.is_a11y_active() {
            return group.into_any_element();
        }
        let required = Optionality::new(self.optional, self.required).required_text(cx);
        let status = self.status.as_ref().and_then(InputStatus::message_text);
        let texts = described_by([
            required.as_ref(),
            self.description.as_ref(),
            status,
            reason.as_ref(),
        ]);
        let states = ControlStates {
            disabled: self.disabled,
            busy,
            required: required.is_some(),
            read_only: self.read_only,
            invalid: self.status.as_ref().is_some_and(InputStatus::is_error),
        };
        group
            .when(
                texts.is_some() || states != ControlStates::default(),
                |this| {
                    this.role(gpui::Role::Group)
                        .aria_label(texts.unwrap_or_else(|| self.label.clone()))
                        .aria(move |node| states.write(node))
                },
            )
            .into_any_element()
    }
}

/// An icon before a field's text, in the secondary icon color at Astryx's
/// `sm` icon size (1rem).
pub(super) fn start_icon(icon: AnyElement, disabled: bool, t: &Tokens, window: &Window) -> Div {
    let rem = window.rem_size();
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(rem)
        .text_size(rem)
        .text_color(t.color.icon_secondary.hsla())
        .when(disabled, |this| this.opacity(0.5))
        .child(icon)
}

/// The setters every field with a text in it has, whatever its value is, on
/// its `field: FieldProps`.
macro_rules! shared_field_setters {
    ($ty:ident) => {
        impl $ty {
            /// Text shown while the field is empty.
            #[must_use]
            pub fn placeholder(mut self, placeholder: impl Into<::gpui::SharedString>) -> Self {
                self.field.placeholder = placeholder.into();
                self
            }

            /// Supporting text between the label and the field.
            #[must_use]
            pub fn description(mut self, description: impl Into<::gpui::SharedString>) -> Self {
                self.field.description = Some(description.into());
                self
            }

            /// Help for an [`InfoTip`](crate::InfoTip) after the label,
            /// named "About {label}" (`labelTooltip`).
            #[must_use]
            pub fn label_tooltip(mut self, help: impl Into<::gpui::SharedString>) -> Self {
                self.field.label_tooltip = Some(help.into());
                self
            }

            #[must_use]
            pub fn size(mut self, size: $crate::components::ElementSize) -> Self {
                self.field.size = size;
                self.field.size_set = true;
                self
            }

            /// Dim the field and refuse edits.
            #[must_use]
            pub fn disabled(mut self, disabled: bool) -> Self {
                self.field.disabled = disabled;
                self
            }

            /// Mark the label " ∙ Optional". Takes precedence over
            /// [`required`](Self::required).
            #[must_use]
            pub fn optional(mut self, optional: bool) -> Self {
                self.field.optional = optional;
                self
            }

            /// Mark the label " ∙ Required".
            #[must_use]
            pub fn required(mut self, required: bool) -> Self {
                self.field.required = required;
                self
            }

            #[must_use]
            pub fn status(mut self, status: $crate::components::InputStatus) -> Self {
                self.field.status = Some(status);
                self
            }

            /// The width of the whole field: label, control and status together.
            ///
            /// Without one the field fills a column, and in a row it takes a
            /// text field's usual width. `relative(1.0)` fills the row it is
            /// in.
            #[must_use]
            pub fn width(mut self, width: impl Into<::gpui::Length>) -> Self {
                self.field.width = Some(width.into());
                self
            }

            /// Keep the label as the accessible name without drawing it (or the
            /// description).
            #[must_use]
            pub fn label_hidden(mut self, hidden: bool) -> Self {
                self.field.label_hidden = hidden;
                self
            }

            /// Take focus when the field first shows, as Astryx's
            /// `hasAutoFocus`.
            #[must_use]
            pub fn autofocus(mut self, autofocus: bool) -> Self {
                self.field.autofocus = autofocus;
                self
            }
        }
    };
}
pub(super) use shared_field_setters;

/// The setters every text field has, on its `field: FieldProps`.
macro_rules! field_setters {
    ($ty:ident) => {
        $crate::components::text_field::shared_field_setters!($ty);

        impl $ty {
            /// The text in the field.
            #[must_use]
            pub fn value(mut self, value: impl Into<::gpui::SharedString>) -> Self {
                self.field.value = value.into();
                self
            }

            /// Refuse edits but keep the full look, focus, selection and copy.
            #[must_use]
            pub fn read_only(mut self, read_only: bool) -> Self {
                self.field.read_only = read_only;
                self
            }

            #[doc = concat!(
                "Called with the text after each edit, by reference so `cx.listener`\nfits. Setting [`",
                stringify!($ty),
                "::value`] does not call it."
            )]
            #[must_use]
            pub fn on_change(
                mut self,
                handler: impl Fn(&::gpui::SharedString, &mut ::gpui::Window, &mut ::gpui::App)
                + 'static,
            ) -> Self {
                self.field.on_change = Some(::std::rc::Rc::new(handler));
                self
            }

            /// What the Return key of a touch keyboard says. It only labels
            /// the key.
            #[must_use]
            pub fn enter_key_hint(mut self, hint: $crate::components::EnterKeyHint) -> Self {
                self.field.traits.enter_key_hint = Some(hint);
                self
            }

            /// When a touch keyboard capitalizes as you type. Unset, it
            /// never does.
            #[must_use]
            pub fn auto_capitalize(
                mut self,
                capitalize: $crate::components::AutoCapitalize,
            ) -> Self {
                self.field.traits.auto_capitalize = Some(capitalize);
                self
            }

            /// Whether the platform corrects words and offers suggestions as
            /// you type. Unset, it does not.
            #[must_use]
            pub fn auto_correct(mut self, auto_correct: bool) -> Self {
                self.field.traits.auto_correct = Some(auto_correct);
                self
            }
        }
    };
}
pub(super) use field_setters;
/// The `gpui-base` editing states a field can keep.
pub(super) trait Engine: EventEmitter<InputEvent> + Focusable + Sized + 'static {
    /// A new engine; the keyboard traits are fixed once it exists.
    fn create(traits: TextEntryTraits, window: &mut Window, cx: &mut Context<'_, Self>) -> Self;
    fn text(&self) -> SharedString;
    fn configure(&mut self, config: &EngineConfig, window: &mut Window, cx: &mut Context<'_, Self>);
    /// Settings that do not notify, so they can be set on every render.
    fn present(&mut self, style: InputEditorStyle, paddings: Edges<Pixels>);
    fn replace(&mut self, value: SharedString, window: &mut Window, cx: &mut Context<'_, Self>);
    /// Tab brought focus here. A browser selects the whole text of an
    /// `<input>` then, and leaves the caret of a `<textarea>` where it was.
    fn tabbed_into(&mut self, window: &mut Window, cx: &mut Context<'_, Self>);
    /// What may be done with the text now.
    fn capabilities(&self) -> InputContextMenuCapabilities;
    /// Keeps the selected text marked while focus is inside `focus`.
    fn mark_selection_for(&mut self, focus: &FocusHandle, cx: &mut Context<'_, Self>);
}

fn accessibility(config: &EngineConfig, role: gpui::Role) -> InputAccessibility {
    InputAccessibility::new(Some(role))
        .with_label(Some(config.label.clone()))
        .with_placeholder((!config.placeholder.is_empty()).then(|| config.placeholder.clone()))
        .with_value_exposed(!config.masked)
}

/// The placeholder as the editor draws it. The editor orders a line by its
/// first letter, so right to left a mark goes first for the punctuation to
/// fall where the page's direction puts it.
fn shown_placeholder(placeholder: &SharedString, right_to_left: bool) -> SharedString {
    if right_to_left && !placeholder.is_empty() {
        format!("\u{200f}{placeholder}").into()
    } else {
        placeholder.clone()
    }
}

/// Applies the traits that are set; gpui-base takes them only while
/// building a state.
macro_rules! with_traits {
    ($state:expr, $traits:expr) => {{
        let (state, traits) = ($state, $traits);
        let state = match traits.enter_key_hint {
            Some(hint) => state.input_action(hint.action()),
            None => state,
        };
        let state = match traits.auto_capitalize {
            Some(capitalize) => state.autocapitalize(capitalize.platform()),
            None => state,
        };
        match traits.auto_correct {
            Some(auto_correct) => state.autocorrect(auto_correct),
            None => state,
        }
    }};
}

impl Engine for InputState {
    fn create(traits: TextEntryTraits, window: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        with_traits!(Self::new(window, cx), traits)
    }

    fn text(&self) -> SharedString {
        self.value()
    }

    fn configure(
        &mut self,
        config: &EngineConfig,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let placeholder = shown_placeholder(&config.placeholder, config.right_to_left);
        self.set_placeholder(placeholder, window, cx);
        self.set_text_align(
            if config.right_to_left {
                TextAlign::Right
            } else {
                TextAlign::Left
            },
            cx,
        );
        self.set_masked(config.masked, window, cx);
        self.set_disabled(config.disabled, cx);
        self.set_readonly(config.read_only, cx);
        let role = match config.search {
            _ if config.masked => gpui::Role::PasswordInput,
            None => gpui::Role::TextInput,
            Some(None) => gpui::Role::SearchInput,
            Some(Some(_)) => gpui::Role::ComboBox,
        };
        self.set_accessibility(accessibility(config, role).with_expanded(config.search.flatten()));
    }

    fn present(&mut self, style: InputEditorStyle, _: Edges<Pixels>) {
        self.set_editor_style(style);
    }

    fn replace(&mut self, value: SharedString, window: &mut Window, cx: &mut Context<'_, Self>) {
        // A field that shows another form of its value while it has focus
        // swaps the text just after Tab selected it.
        let end = self.value().len();
        let all_selected = end > 0
            && self.focus_handle(cx).is_focused(window)
            && self
                .selections()
                .iter()
                .any(|(range, _)| *range == (0..end));
        self.set_value(value, window, cx);
        if all_selected {
            self.select_all(window, cx);
        }
    }

    fn tabbed_into(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.select_all(window, cx);
    }

    fn capabilities(&self) -> InputContextMenuCapabilities {
        self.context_menu_capabilities()
    }

    fn mark_selection_for(&mut self, focus: &FocusHandle, cx: &mut Context<'_, Self>) {
        self.set_selection_focus(Some(focus.clone()), cx);
    }
}

impl Engine for TextareaState {
    fn create(traits: TextEntryTraits, window: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        with_traits!(Self::new(window, cx), traits)
    }

    fn text(&self) -> SharedString {
        self.value()
    }

    fn configure(&mut self, config: &EngineConfig, _: &mut Window, cx: &mut Context<'_, Self>) {
        // The field draws its placeholder (`wrapped_placeholder`).
        self.set_rows(config.rows, cx);
        self.set_disabled(config.disabled, cx);
        self.set_readonly(config.read_only, cx);
        self.set_accessibility(accessibility(config, gpui::Role::MultilineTextInput));
    }

    fn present(&mut self, style: InputEditorStyle, paddings: Edges<Pixels>) {
        self.set_editor_style(style);
        self.set_editor_paddings(paddings);
    }

    fn replace(&mut self, value: SharedString, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.set_value(value, window, cx);
    }

    fn tabbed_into(&mut self, _: &mut Window, _: &mut Context<'_, Self>) {}

    fn capabilities(&self) -> InputContextMenuCapabilities {
        self.context_menu_capabilities()
    }

    fn mark_selection_for(&mut self, focus: &FocusHandle, cx: &mut Context<'_, Self>) {
        self.set_selection_focus(Some(focus.clone()), cx);
    }
}

/// The editing engine a field keeps across frames, in keyed state.
pub(super) struct EditorSlot<E: Engine> {
    pub(super) editor: Entity<E>,
    handlers: Rc<RefCell<Handlers>>,
    applied: Option<EngineConfig>,
    traits: TextEntryTraits,
    /// Whether the field has asked for focus for `autofocus` yet.
    autofocused: bool,
    menu: TextMenu<E>,
    /// Contains the focus in the field's box ([`framed`](Self::framed)).
    within: FocusHandle,
    _events: [Subscription; 2],
}

/// The current render's callbacks, which the engine's events reach.
#[derive(Default)]
pub(super) struct Handlers {
    pub(super) change: Option<ChangeHandler>,
    pub(super) enter: Option<EnterHandler>,
    pub(super) focus: Option<FocusChangeHandler>,
    pub(super) blur: Option<FocusChangeHandler>,
}

/// What one render asks of the engine.
pub(super) struct Sync {
    pub(super) config: EngineConfig,
    pub(super) style: InputEditorStyle,
    pub(super) paddings: Edges<Pixels>,
    pub(super) value: SharedString,
    pub(super) handlers: Handlers,
    pub(super) traits: TextEntryTraits,
    pub(super) autofocus: bool,
}

impl<E: Engine> EditorSlot<E> {
    pub(super) fn new(
        traits: TextEntryTraits,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let handlers: Rc<RefCell<Handlers>> = Rc::default();
        let (editor, menu, events) = Self::engine(traits, &handlers, window, cx);
        Self {
            editor,
            menu,
            handlers,
            applied: None,
            traits,
            autofocused: false,
            within: cx.focus_handle(),
            _events: events,
        }
    }

    fn engine(
        traits: TextEntryTraits,
        handlers: &Rc<RefCell<Handlers>>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> (Entity<E>, TextMenu<E>, [Subscription; 2]) {
        let editor = cx.new(|cx| E::create(traits, window, cx));
        let menu = TextMenu::new(&editor, cx);
        let (current, left) = (handlers.clone(), menu.clone());
        let left = window.on_focus_out(&menu.within().clone(), cx, move |_, window, cx| {
            let handler = left.let_go().then(|| current.borrow().blur.clone());
            if let Some(handler) = handler.flatten() {
                handler(window, cx);
            }
        });
        let (current, held) = (handlers.clone(), menu.clone());
        let events = window.subscribe(&editor, cx, move |editor, event, window, cx| {
            if held.holds(event, window, cx) {
                return;
            }
            // Cloned out first: a handler may re-render and swap them.
            match event {
                InputEvent::Change => {
                    let value = editor.read(cx).text();
                    let handler = current.borrow().change.clone();
                    if let Some(handler) = handler {
                        handler(&value, window, cx);
                    }
                }
                InputEvent::PressEnter { .. } => {
                    let handler = current.borrow().enter.clone();
                    if let Some(handler) = handler {
                        let value = editor.read(cx).text();
                        handler(&value, window, cx);
                    }
                }
                InputEvent::Focus | InputEvent::Blur => {
                    let handler = if matches!(event, InputEvent::Focus) {
                        if focus::tabbed(window) {
                            editor.update(cx, |editor, cx| editor.tabbed_into(window, cx));
                        }
                        current.borrow().focus.clone()
                    } else {
                        current.borrow().blur.clone()
                    };
                    if let Some(handler) = handler {
                        handler(window, cx);
                    }
                }
            }
        });
        (editor, menu, [events, left])
    }

    /// Whether the text has focus, or the menu opened from it.
    pub(super) fn has_focus(&self, window: &Window, cx: &App) -> bool {
        self.editor.read(cx).focus_handle(cx).is_focused(window)
            || self.menu.within().contains_focused(window, cx)
    }

    /// Whether the field draws its focus look. A disabled field keeps its
    /// tab stop; its ring shows only for keyboard focus
    /// (`inputDisabledFocus.ts`).
    pub(super) fn shows_focus(&self, disabled: bool, window: &Window, cx: &App) -> bool {
        if disabled {
            is_focus_visible(&self.editor.read(cx).focus_handle(cx), window)
        } else {
            self.has_focus(window, cx) || self.within.contains_focused(window, cx)
        }
    }

    /// `frame`, the field's box, which shows focus also while a button in it
    /// has it (`:focus-within`).
    pub(super) fn framed(&self, frame: impl IntoElement) -> FocusWithin {
        focus_within(&self.within, frame)
    }

    /// `input`, the element that draws the editor, with the menu a
    /// right-click opens.
    pub(super) fn with_menu(&self, input: impl IntoElement) -> Div {
        let disabled = self.applied.as_ref().is_some_and(|c| c.disabled);
        self.menu.around(input, disabled)
    }

    pub(super) fn sync(&mut self, sync: Sync, window: &mut Window, cx: &mut Context<'_, Self>) {
        *self.handlers.borrow_mut() = sync.handlers;
        if sync.traits != self.traits {
            // gpui-base fixes the traits when it builds a state, so new ones
            // take a new engine; the value and the focus carry over.
            let focused = self.editor.read(cx).focus_handle(cx).is_focused(window);
            let (editor, menu, events) = Self::engine(sync.traits, &self.handlers, window, cx);
            self.menu = menu;
            (self.editor, self._events) = (editor, events);
            (self.traits, self.applied) = (sync.traits, None);
            if focused {
                self.focus_after_frame(window, cx);
            }
        }
        if sync.autofocus && !self.autofocused {
            self.focus_after_frame(window, cx);
        }
        self.autofocused |= sync.autofocus;

        let changed = self.applied.as_ref() != Some(&sync.config);
        let value = sync.value;
        let mut style = sync.style;
        if cx.has_global::<HiddenCaret>() {
            style.caret = ink(Color::rgba(0));
        }
        self.editor.update(cx, |state, cx| {
            state.present(style, sync.paddings);
            if changed {
                state.configure(&sync.config, window, cx);
            }
            // Controlled: show the caller's value. Typing reports the new
            // text first, so this only differs when the caller changed it
            // or refused the edit; replacing it emits no change event.
            if state.text() != value {
                state.replace(value, window, cx);
            }
        });
        if changed {
            self.applied = Some(sync.config);
        }
    }

    /// Focuses the engine once this frame is drawn: elements drawn before
    /// the field have already reported this frame's focus.
    fn focus_after_frame(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let handle = self.editor.read(cx).focus_handle(cx);
        window.defer(cx, move |window, cx| window.focus(&handle, cx));
    }
}

/// The engine treats a fully transparent color as unset and falls back to its
/// own palette, so transparency is the smallest visible alpha instead.
pub(super) fn ink(color: Color) -> Hsla {
    let mut color = color.hsla();
    if color.a == 0.0 {
        color.a = f32::MIN_POSITIVE;
    }
    color
}

/// A control's text size and line height from `style`, its weight left to
/// the parent: Astryx's reset gives form controls `font: inherit`, so a
/// field in a table header is as bold as the header.
pub(super) fn control_type<S: gpui::Styled>(mut this: S, style: &asterism_tokens::TypeStyle) -> S {
    let text = this.text_style();
    text.font_size = Some(px(style.size).into());
    text.line_height = Some(px(style.line_height()).into());
    this
}

/// The box of a field's editor, its text of `size` in the body font: as
/// Astryx's `<input>`, it fills the room its row leaves, and asks for a
/// browser's default width where nothing sizes the row, as in a popup.
pub(super) fn input_box(size: f32, window: &Window, cx: &App) -> Div {
    let font = cx.theme().body_font();
    let width = font.default_input_width(size, window.scale_factor(), cx);
    div().flex_1().min_w_0().w(px(width))
}

/// The engine colors of a field's text, from `t`.
pub(super) fn editor_style(t: &Tokens) -> InputEditorStyle {
    let c = &t.color;
    InputEditorStyle {
        foreground: ink(c.text_primary),
        muted_foreground: ink(c.text_secondary),
        caret: ink(c.text_primary),
        selection: ink(c.accent_muted),
        background: ink(Color::rgba(0)),
        border: ink(Color::rgba(0)),
        ..Default::default()
    }
}

/// Whether a field draws its focus look. A disabled field keeps its tab
/// stop; its ring shows only for keyboard focus (`inputDisabledFocus.ts`).
pub(super) fn shows_focus(focus: &FocusHandle, disabled: bool, window: &Window) -> bool {
    if disabled {
        is_focus_visible(focus, window)
    } else {
        focus.is_focused(window)
    }
}

/// The border box Astryx's input wrapper draws, with a theme's overrides.
pub(super) struct FieldFrame {
    pub(super) border_width: f32,
    pub(super) corners: [f32; 4],
    border: Color,
    ring: Option<Vec<BoxShadow>>,
    hover_ring: Vec<BoxShadow>,
    disabled: bool,
    /// Over the input group around the field, where its border paints.
    layers: Option<RowLayers>,
}

impl FieldFrame {
    pub(super) fn new(
        t: &Tokens,
        themed: &ComponentStyle<'_>,
        status: Option<InputStatusType>,
        focused: bool,
        disabled: bool,
    ) -> Self {
        let c = &t.color;
        let border = status.map_or(
            if focused { c.accent } else { c.border_control },
            |status| match status {
                InputStatusType::Warning => c.border_warning,
                InputStatusType::Error => c.border_error,
                InputStatusType::Success => c.border_success,
            },
        );
        let ring = |color: Color| BoxShadow {
            color: color.hsla(),
            offset: point(px(0.0), px(0.0)),
            blur_radius: px(0.0),
            spread_radius: px(2.0),
            inset: true,
        };
        Self {
            border_width: t.size.border_width,
            corners: themed
                .edges(Property::BorderRadius)
                .unwrap_or([t.radius.element; 4]),
            // A theme's border color is unconditional in Astryx's theme
            // layer, which outranks the component's focus and status colors.
            border: themed
                .color(Property::BorderColor, c.text_primary)
                .unwrap_or(border),
            ring: focused.then(|| vec![ring(c.accent_muted)]),
            hover_ring: match status {
                None => vec![ring(c.border_control.with_alpha_factor(0.3))],
                Some(InputStatusType::Warning) => shadows(t.shadow.inset_warning),
                Some(InputStatusType::Error) => shadows(t.shadow.inset_error),
                Some(InputStatusType::Success) => shadows(t.shadow.inset_success),
            },
            disabled,
            layers: None,
        }
    }

    /// Takes the frame's place in the input group around the field, if any:
    /// it rounds only the group's outer corners, unless the theme sets them,
    /// and its border paints over the member after it.
    pub(super) fn join(
        mut self,
        member: Option<GroupMember>,
        themed: &ComponentStyle<'_>,
        t: &Tokens,
        cx: &App,
    ) -> Self {
        let Some(member) = member else {
            return self;
        };
        if themed.edges(Property::BorderRadius).is_none() {
            self.corners = member.corners(t.radius.element);
        }
        self.layers = member.layers(cx);
        self
    }

    /// The frame without its hover ring, as a busy field's.
    pub(super) fn without_hover(mut self) -> Self {
        self.hover_ring.clear();
        self
    }

    /// Takes the frame's rings, to paint over what the field paints on its
    /// own background; they fill the padding box they are a child of.
    pub(super) fn take_rings(&mut self, group: SharedString) -> Div {
        let hover_ring = std::mem::take(&mut self.hover_ring);
        let disabled = self.disabled;
        let ring = self.ring.as_mut().map(std::mem::take);
        super::padding_box(self.border_width, self.corners).map(|this| match ring {
            Some(ring) => this.shadow(ring),
            None if !disabled => this.group_hover(group, move |s| s.shadow(hover_ring)),
            None => this,
        })
    }

    /// The frame, filling the field it is an absolute child of; `group` is
    /// the field's hover group. The frame is its own layer: the input engine
    /// already dims a disabled field's text by half, as Astryx's opacity
    /// does, so the opacity goes on the frame, its rings and the icons only.
    pub(super) fn render(mut self, t: &Tokens, group: SharedString) -> Div {
        let rings = self.take_rings(group);
        let [tl, tr, br, bl] = self.corners;
        let disabled = self.disabled;
        let width = self.border_width;
        let border = self.border.hsla();
        let outer = || {
            div()
                .absolute()
                .rounded_tl(px(tl))
                .rounded_tr(px(tr))
                .rounded_br(px(br))
                .rounded_bl(px(bl))
                .border(px(width))
                .when(disabled, |this| this.opacity(0.5))
        };
        let raised = self.layers.map(|layers| {
            let layer = if self.ring.is_some() {
                RowLayer::Focused
            } else {
                RowLayer::Input
            };
            // From the padding box this is laid out in, out to the border's.
            layers.raise(layer, outer().inset(px(-width)).border_color(border))
        });
        outer()
            .inset_0()
            .when(raised.is_none(), |this| this.border_color(border))
            .bg(t.color.background_surface.hsla())
            .child(rings)
            .children(raised)
    }
}

/// A status's glyph in its icon color, at `size`.
pub(super) fn status_icon(
    status: InputStatusType,
    t: &Tokens,
    icons: &'static Icons,
    size: f32,
    disabled: bool,
) -> Div {
    let c = &t.color;
    let (glyph, color) = match status {
        InputStatusType::Warning => (Glyph::Warning, c.icon_warning),
        InputStatusType::Error => (Glyph::Error, c.icon_error),
        InputStatusType::Success => (Glyph::Success, c.icon_success),
    };
    div()
        .flex_none()
        .when(disabled, |this| this.opacity(0.5))
        .child(icon(glyph.of(icons), size, color.hsla()))
}

#[cfg(test)]
mod tests {
    use gpui::TextInputConfiguration;

    use super::*;

    #[test]
    fn traits_map_onto_the_platforms() {
        assert_eq!(EnterKeyHint::Previous.action(), TextInputAction::Previous);
        assert_eq!(AutoCapitalize::Off.platform(), Autocapitalize::None);
        assert_eq!(AutoCapitalize::On.platform(), Autocapitalize::Sentences);
        assert_eq!(AutoCapitalize::Words.platform(), Autocapitalize::Words);
    }

    #[gpui::test]
    fn a_one_line_field_starts_where_the_page_does(cx: &mut gpui::TestAppContext) {
        let (_, cx) = cx.add_window_view(|_, _| gpui::Empty);
        cx.update(|window, cx| {
            let editor = cx.new(|cx| InputState::create(TextEntryTraits::default(), window, cx));
            for (right_to_left, align, placeholder) in [
                (true, TextAlign::Right, "\u{200f}Search…"),
                (false, TextAlign::Left, "Search…"),
            ] {
                let config = EngineConfig {
                    placeholder: "Search…".into(),
                    label: "Search".into(),
                    disabled: false,
                    read_only: false,
                    masked: false,
                    rows: 1,
                    search: None,
                    right_to_left,
                };
                editor.update(cx, |editor, cx| editor.configure(&config, window, cx));
                let presentation = editor.read(cx).presentation();
                assert_eq!(presentation.text_align(), align);
                assert_eq!(presentation.placeholder().as_ref(), placeholder);
            }
        });
    }

    #[gpui::test]
    fn the_engine_carries_the_traits(cx: &mut gpui::TestAppContext) {
        let traits = TextEntryTraits {
            enter_key_hint: Some(EnterKeyHint::Search),
            auto_capitalize: Some(AutoCapitalize::Words),
            auto_correct: Some(true),
        };
        let (_, cx) = cx.add_window_view(|_, _| gpui::Empty);
        let configuration = |traits, cx: &mut gpui::VisualTestContext| {
            cx.update(|window, cx| {
                let slot = cx.new(|cx| EditorSlot::<TextareaState>::new(traits, window, cx));
                slot.read(cx).editor.read(cx).text_input_configuration()
            })
        };
        assert_eq!(
            configuration(traits, cx),
            TextInputConfiguration {
                autocorrect: true,
                autocapitalize: Autocapitalize::Words,
                suggestions: true,
                input_action: TextInputAction::Search,
            }
        );
        // Unset traits keep the engine's defaults: a multi-line field's
        // key breaks the line.
        assert_eq!(
            configuration(TextEntryTraits::default(), cx).input_action,
            TextInputAction::Enter
        );
    }
}
