//! Astryx's `DateTimeInput` as a mouse and keyboard use it
//! (`PointerDateTimeField`): a typed date with a calendar under it beside a
//! typed time, with a list of preset times if asked for, in one field.

use std::{rc::Rc, sync::Arc};

use asterism_tokens::{Component, Property, Tokens};
use gpui::{
    Action, App, Context, ElementId, Entity, FocusHandle, Focusable as _, InteractiveElement as _,
    IntoElement, KeyBinding, ParentElement as _, RenderOnce, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window,
    base::{
        Popup,
        input::{Enter, Escape, Input, InputState, MoveDown, MoveEnd, MoveHome, MoveUp},
    },
    prelude::FluentBuilder as _,
    px,
};

use crate::mirror::{Div, div};
use jiff::civil::{Date, DateTime, Time, Weekday};

use super::{
    AstryxValue as _, Calendar, CalendarHandle, CalendarValue, DateInputFormat, ElementSize,
    EntryErrorBehavior, InputStatus, InputStatusType, PopoverAlignment, PopoverPlacement, Spinner,
    SpinnerSize, ThemedBox,
    calendar_popup::CalendarPopup,
    copied::{announcement, announcement_as},
    date_entry::{Commit, DateEntry, EntryRules},
    date_grid::DateConstraints,
    date_input::{rejection_message, text_field},
    date_parse::DateInputEntryError,
    field::{FieldStatusVariant, LabelPress, clear_button},
    focus::hover_group,
    form_layout::current_form,
    icon::Glyph,
    popover::anchor,
    selector_field::open_state_icon,
    text_field::{
        EditorSlot, EngineConfig, FieldFrame, FieldProps, Handlers, Sync, control_type,
        editor_style,
    },
    time_entry::{TimeEntry, TimeRules},
    time_input::stepped,
    time_options::{Move, TimeOptions, times},
    time_parse::{HourFormat, read, without_seconds},
};
use crate::{
    AsterismStyled as _, clock,
    datetime::{clock_time, counts_twelve_hours},
    i18n::{self, translate},
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _},
};

const TIME_CONTEXT: &str = "DateTimeInputTime";

/// The width under which a segment takes a row of its own
/// (`HORIZONTAL_SEGMENT_BASIS` in Astryx's `DateTimeInput.tsx`).
const SEGMENT_BASIS: f32 = 196.0;

/// How the field writes its date.
const FORMAT: DateInputFormat = DateInputFormat::DateLong;

/// Opens the list of times and leaves focus in the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Action)]
#[action(namespace = astryx_date_time_input, no_json)]
struct OpenTimes;

pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("alt-down", OpenTimes, Some(TIME_CONTEXT))]);
}

type ValueHandler = Rc<dyn Fn(&Option<DateTime>, &mut Window, &mut App)>;
type EntryErrorHandler = Rc<dyn Fn(&Option<DateInputEntryError>, &mut Window, &mut App)>;

/// A field for a date and a time of day, side by side under one label, as
/// Astryx's `DateTimeInput`. The time goes under the date where the two do
/// not fit.
///
/// Controlled: store what `on_change` reports and pass it back through
/// [`DateTimeInput::value`]. The date is typed or picked as in a
/// [`DateInput`](crate::DateInput), and the time typed or stepped with Up
/// and Down as in a [`TimeInput`](crate::TimeInput).
///
/// The value always has both parts. A date entered first takes the time it
/// is, a time entered without a date is not reported, emptying the date
/// reports `None`, and an emptied time comes back.
///
/// ```no_run
/// # use gpui_asterism::*;
/// # let meeting: Option<DateTime> = None;
/// DateTimeInput::new("meeting", "Meeting")
///     .value(meeting)
///     .min(DateTime::constant(2026, 1, 5, 9, 0, 0, 0))
///     .time_option_interval(30)
///     .on_change(|meeting, _, _| println!("{meeting:?}"));
/// ```
#[derive(IntoElement)]
pub struct DateTimeInput {
    field: FieldProps,
    value: Option<DateTime>,
    on_change: Option<ValueHandler>,
    on_entry_error_change: Option<EntryErrorHandler>,
    entry_error_behavior: Option<EntryErrorBehavior>,
    min: Option<DateTime>,
    max: Option<DateTime>,
    constraints: DateConstraints,
    months: u8,
    week_start: Weekday,
    hour_format: Option<HourFormat>,
    has_seconds: bool,
    time_increment: u32,
    time_option_interval: Option<u32>,
    time_label: Option<SharedString>,
    time_placeholder: Option<SharedString>,
    has_clear: bool,
    loading: bool,
    disabled_message: Option<SharedString>,
}

impl DateTimeInput {
    /// A date and time field; `label` is shown above it and names it.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            field: FieldProps::new(id.into(), label.into()),
            value: None,
            on_change: None,
            on_entry_error_change: None,
            entry_error_behavior: None,
            min: None,
            max: None,
            constraints: DateConstraints::default(),
            months: 1,
            week_start: Weekday::Sunday,
            hour_format: None,
            has_seconds: false,
            time_increment: 1,
            time_option_interval: None,
            time_label: None,
            time_placeholder: None,
            has_clear: false,
            loading: false,
            disabled_message: None,
        }
    }

    /// The date and time in the field; `None` leaves it empty.
    #[must_use]
    pub fn value(mut self, value: impl Into<Option<DateTime>>) -> Self {
        self.value = value.into();
        self
    }

    /// Called with the date and time after either changes, or `None` when
    /// the field is cleared. Not called when setting [`value`](Self::value).
    #[must_use]
    pub fn on_change(
        mut self,
        handler: impl Fn(&Option<DateTime>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// The first date and time the field takes. Its time bounds the times of
    /// its own date only. A new date keeps the time in the field, moved into
    /// the bounds.
    #[must_use]
    pub fn min(mut self, min: impl Into<Option<DateTime>>) -> Self {
        self.min = min.into();
        self
    }

    /// The last date and time the field takes, as [`min`](Self::min).
    #[must_use]
    pub fn max(mut self, max: impl Into<Option<DateTime>>) -> Self {
        self.max = max.into();
        self
    }

    /// Refuses the dates `accepts` returns false for, such as weekends.
    /// Every constraint added must accept a date.
    #[must_use]
    pub fn date_constraint(mut self, accepts: impl Fn(&Date) -> bool + 'static) -> Self {
        self.constraints.tests.push(Rc::new(accepts));
        self
    }

    /// How many months the calendar shows side by side, 1 (the default)
    /// or 2.
    #[must_use]
    pub fn months(mut self, months: u8) -> Self {
        self.months = months;
        self
    }

    /// The day the calendar's weeks start on, Sunday by default.
    #[must_use]
    pub fn week_starts_on(mut self, day: Weekday) -> Self {
        self.week_start = day;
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

    /// The minutes Up and Down step the time by, 1 by default.
    #[must_use]
    pub fn time_increment(mut self, minutes: u32) -> Self {
        self.time_increment = minutes;
        self
    }

    /// Lists a time every so many `minutes`, such as 15 or 60, under the
    /// time. Pressing the time or Alt+Down opens the list and leaves focus
    /// in the text; other times can still be typed.
    #[must_use]
    pub fn time_option_interval(mut self, minutes: u32) -> Self {
        self.time_option_interval = Some(minutes);
        self
    }

    /// The time's accessible name, "{label} time" by default.
    #[must_use]
    pub fn time_label(mut self, label: impl Into<SharedString>) -> Self {
        self.time_label = Some(label.into());
        self
    }

    /// Text shown while there is no date, "Select a date" by default.
    #[must_use]
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.field.placeholder = placeholder.into();
        self
    }

    /// Text shown while there is no time, "Select a time" by default. The
    /// time shows an example instead while it has focus.
    #[must_use]
    pub fn time_placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.time_placeholder = Some(placeholder.into());
        self
    }

    /// Show a clear (×) button after the date while the field holds a value
    /// and is editable. It reports `None` through
    /// [`on_change`](Self::on_change) and focuses the date.
    #[must_use]
    pub fn has_clear(mut self, has_clear: bool) -> Self {
        self.has_clear = has_clear;
        self
    }

    /// Show a spinner, dim both parts and refuse edits and picks.
    #[must_use]
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// Called each time the rejection of the typed date changes, with `None`
    /// when it ends. With it, a [`status`](Self::status) that is an error
    /// with a message shows in place of the field's own message, so the app
    /// can word the rejection. A rejected time is not reported.
    #[must_use]
    pub fn on_entry_error_change(
        mut self,
        handler: impl Fn(&Option<DateInputEntryError>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_entry_error_change = Some(Rc::new(handler));
        self
    }

    /// When the field shows its rejection of a complete date or time: as
    /// soon as it is typed, or on Enter or blur. By default as the
    /// [`FormLayout`](crate::FormLayout) around it says, else at once. Other
    /// text always waits for Enter or blur.
    #[must_use]
    pub fn entry_error_behavior(mut self, behavior: EntryErrorBehavior) -> Self {
        self.entry_error_behavior = Some(behavior);
        self
    }

    /// Why a disabled field is disabled, shown in a tooltip when the pointer
    /// is over it.
    #[must_use]
    pub fn disabled_message(mut self, message: impl Into<SharedString>) -> Self {
        self.disabled_message = Some(message.into());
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

    /// Dim the field and refuse edits and picks. It keeps its place in the
    /// Tab order.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.field.disabled = disabled;
        self
    }

    /// Mark the label " ∙ Optional". Takes precedence over
    /// [`DateTimeInput::required`].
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

    /// A validation status, its message in a box under the field. A
    /// rejection the field shows replaces it, except as
    /// [`on_entry_error_change`](Self::on_entry_error_change) says; an error
    /// with a message also stays over a rejected time.
    #[must_use]
    pub fn status(mut self, status: InputStatus) -> Self {
        self.field.status = Some(status);
        self
    }

    /// The width of the whole field: label, controls and status together.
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
}

/// What the field remembers across frames.
struct FieldState {
    date: DateEntry,
    time: TimeEntry,
    /// The time last stepped to, which assistive technology would not hear
    /// from the text alone.
    stepped: Option<SharedString>,
    /// The last rejection reported to `on_entry_error_change`.
    reported: Option<DateInputEntryError>,
    on_error: Option<EntryErrorHandler>,
    calendar: CalendarHandle,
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
            date: DateEntry::default(),
            time: TimeEntry::default(),
            stepped: None,
            reported: None,
            on_error: None,
            calendar: CalendarHandle::new(),
            _release: release,
        }
    }
}

/// `time` on `date`, moved into the bounds.
fn on_date(date: Date, time: Time, min: Option<DateTime>, max: Option<DateTime>) -> DateTime {
    let at = date.to_datetime(time);
    let at = min
        .filter(|min| min.date() == date)
        .map_or(at, |min| at.max(min));
    max.filter(|max| max.date() == date)
        .map_or(at, |max| at.min(max))
}

/// One render's props, which the field's event handlers act on.
struct Control {
    state: Entity<FieldState>,
    popup: CalendarPopup,
    times: TimeOptions,
    date_input: FocusHandle,
    time_input: FocusHandle,
    value: Option<DateTime>,
    min: Option<DateTime>,
    max: Option<DateTime>,
    date_rules: EntryRules,
    time_rules: TimeRules,
    increment: u32,
    /// A disabled or busy field.
    locked: bool,
    on_change: Option<ValueHandler>,
}

impl Control {
    fn date(&self) -> Option<Date> {
        self.value.map(DateTime::date)
    }

    fn time(&self) -> Option<Time> {
        self.value.map(DateTime::time)
    }

    fn write(&self, time: Time) -> SharedString {
        let TimeRules {
            locale,
            format,
            seconds,
            ..
        } = &self.time_rules;
        clock_time(time, locale, *format == HourFormat::TwelveHour, *seconds).into()
    }

    fn change(&self, value: Option<DateTime>, window: &mut Window, cx: &mut App) {
        if !self.locked
            && let Some(handler) = &self.on_change
        {
            handler(&value, window, cx);
        }
    }

    fn change_date(&self, date: Date, window: &mut Window, cx: &mut App) {
        let time = self.time().unwrap_or_else(|| {
            let now = clock::wall(cx).time();
            let second = if self.time_rules.seconds {
                now.second()
            } else {
                0
            };
            Time::constant(now.hour(), now.minute(), second, 0)
        });
        let at = on_date(date, time, self.min, self.max);
        self.change(Some(at), window, cx);
    }

    /// Reports a new time. Without a date there is no value to report, and
    /// an emptied time leaves the value: it is never half cleared.
    fn change_time(&self, time: Option<Time>, window: &mut Window, cx: &mut App) {
        if let (Some(date), Some(time)) = (self.date(), time) {
            self.change(Some(date.to_datetime(time)), window, cx);
        }
    }

    /// Tells the caller about a rejected date that changed.
    fn report(&self, window: &mut Window, cx: &mut App) {
        let (error, handler) = self.state.update(cx, |state, cx| {
            cx.notify();
            let error = state.date.shown(&self.date_rules);
            let changed = state.reported != error;
            state.reported.clone_from(&error);
            (error, state.on_error.clone().filter(|_| changed))
        });
        if let Some(handler) = handler {
            handler(&error, window, cx);
        }
    }

    fn edit_date(&self, text: &SharedString, window: &mut Window, cx: &mut App) {
        let date = self.state.update(cx, |state, _| {
            if state.date.pending() == Some(text) {
                return None;
            }
            state.date.edit(text, self.date(), &self.date_rules)
        });
        self.report(window, cx);
        if let Some(date) = date {
            self.change_date(date, window, cx);
            if self.popup.is_open(cx) {
                let calendar = self.state.read(cx).calendar.clone();
                calendar.navigate_to(date, window, cx);
            }
        }
    }

    /// Commits the typed date, on Enter or blur.
    fn commit_date(&self, window: &mut Window, cx: &mut App) {
        let commit = self.state.update(cx, |state, _| {
            state.date.commit(self.date(), &self.date_rules)
        });
        match commit {
            Commit::Done(Some(date)) => self.change_date(date, window, cx),
            Commit::Cleared if self.value.is_some() => self.change(None, window, cx),
            _ => {}
        }
        self.report(window, cx);
    }

    fn pick_date(&self, date: Date, window: &mut Window, cx: &mut App) {
        // A calendar left open can outlive an enabled field.
        if self.locked {
            self.popup.close(window, cx);
            return;
        }
        self.change_date(date, window, cx);
        self.state.update(cx, |state, _| state.date.reset());
        self.report(window, cx);
        self.popup.close(window, cx);
    }

    fn edit_time(&self, text: &SharedString, window: &mut Window, cx: &mut App) {
        if self.locked || self.state.read(cx).time.pending() == Some(text) {
            return;
        }
        let time = self.state.update(cx, |state, cx| {
            cx.notify();
            state.stepped = None;
            state.time.edit(text, self.time(), &self.time_rules)
        });
        if let Some(typed) = self.typed_time(cx) {
            self.times.follow(typed, cx);
        }
        self.change_time(time, window, cx);
    }

    /// The time the typed text names, in bounds or not.
    fn typed_time(&self, cx: &App) -> Option<Time> {
        let TimeRules {
            locale, seconds, ..
        } = &self.time_rules;
        let text = self.state.read(cx).time.pending()?;
        read(text, locale, *seconds)
    }

    /// Commits the typed time, on Enter or blur.
    fn commit_time(&self, blur: bool, window: &mut Window, cx: &mut App) {
        let time = self.state.update(cx, |state, cx| {
            cx.notify();
            state.time.commit(blur, self.time(), &self.time_rules)
        });
        self.change_time(time.flatten(), window, cx);
    }

    /// Steps the time up or down, unless that leaves the bounds.
    fn step(&self, direction: i64, window: &mut Window, cx: &mut App) {
        let Some(from) = self.time() else {
            return;
        };
        let mut to = stepped(from, direction * i64::from(self.increment));
        if !self.time_rules.seconds {
            to = without_seconds(to);
        }
        if !self.time_rules.allows(to) {
            return;
        }
        let text = self.write(to);
        self.state.update(cx, |state, cx| {
            state.stepped = Some(text);
            cx.notify();
        });
        self.change_time(Some(to), window, cx);
    }

    /// Takes a time from the list, or one typed while it is open.
    fn pick_time(&self, time: Time, window: &mut Window, cx: &mut App) {
        if self.locked || !self.time_rules.allows(time) {
            return;
        }
        self.state.update(cx, |state, cx| {
            state.time.reset();
            cx.notify();
        });
        if Some(time) != self.shown_time() {
            self.change_time(Some(time), window, cx);
        }
        self.times.close(cx);
        window.focus(&self.time_input, cx);
    }

    /// Enter while the list is open: the typed time, which the highlight
    /// only comes close to, else the highlighted one.
    fn pick_active(&self, window: &mut Window, cx: &mut App) {
        let typed = self.typed_time(cx).filter(|_| self.times.follows_text(cx));
        if let Some(time) = typed.or_else(|| self.times.active(cx)) {
            self.pick_time(time, window, cx);
        }
    }

    /// The value's time as the field shows it, which can leave out seconds.
    fn shown_time(&self) -> Option<Time> {
        shown_time(self.value, self.time_rules.seconds)
    }

    fn clear(&self, window: &mut Window, cx: &mut App) {
        self.change(None, window, cx);
        window.focus(&self.date_input, cx);
    }
}

fn shown_time(value: Option<DateTime>, seconds: bool) -> Option<Time> {
    let time = value?.time();
    Some(if seconds { time } else { without_seconds(time) })
}

/// The bordered box of the date or the time (`inputWrapperStyles`).
struct Segment {
    target: Component,
    size: ElementSize,
    status: Option<InputStatusType>,
    focused: bool,
    locked: bool,
}

impl Segment {
    /// The box, and the tokens its theme rules set for what it holds.
    fn render(self, id: &ElementId, base: &Rc<Tokens>, cx: &App) -> (Div, Option<Rc<Tokens>>) {
        let mut props = vec![("size", self.size.astryx_name())];
        if let Some(status) = self.status {
            props.push(("status", status.astryx_name()));
        }
        let scoped = scoped_tokens(base, self.target, &props, cx);
        let t: &Tokens = scoped.as_ref().unwrap_or(base);
        let themed = base.component(self.target, &props);
        let mut frame = FieldFrame::new(t, &themed, self.status, self.focused, self.locked);
        if self.locked {
            frame = frame.without_hover();
        }
        let border_width = frame.border_width;
        let [pad_start, pad_end] = super::themed_padding_inline(&themed).unwrap_or([t.space.s2; 2]);
        let height = self
            .size
            .element(t)
            .max(t.text.body.line_height() + 2.0 * border_width);
        let group = hover_group("date-time-input", id);
        let segment = div()
            .group(group.clone())
            .relative()
            .flex()
            .items_center()
            .gap(px(t.space.s2))
            .w_full()
            .h(px(height))
            .pl(px(border_width + pad_start))
            .pr(px(border_width + pad_end))
            .font_stack(cx.theme().body_font())
            .map(|this| control_type(this, &t.text.body))
            .text_color(t.color.text_primary.hsla())
            .child(frame.render(t, group));
        (segment, scoped)
    }
}

impl RenderOnce for DateTimeInput {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.field.inherit_size(cx);
        let id = self.field.id.clone();
        let named = |name: &'static str| ElementId::NamedChild(Arc::new(id.clone()), name.into());
        let disabled = self.field.disabled;
        let locked = disabled || self.loading;
        let locale = i18n::locale(cx).to_owned();
        let format = self.hour_format.unwrap_or(if counts_twelve_hours(&locale) {
            HourFormat::TwelveHour
        } else {
            HourFormat::TwentyFourHour
        });
        let behavior = self
            .entry_error_behavior
            .or(current_form(cx).default_entry_error_behavior)
            .unwrap_or_default();
        self.constraints.min = self.min.map(DateTime::date);
        self.constraints.max = self.max.map(DateTime::date);
        let date_rules = EntryRules {
            locale: locale.clone(),
            today: clock::today(cx),
            constraints: self.constraints.clone(),
            behavior,
            locked,
        };
        let on_this_date = |bound: Option<DateTime>| {
            bound
                .filter(|bound| Some(bound.date()) == self.value.map(DateTime::date))
                .map(DateTime::time)
        };
        let time_rules = TimeRules {
            locale,
            format,
            seconds: self.has_seconds,
            min: on_this_date(self.min),
            max: on_this_date(self.max),
            behavior,
            disabled: false,
            loading: locked,
        };

        let state = window.use_keyed_state(named("state"), cx, FieldState::new);
        let traits = self.field.traits;
        let date_slot = window.use_keyed_state(named("date-editor"), cx, move |window, cx| {
            EditorSlot::<InputState>::new(traits, window, cx)
        });
        let time_slot = window.use_keyed_state(named("time-editor"), cx, move |window, cx| {
            EditorSlot::<InputState>::new(traits, window, cx)
        });
        let date_input = date_slot.read(cx).editor.read(cx).focus_handle(cx);
        let time_input = time_slot.read(cx).editor.read(cx).focus_handle(cx);
        let hears_errors = self.on_entry_error_change.is_some();
        let (date_error, time_error, reported) = state.update(cx, |state, _| {
            state.on_error = self.on_entry_error_change.take();
            state.date.sync(self.value.map(DateTime::date), &date_rules);
            state.time.sync(self.value.map(DateTime::time), &time_rules);
            let error = state.date.shown(&date_rules);
            let reported = state.reported == error;
            (error, state.time.shown(&time_rules).is_some(), reported)
        });
        let popup = CalendarPopup::new(&id, date_input.clone(), locked, window, cx);
        let options = self
            .time_option_interval
            .filter(|_| !locked)
            .map(|interval| times(interval, |time| time_rules.allows(time)))
            .unwrap_or_default();
        let selected = shown_time(self.value, self.has_seconds);
        let control = Rc::new(Control {
            state: state.clone(),
            popup,
            times: TimeOptions::new(&id, options, selected, window, cx),
            date_input,
            time_input,
            value: self.value,
            min: self.min,
            max: self.max,
            date_rules,
            time_rules,
            increment: self.time_increment,
            locked,
            on_change: self.on_change.take(),
        });
        if !reported {
            // A rejection new props start, change or end.
            let control = control.clone();
            window.defer(cx, move |window, cx| control.report(window, cx));
        }

        // A rejected date comes before a rejected time, and either replaces
        // the caller's status, unless the caller words it or has yet to hear
        // of it.
        let status = self.field.status.take();
        let worded = status.as_ref().is_some_and(|status| {
            status.status_type() == InputStatusType::Error && status.message_text().is_some()
        });
        let own_date = date_error
            .as_ref()
            .filter(|_| !(hears_errors && (!reported || worded)))
            .map(|error| {
                let message = rejection_message(error, &control.date_rules, FORMAT, cx);
                InputStatus::error(message)
            });
        let invalid_time = translate(cx, "@astryx.timeInput.invalidTime", &[]);
        let own_time = (time_error && date_error.is_none() && !worded)
            .then(|| InputStatus::error(invalid_time.clone()));
        let date_status = own_date.or_else(|| status.clone());
        let time_status = own_time.or(status);
        self.field.status = if date_error.is_some() {
            date_status.clone()
        } else {
            time_status.clone()
        };
        // A rejected time under another message.
        let unsaid = (time_error && (date_error.is_some() || worded)).then_some(invalid_time);

        let base = cx.tokens();
        let props = self.field.theme_props();
        let scoped = scoped_tokens(&base, Component::DateTimeInput, &props, cx);
        let t = scoped.clone().unwrap_or_else(|| base.clone());
        let themed = base.component(Component::DateTimeInput, &props);
        let row = ThemedBox::new(&themed, 0.0, t.color.text_primary, window);

        let date = self.date_segment(
            &control,
            date_error.is_some(),
            date_status,
            &t,
            &date_slot,
            window,
            cx,
        );
        let time = self.time_segment(
            &control,
            time_error,
            time_status,
            unsaid,
            &t,
            &time_slot,
            window,
            cx,
        );
        let element = div()
            .map(|this| row.apply(this))
            .when_some(
                themed.color(Property::BackgroundColor, t.color.text_primary),
                |this, fill| this.bg(fill.hsla()),
            )
            .flex()
            .flex_wrap()
            .gap(px(t.space.s2))
            .w_full()
            .child(date)
            .child(time);
        let element = scope(scoped, element);
        // Astryx's label points at the date.
        let label_press =
            LabelPress::focus(control.date_input.clone()).opens(control.popup.is_open(cx), {
                let popup = control.popup.clone();
                move |_, cx| popup.open(cx)
            });
        let reason = self.disabled_message.take();
        let element = self
            .field
            .explain_editor(element, reason, None, self.loading, window, cx);
        self.field.wrap(
            element,
            label_press,
            FieldStatusVariant::Detached,
            &t,
            window,
            cx,
        )
    }
}

impl DateTimeInput {
    /// The date's box, over its calendar.
    fn date_segment(
        &self,
        control: &Rc<Control>,
        rejected: bool,
        status: Option<InputStatus>,
        base: &Rc<Tokens>,
        slot: &Entity<EditorSlot<InputState>>,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement + use<> {
        let id = ElementId::NamedChild(Arc::new(self.field.id.clone()), "date".into());
        let named = |name: &'static str| ElementId::NamedChild(Arc::new(id.clone()), name.into());
        let (state, popup, locked) = (&control.state, &control.popup, control.locked);
        let open = popup.is_open(cx);
        let input = control.date_input.clone();
        let (segment, scoped) = Segment {
            target: Component::DateTimeInputDateSegment,
            size: self.field.size,
            status: status.as_ref().map(InputStatus::status_type),
            focused: popup.field_focused(window, cx),
            locked,
        }
        .render(&id, base, cx);
        let t: &Tokens = scoped.as_ref().unwrap_or(base);

        let placeholder = if self.field.placeholder.is_empty() {
            translate(cx, "@astryx.dateTimeInput.placeholder", &[])
        } else {
            self.field.placeholder.clone()
        };
        let text = state.read(cx).date.pending().cloned().unwrap_or_else(|| {
            control
                .date()
                .map(|date| FORMAT.write(date, &control.date_rules.locale))
                .unwrap_or_default()
        });
        let handlers = Handlers {
            change: Some(Rc::new({
                let control = control.clone();
                move |text: &SharedString, window: &mut Window, cx: &mut App| {
                    control.edit_date(text, window, cx);
                }
            })),
            enter: Some(Rc::new({
                let control = control.clone();
                move |_: &SharedString, window: &mut Window, cx: &mut App| {
                    control.commit_date(window, cx);
                }
            })),
            focus: Some(Rc::new({
                let state = state.clone();
                move |_: &mut Window, cx: &mut App| {
                    state.update(cx, |state, _| state.date.focused = true);
                }
            })),
            blur: Some(Rc::new({
                let control = control.clone();
                move |window: &mut Window, cx: &mut App| {
                    control
                        .state
                        .update(cx, |state, _| state.date.focused = false);
                    control.commit_date(window, cx);
                }
            })),
        };
        let editor = self.edit(
            slot,
            Text {
                label: self.field.label.clone(),
                placeholder,
                value: text,
                locked,
                popup: Some(popup.is_open(cx)),
                handlers,
            },
            t,
            window,
            cx,
        );

        let place = popup.place(&id, window, cx);
        let toggle = popup.toggle_button(
            &id,
            Component::DateTimeInputToggleIcon,
            true,
            locked,
            t,
            window,
            cx,
        );
        let clear = (self.has_clear && self.value.is_some() && !locked).then(|| {
            let label = translate(
                cx,
                "@astryx.dateInput.clear",
                &[("label", self.field.label.as_ref().into())],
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
        let has_clear = clear.is_some();
        let segment = segment
            .child(toggle)
            .child(
                div()
                    .id(named("text"))
                    .flex_1()
                    .min_w_0()
                    .text_color(text_color(rejected, t))
                    .when(!locked, |this| {
                        let popup = popup.clone();
                        this.on_click(move |_, _, cx| popup.open(cx))
                    })
                    .child(editor),
            )
            .children(clear)
            .when(self.loading, |this| {
                this.child(
                    div().flex_none().opacity(0.5).child(
                        Spinner::new(named("spinner"))
                            .size(SpinnerSize::Sm)
                            .announced(),
                    ),
                )
            })
            .child(place.placed.measure_trigger(open));
        let calendar = open.then(|| {
            Calendar::new(named("calendar"))
                .value(control.date())
                .constraints(self.constraints.clone())
                .months(self.months)
                .week_starts_on(self.week_start)
                .handle(&state.read(cx).calendar)
                .on_change({
                    let control = control.clone();
                    move |value: &CalendarValue, window, cx| {
                        if let Some(date) = value.date() {
                            control.pick_date(date, window, cx);
                        }
                    }
                })
                .into_any_element()
        });
        let anchored = popup.anchored(
            place,
            scope(scoped, segment),
            translate(cx, "@astryx.dateTimeInput.dialogLabel", &[]),
            calendar,
            window,
            cx,
        );
        let last = {
            let input = input.clone();
            move |window: &Window| !(has_clear && input.is_focused(window))
        };
        text_field(&id, popup, input, last, cx)
            .flex_1()
            .flex_basis(px(SEGMENT_BASIS))
            .min_w_0()
            .child(anchored)
    }

    /// The time's box, over its preset times.
    fn time_segment(
        &self,
        control: &Rc<Control>,
        rejected: bool,
        status: Option<InputStatus>,
        unsaid: Option<SharedString>,
        base: &Rc<Tokens>,
        slot: &Entity<EditorSlot<InputState>>,
        window: &mut Window,
        cx: &mut App,
    ) -> impl IntoElement + use<> {
        let id = ElementId::NamedChild(Arc::new(self.field.id.clone()), "time".into());
        let named = |name: &'static str| ElementId::NamedChild(Arc::new(id.clone()), name.into());
        let (state, times, locked) = (&control.state, &control.times, control.locked);
        let open = times.is_open(cx);
        let input = control.time_input.clone();
        let focused = slot.read(cx).has_focus(window, cx);
        let (segment, scoped) = Segment {
            target: Component::DateTimeInputTimeSegment,
            size: self.field.size,
            status: status.as_ref().map(InputStatus::status_type),
            focused,
            locked,
        }
        .render(&id, base, cx);
        let t: &Tokens = scoped.as_ref().unwrap_or(base);

        let label = self.time_label.clone().unwrap_or_else(|| {
            translate(
                cx,
                "@astryx.dateTimeInput.timeSuffix",
                &[("label", self.field.label.as_ref().into())],
            )
        });
        let placeholder = if focused && !locked {
            let hint = match control.time_rules.format {
                HourFormat::TwelveHour => "@astryx.dateTimeInput.timeHint12h",
                HourFormat::TwentyFourHour => "@astryx.dateTimeInput.timeHint24h",
            };
            translate(cx, hint, &[])
        } else {
            self.time_placeholder
                .clone()
                .unwrap_or_else(|| translate(cx, "@astryx.dateTimeInput.timePlaceholder", &[]))
        };
        let text = state.read(cx).time.pending().cloned().unwrap_or_else(|| {
            control
                .time()
                .map(|time| control.write(time))
                .unwrap_or_default()
        });
        let handlers = Handlers {
            change: Some(Rc::new({
                let control = control.clone();
                move |text: &SharedString, window: &mut Window, cx: &mut App| {
                    control.edit_time(text, window, cx);
                }
            })),
            enter: Some(Rc::new({
                let control = control.clone();
                move |_: &SharedString, window: &mut Window, cx: &mut App| {
                    if !control.locked {
                        control.commit_time(false, window, cx);
                    }
                }
            })),
            focus: None,
            blur: Some(Rc::new({
                let control = control.clone();
                move |window: &mut Window, cx: &mut App| {
                    control.times.close(cx);
                    control.state.update(cx, |state, _| state.stepped = None);
                    control.commit_time(true, window, cx);
                }
            })),
        };
        let editor = self.edit(
            slot,
            Text {
                label: label.clone(),
                placeholder,
                value: text,
                locked,
                popup: self.time_option_interval.map(|_| open),
                handlers,
            },
            t,
            window,
            cx,
        );

        let (clock, clock_color) = open_state_icon(
            Component::DateTimeInputClockIcon,
            Glyph::Clock,
            false,
            0.0,
            t,
            window,
            cx,
        );
        let popup_id = named("popover");
        let placed = times.place(&popup_id, window, cx);
        let said = state.read(cx).stepped.clone();
        let told = times.told(cx).map(|time| control.write(time));
        let segment = segment
            .id(named("control"))
            .when(!locked, |this| {
                let (times, input) = (times.clone(), input.clone());
                this.on_click(move |_, window, cx| {
                    window.focus(&input, cx);
                    times.open(cx);
                })
            })
            .child(
                clock
                    .text_color(clock_color.hsla())
                    .when(locked, |this| this.opacity(0.5)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_color(text_color(rejected, t))
                    .child(editor),
            )
            .child(placed.measure_trigger(open))
            .children(unsaid.map(|message| announcement_as(named("rejection"), message, true)))
            .children(said.map(|time| announcement(named("stepped"), time)))
            .children(told.map(|time| announcement(named("option"), time)));

        let pick: Rc<dyn Fn(Time, &mut Window, &mut App)> = Rc::new({
            let control = control.clone();
            move |time, window, cx| control.pick_time(time, window, cx)
        });
        let list = times.surface(
            &popup_id,
            &placed,
            translate(
                cx,
                "@astryx.dateTimeInput.timeOptionsLabel",
                &[("label", label.as_ref().into())],
            ),
            self.field.size,
            |time| control.write(time),
            &pick,
            window,
            cx,
        );
        let anchored = Popup::new(popup_id, scope(scoped, segment))
            .anchor(anchor(PopoverPlacement::Below, PopoverAlignment::Start))
            .offset(px(0.0))
            .w_full()
            .when_some(placed.boundary, Popup::boundary)
            .when_some(list, Popup::content);
        div()
            .id(id)
            .key_context(TIME_CONTEXT)
            .flex_1()
            .flex_basis(px(SEGMENT_BASIS))
            .min_w_0()
            // The keys come here ahead of the engine, which would move the
            // caret or clear the text.
            .when(open, |this| {
                let go = |to: Move| {
                    let times = times.clone();
                    move |cx: &mut App| {
                        cx.stop_propagation();
                        times.go(to, cx);
                    }
                };
                let (next, previous) = (go(Move::Next), go(Move::Previous));
                let (first, last) = (go(Move::First), go(Move::Last));
                let (control, times) = (control.clone(), times.clone());
                this.capture_action(move |_: &MoveDown, _, cx| next(cx))
                    .capture_action(move |_: &MoveUp, _, cx| previous(cx))
                    .capture_action(move |_: &MoveHome, _, cx| first(cx))
                    .capture_action(move |_: &MoveEnd, _, cx| last(cx))
                    .capture_action(move |_: &Enter, window, cx| {
                        cx.stop_propagation();
                        control.pick_active(window, cx);
                    })
                    .capture_action(move |_: &Escape, _, cx| {
                        cx.stop_propagation();
                        times.close(cx);
                    })
            })
            .when(!open && !locked, |this| {
                let (up, down, times) = (control.clone(), control.clone(), times.clone());
                this.capture_action(move |_: &MoveUp, window, cx| {
                    cx.stop_propagation();
                    up.step(1, window, cx);
                })
                .capture_action(move |_: &MoveDown, window, cx| {
                    cx.stop_propagation();
                    down.step(-1, window, cx);
                })
                .on_action(move |_: &OpenTimes, _, cx| times.open(cx))
            })
            .child(anchored)
    }

    /// Brings an engine up to this render's `text`, and draws it.
    fn edit(
        &self,
        slot: &Entity<EditorSlot<InputState>>,
        text: Text,
        t: &Tokens,
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        let sync = Sync {
            config: EngineConfig {
                placeholder: text.placeholder,
                label: text.label,
                disabled: text.locked,
                read_only: false,
                masked: false,
                rows: 1,
                search: text.popup.map(Some),
                right_to_left: crate::mirror::is_rtl(),
            },
            style: editor_style(t),
            paddings: Default::default(),
            value: text.value,
            handlers: text.handlers,
            traits: self.field.traits,
            autofocus: false,
        };
        slot.update(cx, |slot, cx| slot.sync(sync, window, cx));
        let slot = slot.read(cx);
        slot.with_menu(Input::new(&slot.editor))
    }
}

/// What a segment's engine shows and reports.
struct Text {
    label: SharedString,
    placeholder: SharedString,
    value: SharedString,
    locked: bool,
    /// With a calendar or a list of options, whether it is open.
    popup: Option<bool>,
    handlers: Handlers,
}

fn text_color(rejected: bool, t: &Tokens) -> gpui::Hsla {
    if rejected {
        t.color.text_secondary.hsla()
    } else {
        t.color.text_primary.hsla()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn at(day: i8, hour: i8, minute: i8) -> DateTime {
        DateTime::constant(2026, 1, day, hour, minute, 0, 0)
    }

    #[test]
    fn date_time_input_builder() {
        let input = DateTimeInput::new("meeting", "Meeting");
        assert_eq!(
            (input.time_increment, input.time_option_interval),
            (1, None)
        );
        assert_eq!((input.months, input.hour_format), (1, None));
        let input = input
            .value(at(6, 14, 30))
            .on_change(|_, _, _| {})
            .on_entry_error_change(|_, _, _| {})
            .entry_error_behavior(EntryErrorBehavior::BlurOrEnter)
            .min(at(5, 9, 0))
            .max(at(9, 17, 0))
            .date_constraint(|date| date.weekday() != Weekday::Sunday)
            .months(2)
            .week_starts_on(Weekday::Monday)
            .hour_format(HourFormat::TwentyFourHour)
            .has_seconds(true)
            .time_increment(15)
            .time_option_interval(30)
            .time_label("Starts at")
            .placeholder("Any day")
            .time_placeholder("Any time")
            .has_clear(true)
            .loading(true)
            .status(InputStatus::warning("Early"))
            .disabled_message("Locked")
            .description("When the team meets")
            .label_tooltip("Help")
            .size(ElementSize::Sm)
            .disabled(true)
            .optional(true)
            .required(true)
            .width(px(420.0))
            .label_hidden(true);
        assert_eq!(input.value, Some(at(6, 14, 30)));
        assert_eq!(
            (input.min, input.max),
            (Some(at(5, 9, 0)), Some(at(9, 17, 0)))
        );
        assert_eq!(input.constraints.tests.len(), 1);
        assert!(input.on_change.is_some() && input.on_entry_error_change.is_some());
        assert_eq!(
            input.entry_error_behavior,
            Some(EntryErrorBehavior::BlurOrEnter)
        );
        assert_eq!((input.months, input.week_start), (2, Weekday::Monday));
        assert_eq!(input.hour_format, Some(HourFormat::TwentyFourHour));
        assert_eq!(
            (input.time_increment, input.time_option_interval),
            (15, Some(30))
        );
        assert_eq!(input.time_label.as_deref(), Some("Starts at"));
        assert_eq!(input.time_placeholder.as_deref(), Some("Any time"));
        assert!(input.has_seconds && input.has_clear && input.loading);
        assert_eq!(input.disabled_message.as_deref(), Some("Locked"));
        let f = &input.field;
        assert_eq!(f.placeholder.as_ref(), "Any day");
        assert_eq!(f.size, ElementSize::Sm);
        assert!(f.disabled && f.optional && f.required && f.label_hidden);
        assert_eq!(f.width, Some(px(420.0).into()));
    }

    #[test]
    fn a_new_date_moves_the_time_into_the_bounds_of_its_day() {
        let (min, max) = (Some(at(5, 9, 0)), Some(at(9, 17, 0)));
        for (day, hour, moved) in [
            (5, 8, at(5, 9, 0)),
            (5, 20, at(5, 20, 0)),
            (6, 8, at(6, 8, 0)),
            (9, 8, at(9, 8, 0)),
            (9, 20, at(9, 17, 0)),
        ] {
            let asked = at(day, hour, 0);
            assert_eq!(on_date(asked.date(), asked.time(), min, max), moved);
        }
        let early = at(5, 8, 0);
        assert_eq!(on_date(early.date(), early.time(), None, None), early);
    }
}
