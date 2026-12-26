//! Calendars, dates and times.

use gpui_asterism::*;

use crate::{Gallery, row};

impl Gallery {
    pub(super) fn calendars(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let due = self
            .due
            .map_or_else(|| "Pick a weekday".to_owned(), |date| format!("Due {date}"));
        let stay = self.stay.map_or_else(
            || "Pick 2 to 21 nights".to_owned(),
            |stay| format!("{} to {}", stay.start, stay.end),
        );
        row()
            .items_start()
            .gap_6()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        Calendar::new("calendar-due")
                            .value(self.due)
                            .week_numbers(true)
                            .date_constraint(|date| {
                                !matches!(date.weekday(), Weekday::Saturday | Weekday::Sunday)
                            })
                            .on_change(cx.listener(|this, value: &CalendarValue, _, cx| {
                                this.due = value.date();
                                cx.notify();
                            })),
                    )
                    .child(Text::new(due).role(TextRole::Supporting)),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        Calendar::new("calendar-stay")
                            .value(self.stay)
                            .months(2)
                            .min_range_span(3)
                            .max_range_span(22)
                            .on_change(cx.listener(|this, value: &CalendarValue, _, cx| {
                                this.stay = value.range();
                                cx.notify();
                            })),
                    )
                    .child(Text::new(stay).role(TextRole::Supporting)),
            )
            .into_any_element()
    }

    pub(super) fn date_inputs(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap_5()
            .w(px(320.0))
            .child(
                DateInput::new("date-due", "Due date")
                    .description("A weekday; type it or pick it.")
                    .has_clear(true)
                    .date_constraint(|date| {
                        !matches!(date.weekday(), Weekday::Saturday | Weekday::Sunday)
                    })
                    .value(self.due)
                    .on_change(cx.listener(|this, value: &Option<Date>, _, cx| {
                        this.due = *value;
                        cx.notify();
                    })),
            )
            .child(
                DateInput::new("date-launch", "Launch (June or July)")
                    .optional(true)
                    .format(DateInputFormat::DateWeekday)
                    .months(2)
                    .min(Date::constant(2026, 6, 1))
                    .max(Date::constant(2026, 7, 31))
                    .value(self.launch)
                    .on_change(cx.listener(|this, value: &Option<Date>, _, cx| {
                        this.launch = *value;
                        cx.notify();
                    })),
            )
            .child(
                DateInput::new("date-review", "Review (small, warning)")
                    .size(ElementSize::Sm)
                    .format(DateInputFormat::Date)
                    .value(Date::constant(2026, 6, 19))
                    .status(InputStatus::warning("The office is closed that day")),
            )
            .child(
                DateInput::new("date-signed", "Signed")
                    .value(Date::constant(2026, 6, 24))
                    .disabled(true)
                    .disabled_message("Set when both sides sign"),
            )
            .into_any_element()
    }

    pub(super) fn date_range_inputs(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        let june = |start, end| {
            DateRange::new(Date::constant(2026, 6, start), Date::constant(2026, 6, end))
        };
        div()
            .flex()
            .flex_col()
            .gap_5()
            .w(px(320.0))
            .child(
                DateRangeInput::new("range-stay", "Stay")
                    .description("2 to 21 nights.")
                    .min_range_span(3)
                    .max_range_span(22)
                    .presets([
                        DateRangePreset::new("First week of June", june(1, 7)),
                        DateRangePreset::new("Mid June", june(8, 21)),
                        DateRangePreset::new("All of June", june(1, 30)),
                    ])
                    .value(self.stay)
                    .on_change(cx.listener(|this, value: &Option<DateRange>, _, cx| {
                        this.stay = *value;
                        cx.notify();
                    })),
            )
            .child(
                DateRangeInput::new("range-report", "Report (small, one month)")
                    .size(ElementSize::Sm)
                    .months(1)
                    .has_clear(false)
                    .value(self.report)
                    .on_change(cx.listener(|this, value: &Option<DateRange>, _, cx| {
                        this.report = *value;
                        cx.notify();
                    }))
                    .status(InputStatus::warning("Figures after June 15 are estimates")),
            )
            .child(
                DateRangeInput::new("range-audit", "Audit")
                    .value(june(8, 12))
                    .disabled(true)
                    .disabled_message("Set by the auditor"),
            )
            .into_any_element()
    }

    pub(super) fn time_inputs(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap_5()
            .w(px(320.0))
            .child(
                TimeInput::new("time-start", "Start time")
                    .description("From 9 AM to 5 PM; Up and Down step 15 minutes.")
                    .has_clear(true)
                    .min(Time::constant(9, 0, 0, 0))
                    .max(Time::constant(17, 0, 0, 0))
                    .increment(15)
                    .value(self.start)
                    .on_change(cx.listener(|this, value: &Option<Time>, _, cx| {
                        this.start = *value;
                        cx.notify();
                    })),
            )
            .child(
                TimeInput::new("time-lap", "Lap (24 hours, seconds)")
                    .optional(true)
                    .hour_format(HourFormat::TwentyFourHour)
                    .has_seconds(true)
                    .value(self.lap)
                    .on_change(cx.listener(|this, value: &Option<Time>, _, cx| {
                        this.lap = *value;
                        cx.notify();
                    })),
            )
            .child(
                TimeInput::new("time-review", "Review (small, warning)")
                    .size(ElementSize::Sm)
                    .value(Time::constant(12, 15, 0, 0))
                    .status(InputStatus::warning("Close to lunch")),
            )
            .child(
                TimeInput::new("time-closing", "Closing time")
                    .value(Time::constant(18, 0, 0, 0))
                    .disabled(true)
                    .disabled_message("Set by the building"),
            )
            .into_any_element()
    }

    pub(super) fn date_time_inputs(&self, cx: &mut Context<'_, Self>) -> AnyElement {
        div()
            .flex()
            .flex_col()
            .gap_5()
            .w(px(420.0))
            .max_w_full()
            .child(
                DateTimeInput::new("date-time-meeting", "Meeting")
                    .description("A weekday; press the time for one every half hour.")
                    .has_clear(true)
                    .date_constraint(|date| {
                        !matches!(date.weekday(), Weekday::Saturday | Weekday::Sunday)
                    })
                    .time_option_interval(30)
                    .value(self.meeting)
                    .on_change(cx.listener(|this, value: &Option<DateTime>, _, cx| {
                        this.meeting = *value;
                        cx.notify();
                    })),
            )
            .child(
                DateTimeInput::new("date-time-departure", "Departure (24 hours)")
                    .optional(true)
                    .hour_format(HourFormat::TwentyFourHour)
                    .time_increment(5)
                    .min(DateTime::constant(2026, 6, 15, 9, 0, 0, 0))
                    .max(DateTime::constant(2026, 7, 31, 18, 0, 0, 0))
                    .value(self.departure)
                    .on_change(cx.listener(|this, value: &Option<DateTime>, _, cx| {
                        this.departure = *value;
                        cx.notify();
                    })),
            )
            .child(
                div().w(px(240.0)).child(
                    DateTimeInput::new("date-time-review", "Review (small, narrow)")
                        .size(ElementSize::Sm)
                        .value(DateTime::constant(2026, 6, 19, 12, 15, 0, 0))
                        .status(InputStatus::warning("Close to lunch")),
                ),
            )
            .child(
                DateTimeInput::new("date-time-release", "Release")
                    .value(DateTime::constant(2026, 6, 24, 10, 0, 0, 0))
                    .disabled(true)
                    .disabled_message("Set by the release manager"),
            )
            .into_any_element()
    }
}
