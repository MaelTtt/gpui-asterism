//! The date rules behind [`Calendar`](super::Calendar): the days a month's
//! grid holds, the month it opens on, which days can be picked, what a pick
//! in a range does, and where a key moves.
//!
//! Months are Gregorian and written as their first day.

use std::rc::Rc;

use jiff::{
    ToSpan as _,
    civil::{Date, Weekday},
};

/// The furthest a key looks for an enabled day, in days (`resolveKeyTarget`
/// in Astryx's `calendarPicking.ts`).
const KEY_SEARCH_DAYS: i64 = 366;

/// A first and a last day, both included, as Astryx's `DateRange`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DateRange {
    pub start: Date,
    pub end: Date,
}

impl DateRange {
    /// The days between two dates, given in either order.
    #[must_use]
    pub fn new(a: Date, b: Date) -> Self {
        Self {
            start: a.min(b),
            end: a.max(b),
        }
    }

    #[must_use]
    pub fn contains(&self, date: Date) -> bool {
        self.start <= date && date <= self.end
    }
}

/// `date` moved by `days`, or `None` past the dates `jiff` has.
pub(super) fn add_days(date: Date, days: i32) -> Option<Date> {
    date.checked_add(days.days()).ok()
}

/// `date` moved by `months`, on the last day of a month too short for it.
/// It stays put past the dates `jiff` has.
pub(super) fn add_months(date: Date, months: i32) -> Date {
    date.checked_add(months.months()).unwrap_or(date)
}

/// Days from `a` to `b`, negative when `b` is before.
fn days_between(a: Date, b: Date) -> i64 {
    a.duration_until(b).as_hours() / 24
}

/// One cell of a month's grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Day {
    pub date: Date,
    /// Whether it belongs to the month before or after.
    pub outside: bool,
}

/// The weeks of the month starting on `first`, seven days each: six of
/// them, or with `variable_rows` as many as the month needs.
pub(super) fn month_weeks(first: Date, week_start: Weekday, variable_rows: bool) -> Vec<[Day; 7]> {
    let leading = i32::from(first.weekday().since(week_start));
    let length = i32::from(first.days_in_month());
    let rows = if variable_rows {
        (leading + length + 6) / 7
    } else {
        6
    };
    (0..rows)
        .map(|row| {
            std::array::from_fn(|column| {
                let offset = row * 7 + column as i32 - leading;
                Day {
                    date: add_days(first, offset).unwrap_or(first),
                    outside: offset < 0 || offset >= length,
                }
            })
        })
        .collect()
}

/// The ISO 8601 number of a row's week: that of its Thursday, which is in
/// the week most of the row's days are in, wherever rows start.
pub(super) fn week_number(week: &[Day; 7]) -> i8 {
    week.iter()
        .find(|day| day.date.weekday() == Weekday::Thursday)
        .map_or(1, |day| day.date.iso_week_date().week())
}

type DateTest = Rc<dyn Fn(&Date) -> bool>;

/// Which days can be picked.
#[derive(Clone, Default)]
pub(super) struct DateConstraints {
    pub min: Option<Date>,
    pub max: Option<Date>,
    /// A day needs every one of them to accept it.
    pub tests: Vec<DateTest>,
    /// The fewest and most days a range holds, counting both ends.
    pub min_span: Option<u32>,
    pub max_span: Option<u32>,
}

impl DateConstraints {
    /// Whether `date` is between the bounds.
    pub(super) fn in_bounds(&self, date: Date) -> bool {
        self.min.is_none_or(|min| date >= min) && self.max.is_none_or(|max| date <= max)
    }

    /// Whether `date` can be picked, with `anchor` the first day picked of
    /// a range under way. The anchor stays enabled whatever the least span,
    /// so that it can be let go of.
    pub(super) fn allows(&self, date: Date, anchor: Option<Date>) -> bool {
        let in_span = anchor.is_none_or(|anchor| {
            let distance = days_between(anchor, date).abs();
            self.max_span.is_none_or(|max| distance < i64::from(max))
                && (distance == 0
                    || self
                        .min_span
                        .is_none_or(|min| distance >= i64::from(min) - 1))
        });
        self.in_bounds(date) && in_span && self.tests.iter().all(|test| test(&date))
    }

    /// Whether `range` can be picked whole, as a preset is: both its ends
    /// can, and it is neither too short nor too long.
    pub(super) fn allows_range(&self, range: DateRange) -> bool {
        let days = days_between(range.start, range.end).abs() + 1;
        self.max_span.is_none_or(|max| days <= i64::from(max))
            && self.min_span.is_none_or(|min| days >= i64::from(min))
            && self.allows(range.start, None)
            && self.allows(range.end, None)
    }

    /// Whether a day before the month `first` can be reached.
    pub(super) fn has_before(&self, first: Date) -> bool {
        self.min.is_none_or(|min| min < first)
    }

    /// Whether a day after the month `last` can be reached.
    pub(super) fn has_after(&self, last: Date) -> bool {
        self.max.is_none_or(|max| max > last.last_of_month())
    }

    /// The month a calendar of `panes` months opens on (Astryx's
    /// `getInitialFocusDate`): the one of `focus`, else of `value`, else of
    /// today or the bound nearest to it. The last two move back when a later
    /// pane would lie wholly past `max`, though not before `min`'s month.
    pub(super) fn opening_month(
        &self,
        focus: Option<Date>,
        value: Option<Date>,
        today: Date,
        panes: i32,
    ) -> Date {
        if let Some(focus) = focus {
            return focus.first_of_month();
        }
        let min = self.min.map(Date::first_of_month);
        // The first pane that puts `max`'s month in the last one.
        let last_start = |max: Date| add_months(max.first_of_month(), 1 - panes);
        if value.is_none() {
            if let Some(min) = self.min.filter(|min| today < *min) {
                return min.first_of_month();
            }
            if let Some(max) = self.max.filter(|max| today > *max) {
                let start = last_start(max);
                return min.map_or(start, |min| start.max(min));
            }
        }
        let month = value.unwrap_or(today).first_of_month();
        match self.max {
            Some(max) if month > last_start(max) && month <= max.first_of_month() => {
                let start = min.map_or(last_start(max), |min| last_start(max).max(min));
                start.min(month)
            }
            _ => month,
        }
    }

    /// The day a key moves to from `from`, or `None` when it goes nowhere.
    ///
    /// A step of days skips the disabled ones in its direction. A step of
    /// months keeps the day of the month, and on a disabled one takes the
    /// month's first enabled day. Only a day past a bound stops a step, never
    /// the change of month itself.
    pub(super) fn key_target(
        &self,
        from: Date,
        step: KeyStep,
        anchor: Option<Date>,
    ) -> Option<Date> {
        match step {
            KeyStep::Days(days) => {
                let mut date = add_days(from, days)?;
                while days_between(from, date).abs() <= KEY_SEARCH_DAYS && self.in_bounds(date) {
                    if self.allows(date, anchor) {
                        return Some(date);
                    }
                    date = add_days(date, days)?;
                }
                None
            }
            KeyStep::Months(months) => {
                let date = add_months(from, months);
                if date == from || !self.in_bounds(date) {
                    return None;
                }
                if self.allows(date, anchor) {
                    return Some(date);
                }
                self.first_enabled(date.first_of_month(), anchor)
            }
        }
    }

    /// The first day of the month `first` that can be picked.
    pub(super) fn first_enabled(&self, first: Date, anchor: Option<Date>) -> Option<Date> {
        (0..i32::from(first.days_in_month()))
            .filter_map(|offset| add_days(first, offset))
            .find(|date| self.allows(*date, anchor))
    }
}

/// How far a key moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum KeyStep {
    Days(i32),
    Months(i32),
}

/// What picking a day does to a range (Astryx's `pickRangeDay`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RangePick {
    /// It is the first day picked.
    Start(Date),
    /// It was the first day already, which a range of one day would be too
    /// short for: the range starts over.
    Cleared,
    Complete(DateRange),
}

impl RangePick {
    pub(super) fn new(anchor: Option<Date>, date: Date, min_span: Option<u32>) -> Self {
        match anchor {
            None => Self::Start(date),
            Some(anchor) if anchor == date && min_span.is_some_and(|min| min > 1) => Self::Cleared,
            Some(anchor) => Self::Complete(DateRange::new(anchor, date)),
        }
    }
}

/// Which ends of a day's stretch of a band are round.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct BandCaps {
    pub start: bool,
    pub end: bool,
}

/// The band over the day at `column` of a week when `range` covers it. It
/// ends at the range's ends, at the row's, and beside a day that breaks it:
/// a disabled one or one of another month.
pub(super) fn band(
    week: &[Day; 7],
    enabled: &[bool; 7],
    column: usize,
    range: Option<DateRange>,
) -> Option<BandCaps> {
    let range = range?;
    let day = week[column];
    if day.outside || !range.contains(day.date) {
        return None;
    }
    let continues = |column: usize| {
        week.get(column)
            .is_some_and(|day| !day.outside && enabled[column] && range.contains(day.date))
    };
    Some(BandCaps {
        start: day.date == range.start || column == 0 || !continues(column - 1),
        end: day.date == range.end || !continues(column + 1),
    })
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    fn bounds(min: Option<Date>, max: Option<Date>) -> DateConstraints {
        DateConstraints {
            min,
            max,
            ..DateConstraints::default()
        }
    }

    #[test]
    fn months_fill_their_weeks() {
        // January 2026 starts on a Thursday.
        let first = date(2026, 1, 1);
        let weeks = month_weeks(first, Weekday::Sunday, false);
        assert_eq!(weeks.len(), 6);
        assert_eq!(weeks[0][0].date, date(2025, 12, 28));
        assert!(weeks[0][3].outside && !weeks[0][4].outside);
        assert!(!weeks[4][6].outside && weeks[5][0].outside);
        assert_eq!(month_weeks(first, Weekday::Sunday, true).len(), 5);
        // February 2026 is four whole weeks from Sunday, five from Monday.
        let february = date(2026, 2, 1);
        assert_eq!(month_weeks(february, Weekday::Sunday, true).len(), 4);
        let weeks = month_weeks(february, Weekday::Monday, true);
        assert_eq!(weeks.len(), 5);
        assert_eq!(weeks[0][0].date, date(2026, 1, 26));
    }

    #[test]
    fn weeks_are_numbered_by_their_thursday() {
        let number = |first, start, row: usize| week_number(&month_weeks(first, start, false)[row]);
        // Sunday 28 December 2025 is in ISO week 52, its row's Thursday in 1.
        assert_eq!(number(date(2026, 1, 1), Weekday::Sunday, 0), 1);
        assert_eq!(number(date(2026, 1, 1), Weekday::Monday, 0), 1);
        // 1 January 2027 is a Friday, in the last week of 2026.
        assert_eq!(number(date(2027, 1, 1), Weekday::Monday, 0), 53);
        assert_eq!(number(date(2027, 1, 1), Weekday::Monday, 1), 1);
    }

    #[test]
    fn a_calendar_opens_where_days_can_be_picked() {
        let today = date(2026, 5, 20);
        let month = |m| date(2026, m, 1);
        let open = |c: &DateConstraints, panes| c.opening_month(None, None, today, panes);

        assert_eq!(open(&bounds(None, None), 2), month(5));
        assert_eq!(open(&bounds(Some(date(2026, 9, 4)), None), 1), month(9));
        assert_eq!(open(&bounds(None, Some(date(2026, 2, 4))), 1), month(2));
        // The last of two panes shows `max`'s month.
        assert_eq!(open(&bounds(None, Some(date(2026, 2, 4))), 2), month(1));
        assert_eq!(open(&bounds(None, Some(today)), 2), month(4));
        assert_eq!(open(&bounds(None, Some(date(2026, 6, 1))), 2), month(5));
        // But the first never goes before `min`'s.
        let february = bounds(Some(date(2026, 2, 1)), Some(date(2026, 2, 4)));
        assert_eq!(open(&february, 2), month(2));
        let may = bounds(Some(date(2026, 5, 2)), Some(date(2026, 5, 25)));
        assert_eq!(open(&may, 2), month(5));

        // A value shows, past the bounds too, and `focus` goes first.
        let value = Some(date(2026, 8, 9));
        assert_eq!(february.opening_month(None, value, today, 2), month(8));
        assert_eq!(
            bounds(None, Some(date(2026, 8, 31))).opening_month(None, value, today, 2),
            month(7)
        );
        let focus = Some(date(2026, 11, 30));
        assert_eq!(february.opening_month(focus, value, today, 2), month(11));
    }

    #[test]
    fn days_are_picked_within_the_constraints() {
        let mut c = bounds(Some(date(2026, 1, 5)), Some(date(2026, 1, 25)));
        assert!(!c.allows(date(2026, 1, 4), None) && c.allows(date(2026, 1, 5), None));
        assert!(c.allows(date(2026, 1, 25), None) && !c.allows(date(2026, 1, 26), None));
        assert!(!c.has_before(date(2026, 1, 1)) && !c.has_after(date(2026, 1, 1)));
        assert!(c.has_before(date(2026, 2, 1)) && c.has_after(date(2025, 12, 1)));

        c.tests
            .push(Rc::new(|date| date.weekday() != Weekday::Sunday));
        assert!(!c.allows(date(2026, 1, 11), None));

        // Spans count both ends, either way, once a day is picked.
        (c.min_span, c.max_span) = (Some(3), Some(5));
        let anchor = Some(date(2026, 1, 14));
        assert!(c.allows(date(2026, 1, 20), None));
        let allowed: Vec<i8> = (5..=25)
            .filter(|&day| c.allows(date(2026, 1, day), anchor))
            .collect();
        assert_eq!(allowed, [10, 12, 14, 16, 17]);
    }

    #[test]
    fn a_second_pick_ends_the_range() {
        let (a, b) = (date(2026, 1, 10), date(2026, 1, 14));
        assert_eq!(RangePick::new(None, a, None), RangePick::Start(a));
        let range = DateRange { start: a, end: b };
        assert_eq!(RangePick::new(Some(a), b, None), RangePick::Complete(range));
        assert_eq!(RangePick::new(Some(b), a, None), RangePick::Complete(range));
        assert_eq!(
            RangePick::new(Some(a), a, Some(1)),
            RangePick::Complete(DateRange { start: a, end: a })
        );
        assert_eq!(RangePick::new(Some(a), a, Some(2)), RangePick::Cleared);
    }

    #[test]
    fn keys_skip_disabled_days_and_stop_at_the_bounds() {
        let mut c = bounds(Some(date(2026, 1, 27)), Some(date(2026, 4, 10)));
        let go = |c: &DateConstraints, from, step| c.key_target(from, step, None);
        let from = date(2026, 2, 3);
        assert_eq!(
            go(&c, from, KeyStep::Days(-7)),
            Some(date(2026, 1, 27)),
            "a bound stops the day, not the month"
        );
        assert_eq!(go(&c, date(2026, 1, 27), KeyStep::Days(-1)), None);
        assert_eq!(
            go(&c, date(2026, 1, 31), KeyStep::Months(1)),
            Some(date(2026, 2, 28))
        );
        assert_eq!(go(&c, from, KeyStep::Months(-1)), None);
        assert_eq!(go(&c, from, KeyStep::Months(12)), None);

        c.tests.push(Rc::new(|date| {
            !matches!(date.weekday(), Weekday::Saturday | Weekday::Sunday)
        }));
        assert_eq!(
            go(&c, date(2026, 2, 6), KeyStep::Days(1)),
            Some(date(2026, 2, 9))
        );
        assert_eq!(
            go(&c, date(2026, 1, 29), KeyStep::Months(1)),
            Some(date(2026, 2, 2)),
            "28 February is a Saturday, and the 1st a Sunday"
        );

        c.tests.push(Rc::new(|_| false));
        assert_eq!(go(&c, from, KeyStep::Days(1)), None);
        assert_eq!(go(&c, from, KeyStep::Months(1)), None);
    }

    #[test]
    fn bands_end_where_the_range_breaks() {
        // The week from Sunday 25 January: 31 is its last day.
        let week = month_weeks(date(2026, 1, 1), Weekday::Sunday, false)[4];
        let range = Some(DateRange::new(date(2026, 1, 26), date(2026, 2, 3)));
        let caps = |enabled: &[bool; 7], column| {
            band(&week, enabled, column, range).map(|caps| (caps.start, caps.end))
        };
        let all = [true; 7];
        assert_eq!(caps(&all, 0), None);
        assert_eq!(caps(&all, 1), Some((true, false)));
        assert_eq!(caps(&all, 3), Some((false, false)));
        assert_eq!(caps(&all, 6), Some((false, true)));
        // A disabled Wednesday, which keeps its own stretch of the band.
        let mut enabled = all;
        enabled[3] = false;
        assert_eq!(caps(&enabled, 2), Some((false, true)));
        assert_eq!(caps(&enabled, 3), Some((false, false)));
        assert_eq!(caps(&enabled, 4), Some((true, false)));
        // February's days on January's last row are not in its band.
        let week = month_weeks(date(2026, 1, 1), Weekday::Sunday, false)[5];
        assert_eq!(band(&week, &all, 0, range), None);
        assert_eq!(band(&week, &all, 0, None), None);
    }
}
