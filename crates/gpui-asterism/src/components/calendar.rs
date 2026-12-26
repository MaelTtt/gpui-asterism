//! Astryx's `Calendar`: a month's days, or two months', to pick a date or a
//! range from.
//!
//! `gpui-base`'s calendar has no roving focus, range spans or month
//! announcements, so the grid moves focus between its days on its own, as
//! `TreeList` does between its rows. The days themselves are its buttons.

use std::{cell::RefCell, collections::HashMap, rc::Rc, sync::Arc};

use asterism_tokens::{Color, Component, Property, ShadowLayer, Tokens};
use gpui::{
    Action, AnyElement, App, ElementId, Entity, FocusHandle, FontWeight, InteractiveElement as _,
    IntoElement, KeyBinding, ParentElement as _, Refineable as _, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window,
    base::{LayoutDirection, TestSupportExt as _, actions::Cancel},
    prelude::FluentBuilder as _,
    px,
};

use crate::{
    aria::Aria as _,
    mirror::{self, Div, div},
};
use gpui::accesskit::{self, AriaCurrent};
use jiff::civil::{Date, Weekday};

use super::{
    ButtonVariant, IconButton, ThemedBox,
    copied::announcement,
    date_grid::{
        BandCaps, DateConstraints, DateRange, Day, KeyStep, RangePick, add_months, band,
        month_weeks, week_number,
    },
    focus::ControlFocus,
    icon::{Glyph, current_color_icon},
    wrapped_text::wrapped_text,
};
use crate::{
    AsterismStyled as _, clock, datetime,
    fade::{Fade, current_backdrop},
    i18n::{self, translate},
    theme::{ActiveTheme as _, ColorExt as _, shadows},
};

const CONTEXT: &str = "Calendar";
const GRID_CONTEXT: &str = "CalendarGrid";

/// The hover group of a day, whose number paints the hover while the
/// pointer is anywhere in the day's press area.
const DAY_GROUP: &str = "astryx-calendar-day";

/// `calendarStyles.calendar` in Astryx's `Calendar/styles.ts`.
const MIN_WIDTH: f32 = 220.0;

/// How far a day's press area reaches past its circle, and a band stays
/// inside its row (`HIT_BLEED` and `BAND_INSET` in `Calendar/styles.ts`).
const INSET: f32 = 2.0;

/// The opacity of a day that cannot be picked (`dayCellTheme.dayDisabled`),
/// which also takes the place of an adjacent month's.
const DISABLED_OPACITY: f32 = 0.3;

/// What a key moves to from the day with focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Action)]
#[action(namespace = astryx_calendar, no_json)]
enum MoveTo {
    Left,
    Right,
    Up,
    Down,
    PreviousMonth,
    NextMonth,
    PreviousYear,
    NextYear,
    WeekStart,
    WeekEnd,
    MonthStart,
    MonthEnd,
}

pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", Cancel, Some(CONTEXT))]);
    cx.bind_keys(
        [
            ("left", MoveTo::Left),
            ("right", MoveTo::Right),
            ("up", MoveTo::Up),
            ("down", MoveTo::Down),
            ("pageup", MoveTo::PreviousMonth),
            ("pagedown", MoveTo::NextMonth),
            ("shift-pageup", MoveTo::PreviousYear),
            ("shift-pagedown", MoveTo::NextYear),
            ("home", MoveTo::WeekStart),
            ("end", MoveTo::WeekEnd),
            ("ctrl-home", MoveTo::MonthStart),
            ("ctrl-end", MoveTo::MonthEnd),
            ("cmd-home", MoveTo::MonthStart),
            ("cmd-end", MoveTo::MonthEnd),
        ]
        .map(|(keys, to)| KeyBinding::new(keys, to, Some(GRID_CONTEXT))),
    );
}

/// What a [`Calendar`] selects: a date or a range of dates, or none yet.
/// It also sets which of the two the calendar picks (Astryx's `mode`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CalendarValue {
    Single(Option<Date>),
    Range(Option<DateRange>),
}

impl CalendarValue {
    /// The selected date, when one is picked at a time.
    #[must_use]
    pub fn date(self) -> Option<Date> {
        match self {
            Self::Single(date) => date,
            Self::Range(_) => None,
        }
    }

    /// The selected range, when ranges are picked.
    #[must_use]
    pub fn range(self) -> Option<DateRange> {
        match self {
            Self::Single(_) => None,
            Self::Range(range) => range,
        }
    }
}

impl Default for CalendarValue {
    fn default() -> Self {
        Self::Single(None)
    }
}

impl From<Date> for CalendarValue {
    fn from(date: Date) -> Self {
        Self::Single(Some(date))
    }
}

impl From<Option<Date>> for CalendarValue {
    fn from(date: Option<Date>) -> Self {
        Self::Single(date)
    }
}

impl From<DateRange> for CalendarValue {
    fn from(range: DateRange) -> Self {
        Self::Range(Some(range))
    }
}

impl From<Option<DateRange>> for CalendarValue {
    fn from(range: Option<DateRange>) -> Self {
        Self::Range(range)
    }
}

type ChangeHandler = Rc<dyn Fn(&CalendarValue, &mut Window, &mut App)>;
type DateHandler = Rc<dyn Fn(&Date, &mut Window, &mut App)>;

/// Shows a month of a [`Calendar`] from outside it (Astryx's
/// `CalendarHandle`). Keep one and pass it with [`Calendar::handle`].
#[derive(Clone, Default)]
pub struct CalendarHandle {
    navigate: Rc<RefCell<Option<DateHandler>>>,
}

impl CalendarHandle {
    pub fn new() -> Self {
        Self::default()
    }

    /// Shows the month `date` is in, or asks the owner to when it controls
    /// the month. Does nothing before the calendar is first drawn.
    pub fn navigate_to(&self, date: Date, window: &mut Window, cx: &mut App) {
        let navigate = self.navigate.borrow().clone();
        if let Some(navigate) = navigate {
            navigate(&date, window, cx);
        }
    }
}

/// Days to pick a date or a range from, as Astryx's `Calendar`.
///
/// Controlled: `on_change` reports each date picked, or each range once both
/// its ends are, to store and pass back through [`value`](Self::value). A
/// range value, even an empty one, makes the calendar pick ranges; Escape
/// lets go of a first day picked.
///
/// Each month is one tab stop. The arrow keys move by a day or a week,
/// Home and End within the week (the month with Ctrl), and Page Up and Page
/// Down by a month (a year with Shift).
///
/// ```no_run
/// # use gpui_asterism::*;
/// # let due: Option<Date> = None;
/// Calendar::new("due")
///     .value(due)
///     .min(Date::constant(2026, 1, 5))
///     .on_change(|value, _, _| println!("{:?}", value.date()));
/// # let stay: Option<DateRange> = None;
/// Calendar::new("stay").value(stay).months(2);
/// ```
#[derive(IntoElement)]
pub struct Calendar {
    id: ElementId,
    value: CalendarValue,
    on_change: Option<ChangeHandler>,
    months: u8,
    constraints: DateConstraints,
    focus_date: Option<Date>,
    on_focus_date_change: Option<DateHandler>,
    handle: Option<CalendarHandle>,
    outside_days: bool,
    week_numbers: bool,
    variable_rows: bool,
    week_start: Weekday,
    style: StyleRefinement,
}

impl Calendar {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            value: CalendarValue::default(),
            on_change: None,
            months: 1,
            constraints: DateConstraints::default(),
            focus_date: None,
            on_focus_date_change: None,
            handle: None,
            outside_days: true,
            week_numbers: false,
            variable_rows: false,
            week_start: Weekday::Sunday,
            style: StyleRefinement::default(),
        }
    }

    /// The selection: a [`Date`] or a [`DateRange`], or an `Option` of one.
    #[must_use]
    pub fn value(mut self, value: impl Into<CalendarValue>) -> Self {
        self.value = value.into();
        self
    }

    /// Called with the date or the range picked, by reference so
    /// `cx.listener` fits.
    #[must_use]
    pub fn on_change(
        mut self,
        handler: impl Fn(&CalendarValue, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// How many months show side by side, 1 (the default) or 2. They wrap
    /// where there is no room for both.
    #[must_use]
    pub fn months(mut self, months: u8) -> Self {
        self.months = months.clamp(1, 2);
        self
    }

    /// The first date that can be picked.
    #[must_use]
    pub fn min(mut self, min: Date) -> Self {
        self.constraints.min = Some(min);
        self
    }

    /// The last date that can be picked.
    #[must_use]
    pub fn max(mut self, max: Date) -> Self {
        self.constraints.max = Some(max);
        self
    }

    /// Disables the dates `accepts` returns false for, such as weekends.
    /// Every constraint added must accept a date.
    #[must_use]
    pub fn date_constraint(mut self, accepts: impl Fn(&Date) -> bool + 'static) -> Self {
        self.constraints.tests.push(Rc::new(accepts));
        self
    }

    /// The bounds and constraints of the field the calendar picks for.
    #[must_use]
    pub(super) fn constraints(mut self, constraints: DateConstraints) -> Self {
        self.constraints = constraints;
        self
    }

    /// The least width that shows a month whole.
    pub(super) fn month_width(&self, t: &Tokens) -> f32 {
        let [_, right, _, left] = padding(t, matches!(self.value, CalendarValue::Range(_)));
        let columns = 7 + u8::from(self.week_numbers);
        let day = t.size.element_md.max(t.size.element_sm + 2.0 * INSET);
        (f32::from(columns) * day + left + right).max(MIN_WIDTH)
    }

    /// The most days a range spans, counting both its ends. Once a first
    /// day is picked, the days too far from it are disabled.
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

    /// A date in the month to show first. With
    /// [`on_focus_date_change`](Self::on_focus_date_change) it is always the
    /// month shown; alone, only the one the calendar opens on. By default
    /// that is the selection's, else today's, or the nearest with a date
    /// that can be picked.
    #[must_use]
    pub fn focus_date(mut self, date: Date) -> Self {
        self.focus_date = Some(date);
        self
    }

    /// Called with the first day of the month the user moves to.
    #[must_use]
    pub fn on_focus_date_change(
        mut self,
        handler: impl Fn(&Date, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_focus_date_change = Some(Rc::new(handler));
        self
    }

    /// Lets `handle` show another month.
    #[must_use]
    pub fn handle(mut self, handle: &CalendarHandle) -> Self {
        self.handle = Some(handle.clone());
        self
    }

    /// Whether a month's first and last weeks show the days of the months
    /// around it, which cannot be picked there. On by default.
    #[must_use]
    pub fn outside_days(mut self, shown: bool) -> Self {
        self.outside_days = shown;
        self
    }

    /// Whether each week starts with its ISO 8601 number.
    #[must_use]
    pub fn week_numbers(mut self, shown: bool) -> Self {
        self.week_numbers = shown;
        self
    }

    /// Gives each month only the weeks it needs, instead of always six.
    #[must_use]
    pub fn variable_rows(mut self, variable: bool) -> Self {
        self.variable_rows = variable;
        self
    }

    /// The day weeks start on, Sunday by default.
    #[must_use]
    pub fn week_starts_on(mut self, day: Weekday) -> Self {
        self.week_start = day;
        self
    }
}

impl Styled for Calendar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// The prop a calendar's theme rules match on.
fn mode(ranges: bool) -> (&'static str, &'static str) {
    ("mode", if ranges { "range" } else { "single" })
}

/// The calendar's padding: top, right, bottom, left.
fn padding(t: &Tokens, ranges: bool) -> [f32; 4] {
    t.component(Component::Calendar, &[mode(ranges)])
        .edges(Property::Padding)
        .unwrap_or([t.space.s3; 4])
}

/// A day's focus and texts, kept while it shows: formatting a date costs
/// more than drawing one.
#[derive(Clone)]
struct DayParts {
    focus: FocusHandle,
    id: SharedString,
    number: SharedString,
    label: SharedString,
}

impl DayParts {
    fn new(date: Date, locale: &str, cx: &mut App) -> Self {
        Self {
            focus: cx.focus_handle(),
            id: date.to_string().into(),
            number: i18n::format_number(locale, f64::from(date.day())).into(),
            label: datetime::full_date(date, locale).into(),
        }
    }
}

/// The day Tab lands on in a month.
struct TabStop {
    date: Date,
    /// The day the month last chose for it, before focus moved it.
    seed: Date,
}

/// A day a key moved to in a month that did not show yet.
struct PendingFocus {
    date: Date,
    /// The day the key was pressed on. Once focus leaves it for elsewhere,
    /// the move is off: an owner that shows the month later must not have
    /// focus stolen.
    from: FocusHandle,
}

/// What a calendar keeps between frames.
#[derive(Default)]
struct CalendarState {
    /// The first month shown, as its first day.
    month: Option<Date>,
    /// The first month of the last frame.
    drawn: Option<Date>,
    /// The first day picked of a range under way.
    anchor: Option<Date>,
    hovered: Option<Date>,
    locale: SharedString,
    days: HashMap<Date, DayParts>,
    /// By month.
    tab_stops: HashMap<Date, TabStop>,
    pending: Option<PendingFocus>,
    announcement: Option<SharedString>,
}

/// What the handlers of a frame share.
struct Shared {
    state: Entity<CalendarState>,
    constraints: DateConstraints,
    ranges: bool,
    anchor: Option<Date>,
    first: Date,
    last: Date,
    panes: i32,
    week_start: Weekday,
    controlled: bool,
    on_change: Option<ChangeHandler>,
    on_focus_date_change: Option<DateHandler>,
}

impl Shared {
    /// Makes `month` the first one shown, or asks the owner to.
    fn show(&self, month: Date, window: &mut Window, cx: &mut App) {
        if let Some(handler) = &self.on_focus_date_change {
            handler(&month, window, cx);
        }
        if !self.controlled {
            self.state.update(cx, |state, cx| {
                state.month = Some(month.first_of_month());
                cx.notify();
            });
        }
    }

    fn step_month(&self, months: i32, window: &mut Window, cx: &mut App) {
        self.show(add_months(self.first, months), window, cx);
    }

    /// The day a key goes to from `from`, if any.
    fn target(&self, from: Date, to: MoveTo, rtl: bool) -> Option<Date> {
        let step = |step| self.constraints.key_target(from, step, self.anchor);
        let forward = if rtl { -1 } else { 1 };
        let month = from.first_of_month();
        let mut days = month_weeks(month, self.week_start, false)
            .into_iter()
            .filter(|week| match to {
                MoveTo::WeekStart | MoveTo::WeekEnd => {
                    week.iter().any(|day| !day.outside && day.date == from)
                }
                _ => true,
            })
            .flatten()
            .filter(|day| !day.outside && self.constraints.allows(day.date, self.anchor))
            .map(|day| day.date);
        match to {
            MoveTo::Left => step(KeyStep::Days(-forward)),
            MoveTo::Right => step(KeyStep::Days(forward)),
            MoveTo::Up => step(KeyStep::Days(-7)),
            MoveTo::Down => step(KeyStep::Days(7)),
            MoveTo::PreviousMonth => step(KeyStep::Months(-1)),
            MoveTo::NextMonth => step(KeyStep::Months(1)),
            MoveTo::PreviousYear => step(KeyStep::Months(-12)),
            MoveTo::NextYear => step(KeyStep::Months(12)),
            MoveTo::WeekStart | MoveTo::MonthStart => days.next(),
            MoveTo::WeekEnd | MoveTo::MonthEnd => days.next_back(),
        }
    }

    fn move_focus(&self, to: MoveTo, window: &mut Window, cx: &mut App) {
        let state = self.state.read(cx);
        let Some((from, focus)) = state
            .days
            .iter()
            .find(|(_, day)| day.focus.is_focused(window))
            .map(|(date, day)| (*date, day.focus.clone()))
        else {
            cx.propagate();
            return;
        };
        let rtl = LayoutDirection::global(cx).is_rtl();
        let Some(date) = self.target(from, to, rtl) else {
            return;
        };
        let month = date.first_of_month();
        if self.first <= month && month <= self.last {
            let focus = state.days.get(&date).map(|day| day.focus.clone());
            if let Some(focus) = focus {
                window.focus(&focus, cx);
            }
            return;
        }
        self.state.update(cx, |state, _| {
            state.pending = Some(PendingFocus { date, from: focus });
        });
        // The least the months can move to show it.
        let first = if month < self.first {
            month
        } else {
            add_months(month, 1 - self.panes)
        };
        self.show(first, window, cx);
    }

    fn pick(&self, date: Date, window: &mut Window, cx: &mut App) {
        let value = if self.ranges {
            let pick = RangePick::new(self.anchor, date, self.constraints.min_span);
            let locale = i18n::locale(cx);
            let named = |date| datetime::full_date(date, locale).into();
            let message = match pick {
                RangePick::Start(date) => translate(
                    cx,
                    "@astryx.calendar.rangeStartAnnounce",
                    &[("date", named(date))],
                ),
                RangePick::Cleared => translate(
                    cx,
                    "@astryx.calendar.rangeClearedAnnounce",
                    &[("date", named(date))],
                ),
                RangePick::Complete(range) => translate(
                    cx,
                    "@astryx.calendar.rangeCompleteAnnounce",
                    &[("start", named(range.start)), ("end", named(range.end))],
                ),
            };
            self.state.update(cx, |state, cx| {
                state.anchor = match pick {
                    RangePick::Start(date) => Some(date),
                    RangePick::Cleared | RangePick::Complete(_) => None,
                };
                state.announcement = Some(message);
                cx.notify();
            });
            let RangePick::Complete(range) = pick else {
                return;
            };
            CalendarValue::from(range)
        } else {
            CalendarValue::from(date)
        };
        if let Some(on_change) = &self.on_change {
            on_change(&value, window, cx);
        }
    }

    fn hover(&self, date: Date, hovered: bool, cx: &mut App) {
        self.state.update(cx, |state, cx| {
            // A day may hear that the pointer left after the next one hears
            // that it came.
            let next = if hovered {
                Some(date)
            } else {
                state.hovered.filter(|other| *other != date)
            };
            if state.hovered != next {
                state.hovered = next;
                // The preview is all a hovered day changes.
                if state.anchor.is_some() {
                    cx.notify();
                }
            }
        });
    }
}

/// What the days of a frame are drawn from.
struct Paint {
    shared: Rc<Shared>,
    tokens: Rc<Tokens>,
    backdrop: Color,
    selected: Option<Date>,
    range: Option<DateRange>,
    preview: Option<DateRange>,
    today: Date,
    outside_days: bool,
    week_numbers: bool,
    variable_rows: bool,
}

/// How a theme paints a band.
#[derive(Clone, Copy)]
struct BandStyle {
    color: Color,
    /// Top-left, top-right, bottom-right, bottom-left, in place of the caps'.
    corners: Option<[f32; 4]>,
}

impl Paint {
    /// The theme's rules for the stretch of `range`'s band under `date`.
    fn band_style(&self, band: Component, range: Option<DateRange>, date: Date) -> BandStyle {
        let t = &self.tokens;
        let mut props = Vec::with_capacity(2);
        if range.is_some_and(|range| range.start == date) {
            props.push(("start", "start"));
        }
        if range.is_some_and(|range| range.end == date) {
            props.push(("end", "end"));
        }
        let base = match band {
            Component::CalendarRange => t.color.accent_muted,
            _ => t.color.overlay_hover,
        };
        let themed = t.component(band, &props);
        BandStyle {
            color: themed
                .color(Property::BackgroundColor, t.color.text_primary)
                .unwrap_or(base),
            corners: themed.edges(Property::BorderRadius),
        }
    }

    /// A stretch of a band under a day.
    fn band(&self, style: BandStyle, caps: BandCaps) -> Div {
        let radius = |capped: bool| if capped { self.tokens.radius.full } else { 0.0 };
        let inset = |capped: bool| px(if capped { INSET } else { 0.0 });
        let BandCaps { start, end } = caps;
        let [tl, tr, br, bl] = style
            .corners
            .unwrap_or_else(|| [start, end, end, start].map(radius));
        div()
            .absolute()
            .top(px(INSET))
            .bottom(px(INSET))
            .left(inset(start))
            .right(inset(end))
            .rounded_tl(px(tl))
            .rounded_tr(px(tr))
            .rounded_br(px(br))
            .rounded_bl(px(bl))
            .bg(style.color.hsla())
    }

    fn day_label(&self, date: Date, label: &SharedString, cx: &App) -> SharedString {
        let covered = self.range.filter(|range| range.contains(date));
        let key = if self.selected == Some(date) {
            "@astryx.calendar.daySelected"
        } else if let Some(range) = covered {
            match (range.start == date, range.end == date) {
                // The first day picked of a range under way is only its start.
                (true, true) if self.shared.anchor.is_none() => {
                    "@astryx.calendar.dayRangeStartAndEnd"
                }
                (true, _) => "@astryx.calendar.dayRangeStart",
                (_, true) => "@astryx.calendar.dayRangeEnd",
                _ => "@astryx.calendar.dayInRange",
            }
        } else {
            return label.clone();
        };
        translate(cx, key, &[("date", label.clone().into())])
    }

    fn day(
        &self,
        week: &[Day; 7],
        allowed: &[bool; 7],
        column: usize,
        parts: &DayParts,
        tab_stop: bool,
        window: &Window,
        cx: &App,
    ) -> AnyElement {
        let t = &self.tokens;
        let c = &t.color;
        let Day { date, outside } = week[column];
        let disabled = outside || !allowed[column];
        let range = band(week, allowed, column, self.range);
        let preview = band(week, allowed, column, self.preview);
        let endpoint = !outside
            && (self.selected == Some(date)
                || self
                    .range
                    .is_some_and(|range| range.start == date || range.end == date));
        let (fill, ink) = if endpoint {
            (c.accent, c.on_accent)
        } else if outside {
            (Color::rgba(0), c.text_secondary)
        } else {
            (Color::rgba(0), c.text_primary)
        };
        let is_today = !outside && date == self.today;
        let marker = (is_today && self.selected != Some(date)).then_some(if range.is_some() {
            ("today-in-range", c.text_primary)
        } else {
            ("today-only", c.border_emphasized)
        });
        let mut props = Vec::with_capacity(5);
        if endpoint {
            props.push(("selected", "selected"));
        }
        if is_today {
            props.push(("today", "today"));
        }
        if disabled {
            props.push(("disabled", "disabled"));
        }
        if range.is_some() {
            props.push(("in-range", "in-range"));
        }
        if let Some((marker, _)) = marker {
            props.push(("marker", marker));
        }
        let themed = t.component(Component::CalendarDay, &props);
        let ink = themed.color(Property::Color, ink).unwrap_or(ink);
        let fill_in = |states: &[&'static str]| {
            states
                .iter()
                .fold(themed, |style, state| style.state(state))
                .color(Property::BackgroundColor, ink)
                .unwrap_or(fill)
        };
        let (hover, pressed) = (fill_in(&[":hover"]), fill_in(&[":hover", ":active"]));
        let fill = fill_in(&[]);
        let frame = ThemedBox::new(&themed, t.radius.full, ink, window);
        let weight = themed
            .number(Property::FontWeight)
            .unwrap_or(t.font.weight.normal);
        let day_shadows = match themed.shadow(Property::BoxShadow) {
            Some(layers) => layers.to_vec(),
            None => marker
                .map(|(_, color)| ShadowLayer {
                    x: 0.0,
                    y: 0.0,
                    blur: 0.0,
                    spread: 1.0,
                    inset: true,
                    color,
                })
                .into_iter()
                .collect(),
        };
        let range = range.map(|caps| {
            (
                self.band_style(Component::CalendarRange, self.range, date),
                caps,
            )
        });
        let preview = preview.map(|caps| {
            let style = self.band_style(Component::CalendarRangePreview, self.preview, date);
            (style, caps)
        });
        let fade = disabled.then(|| {
            let backdrop = [range, preview]
                .into_iter()
                .flatten()
                .fold(self.backdrop, |under, (band, _)| band.color.over(under));
            Fade {
                opacity: DISABLED_OPACITY,
                backdrop,
            }
        });
        // A number and a ring on nothing are one layer, which fades exactly
        // over the bands.
        let on_day = |color: Color| match fade {
            Some(fade) if fill.a > 0 => fade.over(color, fill),
            Some(fade) => color.with_alpha_factor(fade.opacity),
            None => color,
        };
        let day_shadows: Vec<ShadowLayer> = day_shadows
            .into_iter()
            .map(|layer| ShadowLayer {
                color: match fade {
                    Some(fade) if !layer.inset => layer.color.with_alpha_factor(fade.opacity),
                    _ => on_day(layer.color),
                },
                ..layer
            })
            .collect();
        let day_shadows = shadows(&day_shadows);
        let hover = c.overlay_hover.over(hover).hsla();
        let pressed = c.overlay_pressed.over(pressed).hsla();
        let focus = ControlFocus::with_handle(parts.focus.clone(), disabled, window);
        let ring = focus.ring_edges(t, t.focus.outline_color, frame.corners, [frame.border.0; 4]);

        let circle = frame
            .apply(div())
            .id("circle")
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .min_w(px(t.size.element_sm))
            .min_h(px(t.size.element_sm))
            .type_style(&t.text.body)
            .font_weight(FontWeight(weight))
            .text_color(on_day(ink).hsla())
            .when(fill.a > 0, |this| {
                this.bg(fade.map_or(fill, |fade| fade.color(fill)).hsla())
            })
            .when(!day_shadows.is_empty(), |this| this.shadow(day_shadows))
            .when(!disabled, |this| {
                this.group_hover(DAY_GROUP, move |s| s.bg(hover))
                    .group_active(DAY_GROUP, move |s| s.bg(pressed))
            })
            .child(parts.number.clone())
            .children(ring);
        let shared = self.shared.clone();
        let hovered = shared.clone();
        let button = mirror::Button::new(parts.id.clone())
            .group(DAY_GROUP)
            .p(px(INSET))
            .accessibility_label(self.day_label(date, &parts.label, cx))
            .when(is_today, |this| this.aria_current(AriaCurrent::Date))
            .track_focus(&focus.handle)
            // The day of another month is there twice with two months.
            .focusable(!outside)
            .tab_stop(tab_stop)
            .disabled(disabled)
            .when(!disabled, |this| {
                this.cursor_pointer()
                    .on_click(move |_, window, cx| shared.pick(date, window, cx))
            })
            .when(!disabled && self.shared.ranges, |this| {
                this.on_hover(move |over, _, cx| hovered.hover(date, *over, cx))
            })
            .child(circle);
        self.cell()
            .id(("day", column))
            .role(Role::GridCell)
            .aria_column_index(column + 1)
            .when(
                !outside && (self.selected == Some(date) || range.is_some()),
                |this| this.aria_selected(true),
            )
            .children(range.map(|(style, caps)| self.band(style, caps)))
            .children(preview.map(|(style, caps)| self.band(style, caps)))
            .child(button)
            .into_any_element()
    }

    /// An empty cell of a week.
    fn cell(&self) -> Div {
        div()
            .relative()
            .flex()
            .items_center()
            .justify_center()
            .min_h(px(self.tokens.size.element_md))
    }

    /// A row of a month: its week number's cell, then its seven days'.
    fn row(&self, index: usize, number: Option<AnyElement>, cells: Vec<AnyElement>) -> AnyElement {
        div()
            .id(("week", index))
            .role(Role::Row)
            .aria_row_index(index + 1)
            .flex()
            .children(number)
            .child(
                div()
                    .flex_1()
                    .grid()
                    .grid_cols_min_content(7)
                    .children(cells),
            )
            .into_any_element()
    }

    fn header(&self, cx: &App) -> AnyElement {
        let t = &self.tokens;
        let locale = i18n::locale(cx);
        let names = datetime::weekday_names(locale);
        let height = t.size.element_md + t.space.s1;
        let cells = (0..7_usize)
            .map(|column| {
                let start = self.shared.week_start.to_sunday_zero_offset() as usize;
                let name = SharedString::from(names[(start + column) % 7]);
                self.cell()
                    .id(("weekday", column))
                    .role(Role::ColumnHeader)
                    .aria_label(name.clone())
                    .min_w(px(t.size.element_md))
                    .h(px(height))
                    .pb(px(t.space.s1))
                    .child(wrapped_text(name))
                    .into_any_element()
            })
            .collect();
        let number = self.week_numbers.then(|| {
            div()
                .id("weeks")
                .role(Role::ColumnHeader)
                .aria_label(datetime::week_name(locale))
                .flex_none()
                .w(px(t.size.element_md))
                .into_any_element()
        });
        div()
            .type_style(&t.text.supporting)
            .font_weight(FontWeight(t.font.weight.normal))
            .text_color(t.color.text_secondary.hsla())
            .child(self.row(0, number, cells))
            .into_any_element()
    }

    /// The month starting on `first`, as the calendar's `index`th.
    fn month(&self, index: usize, first: Date, window: &Window, cx: &App) -> AnyElement {
        let t = &self.tokens;
        let locale = i18n::locale(cx);
        let weeks = month_weeks(first, self.shared.week_start, self.variable_rows);
        let state = self.shared.state.read(cx);
        let tab_stop = state.tab_stops.get(&first).map(|stop| stop.date);
        let rows = weeks.iter().enumerate().map(|(row, week)| {
            let allowed =
                week.map(|day| self.shared.constraints.allows(day.date, self.shared.anchor));
            let number = self.week_numbers.then(|| {
                let number = i18n::format_number(locale, f64::from(week_number(week)));
                let number = SharedString::from(number);
                div()
                    .id("number")
                    .role(Role::RowHeader)
                    .aria_label(number.clone())
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(t.size.element_md))
                    .type_style(&t.text.supporting)
                    .font_weight(FontWeight(t.font.weight.normal))
                    .text_color(t.color.text_secondary.hsla())
                    .child(number)
                    .into_any_element()
            });
            let cells = (0..7)
                .map(|column| {
                    let day = week[column];
                    match state.days.get(&day.date) {
                        Some(parts) if !day.outside || self.outside_days => {
                            let tab_stop = !day.outside && tab_stop == Some(day.date);
                            self.day(week, &allowed, column, parts, tab_stop, window, cx)
                        }
                        _ => self
                            .cell()
                            .id(("day", column))
                            .role(Role::GridCell)
                            .aria_column_index(column + 1)
                            .into_any_element(),
                    }
                })
                .collect();
            self.row(row + 1, number, cells)
        });
        let shared = self.shared.clone();
        div()
            .id(("month", index))
            .test_support()
            .key_context(GRID_CONTEXT)
            .role(Role::Grid)
            .aria_label(datetime::month_label(first, locale))
            .when(self.shared.ranges, |this| {
                this.aria(accesskit::Node::set_multiselectable)
            })
            .aria_row_count(weeks.len() + 1)
            .aria_column_count(7 + usize::from(self.week_numbers))
            .flex_1()
            .on_action(move |to: &MoveTo, window, cx| shared.move_focus(*to, window, cx))
            .child(self.header(cx))
            .children(rows)
            .into_any_element()
    }
}

impl CalendarState {
    /// Keeps what the months shown need, and lets go of the rest.
    fn lay_out(
        &mut self,
        months: &[Date],
        shared: &Shared,
        selected: Option<Date>,
        today: Date,
        window: &Window,
        cx: &mut App,
    ) {
        let locale = SharedString::from(i18n::locale(cx).to_owned());
        if self.locale != locale {
            // The days' texts are the other locale's.
            for (date, parts) in &mut self.days {
                *parts = DayParts {
                    focus: parts.focus.clone(),
                    ..DayParts::new(*date, &locale, cx)
                };
            }
            self.locale = locale;
        }
        let shown: Vec<Date> = months
            .iter()
            .flat_map(|month| month_weeks(*month, shared.week_start, false))
            .flatten()
            .map(|day| day.date)
            .collect();
        self.days
            .retain(|date, _| shown.iter().any(|shown| shown == date));
        for date in shown {
            self.days
                .entry(date)
                .or_insert_with(|| DayParts::new(date, &self.locale, cx));
        }

        self.tab_stops.retain(|month, _| months.contains(month));
        let allowed = |date: Date| shared.constraints.allows(date, shared.anchor);
        for &month in months {
            let within = |date: &Date| date.first_of_month() == month && allowed(*date);
            let seed = selected
                .filter(within)
                .or(Some(today).filter(within))
                .or_else(|| shared.constraints.first_enabled(month, shared.anchor));
            let Some(seed) = seed else {
                self.tab_stops.remove(&month);
                continue;
            };
            let stop = self
                .tab_stops
                .entry(month)
                .or_insert(TabStop { date: seed, seed });
            if stop.seed != seed || !allowed(stop.date) {
                *stop = TabStop { date: seed, seed };
            }
            let focused = self
                .days
                .iter()
                .find(|(date, day)| within(date) && day.focus.is_focused(window));
            if let Some((date, _)) = focused {
                stop.date = *date;
            }
        }
    }

    /// The day a key moved to, once its month shows and focus still waits
    /// for it.
    fn claim_focus(&mut self, months: &[Date], window: &Window) -> Option<FocusHandle> {
        let pending = self.pending.take()?;
        if !pending.from.is_focused(window) {
            return None;
        }
        let month = pending.date.first_of_month();
        if !months.contains(&month) {
            self.pending = Some(pending);
            return None;
        }
        if let Some(stop) = self.tab_stops.get_mut(&month) {
            stop.date = pending.date;
        }
        self.days.get(&pending.date).map(|day| day.focus.clone())
    }
}

impl RenderOnce for Calendar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| CalendarState::default());
        let today = clock::today(cx);
        let panes = i32::from(self.months);
        let ranges = matches!(self.value, CalendarValue::Range(_));
        let selected = self.value.date();
        let controlled = self
            .focus_date
            .filter(|_| self.on_focus_date_change.is_some());
        let opening = || {
            let value = selected.or(self.value.range().map(|range| range.start));
            self.constraints
                .opening_month(self.focus_date, value, today, panes)
        };
        let first = state.update(cx, |state, _| match controlled {
            Some(date) => date.first_of_month(),
            None => *state.month.get_or_insert_with(opening),
        });
        let months: Vec<Date> = (0..panes).map(|n| add_months(first, n)).collect();
        let last = months[months.len() - 1];
        let title: SharedString = months
            .iter()
            .map(|month| datetime::month_label(*month, i18n::locale(cx)))
            .collect::<Vec<_>>()
            .join(" – ")
            .into();
        let anchor = state.read(cx).anchor.filter(|_| ranges);
        let shared = Rc::new(Shared {
            state: state.clone(),
            constraints: self.constraints,
            ranges,
            anchor,
            first,
            last,
            panes,
            week_start: self.week_start,
            controlled: controlled.is_some(),
            on_change: self.on_change,
            on_focus_date_change: self.on_focus_date_change,
        });
        let (focus, hovered, message) = state.update(cx, |state, cx| {
            state.lay_out(&months, &shared, selected, today, window, cx);
            // The month a calendar opens on is not a change to announce.
            if state
                .drawn
                .replace(first)
                .is_some_and(|drawn| drawn != first)
            {
                state.announcement = Some(title.clone());
            }
            (
                state.claim_focus(&months, window),
                state.hovered,
                state.announcement.clone(),
            )
        });
        if let Some(focus) = focus {
            window.focus(&focus, cx);
        }
        if let Some(handle) = &self.handle {
            // Only what it takes: whoever keeps the handle is often what
            // `on_change` holds, and the two would keep each other alive.
            let controlled = shared.controlled;
            let on_focus_date_change = shared.on_focus_date_change.clone().filter(|_| controlled);
            let state = shared.state.downgrade();
            *handle.navigate.borrow_mut() = Some(Rc::new(move |date, window, cx| {
                if let Some(ask) = &on_focus_date_change {
                    ask(date, window, cx);
                } else if !controlled {
                    state
                        .update(cx, |state, cx| {
                            state.month = Some(date.first_of_month());
                            cx.notify();
                        })
                        .ok();
                }
            }));
        }

        let t = cx.tokens();
        let rtl = LayoutDirection::global(cx).is_rtl();
        let range = match anchor {
            Some(anchor) => Some(DateRange::new(anchor, anchor)),
            None => self.value.range(),
        };
        let preview = anchor
            .zip(hovered)
            .filter(|(anchor, hovered)| anchor != hovered)
            .map(|(anchor, hovered)| DateRange::new(anchor, hovered));
        let paint = Paint {
            shared: shared.clone(),
            tokens: t.clone(),
            backdrop: current_backdrop(cx),
            selected,
            range,
            preview,
            today,
            outside_days: self.outside_days,
            week_numbers: self.week_numbers,
            variable_rows: self.variable_rows,
        };
        let panes: Vec<AnyElement> = months
            .iter()
            .enumerate()
            .map(|(index, month)| paint.month(index, *month, window, cx))
            .collect();

        let icons = cx.theme().astryx().icons;
        let rem = f32::from(window.rem_size());
        let nav = |id: &'static str, key: &str, forward: bool, enabled: bool| {
            let glyph = if forward == rtl {
                Glyph::ChevronLeft
            } else {
                Glyph::ChevronRight
            };
            let shared = shared.clone();
            let mut props = vec![("nav", if forward { "next" } else { "prev" })];
            if !enabled {
                props.push(("disabled", "disabled"));
            }
            let themed = t.component(Component::CalendarNav, &props);
            let ink = themed.color(Property::Color, t.color.text_primary);
            let fill = themed.color(
                Property::BackgroundColor,
                ink.unwrap_or(t.color.text_primary),
            );
            let corners = themed.edges(Property::BorderRadius);
            IconButton::new(
                id,
                translate(cx, key, &[]),
                current_color_icon(glyph.of(icons), rem, 0.0),
            )
            .variant(ButtonVariant::Ghost)
            .when_some(ink, IconButton::text_primary)
            .when_some(fill, IconButton::fill)
            .when_some(corners, |this, [radius, ..]| this.radius(radius))
            .inert(!enabled)
            .on_click(move |_, window, cx| {
                shared.step_month(if forward { 1 } else { -1 }, window, cx);
            })
        };
        let previous = nav(
            "previous",
            "@astryx.calendar.previousMonth",
            false,
            shared.constraints.has_before(first),
        );
        let next = nav(
            "next",
            "@astryx.calendar.nextMonth",
            true,
            shared.constraints.has_after(last),
        );

        let refinement = self.style;
        let props = [mode(ranges)];
        let themed = t.component(Component::Calendar, &props);
        let fill = themed.color(Property::BackgroundColor, t.color.text_primary);
        let shadow = themed.shadow(Property::BoxShadow);
        let [top, right, bottom, left] = padding(&t, ranges);
        ThemedBox::new(&themed, 0.0, t.color.text_primary, window)
            .apply(div())
            .id(self.id.clone())
            .key_context(CONTEXT)
            .when(anchor.is_some(), |this| {
                this.on_action(move |_: &Cancel, _, cx| {
                    state.update(cx, |state, cx| {
                        state.anchor = None;
                        cx.notify();
                    });
                })
            })
            .relative()
            .min_w(px(MIN_WIDTH))
            .pt(px(top))
            .pr(px(right))
            .pb(px(bottom))
            .pl(px(left))
            .when_some(fill, |this, fill| this.bg(fill.hsla()))
            .when_some(shadow, |this, layers| this.shadow(shadows(layers)))
            .font_stack(cx.theme().body_font())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(t.space.s2))
                    .mb(px(t.space.s2))
                    .child(previous)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_center()
                            .type_style(&t.text.label)
                            .font_weight(FontWeight(t.font.weight.semibold))
                            .text_color(t.color.text_primary.hsla())
                            .child(wrapped_text(title).read(window, cx)),
                    )
                    .child(next),
            )
            .child(div().flex().flex_wrap().gap(px(t.space.s4)).children(panes))
            .when_some(message, |this, message| {
                this.child(announcement(
                    ElementId::NamedChild(Arc::new(self.id), "calendar".into()),
                    message,
                ))
            })
            .map(|mut this| {
                this.style().refine(&refinement);
                this
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar_builder() {
        let (from, to) = (Date::constant(2026, 1, 5), Date::constant(2026, 1, 9));
        let handle = CalendarHandle::new();
        let calendar = Calendar::new("stay")
            .value(DateRange::new(to, from))
            .on_change(|_, _, _| {})
            .months(7)
            .min(from)
            .max(to)
            .date_constraint(|date| date.weekday() != Weekday::Sunday)
            .min_range_span(2)
            .max_range_span(4)
            .focus_date(to)
            .on_focus_date_change(|_, _, _| {})
            .handle(&handle)
            .outside_days(false)
            .week_numbers(true)
            .variable_rows(true)
            .week_starts_on(Weekday::Monday);
        assert_eq!(
            calendar.value.range(),
            Some(DateRange {
                start: from,
                end: to
            })
        );
        assert_eq!(calendar.value.date(), None);
        assert_eq!(calendar.months, 2);
        let constraints = &calendar.constraints;
        assert_eq!((constraints.min, constraints.max), (Some(from), Some(to)));
        assert_eq!(
            (constraints.min_span, constraints.max_span),
            (Some(2), Some(4))
        );
        assert_eq!(constraints.tests.len(), 1);
        assert_eq!(calendar.focus_date, Some(to));
        assert!(calendar.on_change.is_some() && calendar.on_focus_date_change.is_some());
        assert!(calendar.handle.is_some());
        assert!(!calendar.outside_days && calendar.week_numbers && calendar.variable_rows);
        assert_eq!(calendar.week_start, Weekday::Monday);
    }

    #[test]
    fn values_name_what_they_pick() {
        let date = Date::constant(2026, 1, 5);
        assert_eq!(CalendarValue::from(date).date(), Some(date));
        assert_eq!(CalendarValue::from(None::<Date>), CalendarValue::default());
        assert_eq!(
            CalendarValue::from(None::<DateRange>),
            CalendarValue::Range(None)
        );
    }
}
