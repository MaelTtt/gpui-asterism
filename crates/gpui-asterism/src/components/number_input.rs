//! Astryx's `NumberInput`: a one-line field that keeps typed text as a
//! draft and commits it as a number on Enter or blur, with optional
//! steppers, units and a clear button.

use std::{rc::Rc, sync::Arc, time::Duration};

use asterism_tokens::{Component, Tokens};
use gpui::{
    AnyElement, App, Context, ElementId, Entity, Focusable as _, InteractiveElement as _,
    IntoElement, MouseButton, ParentElement as _, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, Task, Window,
    base::{
        NumberInput as SpinButton,
        input::{Enter, Input, InputState, MaskPattern},
    },
    prelude::FluentBuilder as _,
    px,
};

use crate::mirror::div;

use super::{
    ElementSize, InputStatus, InputStatusType, astryx_values,
    copied::announcement_as,
    field::{FieldStatusVariant, LabelPress, clear_button},
    focus::hover_group,
    icon::{Glyph, IconSlot, current_color_icon, icon},
    number_parse::{
        Commit, NumberInputEntryError, Rules, format_editable, js_number, parse_number_input,
        rejection, resolve_commit, stepped,
    },
    text_field::{
        EditorSlot, FieldFrame, FieldProps, FocusChangeHandler, Handlers, Sync, control_type,
        editor_style, input_box,
    },
    wrapped_text::wrapped_text,
};
use crate::{
    AsterismStyled as _,
    aria::Aria,
    i18n::{self, translate},
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _},
};

/// When a [`NumberInput`] shows its own entry error. A typed number is
/// complete only at Enter or blur, so both show it then, never while a
/// person types; Astryx keeps both names for its form defaults.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum EntryErrorBehavior {
    #[default]
    Complete,
    BlurOrEnter,
}

astryx_values!(EntryErrorBehavior { Complete => "complete", BlurOrEnter => "blur-or-enter" });

/// A held stepper's timing (`STEPPER_HOLD` in Astryx's `NumberInput.tsx`):
/// the first repeat comes after `DELAY`, each later interval is
/// `ACCELERATION` times the one before, from `FIRST` down to `MIN`.
const HOLD_DELAY_MS: f64 = 500.0;
const HOLD_FIRST_MS: f64 = 250.0;
const HOLD_ACCELERATION: f64 = 0.9;
const HOLD_MIN_MS: f64 = 50.0;

type ValueHandler = Rc<dyn Fn(&Option<f64>, &mut Window, &mut App)>;
type EntryErrorHandler = Rc<dyn Fn(&Option<NumberInputEntryError>, &mut Window, &mut App)>;
type BlankHandler = Rc<dyn Fn(bool, &mut Window, &mut App)>;
type Formatter = Rc<dyn Fn(f64) -> SharedString>;

/// An Astryx number input: a label and an optional description above a
/// one-line field that holds a number, with an optional status under it.
///
/// Controlled: typing keeps a draft, and Enter or blur commits it. A draft
/// that reads as a number (in the locale's way of writing one, see
/// [`i18n::set_locale`]) is clamped to `min`/`max` and reported through
/// `on_change`; store it and pass it back through [`NumberInput::value`].
/// Clearing reports `None`.
/// Text that is no number stays in the field, marked "Invalid number".
/// Up and Down, the wheel over the focused field and the optional steppers
/// step the value on the grid from `min` by `step`.
///
/// ```no_run
/// # use gpui_asterism::*;
/// # let seats = Some(4.0);
/// NumberInput::new("seats", "Seats")
///     .value(seats)
///     .min(1.0)
///     .max(12.0)
///     .integer_only(true)
///     .on_change(|seats, _, _| println!("{seats:?}"));
/// ```
#[derive(IntoElement)]
pub struct NumberInput {
    field: FieldProps,
    value: Option<f64>,
    on_change: Option<ValueHandler>,
    on_entry_error_change: Option<EntryErrorHandler>,
    on_blank_change: Option<BlankHandler>,
    on_focus: Option<FocusChangeHandler>,
    on_blur: Option<FocusChangeHandler>,
    on_enter: Option<ValueHandler>,
    entry_error_behavior: EntryErrorBehavior,
    start_icon: Option<AnyElement>,
    start_glyph: Option<Glyph>,
    label_icon: Option<IconSlot>,
    has_clear: bool,
    status_variant: FieldStatusVariant,
    disabled_message: Option<SharedString>,
    min: Option<f64>,
    max: Option<f64>,
    step: Option<f64>,
    format_value: Option<Formatter>,
    wheel_enabled: bool,
    has_number_steppers: bool,
    units: Option<SharedString>,
    integer_only: bool,
    live: bool,
}

impl NumberInput {
    /// A number input; `label` is shown above it and names it.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            field: FieldProps::new(id.into(), label.into()),
            value: None,
            on_change: None,
            on_entry_error_change: None,
            on_blank_change: None,
            on_focus: None,
            on_blur: None,
            on_enter: None,
            entry_error_behavior: EntryErrorBehavior::default(),
            start_icon: None,
            start_glyph: None,
            label_icon: None,
            has_clear: false,
            status_variant: FieldStatusVariant::default(),
            disabled_message: None,
            min: None,
            max: None,
            step: None,
            format_value: None,
            wheel_enabled: true,
            has_number_steppers: false,
            units: None,
            integer_only: false,
            live: false,
        }
    }

    /// The number in the field; `None` leaves it empty.
    #[must_use]
    pub fn value(mut self, value: impl Into<Option<f64>>) -> Self {
        self.value = value.into();
        self
    }

    /// Called with the committed number: a valid draft on Enter or blur,
    /// clamped to the range, or a step; `None` when a
    /// [`has_clear`](Self::has_clear) field is cleared. Not called when the
    /// number is unchanged, or when setting [`value`](Self::value).
    #[must_use]
    pub fn on_change(
        mut self,
        handler: impl Fn(&Option<f64>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Show a clear (×) button while the field holds a number and is
    /// editable. It, or committing an empty draft, reports `None` through
    /// [`on_change`](Self::on_change) and focuses the field.
    #[must_use]
    pub fn has_clear(mut self, has_clear: bool) -> Self {
        self.has_clear = has_clear;
        self
    }

    /// Called each time the field's rejection of typed text changes, with
    /// `None` when it ends. A rejection starts only at Enter or blur.
    #[must_use]
    pub fn on_entry_error_change(
        mut self,
        handler: impl Fn(&Option<NumberInputEntryError>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_entry_error_change = Some(Rc::new(handler));
        self
    }

    /// When the field shows its own entry error. Both values show it at
    /// Enter or blur.
    #[must_use]
    pub fn entry_error_behavior(mut self, behavior: EntryErrorBehavior) -> Self {
        self.entry_error_behavior = behavior;
        self
    }

    /// The smallest number; a smaller entry commits as it.
    #[must_use]
    pub fn min(mut self, min: impl Into<Option<f64>>) -> Self {
        self.min = min.into();
        self
    }

    /// The largest number; a larger entry commits as it.
    #[must_use]
    pub fn max(mut self, max: impl Into<Option<f64>>) -> Self {
        self.max = max.into();
        self
    }

    /// How far a step moves, 1 by default.
    #[must_use]
    pub fn step(mut self, step: impl Into<Option<f64>>) -> Self {
        self.step = step.into();
        self
    }

    /// Only whole numbers: a fraction is rejected, and the range's bounds
    /// round inward.
    #[must_use]
    pub fn integer_only(mut self, integer_only: bool) -> Self {
        self.integer_only = integer_only;
        self
    }

    /// The committed number as shown while the field is not focused; the
    /// plain number shows while it is, so it stays editable.
    #[must_use]
    pub fn format_value(mut self, format: impl Fn(f64) -> SharedString + 'static) -> Self {
        self.format_value = Some(Rc::new(format));
        self
    }

    /// Whether the wheel over the focused field steps the number (on by
    /// default).
    #[must_use]
    pub fn wheel_enabled(mut self, enabled: bool) -> Self {
        self.wheel_enabled = enabled;
        self
    }

    /// Show increment and decrement buttons at the end of the field. Holding
    /// one repeats the step and commits once, when it is released.
    #[must_use]
    pub fn has_number_steppers(mut self, has_steppers: bool) -> Self {
        self.has_number_steppers = has_steppers;
        self
    }

    /// Units after the number, such as `%` or `GB`.
    #[must_use]
    pub fn units(mut self, units: impl Into<SharedString>) -> Self {
        self.units = Some(units.into());
        self
    }

    /// An icon before the number, in the secondary icon color.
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

    /// An icon before the label text, in the label's color. Astryx draws a
    /// semantic icon at its `sm` size (1rem).
    #[must_use]
    pub fn label_icon(mut self, icon: impl IntoElement) -> Self {
        self.label_icon = Some(IconSlot::element(icon));
        self
    }

    #[doc(hidden)]
    #[must_use]
    pub fn label_icon_named(mut self, name: &str) -> Self {
        self.label_icon = IconSlot::named(name);
        self
    }

    /// How the [`status`](Self::status) message shows: attached under the
    /// field (the default), in its own box below it, or in a tooltip on the
    /// status icon.
    #[must_use]
    pub fn status_variant(mut self, variant: FieldStatusVariant) -> Self {
        self.status_variant = variant;
        self
    }

    /// Why a disabled field is disabled, shown in a tooltip when the pointer
    /// is over it.
    #[must_use]
    pub fn disabled_message(mut self, message: impl Into<SharedString>) -> Self {
        self.disabled_message = Some(message.into());
        self
    }

    /// Text shown while the field is empty.
    #[must_use]
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.field.placeholder = placeholder.into();
        self
    }

    /// Supporting text between the label and the field.
    #[must_use]
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.field.description = Some(description.into());
        self
    }

    /// Help for an [`InfoTip`](crate::InfoTip) after the label, named
    /// "About {label}" (`labelTooltip`).
    #[must_use]
    pub fn label_tooltip(mut self, help: impl Into<SharedString>) -> Self {
        self.field.label_tooltip = Some(help.into());
        self
    }

    #[must_use]
    pub fn size(mut self, size: ElementSize) -> Self {
        self.field.size = size;
        self.field.size_set = true;
        self
    }

    /// Dim the field and refuse edits and steps.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.field.disabled = disabled;
        self
    }

    /// Refuse edits and steps but keep the full look, focus and copy.
    #[must_use]
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.field.read_only = read_only;
        self
    }

    /// Mark the label " ∙ Optional". Takes precedence over
    /// [`NumberInput::required`].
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

    /// A validation status. An entry error the field shows replaces it,
    /// unless it is an error with a message.
    #[must_use]
    pub fn status(mut self, status: InputStatus) -> Self {
        self.field.status = Some(status);
        self
    }

    /// The width of the whole field: label, control and status together.
    #[must_use]
    pub fn width(mut self, width: impl Into<gpui::Length>) -> Self {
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

    /// Take focus when the field first shows, as Astryx's `hasAutoFocus`.
    #[must_use]
    pub fn autofocus(mut self, autofocus: bool) -> Self {
        self.field.autofocus = autofocus;
        self
    }

    /// Called when the field takes focus.
    #[must_use]
    pub fn on_focus(mut self, handler: impl Fn(&(), &mut Window, &mut App) + 'static) -> Self {
        self.on_focus = Some(Rc::new(move |window, cx| handler(&(), window, cx)));
        self
    }

    /// Called when the field loses focus, after the draft commits.
    #[must_use]
    pub fn on_blur(mut self, handler: impl Fn(&(), &mut Window, &mut App) + 'static) -> Self {
        self.on_blur = Some(Rc::new(move |window, cx| handler(&(), window, cx)));
        self
    }

    /// Reports each draft that reads as a number while it is typed, and
    /// on Enter or blur restores the number from before the edit when the
    /// draft cannot commit (Astryx's table filter, `useLiveNumberFilter`).
    #[must_use]
    pub(crate) fn live(mut self, live: bool) -> Self {
        self.live = live;
        self
    }

    /// Called with whether all the text was deleted and nothing decided yet,
    /// at each edit and once the draft ends.
    #[must_use]
    pub(crate) fn on_blank_change(
        mut self,
        handler: impl Fn(bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_blank_change = Some(Rc::new(handler));
        self
    }

    /// Called with the number when Enter is pressed in the field, after the
    /// draft commits. A draft that is refused leaves the number as it was.
    #[must_use]
    pub fn on_enter(
        mut self,
        handler: impl Fn(&Option<f64>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_enter = Some(Rc::new(handler));
        self
    }
}

/// What the field remembers across frames.
#[derive(Default)]
struct Draft {
    /// The typed text not yet committed; `None` shows the value.
    pending: Option<SharedString>,
    focused: bool,
    /// The rejection shown since the last Enter or blur.
    rejection: Option<NumberInputEntryError>,
    /// Whether blur kept a rejected draft.
    kept_at_blur: bool,
    /// The last rejection reported to `on_entry_error_change`.
    reported: Option<NumberInputEntryError>,
    /// The value last rendered, so a new one can replace a kept draft.
    seen: Option<Option<u64>>,
    rules: Option<Rules>,
    /// The stepper under a press, and its repeats once held.
    press: Option<Press>,
    /// The engine whose input mask was lifted, and the range it was given.
    engine: Option<(gpui::EntityId, [Option<u64>; 2])>,
    /// A live field's number from before the edit, which a draft that
    /// cannot commit restores.
    edit_start: Option<f64>,
    on_error: Option<EntryErrorHandler>,
    _release: Option<Subscription>,
}

impl Draft {
    fn new(window: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        // The rejection ends with the field.
        let release = cx.on_release_in(window, |this, window, cx| {
            if this.reported.take().is_some()
                && let Some(handler) = &this.on_error
            {
                handler(&None, window, cx);
            }
        });
        Self {
            _release: Some(release),
            ..Self::default()
        }
    }
}

struct Press {
    direction: i8,
    /// The value the repeats reached; `None` until the first repeat.
    held: Option<f64>,
    _repeats: Option<Task<()>>,
}

/// One render's props, which the field's event handlers act on.
struct Control {
    draft: Entity<Draft>,
    value: Option<f64>,
    rules: Rules,
    step: Option<f64>,
    has_clear: bool,
    disabled: bool,
    read_only: bool,
    on_change: Option<ValueHandler>,
    on_error: Option<EntryErrorHandler>,
    on_blank_change: Option<BlankHandler>,
    live: bool,
}

impl Control {
    fn report(&self, error: Option<NumberInputEntryError>, window: &mut Window, cx: &mut App) {
        let changed = self.draft.update(cx, |draft, _| {
            let changed = draft.reported != error;
            draft.reported.clone_from(&error);
            changed
        });
        if changed && let Some(handler) = &self.on_error {
            handler(&error, window, cx);
        }
    }

    fn change(&self, value: f64, window: &mut Window, cx: &mut App) {
        self.mark_edit_start(Some(value), cx);
        if Some(value) != self.value
            && let Some(handler) = &self.on_change
        {
            handler(&Some(value), window, cx);
        }
    }

    fn clear(&self, window: &mut Window, cx: &mut App) {
        self.mark_edit_start(None, cx);
        if self.value.is_some()
            && let Some(handler) = &self.on_change
        {
            handler(&None, window, cx);
        }
    }

    fn mark_edit_start(&self, value: Option<f64>, cx: &mut App) {
        if self.live {
            self.draft.update(cx, |draft, _| draft.edit_start = value);
        }
    }

    /// A live field reports the number its draft reads as.
    fn report_live(&self, text: &str, window: &mut Window, cx: &mut App) {
        if self.live
            && let Some(value) = parse_number_input(text, &self.rules)
            && Some(value) != self.value
            && let Some(handler) = &self.on_change
        {
            handler(&Some(value), window, cx);
        }
    }

    /// A live field gives back the number from before the edit when its
    /// draft cannot commit.
    fn restore_rejected(&self, pending: &str, window: &mut Window, cx: &mut App) {
        if !self.live || resolve_commit(pending, &self.rules, self.has_clear) != Commit::Revert {
            return;
        }
        let start = self.draft.read(cx).edit_start;
        if self.value != start
            && let Some(handler) = &self.on_change
        {
            handler(&start, window, cx);
        }
    }

    fn end_draft(&self, window: &mut Window, cx: &mut App) {
        self.draft.update(cx, |draft, cx| {
            draft.pending = None;
            draft.rejection = None;
            draft.kept_at_blur = false;
            cx.notify();
        });
        self.report(None, window, cx);
        self.report_blank(false, window, cx);
    }

    fn report_blank(&self, is_blank: bool, window: &mut Window, cx: &mut App) {
        if let Some(handler) = &self.on_blank_change {
            handler(is_blank, window, cx);
        }
    }

    /// Keeps the whole edit as a draft; a shown rejection ends once the
    /// draft is valid or empty.
    fn edit(&self, text: &SharedString, window: &mut Window, cx: &mut App) {
        if self.disabled || self.read_only {
            return;
        }
        let ends = self.draft.update(cx, |draft, cx| {
            if draft.pending.as_ref() == Some(text) {
                return false;
            }
            draft.pending = Some(text.clone());
            draft.kept_at_blur = false;
            let ends = draft.rejection.is_some() && rejection(text, &self.rules).is_none();
            if ends {
                draft.rejection = None;
            }
            cx.notify();
            ends
        });
        if ends {
            self.report(None, window, cx);
        }
        self.report_blank(text.trim().is_empty(), window, cx);
        self.report_live(text, window, cx);
    }

    /// Returns the number the field has then.
    fn commit(&self, blur: bool, window: &mut Window, cx: &mut App) -> Option<f64> {
        let Some(pending) = self.draft.read(cx).pending.clone() else {
            return self.value;
        };
        if self.disabled {
            self.end_draft(window, cx);
            return self.value;
        }
        self.restore_rejected(&pending, window, cx);
        if let Some(error) = rejection(&pending, &self.rules) {
            self.draft.update(cx, |draft, cx| {
                draft.rejection = Some(error.clone());
                draft.kept_at_blur |= blur;
                cx.notify();
            });
            self.report(Some(error), window, cx);
            return self.value;
        }
        let decision = resolve_commit(&pending, &self.rules, self.has_clear);
        self.draft.update(cx, |draft, cx| {
            draft.rejection = None;
            draft.kept_at_blur = false;
            if blur || matches!(decision, Commit::Value { clamped: true, .. }) {
                draft.pending = None;
            }
            cx.notify();
        });
        self.report(None, window, cx);
        if blur {
            self.report_blank(false, window, cx);
        }
        match decision {
            Commit::Clear => {
                self.clear(window, cx);
                None
            }
            Commit::Value { value, .. } => {
                self.change(value, window, cx);
                Some(value)
            }
            Commit::Revert => self.value,
        }
    }

    fn value_for_stepping(&self, cx: &App) -> Option<f64> {
        match &self.draft.read(cx).pending {
            None => self.value,
            Some(text) if text.trim().is_empty() => None,
            Some(text) => parse_number_input(text, &self.rules).or(self.value),
        }
    }

    fn next(&self, from: Option<f64>, direction: i8) -> Option<f64> {
        stepped(
            from,
            direction,
            self.rules.min,
            self.rules.max,
            self.step,
            self.rules.integer_only,
        )
    }

    fn can_step(&self, direction: i8, cx: &App) -> bool {
        let draft = self.draft.read(cx);
        let base = draft
            .press
            .as_ref()
            .and_then(|p| p.held)
            .or_else(|| self.value_for_stepping(cx));
        self.next(base, direction) != base
    }

    fn step(&self, direction: i8, window: &mut Window, cx: &mut App) {
        if self.disabled || self.read_only {
            return;
        }
        let Some(next) = self.next(self.value_for_stepping(cx), direction) else {
            return;
        };
        self.end_draft(window, cx);
        self.change(next, window, cx);
    }

    /// A press on a stepper: held past the delay, it repeats into a draft
    /// of its own, faster each time, until a bound.
    fn press(self: &Rc<Self>, direction: i8, window: &mut Window, cx: &mut App) {
        let first = self.next(self.value_for_stepping(cx), direction);
        let repeats = (!self.disabled && !self.read_only && self.can_step(direction, cx))
            .then_some(first)
            .flatten()
            .map(|first| {
                let control = self.clone();
                window.spawn(cx, async move |cx| {
                    let mut wait = HOLD_DELAY_MS;
                    let mut interval = HOLD_FIRST_MS;
                    loop {
                        cx.background_executor()
                            .timer(Duration::from_secs_f64(wait / 1000.0))
                            .await;
                        let moved = cx.update(|_, cx| {
                            control.draft.update(cx, |draft, cx| {
                                let Some(press) = draft.press.as_mut() else {
                                    return false;
                                };
                                let next = match press.held {
                                    None => Some(first),
                                    held => control.next(held, direction),
                                };
                                if next.is_none() || next == press.held {
                                    return false;
                                }
                                press.held = next;
                                cx.notify();
                                true
                            })
                        });
                        if !matches!(moved, Ok(true)) {
                            break;
                        }
                        wait = interval;
                        interval = (interval * HOLD_ACCELERATION).max(HOLD_MIN_MS);
                    }
                })
            });
        self.draft.update(cx, |draft, cx| {
            draft.press = Some(Press {
                direction,
                held: None,
                _repeats: repeats,
            });
            cx.notify();
        });
    }

    /// The press ends: released on its stepper before the first repeat, it
    /// is a click and steps once; after a repeat, wherever it is released,
    /// the held value commits.
    /// Returns whether the press did anything.
    fn release(&self, direction: i8, inside: bool, window: &mut Window, cx: &mut App) -> bool {
        // Each stepper hears a release anywhere; only the pressed one ends
        // the press.
        let Some(press) = self.draft.update(cx, |draft, cx| {
            if draft.press.as_ref()?.direction != direction {
                return None;
            }
            cx.notify();
            draft.press.take()
        }) else {
            return false;
        };
        if self.disabled || self.read_only {
            return false;
        }
        match press.held {
            Some(held) => {
                self.end_draft(window, cx);
                self.change(held, window, cx);
                true
            }
            None if inside && self.can_step(direction, cx) => {
                self.step(direction, window, cx);
                true
            }
            None => false,
        }
    }
}

/// The text the field shows.
fn display(
    draft: &Draft,
    value: Option<f64>,
    format: Option<&Formatter>,
    locale: &str,
) -> SharedString {
    if let Some(held) = draft.press.as_ref().and_then(|p| p.held) {
        return format_editable(held, locale).into();
    }
    if let Some(pending) = &draft.pending {
        return pending.clone();
    }
    match value {
        None => SharedString::default(),
        Some(value) if draft.focused => format_editable(value, locale).into(),
        Some(value) => format.map_or_else(|| js_number(value).into(), |format| format(value)),
    }
}

impl RenderOnce for NumberInput {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let member = self.field.join(cx);
        let id = self.field.id.clone();
        let named = |name: &'static str| ElementId::NamedChild(Arc::new(id.clone()), name.into());
        let disabled = self.field.disabled;
        let read_only = self.field.read_only;
        let rules = Rules {
            min: self.min,
            max: self.max,
            integer_only: self.integer_only,
            locale: i18n::locale(cx).to_owned(),
        };

        // Bring the remembered draft up to this render's props.
        let draft = window.use_keyed_state(named("draft"), cx, Draft::new);
        let value_bits = self.value.map(f64::to_bits);
        let ended = draft.update(cx, |draft, _| {
            let mut ended = false;
            draft.on_error.clone_from(&self.on_entry_error_change);
            // A field that turns disabled drops its draft; one that turns
            // disabled or read-only ends a held stepper with no commit.
            if disabled && (draft.pending.is_some() || draft.rejection.is_some()) {
                draft.pending = None;
                draft.rejection = None;
                draft.kept_at_blur = false;
                ended = true;
            }
            if disabled || read_only {
                draft.press = None;
            }
            // A new value replaces a rejected or blur-kept draft.
            let replaced = draft.seen.is_some_and(|seen| seen != value_bits);
            draft.seen = Some(value_bits);
            if replaced && (draft.rejection.is_some() || draft.kept_at_blur) {
                draft.pending = None;
                draft.rejection = None;
                draft.kept_at_blur = false;
                ended = true;
            } else if draft.rules.as_ref().is_some_and(|r| *r != rules)
                && let (Some(_), Some(pending)) = (&draft.rejection, &draft.pending)
            {
                // New rules judge a rejected draft again.
                draft.rejection = rejection(pending, &rules);
                ended = draft.rejection.is_none();
            }
            draft.rules = Some(rules.clone());
            ended
        });

        let control = Rc::new(Control {
            draft: draft.clone(),
            value: self.value,
            rules: rules.clone(),
            step: self.step,
            has_clear: self.has_clear,
            disabled,
            read_only,
            on_change: self.on_change.clone(),
            on_error: self.on_entry_error_change.clone(),
            on_blank_change: self.on_blank_change.clone(),
            live: self.live,
        });
        if ended || draft.read(cx).rejection != draft.read(cx).reported {
            let control = control.clone();
            window.defer(cx, move |window, cx| {
                let current = control.draft.read(cx).rejection.clone();
                control.report(current, window, cx);
            });
        }

        let state = draft.read(cx);
        let holding = state.press.as_ref().is_some_and(|p| p.held.is_some());
        // A held stepper shows a value on the grid, so it shows no rejection.
        let shown_error = state.rejection.clone().filter(|_| !holding && !disabled);
        let text = display(state, self.value, self.format_value.as_ref(), &rules.locale);
        // The field's own message replaces the caller's status, unless that
        // is an error with a message.
        let caller_error = self.field.status.as_ref().is_some_and(|s| {
            s.status_type() == InputStatusType::Error && s.message_text().is_some()
        });
        let message = shown_error
            .is_some()
            .then(|| translate(cx, "@astryx.numberInput.invalidNumber", &[]));
        if let Some(message) = message.clone().filter(|_| !caller_error) {
            self.field.status = Some(InputStatus::error(message));
        }
        // What no status says out loud: a group draws no status of its members.
        let unsaid = message.filter(|_| caller_error || member.is_some());

        let base = cx.tokens();
        let f = &self.field;
        let props = f.theme_props();
        let scoped = scoped_tokens(&base, Component::NumberInput, &props, cx);
        let t: &Tokens = &scoped.clone().unwrap_or_else(|| base.clone());
        let icons = cx.theme().astryx().icons;
        let themed = base.component(Component::NumberInput, &props);

        let traits = f.traits;
        let slot = window.use_keyed_state(id.clone(), cx, move |window, cx| {
            EditorSlot::<InputState>::new(traits, window, cx)
        });
        let text_color = if shown_error.is_some() {
            t.color.text_secondary
        } else {
            t.color.text_primary
        };
        let handlers = Handlers {
            change: Some(Rc::new({
                let control = control.clone();
                move |text: &SharedString, window: &mut Window, cx: &mut App| {
                    control.edit(text, window, cx);
                }
            })),
            enter: Some(Rc::new({
                let (control, on_enter) = (control.clone(), self.on_enter.clone());
                move |_: &SharedString, window: &mut Window, cx: &mut App| {
                    if control.disabled {
                        return;
                    }
                    let value = control.commit(false, window, cx);
                    if let Some(on_enter) = &on_enter {
                        on_enter(&value, window, cx);
                    }
                }
            })),
            focus: Some(Rc::new({
                let (draft, on_focus, value) = (draft.clone(), self.on_focus.clone(), self.value);
                move |window: &mut Window, cx: &mut App| {
                    draft.update(cx, |draft, cx| {
                        draft.focused = true;
                        draft.edit_start = value;
                        cx.notify();
                    });
                    if let Some(on_focus) = &on_focus {
                        on_focus(window, cx);
                    }
                }
            })),
            blur: Some(Rc::new({
                let (control, on_blur) = (control.clone(), self.on_blur.clone());
                move |window: &mut Window, cx: &mut App| {
                    control.commit(true, window, cx);
                    control.draft.update(cx, |draft, cx| {
                        draft.focused = false;
                        cx.notify();
                    });
                    if let Some(on_blur) = &on_blur {
                        on_blur(window, cx);
                    }
                }
            })),
        };
        let sync = Sync {
            config: f.engine_config(false, 1),
            style: editor_style(t),
            paddings: Default::default(),
            value: text,
            handlers,
            traits,
            autofocus: f.autofocus,
        };
        slot.update(cx, |slot, cx| slot.sync(sync, window, cx));
        let editor = slot.read(cx).editor.clone();
        // Astryx's field takes any text and judges it at commit; the spin
        // button would otherwise mask what can be typed.
        let engine = (
            editor.entity_id(),
            [self.min, self.max].map(|n| n.map(f64::to_bits)),
        );
        if draft.read(cx).engine != Some(engine) {
            editor.update(cx, |state, cx| {
                state.set_mask_pattern(MaskPattern::None, window, cx);
                // Only told to screen readers: without a mask it clamps nothing.
                state.set_min(self.min, window, cx);
                state.set_max(self.max, window, cx);
            });
            draft.update(cx, |draft, _| draft.engine = Some(engine));
        }
        let focus = editor.read(cx).focus_handle(cx);
        let label_press = LabelPress::focus(focus.clone());

        let status = f.status_type();
        let frame = FieldFrame::new(
            t,
            &themed,
            status,
            slot.read(cx).shows_focus(disabled, window, cx),
            disabled,
        )
        .join(member, &themed, t, cx);
        let border_width = frame.border_width;
        let [_, radius_tr, radius_br, _] = frame.corners;
        let [pad_start, pad_end] = super::themed_padding_inline(&themed).unwrap_or([t.space.s2; 2]);
        let height = f
            .size
            .element(t)
            .max(t.text.body.line_height() + 2.0 * border_width);
        let group = hover_group("number-input", &id);
        let rem = f32::from(window.rem_size());

        let clear =
            (self.has_clear && self.value.is_some() && !disabled && !read_only).then(|| {
                let label = translate(
                    cx,
                    "@astryx.numberInput.clearLabel",
                    &[("label", f.label.as_ref().into())],
                );
                let (control, focus) = (control.clone(), focus.clone());
                clear_button(
                    named("clear"),
                    label,
                    move |window, cx| {
                        control.end_draft(window, cx);
                        control.clear(window, cx);
                        focus.focus(window, cx);
                    },
                    t,
                    window,
                    cx,
                )
            });
        let start_icon = self.start_icon.take().or_else(|| {
            self.start_glyph.map(|glyph| {
                icon(glyph.of(icons), rem, t.color.icon_secondary.hsla()).into_any_element()
            })
        });
        // A group's status shows under the group.
        let trailing_status =
            f.trailing_status(self.status_variant, member, disabled, t, window, cx);
        let steppers = self.has_number_steppers.then(|| {
            let stepper = |direction: i8| {
                let enabled = !disabled && !read_only && control.can_step(direction, cx);
                let increment = direction > 0;
                let label = translate(
                    cx,
                    if increment {
                        "@astryx.numberInput.incrementLabel"
                    } else {
                        "@astryx.numberInput.decrementLabel"
                    },
                    &[("label", f.label.as_ref().into())],
                );
                let c = &t.color;
                let surface = c.background_surface;
                let (press, release, release_out) =
                    (control.clone(), control.clone(), control.clone());
                let focus = focus.clone();
                div()
                    .id(named(if increment { "increment" } else { "decrement" }))
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .items_center()
                    .justify_center()
                    .bg(surface.hsla())
                    .text_color(
                        if enabled {
                            c.icon_secondary
                        } else {
                            c.icon_disabled
                        }
                        .hsla(),
                    )
                    // GPUI clips to rectangles, so each button rounds the
                    // column's corner it fills.
                    .map(|this| {
                        if increment {
                            this.rounded_tr(px(radius_tr))
                        } else {
                            this.rounded_br(px(radius_br))
                                .border_t(px(border_width))
                                .border_color(c.border_emphasized.hsla())
                        }
                    })
                    .when(enabled, |this| {
                        this.cursor_pointer()
                            .hover(|s| s.bg(c.overlay_hover.over(surface).hsla()))
                            .active(|s| s.bg(c.overlay_pressed.over(surface).hsla()))
                    })
                    .role(Role::Button)
                    .aria_label(label)
                    .map(|this| {
                        if enabled {
                            this.aria_clickable()
                        } else {
                            Aria::aria_disabled(this)
                        }
                    })
                    // The press keeps focus where it is; a click that steps
                    // focuses the field, as Astryx's stepper buttons.
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        cx.stop_propagation();
                        press.press(direction, window, cx);
                    })
                    .on_mouse_up(MouseButton::Left, move |_, window, cx| {
                        if release.release(direction, true, window, cx) {
                            focus.focus(window, cx);
                        }
                    })
                    .on_mouse_up_out(MouseButton::Left, move |_, window, cx| {
                        release_out.release(direction, false, window, cx);
                    })
                    // Icon size `xsm`, 0.75rem; the increment turns it over.
                    .child(current_color_icon(
                        Glyph::StepperDown.of(icons),
                        0.75 * rem,
                        if increment { 180.0 } else { 0.0 },
                    ))
            };
            div()
                .flex()
                .flex_col()
                .flex_none()
                .w(px(t.space.s4))
                .h(px(height - 2.0 * border_width))
                .border_l(px(border_width))
                .border_color(t.color.border_emphasized.hsla())
                .rounded_tr(px(radius_tr))
                .rounded_br(px(radius_br))
                .overflow_hidden()
                // Astryx's disabled wrapper dims what it holds.
                .when(disabled, |this| this.opacity(0.5))
                .child(stepper(1))
                .child(stepper(-1))
        });

        let row = div()
            .flex()
            .items_center()
            .gap(px(t.space.s2))
            .size_full()
            .when_some(start_icon, |this, start_icon| {
                this.child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size(px(rem))
                        .text_size(px(rem))
                        .text_color(t.color.icon_secondary.hsla())
                        .when(disabled, |this| this.opacity(0.5))
                        .child(start_icon),
                )
            })
            .child(
                input_box(t.text.body.size, window, cx)
                    .text_color(text_color.hsla())
                    .child(slot.read(cx).with_menu(Input::new(&editor))),
            )
            .when_some(self.units, |this, units| {
                this.child(
                    div()
                        .flex_none()
                        .text_color(t.color.text_secondary.hsla())
                        .when(disabled, |this| this.opacity(0.5))
                        .child(wrapped_text(units).read(window, cx)),
                )
            })
            .children(clear)
            .children(trailing_status)
            .children(steppers)
            .children(unsaid.map(|message| announcement_as(named("rejection"), message, true)));

        let spin = SpinButton::new(&editor)
            .stepper(false)
            .disabled(disabled)
            .accessibility_label(f.label.clone())
            .on_step({
                let control = control.clone();
                move |action, window, cx| {
                    let direction = match action {
                        gpui::base::StepAction::Increment => 1,
                        gpui::base::StepAction::Decrement => -1,
                    };
                    control.step(direction, window, cx);
                }
            })
            .flex_1()
            .min_w_0()
            .h_full()
            .input(row);

        let wheel = self.wheel_enabled && !disabled && !read_only;
        let element = div()
            .id(id.clone())
            .group(group.clone())
            .relative()
            .flex()
            .items_center()
            .h(px(height))
            .when_some(member, |this, member| {
                member.place(this, border_width, true)
            })
            .pl(px(border_width + pad_start))
            .pr(px(border_width
                + if self.has_number_steppers {
                    0.0
                } else {
                    pad_end
                }))
            .font_stack(cx.theme().body_font())
            .map(|this| control_type(this, &t.text.body))
            .text_color(t.color.text_primary.hsla())
            .child(frame.render(t, group))
            .child(spin)
            // The engine handles Enter only while the field is editable; a
            // read-only field's Enter reaches the frame instead.
            .when_some(
                self.on_enter.clone().filter(|_| read_only && !disabled),
                |this, handler| {
                    let value = self.value;
                    this.on_action(move |_: &Enter, window, cx| handler(&value, window, cx))
                },
            )
            .when(wheel, |this| {
                let (control, focus) = (control.clone(), focus.clone());
                this.on_scroll(move |event, window, cx| {
                    let delta = event.delta.pixel_delta(px(16.0)).y;
                    if !focus.is_focused(window) || delta == px(0.0) || event.modifiers.modified() {
                        return;
                    }
                    cx.stop_propagation();
                    control.step(if delta > px(0.0) { 1 } else { -1 }, window, cx);
                })
            });
        let element = scope(scoped, slot.read(cx).framed(element));
        let reason = self.disabled_message.clone();
        let element = self
            .field
            .explain_editor(element, reason, member, false, window, cx);
        // In a group, the group's field draws the label and status.
        if member.is_some() {
            return element;
        }
        self.field.label_icon = self.label_icon.take().map(|icon| icon.resolve(window, cx));
        self.field
            .wrap(element, label_press, self.status_variant, t, window, cx)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn number_input_builder() {
        let input = NumberInput::new("seats", "Seats")
            .value(4.0)
            .min(1.0)
            .max(12.0)
            .step(1.0)
            .integer_only(true)
            .has_number_steppers(true)
            .units("seats")
            .has_clear(true)
            .on_change(|_, _, _| {})
            .on_entry_error_change(|_, _, _| {})
            .on_focus(|_, _, _| {})
            .on_blur(|_, _, _| {})
            .on_enter(|_, _, _| {})
            .format_value(|v| format!("{v} seats").into())
            .wheel_enabled(false)
            .entry_error_behavior(EntryErrorBehavior::BlurOrEnter)
            .placeholder("0")
            .description("Per room")
            .size(ElementSize::Sm)
            .disabled(true)
            .read_only(true)
            .optional(true)
            .required(true)
            .status(InputStatus::warning("Nearly full"))
            .status_variant(FieldStatusVariant::Tooltip)
            .disabled_message("Locked")
            .width(px(200.0))
            .label_hidden(true)
            .autofocus(true)
            .start_icon(div());
        assert_eq!(input.value, Some(4.0));
        assert_eq!(
            (input.min, input.max, input.step),
            (Some(1.0), Some(12.0), Some(1.0))
        );
        assert!(input.integer_only && input.has_number_steppers && input.has_clear);
        assert!(!input.wheel_enabled && input.start_icon.is_some());
        let named = NumberInput::new("n", "N").label_icon_named("info");
        assert!(matches!(
            named.label_icon,
            Some(IconSlot::Glyph(Glyph::Info))
        ));
        assert_eq!(input.units.as_deref(), Some("seats"));
        assert!(input.on_change.is_some());
        assert!(input.on_entry_error_change.is_some() && input.on_enter.is_some());
        assert!(input.on_focus.is_some() && input.on_blur.is_some());
        assert_eq!(input.entry_error_behavior, EntryErrorBehavior::BlurOrEnter);
        assert_eq!(
            input.format_value.as_ref().map(|f| f(2.0)).as_deref(),
            Some("2 seats")
        );
        let f = &input.field;
        assert_eq!(f.placeholder.as_ref(), "0");
        assert_eq!(f.size, ElementSize::Sm);
        assert!(f.disabled && f.read_only && f.optional && f.required && f.label_hidden);
        assert_eq!(f.width, Some(px(200.0).into()));
        assert!(f.autofocus);
    }

    #[test]
    fn the_field_shows_the_draft_then_the_value() {
        let mut draft = Draft::default();
        assert_eq!(display(&draft, Some(1.5), None, "de"), "1.5");
        draft.focused = true;
        assert_eq!(display(&draft, Some(1.5), None, "de"), "1,5");
        draft.pending = Some("abc".into());
        assert_eq!(display(&draft, Some(1.5), None, "en"), "abc");
        draft.focused = false;
        draft.pending = None;
        let format: Formatter = Rc::new(|v| format!("{v:.2}").into());
        assert_eq!(display(&draft, Some(1.5), Some(&format), "en"), "1.50");
        assert_eq!(display(&draft, None, Some(&format), "en"), "");
    }
}
