//! Astryx's `DateInput` as a mouse and keyboard use it
//! (`PointerDateField`): a text field that reads typed dates, with a
//! calendar in a popover under it.

use std::{cell::Cell, rc::Rc, sync::Arc};

use astryx_tokens::{Component, Property, Tokens};
use gpui::{
    Action, AnyElement, App, Context, ElementId, Entity, FocusHandle, Focusable as _,
    InteractiveElement as _, IntoElement, KeyBinding, ParentElement as _, RenderOnce, Role,
    SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled as _, Subscription,
    Window,
    base::{
        DeferredPopover, FocusTrapElement as _, GlobalState, Popup,
        actions::Cancel,
        input::{Escape, Input, InputState, MoveDown},
    },
    div,
    prelude::FluentBuilder as _,
    px,
};
use jiff::civil::{Date, Weekday};

use super::{
    Calendar, CalendarHandle, CalendarValue, ElementSize, EntryErrorBehavior, InputStatus,
    InputStatusType, PopoverAlignment, PopoverPlacement, Spinner, SpinnerSize, Tooltip,
    astryx_values,
    copied::announcement,
    date_entry::{Commit, DateEntry, EntryRules},
    date_grid::DateConstraints,
    date_parse::DateInputEntryError,
    drop_shadows,
    field::{FieldStatusVariant, clear_button},
    focus::{ControlFocus, hover_group},
    form_layout::current_form,
    icon::Glyph,
    padding_box,
    popover::{
        FOCUS_IN_FRAMES, Placed, anchor, focus_first_tab_stop, focused_close_button, place, toward,
    },
    selector_field::open_state_icon,
    text_field::{
        EditorSlot, FieldFrame, FieldProps, FocusChangeHandler, Handlers, Sync, control_type,
        editor_style, status_icon,
    },
    tooltip::entrance,
};
use crate::{
    AstryxStyled as _, clock,
    container::{AlignsEdges, publish_scoped},
    datetime::{InstantFormat, shared_date},
    fade,
    i18n::{self, translate},
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _, shadows},
};

const CONTEXT: &str = "DateInput";

/// The control's least width (`sizeStyles` in Astryx's `DateInput.tsx`).
const MIN_WIDTH: f32 = 180.0;

/// Opens the calendar and leaves focus in the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Action)]
#[action(namespace = astryx_date_input, no_json)]
struct OpenCalendar;

/// Moves focus from the field's last control into its open calendar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Action)]
#[action(namespace = astryx_date_input, no_json)]
struct EnterCalendar;

pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("escape", Cancel, Some(CONTEXT)),
        KeyBinding::new("alt-down", OpenCalendar, Some(CONTEXT)),
        KeyBinding::new("tab", EnterCalendar, Some(CONTEXT)),
    ]);
}

/// How a [`DateInput`] writes its date, as [`Timestamp`](crate::Timestamp)
/// writes the same formats.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DateInputFormat {
    /// "Mar 21, 2026".
    Date,
    /// "March 21, 2026".
    #[default]
    DateLong,
    /// "Sat, Mar 21, 2026".
    DateWeekday,
    /// "2026-03-21", in every locale.
    SystemDate,
}

astryx_values!(DateInputFormat {
    Date => "date", DateLong => "date_long", DateWeekday => "date_weekday",
    SystemDate => "system_date",
});

impl DateInputFormat {
    fn write(self, date: Date, locale: &str) -> SharedString {
        let format = match self {
            Self::Date => InstantFormat::Date,
            Self::DateLong => InstantFormat::DateLong,
            Self::DateWeekday => InstantFormat::DateWeekday,
            Self::SystemDate => InstantFormat::SystemDate,
        };
        shared_date(date, format, locale).into()
    }
}

type ValueHandler = Rc<dyn Fn(&Option<Date>, &mut Window, &mut App)>;
type EntryErrorHandler = Rc<dyn Fn(&Option<DateInputEntryError>, &mut Window, &mut App)>;
type Formatter = Rc<dyn Fn(Date) -> SharedString>;

/// A field for a date, typed or picked from a calendar, as Astryx's
/// `DateInput`.
///
/// Controlled: store what `on_change` reports and pass it back through
/// [`DateInput::value`]. A date is read the way the locale writes one (see
/// [`i18n::set_locale`]) and reported as soon as more typing cannot change
/// it, or on Enter or blur. Text the field rejects stays, with a message
/// under it. Clearing the text reports `None`.
///
/// Pressing the text, Down or Alt+Down opens the calendar and leaves focus
/// in the text; the calendar button moves focus into it. Escape, a press
/// outside or focus moving on closes it.
///
/// ```no_run
/// # use gpui_astryx::*;
/// # let due: Option<Date> = None;
/// DateInput::new("due", "Due date")
///     .value(due)
///     .min(Date::constant(2026, 1, 5))
///     .has_clear(true)
///     .on_change(|date, _, _| println!("{date:?}"));
/// ```
#[derive(IntoElement)]
pub struct DateInput {
    field: FieldProps,
    value: Option<Date>,
    on_change: Option<ValueHandler>,
    on_entry_error_change: Option<EntryErrorHandler>,
    on_focus: Option<FocusChangeHandler>,
    on_blur: Option<FocusChangeHandler>,
    entry_error_behavior: Option<EntryErrorBehavior>,
    constraints: DateConstraints,
    format: DateInputFormat,
    format_value: Option<Formatter>,
    months: u8,
    week_start: Weekday,
    has_clear: bool,
    loading: bool,
    status_variant: FieldStatusVariant,
    disabled_message: Option<SharedString>,
}

impl DateInput {
    /// A date field; `label` is shown above it and names it.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            field: FieldProps::new(id.into(), label.into()),
            value: None,
            on_change: None,
            on_entry_error_change: None,
            on_focus: None,
            on_blur: None,
            entry_error_behavior: None,
            constraints: DateConstraints::default(),
            format: DateInputFormat::default(),
            format_value: None,
            months: 1,
            week_start: Weekday::Sunday,
            has_clear: false,
            loading: false,
            status_variant: FieldStatusVariant::default(),
            disabled_message: None,
        }
    }

    /// The date in the field; `None` leaves it empty.
    #[must_use]
    pub fn value(mut self, value: impl Into<Option<Date>>) -> Self {
        self.value = value.into();
        self
    }

    /// Called with the date typed or picked, or `None` when the field is
    /// cleared. Not called when the date is unchanged while typing, or when
    /// setting [`value`](Self::value).
    #[must_use]
    pub fn on_change(
        mut self,
        handler: impl Fn(&Option<Date>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// The first date the field takes.
    #[must_use]
    pub fn min(mut self, min: impl Into<Option<Date>>) -> Self {
        self.constraints.min = min.into();
        self
    }

    /// The last date the field takes.
    #[must_use]
    pub fn max(mut self, max: impl Into<Option<Date>>) -> Self {
        self.constraints.max = max.into();
        self
    }

    /// Refuses the dates `accepts` returns false for, such as weekends.
    /// Every constraint added must accept a date.
    #[must_use]
    pub fn date_constraint(mut self, accepts: impl Fn(&Date) -> bool + 'static) -> Self {
        self.constraints.tests.push(Rc::new(accepts));
        self
    }

    /// How the date is written while no text is being typed.
    #[must_use]
    pub fn format(mut self, format: DateInputFormat) -> Self {
        self.format = format;
        self
    }

    /// Writes the date your own way instead of in a
    /// [`format`](Self::format). An edit of text the field cannot read as a
    /// date is rejected.
    #[must_use]
    pub fn format_value(mut self, format: impl Fn(Date) -> SharedString + 'static) -> Self {
        self.format_value = Some(Rc::new(format));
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

    /// Show a clear (×) button while the field holds a date and is
    /// editable. It reports `None` through [`on_change`](Self::on_change)
    /// and focuses the field.
    #[must_use]
    pub fn has_clear(mut self, has_clear: bool) -> Self {
        self.has_clear = has_clear;
        self
    }

    /// Show a spinner and refuse edits and picks, keeping the full look and
    /// focus.
    #[must_use]
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// Called each time the field's rejection of typed text changes, with
    /// `None` when it ends. With it, a [`status`](Self::status) that is an
    /// error with a message shows in place of the field's own message, so
    /// the app can word the rejection.
    #[must_use]
    pub fn on_entry_error_change(
        mut self,
        handler: impl Fn(&Option<DateInputEntryError>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_entry_error_change = Some(Rc::new(handler));
        self
    }

    /// When the field shows its rejection of a complete date: as soon as it
    /// is typed, or on Enter or blur. By default as the
    /// [`FormLayout`](crate::FormLayout) around it says, else at once. Text
    /// that is no date always waits for Enter or blur.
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

    /// Text shown while the field is empty, "Select a date" by default.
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

    /// Dim the field and refuse edits and picks. It keeps its place in the
    /// Tab order.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.field.disabled = disabled;
        self
    }

    /// Mark the label " ∙ Optional". Takes precedence over
    /// [`DateInput::required`].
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

    /// A validation status. A rejection the field shows replaces it, except
    /// as [`on_entry_error_change`](Self::on_entry_error_change) says.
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
    entry: DateEntry,
    /// The last rejection reported to `on_entry_error_change`.
    reported: Option<DateInputEntryError>,
    on_error: Option<EntryErrorHandler>,
    /// While the calendar is open, what tells the layers around it so.
    open: Option<DeferredPopover>,
    /// Holds the field's controls and its calendar.
    root: FocusHandle,
    toggle: FocusHandle,
    surface: FocusHandle,
    close: FocusHandle,
    /// How many frames tried to move focus from the surface into it.
    focus_tries: Rc<Cell<u8>>,
    calendar: CalendarHandle,
    _subscriptions: [Subscription; 2],
}

impl FieldState {
    fn new(window: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        let root = cx.focus_handle();
        let focus_out = cx.on_focus_out(&root, window, |this, _, window, cx| {
            // A window that loses focus keeps its focused control, and an
            // open calendar.
            let moved_on = window
                .focused(cx)
                .is_some_and(|focused| !this.root.contains(&focused, window));
            if moved_on && this.open.take().is_some() {
                cx.notify();
            }
        });
        // The rejection ends with the field.
        let release = cx.on_release_in(window, |this, window, cx| {
            if this.reported.take().is_some()
                && let Some(handler) = &this.on_error
            {
                handler(&None, window, cx);
            }
        });
        Self {
            entry: DateEntry::default(),
            reported: None,
            on_error: None,
            open: None,
            root,
            toggle: cx.focus_handle(),
            surface: cx.focus_handle(),
            close: cx.focus_handle(),
            focus_tries: Rc::default(),
            calendar: CalendarHandle::new(),
            _subscriptions: [focus_out, release],
        }
    }
}

/// One render's props, which the field's event handlers act on.
struct Control {
    state: Entity<FieldState>,
    input: FocusHandle,
    value: Option<Date>,
    rules: EntryRules,
    disabled: bool,
    on_change: Option<ValueHandler>,
}

impl Control {
    fn change(&self, value: Option<Date>, window: &mut Window, cx: &mut App) {
        if !self.rules.locked
            && let Some(handler) = &self.on_change
        {
            handler(&value, window, cx);
        }
    }

    /// Tells the caller about a rejection that changed.
    fn report(&self, window: &mut Window, cx: &mut App) {
        let (error, handler) = self.state.update(cx, |state, cx| {
            cx.notify();
            let error = state.entry.shown(&self.rules);
            let changed = state.reported != error;
            state.reported.clone_from(&error);
            (error, state.on_error.clone().filter(|_| changed))
        });
        if let Some(handler) = handler {
            handler(&error, window, cx);
        }
    }

    fn edit(&self, text: &SharedString, window: &mut Window, cx: &mut App) {
        let date = self.state.update(cx, |state, _| {
            if state.entry.pending() == Some(text) {
                return None;
            }
            state.entry.edit(text, self.value, &self.rules)
        });
        self.report(window, cx);
        if let Some(date) = date {
            self.change(Some(date), window, cx);
            let state = self.state.read(cx);
            if state.open.is_some() {
                let calendar = state.calendar.clone();
                calendar.navigate_to(date, window, cx);
            }
        }
    }

    /// Commits the typed text, on Enter or blur.
    fn commit(&self, window: &mut Window, cx: &mut App) {
        let commit = self
            .state
            .update(cx, |state, _| state.entry.commit(self.value, &self.rules));
        match commit {
            Commit::Done(Some(date)) => self.change(Some(date), window, cx),
            Commit::Cleared if self.value.is_some() => self.change(None, window, cx),
            _ => {}
        }
        self.report(window, cx);
    }

    fn is_open(&self, cx: &App) -> bool {
        self.state.read(cx).open.is_some()
    }

    fn open(&self, cx: &mut App) {
        if self.rules.locked || self.is_open(cx) {
            return;
        }
        let layer = GlobalState::register_deferred_popover(cx);
        self.state.update(cx, |state, cx| {
            state.open = Some(layer);
            cx.notify();
        });
    }

    /// Puts focus on the open calendar's first control.
    fn enter(&self, window: &mut Window, cx: &mut App) {
        let state = self.state.read(cx);
        state.focus_tries.set(0);
        let surface = state.surface.clone();
        window.focus(&surface, cx);
        window.refresh();
    }

    /// Closes the calendar. Focus that would be left on it, or on nothing,
    /// goes to the text.
    fn close(&self, window: &mut Window, cx: &mut App) {
        let (closed, root, surface) = self.state.update(cx, |state, cx| {
            cx.notify();
            (
                state.open.take().is_some(),
                state.root.clone(),
                state.surface.clone(),
            )
        });
        let detached = surface.contains_focused(window, cx)
            || root.is_focused(window)
            || window.focused(cx).is_none();
        if closed && detached {
            window.focus(&self.input, cx);
        }
    }

    fn toggle(&self, window: &mut Window, cx: &mut App) {
        if self.rules.locked {
            return;
        }
        if self.is_open(cx) {
            self.close(window, cx);
        } else {
            self.open(cx);
            self.enter(window, cx);
        }
    }

    fn pick(&self, date: Date, window: &mut Window, cx: &mut App) {
        // A calendar left open can outlive an enabled field.
        if self.disabled {
            return;
        }
        self.change(Some(date), window, cx);
        self.state.update(cx, |state, _| state.entry.reset());
        self.report(window, cx);
        self.close(window, cx);
    }

    fn clear(&self, window: &mut Window, cx: &mut App) {
        self.change(None, window, cx);
        window.focus(&self.input, cx);
    }

    /// Why the field rejects its text.
    fn message(
        &self,
        error: &DateInputEntryError,
        format: DateInputFormat,
        cx: &App,
    ) -> SharedString {
        let write = |date: Option<Date>| {
            date.map(|date| format.write(date, &self.rules.locale))
                .unwrap_or_default()
        };
        match error {
            DateInputEntryError::Unreadable { .. } | DateInputEntryError::Incomplete { .. } => {
                translate(cx, "@astryx.dateInput.invalidDate", &[])
            }
            DateInputEntryError::Nonexistent { .. } => translate(
                cx,
                "@astryx.dateInput.nonexistentDate",
                &[("named", "no".into()), ("calendar", "".into())],
            ),
            DateInputEntryError::OutOfRange { .. } | DateInputEntryError::Unavailable { .. } => {
                let DateConstraints { min, max, .. } = self.rules.constraints;
                let bounds = match (error, min, max) {
                    (DateInputEntryError::Unavailable { .. }, ..) => "none",
                    (_, Some(_), Some(_)) => "both",
                    (_, Some(_), None) => "min",
                    _ => "max",
                };
                translate(
                    cx,
                    "@astryx.dateInput.outOfRangeDate",
                    &[
                        ("bounds", bounds.into()),
                        ("min", write(min).into()),
                        ("max", write(max).into()),
                    ],
                )
            }
        }
    }
}

/// The calendar's surface under the field.
fn layer(
    id: &ElementId,
    control: &Rc<Control>,
    calendar: Calendar,
    placed: &Placed,
    step: f32,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let named = |name: &'static str| ElementId::NamedChild(Arc::new(id.clone()), name.into());
    let state = control.state.read(cx);
    let (surface, close, tries) = (
        state.surface.clone(),
        state.close.clone(),
        state.focus_tries.clone(),
    );
    if surface.is_focused(window) && tries.get() < FOCUS_IN_FRAMES {
        tries.set(tries.get() + 1);
        focus_first_tab_stop(surface.clone(), Some(close.clone()), tries, window, cx);
    }
    let entering = entrance(id.clone(), true, step, window, cx);
    let toward = toward(placed.side, cx);
    let t = cx.tokens();
    let radius = t.radius.container;
    let focus = ControlFocus::with_handle(surface.clone(), false, window);
    let (inset, outset): (Vec<_>, Vec<_>) = shadows(t.shadow.low)
        .into_iter()
        .partition(|shadow| shadow.inset);
    let close_button = {
        let control = control.clone();
        focused_close_button(
            named("close"),
            translate(cx, "@astryx.dateInput.closeCalendar", &[]),
            &close,
            move |window, cx| control.close(window, cx),
            window,
            cx,
        )
    };
    let outside = control.clone();
    let geometry = placed.geometry.clone();
    let panel = div()
        .id(named("calendar-layer"))
        .role(Role::Dialog)
        .aria_label(translate(cx, "@astryx.dateInput.dialogLabel", &[]))
        .relative()
        .left(px(toward.0 * entering.step))
        .top(px(toward.1 * entering.step))
        .when(entering.opacity < 1.0, |this| {
            this.opacity(entering.opacity)
        })
        .flex()
        .flex_col()
        .rounded(px(radius))
        .bg(t.color.background_popover.hsla())
        .max_w(window.viewport_size().width - px(2.0 * t.space.s4))
        // The field is not outside its calendar.
        .on_mouse_down_out(move |event, window, cx| {
            let on_field = geometry
                .read(cx)
                .trigger
                .is_some_and(|field| field.contains(&event.position));
            if !on_field {
                outside.close(window, cx);
            }
        })
        .when(!outset.is_empty(), |this| {
            this.child(drop_shadows(outset, [radius; 4], 0.0))
        })
        .when(!inset.is_empty(), |this| {
            this.child(padding_box(0.0, [radius; 4]).shadow(inset))
        })
        .child(publish_scoped(
            AlignsEdges(false),
            fade::publish_backdrop(t.color.background_popover, calendar, cx),
        ))
        .child(placed.measure_layer())
        .children(focus.ring(&t, t.focus.outline_color, radius, 0.0))
        .child(close_button)
        .focus_trap(named("trap"), &surface);
    // Themes recolor text inside the surface (`astryx-popover`).
    scope(scoped_tokens(&t, Component::Popover, &[], cx), panel).into_any_element()
}

impl RenderOnce for DateInput {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let member = self.field.join(cx);
        let id = self.field.id.clone();
        let named = |name: &'static str| ElementId::NamedChild(Arc::new(id.clone()), name.into());
        let disabled = self.field.disabled;
        let locked = disabled || self.loading;
        // A busy field keeps its look and takes no typing.
        self.field.read_only = self.loading;
        if self.field.placeholder.is_empty() {
            self.field.placeholder = translate(cx, "@astryx.dateInput.placeholder", &[]);
        }
        let rules = EntryRules {
            locale: i18n::locale(cx).to_owned(),
            today: clock::today(cx),
            constraints: self.constraints.clone(),
            behavior: self
                .entry_error_behavior
                .or(current_form(cx).default_entry_error_behavior)
                .unwrap_or_default(),
            locked,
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
            let reported = state.reported == error;
            (error, reported)
        });
        let control = Rc::new(Control {
            state: state.clone(),
            input: input.clone(),
            value: self.value,
            rules,
            disabled,
            on_change: self.on_change.take(),
        });
        if !reported {
            // A rejection new props start, change or end.
            let control = control.clone();
            window.defer(cx, move |window, cx| control.report(window, cx));
        }

        // The field's own message replaces the caller's status, unless the
        // caller words the rejection or has yet to hear of it.
        let message = error
            .as_ref()
            .map(|error| control.message(error, self.format, cx));
        let caller_words = hears_errors
            && (!reported
                || self.field.status.as_ref().is_some_and(|status| {
                    status.status_type() == InputStatusType::Error
                        && status.message_text().is_some()
                }));
        if let Some(message) = message.clone().filter(|_| !caller_words) {
            self.field.status = Some(InputStatus::error(message));
        }

        let base = cx.tokens();
        let f = &self.field;
        let mut props = f.theme_props();
        props.retain(|(name, _)| *name != "readonly");
        let scoped = scoped_tokens(&base, Component::DateInput, &props, cx);
        let t: &Tokens = &scoped.clone().unwrap_or_else(|| base.clone());
        let icons = cx.theme().astryx().icons;
        let themed = base.component(Component::DateInput, &props);

        let text = state.read(cx).entry.pending().cloned().unwrap_or_else(|| {
            self.value
                .map(|date| match &self.format_value {
                    Some(format) => format(date),
                    None => self.format.write(date, &control.rules.locale),
                })
                .unwrap_or_default()
        });
        let text_color = if error.is_some() {
            t.color.text_secondary
        } else {
            t.color.text_primary
        };
        let on_text_focus = |focused: bool, then: Option<FocusChangeHandler>| {
            let control = control.clone();
            let handler: FocusChangeHandler = Rc::new(move |window, cx| {
                control
                    .state
                    .update(cx, |state, _| state.entry.focused = focused);
                if !focused {
                    control.commit(window, cx);
                }
                if let Some(then) = &then {
                    then(window, cx);
                }
            });
            Some(handler)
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
                move |window: &mut Window, cx: &mut App| control.commit(window, cx)
            })),
            focus: on_text_focus(true, self.on_focus.take()),
            blur: on_text_focus(false, self.on_blur.take()),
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

        let (root, toggle, surface) = {
            let state = state.read(cx);
            (
                state.root.clone(),
                state.toggle.clone(),
                state.surface.clone(),
            )
        };
        let open = control.is_open(cx);
        // Focus on any of the field's controls shows the ring, but not focus
        // in its calendar; in a disabled or busy field only the text's does
        // (`inputFocusRing`).
        let focused = if locked {
            input.is_focused(window)
        } else {
            root.contains_focused(window, cx)
                && !root.is_focused(window)
                && !surface.contains_focused(window, cx)
        };
        let status = f.status_type();
        let mut frame = FieldFrame::new(t, &themed, status, focused, disabled);
        if locked {
            frame = frame.without_hover();
        }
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
        let group = hover_group("date-input", &id);

        // The calendar opens flush against the field, sliding in by a step.
        let step = cx.tokens().space.s1;
        let layer_id = named("popover");
        let placed = place(
            &layer_id,
            PopoverPlacement::Below,
            PopoverAlignment::Start,
            0.0,
            window,
            cx,
        );

        let toggle_button = {
            let (icon, color) = open_state_icon(
                Component::DateInputToggleIcon,
                Glyph::Calendar,
                open,
                0.0,
                t,
                window,
                cx,
            );
            let focus = ControlFocus::with_handle(toggle.clone(), false, window);
            let ring = focus.ring(t, t.focus.outline_color, t.radius.element, 0.0);
            let label = if open {
                "@astryx.dateInput.toggleCalendarClose"
            } else {
                "@astryx.dateInput.openCalendar"
            };
            let control = control.clone();
            gpui::base::Button::new(named("toggle"))
                .track_focus(&toggle)
                .accessibility_label(translate(cx, label, &[]))
                .relative()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .text_color(color.hsla())
                .when(disabled, |this| this.opacity(0.5))
                .when(!locked, |this| this.cursor_pointer())
                .on_click(move |_, window, cx| control.toggle(window, cx))
                .child(icon)
                .children(ring)
        };
        let clear = (self.has_clear && self.value.is_some() && !locked).then(|| {
            let label = translate(
                cx,
                "@astryx.dateInput.clear",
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
        let has_clear = clear.is_some();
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

        let frame = div()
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
            .child(frame.render(t, group))
            .child(toggle_button)
            .child(
                div()
                    .id(named("text"))
                    .flex_1()
                    .min_w_0()
                    .text_color(text_color.hsla())
                    .when(!locked, |this| {
                        let control = control.clone();
                        this.on_click(move |_, _, cx| control.open(cx))
                    })
                    .child(Input::new(&editor)),
            )
            .children(clear)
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
            .children(trailing_status)
            .child(placed.measure_trigger(open))
            // In a group no field shows the message.
            .children(
                message
                    .filter(|_| member.is_some())
                    .map(|message| announcement(named("rejection"), message)),
            );
        let content = if open {
            let calendar = Calendar::new(named("calendar"))
                .value(self.value)
                .constraints(self.constraints)
                .months(self.months)
                .week_starts_on(self.week_start)
                .handle(&state.read(cx).calendar)
                .on_change({
                    let control = control.clone();
                    move |value: &CalendarValue, window, cx| {
                        if let Some(date) = value.date() {
                            control.pick(date, window, cx);
                        }
                    }
                });
            Some(layer(
                &layer_id, &control, calendar, &placed, step, window, cx,
            ))
        } else {
            entrance(layer_id.clone(), false, step, window, cx);
            None
        };
        let popup = Popup::new(layer_id, scope(scoped, frame))
            .anchor(anchor(PopoverPlacement::Below, PopoverAlignment::Start))
            .offset(px(0.0))
            .w_full()
            .when(member.is_some(), |this| this.h_full())
            .when_some(placed.boundary, Popup::boundary)
            .when_some(content, Popup::content);

        let element = div()
            .id(id.clone())
            .key_context(CONTEXT)
            .track_focus(&root)
            .when(member.is_some(), |this| this.flex_1().min_w_0().h_full())
            .when(open, |this| {
                let (typing, elsewhere, entering) =
                    (control.clone(), control.clone(), control.clone());
                // Ahead of the engine, which would clear the text.
                this.capture_action(move |_: &Escape, window, cx| {
                    cx.stop_propagation();
                    typing.close(window, cx);
                })
                .on_action(move |_: &Cancel, window, cx| elsewhere.close(window, cx))
                // The calendar follows the field's last control in the Tab
                // order, though it paints after the page.
                .on_action({
                    let input = input.clone();
                    move |_: &EnterCalendar, window, cx| {
                        let last = !toggle.is_focused(window)
                            && !surface.contains_focused(window, cx)
                            && !(has_clear && input.is_focused(window));
                        if last {
                            entering.enter(window, cx);
                        } else {
                            cx.propagate();
                        }
                    }
                })
            })
            .when(!open, |this| {
                let (down, alt_down) = (control.clone(), control.clone());
                this.capture_action(move |_: &MoveDown, _, cx| {
                    cx.stop_propagation();
                    down.open(cx);
                })
                .on_action(move |_: &OpenCalendar, window, cx| {
                    if alt_down.input.is_focused(window) {
                        alt_down.open(cx);
                    }
                })
            })
            .child(popup);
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
    fn date_input_builder() {
        let (from, to) = (Date::constant(2026, 1, 5), Date::constant(2026, 1, 9));
        let input = DateInput::new("due", "Due date")
            .value(from)
            .on_change(|_, _, _| {})
            .on_entry_error_change(|_, _, _| {})
            .on_focus(|_, _| {})
            .on_blur(|_, _| {})
            .entry_error_behavior(EntryErrorBehavior::BlurOrEnter)
            .min(from)
            .max(to)
            .date_constraint(|date| date.weekday() != Weekday::Sunday)
            .format(DateInputFormat::Date)
            .format_value(|date| date.to_string().into())
            .months(2)
            .week_starts_on(Weekday::Monday)
            .has_clear(true)
            .loading(true)
            .status(InputStatus::warning("A short week"))
            .status_variant(FieldStatusVariant::Tooltip)
            .disabled_message("Locked")
            .placeholder("Pick a day")
            .description("When it ships")
            .label_tooltip("Help")
            .size(ElementSize::Sm)
            .disabled(true)
            .optional(true)
            .required(true)
            .width(px(200.0))
            .label_hidden(true);
        assert_eq!(input.value, Some(from));
        let constraints = &input.constraints;
        assert_eq!((constraints.min, constraints.max), (Some(from), Some(to)));
        assert_eq!(constraints.tests.len(), 1);
        assert!(input.on_change.is_some() && input.on_entry_error_change.is_some());
        assert!(input.on_focus.is_some() && input.on_blur.is_some());
        assert_eq!(
            input.entry_error_behavior,
            Some(EntryErrorBehavior::BlurOrEnter)
        );
        assert_eq!(input.format, DateInputFormat::Date);
        assert_eq!(
            input.format_value.as_ref().map(|f| f(from)).as_deref(),
            Some("2026-01-05")
        );
        assert_eq!((input.months, input.week_start), (2, Weekday::Monday));
        assert!(input.has_clear && input.loading);
        assert_eq!(input.status_variant, FieldStatusVariant::Tooltip);
        assert_eq!(input.disabled_message.as_deref(), Some("Locked"));
        let f = &input.field;
        assert_eq!(f.placeholder.as_ref(), "Pick a day");
        assert_eq!(f.size, ElementSize::Sm);
        assert!(f.disabled && f.optional && f.required && f.label_hidden);
        assert_eq!(f.width, Some(px(200.0)));
    }

    #[test]
    fn formats_write_the_date_as_timestamp_does() {
        let date = Date::constant(2026, 3, 21);
        for (format, text) in [
            (DateInputFormat::Date, "Mar 21, 2026"),
            (DateInputFormat::DateLong, "March 21, 2026"),
            (DateInputFormat::DateWeekday, "Sat, Mar 21, 2026"),
            (DateInputFormat::SystemDate, "2026-03-21"),
        ] {
            assert_eq!(format.write(date, "en").as_ref(), text);
        }
        assert_eq!(
            DateInputFormat::DateLong.write(date, "de").as_ref(),
            "21. März 2026"
        );
    }
}
