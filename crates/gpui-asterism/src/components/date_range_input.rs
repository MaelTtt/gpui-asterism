//! Astryx's `DateRangeInput` as a mouse and keyboard use it: a button that
//! shows the range, with a calendar and optional presets in a popover under
//! it.

use std::{rc::Rc, sync::Arc};

use asterism_tokens::{Component, Property, Tokens};
use gpui::{
    AnyElement, App, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled as _, Window, prelude::FluentBuilder as _, px,
};

use crate::{
    aria::{Aria as _, ControlStates},
    mirror::{self, div},
};
use gpui::accesskit::{AriaCurrent, HasPopup};
use jiff::civil::{Date, Weekday};

use super::{
    Calendar, CalendarValue, DateRange, ElementSize, InputStatus, Spinner, SpinnerSize, ThemedBox,
    Tooltip,
    calendar_popup::CalendarPopup,
    date_grid::DateConstraints,
    field::{FieldStatusVariant, LabelPress, clear_button, described_by},
    focus::{ControlFocus, INERT, hover_group},
    popover::capped,
    selector_field::trigger_text,
    table::measure_text_width,
    text_field::{FieldFrame, FieldProps, control_type, status_icon},
    wrapped_text::wrapped_text,
};
use crate::{
    AsterismStyled as _, clock,
    datetime::{InstantFormat, shared_date, short_date},
    i18n::{self, translate},
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _},
};

const CONTEXT: &str = "DateRangeInput";

/// The control's least width (`sizeStyles` in Astryx's `DateRangeInput.tsx`).
const MIN_WIDTH: f32 = 180.0;

/// The presets' least width (`presetSidebar` in `DateRangePresetList.tsx`).
const PRESETS_MIN_WIDTH: f32 = 140.0;

/// A named range a [`DateRangeInput`] offers beside its calendar, such as
/// "Last 7 days".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DateRangePreset {
    label: SharedString,
    range: DateRange,
}

impl DateRangePreset {
    pub fn new(label: impl Into<SharedString>, range: DateRange) -> Self {
        Self {
            label: label.into(),
            range,
        }
    }
}

type RangeHandler = Rc<dyn Fn(&Option<DateRange>, &mut Window, &mut App)>;

/// A field for a range of dates picked from a calendar, as Astryx's
/// `DateRangeInput`.
///
/// Controlled: store what `on_change` reports and pass it back through
/// [`DateRangeInput::value`]. The first day picked starts a range and the
/// second ends it, which reports the range and closes the calendar. Clearing
/// the field reports `None`.
///
/// Pressing the field, or Enter or Space on it, opens the calendar and moves
/// focus into it. Escape, a press outside or focus moving on closes it.
///
/// ```no_run
/// # use gpui_asterism::*;
/// # let stay: Option<DateRange> = None;
/// let day = |day| Date::constant(2026, 6, day);
/// DateRangeInput::new("stay", "Stay")
///     .value(stay)
///     .min(day(1))
///     .max_range_span(14)
///     .presets([DateRangePreset::new("First week", DateRange::new(day(1), day(7)))])
///     .on_change(|range, _, _| println!("{range:?}"));
/// ```
#[derive(IntoElement)]
pub struct DateRangeInput {
    field: FieldProps,
    value: Option<DateRange>,
    on_change: Option<RangeHandler>,
    constraints: DateConstraints,
    presets: Vec<DateRangePreset>,
    months: u8,
    week_start: Weekday,
    has_clear: bool,
    loading: bool,
    status_variant: FieldStatusVariant,
    disabled_message: Option<SharedString>,
}

impl DateRangeInput {
    /// A date range field; `label` is shown above it and names it.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            field: FieldProps::new(id.into(), label.into()),
            value: None,
            on_change: None,
            constraints: DateConstraints::default(),
            presets: Vec::new(),
            months: 2,
            week_start: Weekday::Sunday,
            has_clear: true,
            loading: false,
            status_variant: FieldStatusVariant::default(),
            disabled_message: None,
        }
    }

    /// The range in the field; `None` leaves it empty.
    #[must_use]
    pub fn value(mut self, value: impl Into<Option<DateRange>>) -> Self {
        self.value = value.into();
        self
    }

    /// Called with the range picked, or `None` when the field is cleared.
    #[must_use]
    pub fn on_change(
        mut self,
        handler: impl Fn(&Option<DateRange>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// The first date that can be picked.
    #[must_use]
    pub fn min(mut self, min: impl Into<Option<Date>>) -> Self {
        self.constraints.min = min.into();
        self
    }

    /// The last date that can be picked.
    #[must_use]
    pub fn max(mut self, max: impl Into<Option<Date>>) -> Self {
        self.constraints.max = max.into();
        self
    }

    /// Disables the dates `accepts` returns false for, such as weekends.
    /// Every constraint added must accept a date. It says where a range
    /// starts and ends; the days between are not asked about.
    #[must_use]
    pub fn date_constraint(mut self, accepts: impl Fn(&Date) -> bool + 'static) -> Self {
        self.constraints.tests.push(Rc::new(accepts));
        self
    }

    /// The most days a range spans, counting both its ends. Once a first
    /// day is picked, the days too far from it are disabled. A
    /// [`value`](Self::value) that is already longer stays.
    #[must_use]
    pub fn max_range_span(mut self, days: u32) -> Self {
        self.constraints.max_span = Some(days);
        self
    }

    /// The fewest days a range spans, counting both its ends. Once a first
    /// day is picked, the days too close to it are disabled; picking it
    /// again lets go of it.
    #[must_use]
    pub fn min_range_span(mut self, days: u32) -> Self {
        self.constraints.min_span = Some(days);
        self
    }

    /// Ranges to pick in one press beside the calendar, or above it where
    /// there is no room beside. One is disabled when the bounds or a
    /// constraint refuse either of its ends, or the spans its length.
    #[must_use]
    pub fn presets(mut self, presets: impl IntoIterator<Item = DateRangePreset>) -> Self {
        self.presets = presets.into_iter().collect();
        self
    }

    /// How many months the calendar shows side by side, 1 or 2 (the
    /// default).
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

    /// Show a clear (×) button while the field holds a range and is
    /// editable, as it does by default. It reports `None` through
    /// [`on_change`](Self::on_change).
    #[must_use]
    pub fn has_clear(mut self, has_clear: bool) -> Self {
        self.has_clear = has_clear;
        self
    }

    /// Show a spinner, dim the field and refuse picks. It keeps its place in
    /// the Tab order.
    #[must_use]
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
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

    /// Text shown while the field is empty, "Select date range" by default.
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

    /// Dim the field and refuse picks. It keeps its place in the Tab order.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.field.disabled = disabled;
        self
    }

    /// Mark the label " ∙ Optional". Takes precedence over
    /// [`DateRangeInput::required`].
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

    /// A validation status.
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
}

/// `range` as the field shows it: "Mar 9 – Mar 21", with the years unless
/// both are this one (`formatRangeDisplay` in `DateRangeInput.tsx`).
fn written(range: DateRange, today: Date, cx: &App) -> SharedString {
    let locale = i18n::locale(cx);
    let this_year = [range.start, range.end]
        .iter()
        .all(|date| date.year() == today.year());
    let write = |date| {
        if this_year {
            short_date(date, locale)
        } else {
            shared_date(date, InstantFormat::Date, locale)
        }
    };
    translate(
        cx,
        "@astryx.dateRangeInput.rangeValue",
        &[
            ("start", write(range.start).into()),
            ("end", write(range.end).into()),
        ],
    )
}

/// One render's props, which the field's event handlers act on.
struct Control {
    popup: CalendarPopup,
    /// The field is disabled or busy.
    locked: bool,
    disabled: bool,
    on_change: Option<RangeHandler>,
}

impl Control {
    fn change(&self, value: Option<DateRange>, window: &mut Window, cx: &mut App) {
        if !self.locked
            && let Some(handler) = &self.on_change
        {
            handler(&value, window, cx);
        }
    }

    fn pick(&self, range: DateRange, window: &mut Window, cx: &mut App) {
        // A calendar left open can outlive an enabled field.
        if self.disabled {
            return;
        }
        self.change(Some(range), window, cx);
        self.popup.close(window, cx);
    }
}

/// What the popover holds: the presets and the calendar.
#[derive(IntoElement)]
struct RangePanel {
    id: ElementId,
    control: Rc<Control>,
    value: Option<DateRange>,
    constraints: DateConstraints,
    presets: Vec<DateRangePreset>,
    calendar: Calendar,
}

impl RangePanel {
    fn preset(
        &self,
        index: usize,
        preset: &DateRangePreset,
        t: &Tokens,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let range = preset.range;
        let active = self.value == Some(range);
        let disabled = self.control.disabled || !self.constraints.allows_range(range);
        let mut props = Vec::with_capacity(2);
        if active {
            props.push(("selected", "selected"));
        }
        if disabled {
            props.push(("disabled", "disabled"));
        }
        let themed = t.component(Component::DateRangeInputPreset, &props);
        let ink = if disabled {
            t.color.text_disabled
        } else if active {
            t.color.text_accent
        } else {
            t.color.text_primary
        };
        let ink = themed.color(Property::Color, ink).unwrap_or(ink);
        let fill = themed
            .color(Property::BackgroundColor, ink)
            .or((active && !disabled).then_some(t.color.accent_muted));
        let hover = themed
            .state(":hover")
            .color(Property::BackgroundColor, ink)
            .or(fill)
            .unwrap_or(t.color.overlay_hover);
        let frame = ThemedBox::new(&themed, t.radius.element, ink, window);
        let focus = ControlFocus::new(&("preset-focus", index).into(), false, window, cx);
        let ring = focus.ring_edges(t, t.focus.outline_color, frame.corners, [frame.border.0; 4]);
        let control = self.control.clone();
        frame
            .apply(mirror::Button::new(("preset", index)))
            .track_focus(&focus.handle)
            .accessibility_label(preset.label.clone())
            .when(disabled || active, |this| {
                this.aria(move |node| {
                    if disabled {
                        node.set_disabled();
                    }
                    if active {
                        node.set_aria_current(AriaCurrent::True);
                    }
                })
            })
            .relative()
            .flex()
            .w_full()
            .justify_start()
            .py(px(t.space.s1))
            .px(px(t.space.s2))
            .font_stack(cx.theme().body_font())
            .type_style(&t.text.label)
            .font_weight(FontWeight(t.font.weight.normal))
            .text_color(ink.hsla())
            .when_some(fill, |this, fill| this.bg(fill.hsla()))
            .when(disabled, |this| this.key_context(INERT))
            .when(!disabled, |this| {
                this.cursor_pointer()
                    .hover(move |s| s.bg(hover.hsla()))
                    .on_click(move |_, window, cx| control.pick(range, window, cx))
            })
            .child(wrapped_text(preset.label.clone()))
            .children(ring)
            .into_any_element()
    }

    /// The width of the presets at their longest label, with the divider.
    fn presets_width(&self, t: &Tokens, window: &mut Window, cx: &mut App) -> f32 {
        let mut label = t.text.label;
        label.weight = t.font.weight.normal;
        let widest = self
            .presets
            .iter()
            .map(|preset| measure_text_width(&preset.label, &label, window, cx))
            .fold(0.0, f32::max);
        let around = 2.0 * (t.space.s2 + t.space.s3) + t.size.border_width;
        (widest + around).max(PRESETS_MIN_WIDTH)
    }
}

impl RenderOnce for RangePanel {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        let edge = 2.0 * t.space.s4;
        let viewport = window.viewport_size();
        let cap = viewport.height - px(edge);
        let scroll_id = (self.id.clone(), "height").into();
        if self.presets.is_empty() {
            let calendar = self.calendar.into_any_element();
            return capped(scroll_id, Some(calendar), cap, px(0.0), window, cx);
        }

        // Astryx's row wraps where one month has no room beside the presets.
        let presets_width = self.presets_width(&t, window, cx);
        let width = presets_width + self.calendar.month_width(&t);
        let stacked = px(width) > viewport.width - px(edge);
        let border = t.size.border_width;
        let themed = t.component(Component::DateRangeInputPresets, &[]);
        let fill = themed.color(Property::BackgroundColor, t.color.text_primary);
        let line = t.color.border_emphasized;
        let line = themed.color(Property::BorderColor, line).unwrap_or(line);
        let buttons: Vec<_> = self
            .presets
            .iter()
            .enumerate()
            .map(|(index, preset)| self.preset(index, preset, &t, window, cx))
            .collect();
        let presets = div()
            .id("presets")
            .role(Role::Group)
            .aria_label(translate(
                cx,
                "@astryx.dateRangeInput.presetDateRanges",
                &[],
            ))
            .flex()
            .flex_none()
            .flex_col()
            .gap(px(t.space.s1))
            .p(px(t.space.s3))
            .min_w(px(PRESETS_MIN_WIDTH))
            // GPUI rounds a text's width up to a whole pixel, which would
            // move the calendar beside it.
            .when(!stacked, |this| {
                this.w(px(presets_width)).whitespace_nowrap()
            })
            .border_color(line.hsla())
            .map(|this| {
                if stacked {
                    this.border_b(px(border))
                } else {
                    this.border_r(px(border))
                }
            })
            .when_some(fill, |this, fill| this.bg(fill.hsla()))
            .children(buttons);
        let content = div()
            .flex()
            .when(stacked, |this| this.flex_col())
            .child(presets)
            .child(self.calendar)
            .into_any_element();
        capped(scroll_id, Some(content), cap, px(0.0), window, cx)
    }
}

impl RenderOnce for DateRangeInput {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.field.inherit_size(cx);
        let id = self.field.id.clone();
        let named = |name: &'static str| ElementId::NamedChild(Arc::new(id.clone()), name.into());
        let disabled = self.field.disabled;
        let locked = disabled || self.loading;
        let props = self.field.theme_props();
        // A busy field looks disabled, but themes do not match it as one.
        self.field.disabled = locked;

        let trigger = ControlFocus::new(&named("trigger-focus"), locked, window, cx).handle;
        let popup = CalendarPopup::new(&id, trigger.clone(), locked, window, cx);
        let control = Rc::new(Control {
            popup: popup.clone(),
            locked,
            disabled,
            on_change: self.on_change.take(),
        });

        let base = cx.tokens();
        let scoped = scoped_tokens(&base, Component::DateRangeInput, &props, cx);
        let t: &Tokens = &scoped.clone().unwrap_or_else(|| base.clone());
        let icons = cx.theme().astryx().icons;
        let themed = base.component(Component::DateRangeInput, &props);
        let f = &self.field;
        let status = f.status_type();
        let open = popup.is_open(cx);
        let mut frame =
            FieldFrame::new(t, &themed, status, popup.field_focused(window, cx), locked);
        if locked {
            frame = frame.without_hover();
        }
        let border_width = frame.border_width;
        let [pad_start, pad_end] = super::themed_padding_inline(&themed).unwrap_or([t.space.s2; 2]);
        let height = f
            .size
            .element(t)
            .max(t.text.body.line_height() + 2.0 * border_width);
        let group = hover_group("date-range-input", &id);

        let (text, text_color) = match self.value {
            Some(range) => (written(range, clock::today(cx), cx), t.color.text_primary),
            None if f.placeholder.is_empty() => (
                translate(cx, "@astryx.dateRangeInput.placeholder", &[]),
                t.color.text_secondary,
            ),
            None => (f.placeholder.clone(), t.color.text_secondary),
        };
        let name = translate(
            cx,
            "@astryx.dateRangeInput.triggerLabel",
            &[
                ("label", f.label.as_ref().into()),
                ("value", text.as_ref().into()),
            ],
        );
        let required =
            (f.required && !f.optional).then(|| translate(cx, "@astryx.field.required", &[]));
        let description = described_by([
            f.description.as_ref(),
            f.status.as_ref().and_then(InputStatus::message_text),
            required.as_ref(),
            self.disabled_message.as_ref().filter(|_| disabled),
        ]);

        let place = popup.place(&id, window, cx);
        // Astryx keeps the calendar button out of the Tab order: the range
        // itself does the same.
        let toggle_button = popup.toggle_button(
            &id,
            Component::DateRangeInputToggleIcon,
            false,
            locked,
            t,
            window,
            cx,
        );
        let range_button = {
            let popup = popup.clone();
            let states = ControlStates {
                disabled: locked,
                busy: self.loading,
                invalid: f.status.as_ref().is_some_and(InputStatus::is_error),
                ..ControlStates::default()
            };
            mirror::Button::new(named("trigger"))
                .track_focus(&trigger)
                .accessibility_label(name)
                .when_some(description, |this, description| {
                    this.aria_description(description)
                })
                .aria_expanded(open)
                .aria(move |node| {
                    states.write(node);
                    node.set_has_popup(HasPopup::Dialog);
                })
                .flex()
                .flex_1()
                .min_w_0()
                .justify_start()
                .overflow_hidden()
                // GPUI Kit's button has lines as tall as its font size,
                // which would clip the letters that reach lower.
                .map(|this| control_type(this, &t.text.body))
                .text_color(text_color.hsla())
                .when(locked, |this| this.opacity(0.5))
                .when(!locked, |this| this.cursor_pointer())
                .on_click(move |_, window, cx| popup.toggle(window, cx))
                .child(trigger_text(text))
        };
        let clear = (self.has_clear && self.value.is_some() && !locked).then(|| {
            let label = translate(
                cx,
                "@astryx.dateInput.clear",
                &[("label", f.label.as_ref().into())],
            );
            let (control, trigger) = (control.clone(), trigger.clone());
            clear_button(
                named("clear"),
                label,
                move |window, cx| {
                    control.change(None, window, cx);
                    // The button goes with the range, and takes the focus a
                    // key press left on it along.
                    if window.last_input_was_keyboard() {
                        window.focus(&trigger, cx);
                    }
                },
                t,
                window,
                cx,
            )
        });
        let has_clear = clear.is_some();
        let trailing_status = status
            .filter(|_| self.status_variant != FieldStatusVariant::Detached)
            .map(|status| {
                let icon = status_icon(status, t, icons, 20.0, locked);
                match f.status.as_ref().and_then(InputStatus::message_text) {
                    Some(message) if self.status_variant == FieldStatusVariant::Tooltip => {
                        Tooltip::new(named("status-tooltip"), icon)
                            .status(message)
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
            .pl(px(border_width + pad_start))
            .pr(px(border_width + pad_end))
            .font_stack(cx.theme().body_font())
            .map(|this| control_type(this, &t.text.body))
            .child(frame.render(t, group))
            .child(toggle_button)
            .child(range_button)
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
            .children(trailing_status)
            .child(place.placed.measure_trigger(open));
        let panel = open.then(|| {
            let calendar = Calendar::new(named("calendar"))
                .value(self.value)
                .constraints(self.constraints.clone())
                .months(self.months)
                .week_starts_on(self.week_start)
                .on_change({
                    let control = control.clone();
                    move |value: &CalendarValue, window, cx| {
                        if let Some(range) = value.range() {
                            control.pick(range, window, cx);
                        }
                    }
                });
            RangePanel {
                id: named("panel"),
                control: control.clone(),
                value: self.value,
                constraints: self.constraints,
                presets: self.presets,
                calendar,
            }
            .into_any_element()
        });
        let anchored = popup.anchored(
            place,
            scope(scoped, frame),
            translate(cx, "@astryx.dateRangeInput.dialogLabel", &[]),
            panel,
            window,
            cx,
        );

        let label_press = LabelPress::focus(trigger.clone()).opens(open, {
            let popup = popup.clone();
            move |window, cx| popup.toggle(window, cx)
        });
        let last = move |window: &Window| !(has_clear && trigger.is_focused(window));
        let element = popup.field(&id, CONTEXT, last, cx).child(anchored);
        let element = match self.disabled_message.clone().filter(|_| disabled) {
            Some(message) => Tooltip::new(named("disabled-message"), element)
                .content(message)
                .trigger_style(StyleRefinement::default().flex_col())
                .into_any_element(),
            None => element.into_any_element(),
        };
        self.field
            .wrap(element, label_press, self.status_variant, t, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn june(day: i8) -> Date {
        Date::constant(2026, 6, day)
    }

    #[test]
    fn date_range_input_builder() {
        let stay = DateRange::new(june(8), june(12));
        let input = DateRangeInput::new("stay", "Stay");
        assert_eq!((input.value, input.months), (None, 2));
        assert!(input.has_clear);

        let input = input
            .value(stay)
            .on_change(|_, _, _| {})
            .min(june(1))
            .max(june(30))
            .date_constraint(|date| date.weekday() != Weekday::Sunday)
            .min_range_span(2)
            .max_range_span(14)
            .presets([DateRangePreset::new("Second week", stay)])
            .months(1)
            .week_starts_on(Weekday::Monday)
            .has_clear(false)
            .loading(true)
            .status(InputStatus::warning("Two rooms are left"))
            .status_variant(FieldStatusVariant::Tooltip)
            .disabled_message("Locked")
            .placeholder("Any dates")
            .description("The nights you need a room")
            .label_tooltip("Help")
            .size(ElementSize::Sm)
            .disabled(true)
            .optional(true)
            .required(true)
            .width(px(280.0))
            .label_hidden(true);
        assert_eq!(input.value, Some(stay));
        assert!(input.on_change.is_some());
        let constraints = &input.constraints;
        assert_eq!(
            (constraints.min, constraints.max),
            (Some(june(1)), Some(june(30)))
        );
        assert_eq!(
            (constraints.min_span, constraints.max_span),
            (Some(2), Some(14))
        );
        assert_eq!(constraints.tests.len(), 1);
        assert_eq!(input.presets, [DateRangePreset::new("Second week", stay)]);
        assert_eq!((input.months, input.week_start), (1, Weekday::Monday));
        assert!(!input.has_clear && input.loading);
        assert_eq!(input.status_variant, FieldStatusVariant::Tooltip);
        assert_eq!(input.disabled_message.as_deref(), Some("Locked"));
        let f = &input.field;
        assert_eq!(f.placeholder.as_ref(), "Any dates");
        assert_eq!(f.size, ElementSize::Sm);
        assert!(f.disabled && f.optional && f.required && f.label_hidden);
        assert_eq!(f.width, Some(px(280.0)));
    }

    #[gpui::test]
    fn a_range_shows_its_years_unless_both_are_this_one(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            crate::init(cx);
            let written = |start, end, locale: &str, cx: &mut App| {
                i18n::set_locale(cx, locale);
                written(DateRange::new(start, end), june(15), cx)
            };
            let march = |year, day| Date::constant(year, 3, day);
            for (start, end, locale, text) in [
                (march(2026, 9), march(2026, 21), "en", "Mar 9 – Mar 21"),
                (
                    march(2025, 9),
                    march(2025, 21),
                    "en",
                    "Mar 9, 2025 – Mar 21, 2025",
                ),
                (
                    march(2025, 9),
                    march(2026, 21),
                    "en",
                    "Mar 9, 2025 – Mar 21, 2026",
                ),
                (march(2026, 9), march(2026, 21), "de", "9. März – 21. März"),
            ] {
                assert_eq!(written(start, end, locale, cx).as_ref(), text);
            }
        });
    }
}
