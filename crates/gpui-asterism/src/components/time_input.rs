//! Astryx's `TimeInput` as a mouse and keyboard use it: a text field that
//! reads typed times.

use std::{rc::Rc, sync::Arc};

use asterism_tokens::{Component, Property, Tokens};
use gpui::{
    App, Context, ElementId, Entity, FocusHandle, Focusable as _, InteractiveElement as _,
    IntoElement, ParentElement as _, RenderOnce, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled as _, Subscription, Window,
    base::input::{Input, InputState, MoveDown, MoveUp},
    div,
    prelude::FluentBuilder as _,
    px,
};
use jiff::civil::Time;

use super::{
    ElementSize, EntryErrorBehavior, InputStatus, InputStatusType, Spinner, SpinnerSize, Tooltip,
    copied::announcement,
    field::{FieldStatusVariant, clear_button},
    focus::hover_group,
    form_layout::current_form,
    icon::{Glyph, icon},
    text_field::{
        EditorSlot, FieldFrame, FieldProps, FocusChangeHandler, Handlers, Sync, control_type,
        editor_style, shows_focus, status_icon,
    },
    time_entry::{TimeEntry, TimeRules},
    time_parse::{HourFormat, TimeInputEntryError, without_seconds},
};
use crate::{
    AsterismStyled as _, clock,
    datetime::{clock_time, counts_twelve_hours},
    i18n::{self, translate},
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _},
};

/// The control's least width (`sizeStyles` in Astryx's `TimeInput.tsx`).
const MIN_WIDTH: f32 = 120.0;

const DAY_MINUTES: i64 = 24 * 60;

type ValueHandler = Rc<dyn Fn(&Option<Time>, &mut Window, &mut App)>;
type EntryErrorHandler = Rc<dyn Fn(&Option<TimeInputEntryError>, &mut Window, &mut App)>;

/// A field for a time of day, as Astryx's `TimeInput`.
///
/// Controlled: store what `on_change` reports and pass it back through
/// [`TimeInput::value`]. A time is read the way the locale writes one (see
/// [`i18n::set_locale`]) or the way English does ("2:30 pm", "14:30",
/// "1430", "2pm"), and reported as it is typed. Text the field rejects
/// stays, with a message under it. Emptying the text reports `None` on
/// Enter or blur.
///
/// Up and Down step the time by [`increment`](Self::increment), around
/// midnight; an empty field starts from the time it is.
///
/// ```no_run
/// # use gpui_asterism::*;
/// # let start: Option<Time> = None;
/// TimeInput::new("start", "Start time")
///     .value(start)
///     .min(Time::constant(9, 0, 0, 0))
///     .increment(15)
///     .on_change(|time, _, _| println!("{time:?}"));
/// ```
#[derive(IntoElement)]
pub struct TimeInput {
    field: FieldProps,
    value: Option<Time>,
    on_change: Option<ValueHandler>,
    on_entry_error_change: Option<EntryErrorHandler>,
    on_focus: Option<FocusChangeHandler>,
    on_blur: Option<FocusChangeHandler>,
    entry_error_behavior: Option<EntryErrorBehavior>,
    min: Option<Time>,
    max: Option<Time>,
    hour_format: Option<HourFormat>,
    has_seconds: bool,
    increment: u32,
    has_clear: bool,
    loading: bool,
    status_variant: FieldStatusVariant,
    disabled_message: Option<SharedString>,
}

impl TimeInput {
    /// A time field; `label` is shown above it and names it.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            field: FieldProps::new(id.into(), label.into()),
            value: None,
            on_change: None,
            on_entry_error_change: None,
            on_focus: None,
            on_blur: None,
            entry_error_behavior: None,
            min: None,
            max: None,
            hour_format: None,
            has_seconds: false,
            increment: 1,
            has_clear: false,
            loading: false,
            status_variant: FieldStatusVariant::default(),
            disabled_message: None,
        }
    }

    /// The time in the field; `None` leaves it empty.
    #[must_use]
    pub fn value(mut self, value: impl Into<Option<Time>>) -> Self {
        self.value = value.into();
        self
    }

    /// Called with the time typed or stepped to, or `None` when the field is
    /// emptied. Not called while the time stays the same, or when setting
    /// [`value`](Self::value).
    #[must_use]
    pub fn on_change(
        mut self,
        handler: impl Fn(&Option<Time>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// The first time the field takes.
    #[must_use]
    pub fn min(mut self, min: impl Into<Option<Time>>) -> Self {
        self.min = min.into();
        self
    }

    /// The last time the field takes.
    #[must_use]
    pub fn max(mut self, max: impl Into<Option<Time>>) -> Self {
        self.max = max.into();
        self
    }

    /// How the hours are written, by default as the locale does. Either way
    /// of writing them can be typed.
    #[must_use]
    pub fn hour_format(mut self, format: HourFormat) -> Self {
        self.hour_format = Some(format);
        self
    }

    /// Show and read seconds, which are dropped otherwise.
    #[must_use]
    pub fn has_seconds(mut self, has_seconds: bool) -> Self {
        self.has_seconds = has_seconds;
        self
    }

    /// The minutes Up and Down step by, 1 by default.
    #[must_use]
    pub fn increment(mut self, minutes: u32) -> Self {
        self.increment = minutes;
        self
    }

    /// Show a clear (×) button while the field holds a time and is not
    /// disabled. It reports `None` through [`on_change`](Self::on_change)
    /// and focuses the field.
    #[must_use]
    pub fn has_clear(mut self, has_clear: bool) -> Self {
        self.has_clear = has_clear;
        self
    }

    /// Show a spinner. The field still takes edits, and shows no rejection.
    #[must_use]
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// Called each time the field's rejection of typed text changes, with
    /// `None` when it ends, so the app can word it with an error
    /// [`status`](Self::status).
    #[must_use]
    pub fn on_entry_error_change(
        mut self,
        handler: impl Fn(&Option<TimeInputEntryError>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_entry_error_change = Some(Rc::new(handler));
        self
    }

    /// When the field shows its rejection of a complete time before
    /// [`min`](Self::min) or after [`max`](Self::max): as soon as it is
    /// typed, or on Enter or blur. By default as the
    /// [`FormLayout`](crate::FormLayout) around it says, else at once. Other
    /// text always waits for Enter or blur.
    #[must_use]
    pub fn entry_error_behavior(mut self, behavior: EntryErrorBehavior) -> Self {
        self.entry_error_behavior = Some(behavior);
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

    /// Text shown while the field is empty, "Select a time" by default. A
    /// focused field shows an example of a time instead.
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

    /// Dim the field and refuse edits. It keeps its place in the Tab order.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.field.disabled = disabled;
        self
    }

    /// Mark the label " ∙ Optional". Takes precedence over
    /// [`TimeInput::required`].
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

    /// A validation status. A rejection the field shows replaces it, unless
    /// it is an error with a message.
    #[must_use]
    pub fn status(mut self, status: InputStatus) -> Self {
        self.field.status = Some(status);
        self
    }

    /// The width of the whole field: label, control and status together.
    #[must_use]
    pub fn width(mut self, width: gpui::Pixels) -> Self {
        self.field.width = Some(width);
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

    /// Called when the text takes focus.
    #[must_use]
    pub fn on_focus(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_focus = Some(Rc::new(handler));
        self
    }

    /// Called when the text loses focus, after it commits.
    #[must_use]
    pub fn on_blur(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_blur = Some(Rc::new(handler));
        self
    }
}

/// What the field remembers across frames.
struct FieldState {
    entry: TimeEntry,
    /// The time last stepped to, which assistive technology would not hear
    /// from the text alone.
    stepped: Option<SharedString>,
    /// The last rejection reported to `on_entry_error_change`.
    reported: Option<TimeInputEntryError>,
    on_error: Option<EntryErrorHandler>,
    _release: Subscription,
}

impl FieldState {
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
            entry: TimeEntry::default(),
            stepped: None,
            reported: None,
            on_error: None,
            _release: release,
        }
    }
}

/// `time` moved by `minutes`, around midnight.
pub(super) fn stepped(time: Time, minutes: i64) -> Time {
    let from = i64::from(time.hour()) * 60 + i64::from(time.minute());
    let to = (from + minutes).rem_euclid(DAY_MINUTES);
    let part = |n: i64| i8::try_from(n).unwrap_or_default();
    Time::constant(part(to / 60), part(to % 60), time.second(), 0)
}

/// One render's props, which the field's event handlers act on.
struct Control {
    state: Entity<FieldState>,
    input: FocusHandle,
    value: Option<Time>,
    rules: TimeRules,
    increment: u32,
    on_change: Option<ValueHandler>,
}

impl Control {
    fn write(&self, time: Time) -> SharedString {
        let TimeRules {
            locale,
            format,
            seconds,
            ..
        } = &self.rules;
        clock_time(time, locale, *format == HourFormat::TwelveHour, *seconds).into()
    }

    fn change(&self, value: Option<Time>, window: &mut Window, cx: &mut App) {
        if let Some(handler) = &self.on_change {
            handler(&value, window, cx);
        }
    }

    /// Tells the caller about a rejection that changed.
    fn report(&self, window: &mut Window, cx: &mut App) {
        let (error, handler) = self.state.update(cx, |state, cx| {
            cx.notify();
            let error = state.entry.shown(&self.rules).cloned();
            let changed = state.reported != error;
            state.reported.clone_from(&error);
            (error, state.on_error.clone().filter(|_| changed))
        });
        if let Some(handler) = handler {
            handler(&error, window, cx);
        }
    }

    fn edit(&self, text: &SharedString, window: &mut Window, cx: &mut App) {
        let time = self.state.update(cx, |state, _| {
            if state.entry.pending() == Some(text) {
                return None;
            }
            state.stepped = None;
            state.entry.edit(text, self.value, &self.rules)
        });
        self.report(window, cx);
        if time.is_some() {
            self.change(time, window, cx);
        }
    }

    /// Commits the typed text, on Enter or blur.
    fn commit(&self, blur: bool, window: &mut Window, cx: &mut App) {
        let change = self.state.update(cx, |state, _| {
            state.entry.commit(blur, self.value, &self.rules)
        });
        self.report(window, cx);
        if let Some(value) = change {
            self.change(value, window, cx);
        }
    }

    /// Steps the time up or down, unless that leaves the bounds.
    fn step(&self, direction: i64, window: &mut Window, cx: &mut App) {
        let from = self.value.unwrap_or_else(|| clock::wall(cx).time());
        let mut to = stepped(from, direction * i64::from(self.increment));
        if !self.rules.seconds {
            to = without_seconds(to);
        }
        if !self.rules.allows(to) {
            return;
        }
        let text = self.write(to);
        self.state.update(cx, |state, _| {
            state.entry.reset();
            state.stepped = Some(text);
        });
        self.report(window, cx);
        self.change(Some(to), window, cx);
    }

    fn clear(&self, window: &mut Window, cx: &mut App) {
        self.change(None, window, cx);
        window.focus(&self.input, cx);
    }
}

impl RenderOnce for TimeInput {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let member = self.field.join(cx);
        let id = self.field.id.clone();
        let named = |name: &'static str| ElementId::NamedChild(Arc::new(id.clone()), name.into());
        let disabled = self.field.disabled;
        let locale = i18n::locale(cx).to_owned();
        let format = self.hour_format.unwrap_or(if counts_twelve_hours(&locale) {
            HourFormat::TwelveHour
        } else {
            HourFormat::TwentyFourHour
        });
        let rules = TimeRules {
            locale,
            format,
            seconds: self.has_seconds,
            min: self.min,
            max: self.max,
            behavior: self
                .entry_error_behavior
                .or(current_form(cx).default_entry_error_behavior)
                .unwrap_or_default(),
            disabled,
            loading: self.loading,
        };

        let state = window.use_keyed_state(named("state"), cx, FieldState::new);
        let traits = self.field.traits;
        let slot = window.use_keyed_state(id.clone(), cx, move |window, cx| {
            EditorSlot::<InputState>::new(traits, window, cx)
        });
        let input = slot.read(cx).editor.read(cx).focus_handle(cx);
        let hears_errors = self.on_entry_error_change.is_some();
        let (error, reported) = state.update(cx, |state, _| {
            state.on_error = self.on_entry_error_change.take();
            state.entry.sync(self.value, &rules);
            let error = state.entry.shown(&rules);
            (error.is_some(), state.reported.as_ref() == error)
        });
        let control = Rc::new(Control {
            state: state.clone(),
            input: input.clone(),
            value: self.value,
            rules,
            increment: self.increment,
            on_change: self.on_change.take(),
        });
        if !reported {
            // A rejection new props start, change or end.
            let control = control.clone();
            window.defer(cx, move |window, cx| control.report(window, cx));
        }

        if input.is_focused(window) && !disabled {
            self.field.placeholder = translate(
                cx,
                match format {
                    HourFormat::TwelveHour => "@astryx.dateTimeInput.timeHint12h",
                    HourFormat::TwentyFourHour => "@astryx.dateTimeInput.timeHint24h",
                },
                &[],
            );
        } else if self.field.placeholder.is_empty() {
            self.field.placeholder = translate(cx, "@astryx.timeInput.placeholder", &[]);
        }

        // The field's own message replaces the caller's status, unless that
        // is an error with a message or the caller has yet to hear of it.
        let message = error.then(|| translate(cx, "@astryx.timeInput.invalidTime", &[]));
        let caller_words = self.field.status.as_ref().is_some_and(|status| {
            status.status_type() == InputStatusType::Error && status.message_text().is_some()
        });
        let shows_own = member.is_none() && !caller_words && (reported || !hears_errors);
        if let Some(message) = message.clone().filter(|_| shows_own) {
            self.field.status = Some(InputStatus::error(message));
        }
        // What no status says out loud.
        let unsaid = message.filter(|_| {
            if caller_words {
                !hears_errors
            } else {
                member.is_some()
            }
        });

        let base = cx.tokens();
        let f = &self.field;
        let props = f.theme_props();
        let scoped = scoped_tokens(&base, Component::TimeInput, &props, cx);
        let t: &Tokens = &scoped.clone().unwrap_or_else(|| base.clone());
        let icons = cx.theme().astryx().icons;
        let themed = base.component(Component::TimeInput, &props);

        let text = state.read(cx).entry.pending().cloned().unwrap_or_else(|| {
            self.value
                .map(|time| control.write(time))
                .unwrap_or_default()
        });
        let text_color = if error {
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
                let control = control.clone();
                move |window: &mut Window, cx: &mut App| control.commit(false, window, cx)
            })),
            focus: self.on_focus.take(),
            blur: Some(Rc::new({
                let (control, then) = (control.clone(), self.on_blur.take());
                move |window: &mut Window, cx: &mut App| {
                    control.state.update(cx, |state, _| state.stepped = None);
                    control.commit(true, window, cx);
                    if let Some(then) = &then {
                        then(window, cx);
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

        let status = f.status_type();
        let focus_shown = shows_focus(&input, disabled, window);
        let mut frame = FieldFrame::new(t, &themed, status, focus_shown, disabled);
        if let Some(member) = member
            && themed.edges(Property::BorderRadius).is_none()
        {
            frame.corners = member.corners(t.radius.element);
        }
        let border_width = frame.border_width;
        let [pad_start, pad_end] = super::themed_padding_inline(&themed).unwrap_or([t.space.s2; 2]);
        let height = f
            .size
            .element(t)
            .max(t.text.body.line_height() + 2.0 * border_width);
        let group = hover_group("time-input", &id);
        let rem = f32::from(window.rem_size());

        let clear = (self.has_clear && self.value.is_some() && !disabled).then(|| {
            let label = translate(
                cx,
                "@astryx.timeInput.clearLabel",
                &[("label", f.label.as_ref().into())],
            );
            let control = control.clone();
            clear_button(
                named("clear"),
                label,
                move |window, cx| control.clear(window, cx),
                t,
                window,
                cx,
            )
        });
        // A group's status shows under the group.
        let trailing_status = status
            .filter(|_| member.is_none() && self.status_variant != FieldStatusVariant::Detached)
            .map(|status| {
                let icon = status_icon(status, t, icons, 20.0, disabled);
                match f.status.as_ref().and_then(InputStatus::message_text) {
                    Some(message) if self.status_variant == FieldStatusVariant::Tooltip => {
                        Tooltip::new(named("status-tooltip"), icon)
                            .content(message.clone())
                            .into_any_element()
                    }
                    _ => icon.into_any_element(),
                }
            });

        let element = div()
            .id(id.clone())
            .group(group.clone())
            .relative()
            .flex()
            .items_center()
            .gap(px(t.space.s2))
            .h(px(height))
            .min_w(px(MIN_WIDTH))
            .when_some(member, |this, member| {
                member.place(this, border_width, true)
            })
            .pl(px(border_width + pad_start))
            .pr(px(border_width + pad_end))
            .font_stack(cx.theme().body_font())
            .map(|this| control_type(this, &t.text.body))
            .text_color(t.color.text_primary.hsla())
            .when(!disabled, |this| {
                let (up, down, input) = (control.clone(), control.clone(), input.clone());
                // Ahead of the engine, which would move the caret.
                this.capture_action(move |_: &MoveUp, window, cx| {
                    cx.stop_propagation();
                    up.step(1, window, cx);
                })
                .capture_action(move |_: &MoveDown, window, cx| {
                    cx.stop_propagation();
                    down.step(-1, window, cx);
                })
                .on_click(move |_, window, cx| window.focus(&input, cx))
            })
            .child(frame.render(t, group))
            .child(
                div()
                    .flex_none()
                    .when(disabled, |this| this.opacity(0.5))
                    .child(icon(
                        Glyph::Clock.of(icons),
                        rem,
                        t.color.icon_secondary.hsla(),
                    )),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_color(text_color.hsla())
                    .child(Input::new(&editor)),
            )
            .when(self.loading, |this| {
                this.child(
                    div()
                        .flex_none()
                        .when(disabled, |this| this.opacity(0.5))
                        .child(
                            Spinner::new(named("spinner"))
                                .size(SpinnerSize::Sm)
                                .decorative(),
                        ),
                )
            })
            .children(clear)
            .children(trailing_status)
            .children(unsaid.map(|message| announcement(named("rejection"), message)))
            .children(
                state
                    .read(cx)
                    .stepped
                    .clone()
                    .map(|time| announcement(named("stepped"), time)),
            );
        let element = scope(scoped, element);
        let element = match self.disabled_message.clone().filter(|_| disabled) {
            Some(message) => Tooltip::new(named("disabled-message"), element)
                .content(message)
                .trigger_style(match member {
                    Some(_) => StyleRefinement::default().flex_col().flex_1().min_w_0(),
                    None => StyleRefinement::default().flex_col(),
                })
                .into_any_element(),
            None => element.into_any_element(),
        };
        // In a group, the group's field draws the label and status.
        if member.is_some() {
            return element;
        }
        self.field
            .wrap(element, self.status_variant, t, cx)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_input_builder() {
        let (from, to) = (Time::constant(9, 0, 0, 0), Time::constant(17, 0, 0, 0));
        let input = TimeInput::new("start", "Start time");
        assert_eq!((input.increment, input.hour_format), (1, None));
        let input = input
            .value(from)
            .on_change(|_, _, _| {})
            .on_entry_error_change(|_, _, _| {})
            .on_focus(|_, _| {})
            .on_blur(|_, _| {})
            .entry_error_behavior(EntryErrorBehavior::BlurOrEnter)
            .min(from)
            .max(to)
            .hour_format(HourFormat::TwentyFourHour)
            .has_seconds(true)
            .increment(15)
            .has_clear(true)
            .loading(true)
            .status(InputStatus::warning("Early"))
            .status_variant(FieldStatusVariant::Tooltip)
            .disabled_message("Locked")
            .placeholder("Any time")
            .description("When it starts")
            .label_tooltip("Help")
            .size(ElementSize::Sm)
            .disabled(true)
            .optional(true)
            .required(true)
            .width(px(200.0))
            .label_hidden(true)
            .autofocus(true);
        assert_eq!(input.value, Some(from));
        assert_eq!((input.min, input.max), (Some(from), Some(to)));
        assert!(input.on_change.is_some() && input.on_entry_error_change.is_some());
        assert!(input.on_focus.is_some() && input.on_blur.is_some());
        assert_eq!(
            input.entry_error_behavior,
            Some(EntryErrorBehavior::BlurOrEnter)
        );
        assert_eq!(input.hour_format, Some(HourFormat::TwentyFourHour));
        assert_eq!(input.increment, 15);
        assert!(input.has_seconds && input.has_clear && input.loading);
        assert_eq!(input.status_variant, FieldStatusVariant::Tooltip);
        assert_eq!(input.disabled_message.as_deref(), Some("Locked"));
        let f = &input.field;
        assert_eq!(f.placeholder.as_ref(), "Any time");
        assert_eq!(f.size, ElementSize::Sm);
        assert!(f.disabled && f.optional && f.required && f.label_hidden && f.autofocus);
        assert_eq!(f.width, Some(px(200.0)));
    }

    #[test]
    fn steps_go_around_midnight_and_keep_the_seconds() {
        let time = Time::constant(23, 50, 12, 0);
        assert_eq!(stepped(time, 15), Time::constant(0, 5, 12, 0));
        assert_eq!(stepped(Time::midnight(), -1), Time::constant(23, 59, 0, 0));
        assert_eq!(stepped(time, 0), time);
        assert_eq!(stepped(time, -2 * DAY_MINUTES), time);
    }
}
