//! What a time field remembers of the text typed in it, and when it reports
//! or rejects it (Astryx's `useTypedTime` in `TimeInput/useTypedTime.ts`,
//! with `Field/useValueReplacesEntry.ts`).

use gpui::SharedString;
use jiff::civil::Time;

use super::{
    EntryErrorBehavior,
    time_parse::{HourFormat, TimeInputEntryError, is_complete, read},
};

/// What one render judges a typed text by.
pub(super) struct TimeRules {
    pub(super) locale: String,
    pub(super) format: HourFormat,
    pub(super) seconds: bool,
    pub(super) min: Option<Time>,
    pub(super) max: Option<Time>,
    pub(super) behavior: EntryErrorBehavior,
    /// A disabled field ignores typing, Enter and blur, and forgets its
    /// text.
    pub(super) disabled: bool,
    /// A busy field takes typing, and hides a rejection without forgetting
    /// it.
    pub(super) loading: bool,
}

/// A typed text, read: `Ok` holds the time it names, if any.
type Reading = Result<Option<Time>, TimeInputEntryError>;

impl TimeRules {
    pub(super) fn allows(&self, time: Time) -> bool {
        self.min.is_none_or(|min| time >= min) && self.max.is_none_or(|max| time <= max)
    }

    fn read(&self, text: &str) -> Reading {
        if text.trim().is_empty() {
            return Ok(None);
        }
        match read(text, &self.locale, self.seconds) {
            None => Err(TimeInputEntryError::Unreadable { text: text.into() }),
            Some(time) if !self.allows(time) => Err(TimeInputEntryError::OutOfRange {
                text: text.into(),
                time,
            }),
            time => Ok(time),
        }
    }
}

/// The typed entry of a time field.
#[derive(Debug, Default)]
pub(super) struct TimeEntry {
    /// The typed text; `None` shows the value.
    pending: Option<SharedString>,
    /// Whether Enter or blur kept the text though it is rejected.
    committed: bool,
    /// Counts each Enter or blur that keeps rejected text.
    kept_commits: u32,
    /// The rejection last shown, which stays while edits leave the text
    /// rejected.
    kept: Option<TimeInputEntryError>,
    /// The value typing last reported, which leaves the text when it comes
    /// back.
    last_reported: Option<Option<Time>>,
    /// The value and `kept_commits` of the last render.
    seen: Option<(Option<Time>, u32)>,
}

impl TimeEntry {
    pub(super) fn pending(&self) -> Option<&SharedString> {
        self.pending.as_ref()
    }

    /// Drops the typed text, as after a step.
    pub(super) fn reset(&mut self) {
        self.pending = None;
        self.committed = false;
        self.kept = None;
    }

    /// Brings the entry up to a render's props.
    pub(super) fn sync(&mut self, value: Option<Time>, rules: &TimeRules) {
        let seen = self.seen.replace((value, self.kept_commits));
        // A value that comes with the Enter or blur that kept a rejected
        // text is the caller restoring its own, which leaves the text.
        let replaces = seen.is_some_and(|(last, kept)| last != value && kept == self.kept_commits);
        if replaces && self.last_reported != Some(value) {
            self.last_reported = None;
            self.reset();
        }
        if rules.disabled {
            self.reset();
        }
        self.settle(rules);
    }

    /// Notes the rejection the text now shows, for the edits after it.
    fn settle(&mut self, rules: &TimeRules) {
        match self.rejection(rules) {
            None => self.kept = None,
            Some(error) => {
                if self.reveals(&error, rules) {
                    self.kept = Some(error);
                }
            }
        }
    }

    fn rejection(&self, rules: &TimeRules) -> Option<TimeInputEntryError> {
        rules.read(self.pending.as_ref()?).err()
    }

    /// Whether `error`, the text's own, shows by now: once Enter or blur
    /// committed the text, or at once for a complete time where the field
    /// does not wait for them.
    fn reveals(&self, error: &TimeInputEntryError, rules: &TimeRules) -> bool {
        self.committed
            || (rules.behavior == EntryErrorBehavior::Complete
                && matches!(error, TimeInputEntryError::OutOfRange { .. })
                && is_complete(error.text(), &rules.locale, rules.format, rules.seconds))
    }

    /// The rejection the field shows.
    pub(super) fn shown(&self, rules: &TimeRules) -> Option<&TimeInputEntryError> {
        self.kept
            .as_ref()
            .filter(|_| !(rules.disabled || rules.loading))
    }

    /// Keeps an edit, and returns the time it names, if the value is
    /// another.
    pub(super) fn edit(
        &mut self,
        text: &SharedString,
        value: Option<Time>,
        rules: &TimeRules,
    ) -> Option<Time> {
        if rules.disabled {
            return None;
        }
        self.pending = Some(text.clone());
        self.committed = false;
        self.settle(rules);
        let time = rules.read(text).ok()?.filter(|time| Some(*time) != value)?;
        self.last_reported = Some(Some(time));
        Some(time)
    }

    /// Commits the typed text, on blur or, leaving it in the field, on
    /// Enter. Returns the value to report, if it is another.
    pub(super) fn commit(
        &mut self,
        blur: bool,
        value: Option<Time>,
        rules: &TimeRules,
    ) -> Option<Option<Time>> {
        let text = self.pending.as_ref().filter(|_| !rules.disabled)?;
        let Ok(time) = rules.read(text) else {
            self.committed = true;
            self.kept_commits = self.kept_commits.wrapping_add(1);
            self.settle(rules);
            return None;
        };
        if blur {
            self.reset();
        }
        (time != value).then(|| {
            self.last_reported = Some(time);
            time
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NINE: Time = Time::constant(9, 0, 0, 0);
    const HALF_PAST_TWO: Time = Time::constant(14, 30, 0, 0);

    fn rules() -> TimeRules {
        TimeRules {
            locale: "en".into(),
            format: HourFormat::TwelveHour,
            seconds: false,
            min: Some(NINE),
            max: Some(Time::constant(17, 0, 0, 0)),
            behavior: EntryErrorBehavior::Complete,
            disabled: false,
            loading: false,
        }
    }

    fn entry(value: Option<Time>, rules: &TimeRules) -> TimeEntry {
        let mut entry = TimeEntry::default();
        entry.sync(value, rules);
        entry
    }

    fn shown(entry: &TimeEntry, rules: &TimeRules) -> Option<(&'static str, String)> {
        entry
            .shown(rules)
            .map(|error| (error.kind(), error.text().to_owned()))
    }

    #[test]
    fn each_time_typed_reports_and_its_echo_leaves_the_text() {
        let rules = rules();
        let mut entry = entry(None, &rules);
        assert_eq!(
            entry.edit(&"2:3 pm".into(), None, &rules),
            Some(Time::constant(14, 3, 0, 0))
        );
        let value = Some(Time::constant(14, 3, 0, 0));
        entry.sync(value, &rules);
        assert_eq!(
            entry.edit(&"2:30 pm".into(), value, &rules),
            Some(HALF_PAST_TWO)
        );
        entry.sync(Some(HALF_PAST_TWO), &rules);
        assert_eq!(entry.pending().map(AsRef::as_ref), Some("2:30 pm"));
        // Enter leaves the text as it is; blur gives way to the value.
        assert_eq!(entry.commit(false, Some(HALF_PAST_TWO), &rules), None);
        assert!(entry.pending().is_some());
        assert_eq!(entry.commit(true, Some(HALF_PAST_TWO), &rules), None);
        assert!(entry.pending().is_none());
    }

    #[test]
    fn a_value_from_outside_replaces_the_text() {
        let rules = rules();
        let mut entry = entry(None, &rules);
        entry.edit(&"2:30 pm".into(), None, &rules);
        entry.sync(Some(NINE), &rules);
        assert_eq!(entry.pending(), None);
    }

    #[test]
    fn emptied_text_reports_at_a_commit() {
        let rules = rules();
        for blur in [false, true] {
            let mut entry = entry(Some(NINE), &rules);
            assert_eq!(entry.edit(&"".into(), Some(NINE), &rules), None);
            assert_eq!(entry.commit(blur, Some(NINE), &rules), Some(None));
        }
    }

    #[test]
    fn a_complete_time_out_of_range_is_rejected_while_typed() {
        let rules = rules();
        let mut entry = entry(None, &rules);
        // Without a day period, more typing can still bring it in range.
        assert_eq!(entry.edit(&"6:30".into(), None, &rules), None);
        assert_eq!(shown(&entry, &rules), None);
        entry.edit(&"6:30 pm".into(), None, &rules);
        let error = Some(("outOfRange", "6:30 pm".to_owned()));
        assert_eq!(shown(&entry, &rules), error);
        // An edit that leaves it rejected keeps the error it shows.
        entry.edit(&"6:3".into(), None, &rules);
        assert_eq!(shown(&entry, &rules), error);
        entry.edit(&"2:30".into(), None, &rules);
        entry.edit(&"2:30 pm".into(), None, &rules);
        assert_eq!(shown(&entry, &rules), None);
    }

    #[test]
    fn other_text_and_a_waiting_field_reject_at_a_commit() {
        for (text, behavior, kind) in [
            ("xy", EntryErrorBehavior::Complete, "unreadable"),
            ("6:30 pm", EntryErrorBehavior::BlurOrEnter, "outOfRange"),
        ] {
            let rules = TimeRules {
                behavior,
                ..rules()
            };
            let mut entry = entry(None, &rules);
            entry.edit(&text.into(), None, &rules);
            assert_eq!(shown(&entry, &rules), None, "{text}");
            assert_eq!(entry.commit(true, None, &rules), None);
            assert_eq!(shown(&entry, &rules), Some((kind, text.to_owned())));
            assert_eq!(entry.pending().map(AsRef::as_ref), Some(text));
            entry.edit(&"".into(), None, &rules);
            assert_eq!(shown(&entry, &rules), None);
        }
    }

    #[test]
    fn a_value_restored_with_the_commit_keeps_the_rejected_text() {
        let rules = rules();
        let mut entry = entry(Some(NINE), &rules);
        entry.edit(&"xy".into(), Some(NINE), &rules);
        entry.commit(false, Some(NINE), &rules);
        entry.sync(Some(HALF_PAST_TWO), &rules);
        assert_eq!(shown(&entry, &rules).map(|e| e.0), Some("unreadable"));
        entry.sync(Some(NINE), &rules);
        assert_eq!(entry.pending(), None);
    }

    #[test]
    fn a_busy_field_hides_its_rejection_and_a_disabled_one_drops_it() {
        let open = rules();
        let busy = TimeRules {
            loading: true,
            ..rules()
        };
        let disabled = TimeRules {
            disabled: true,
            ..rules()
        };
        let mut entry = entry(None, &open);
        entry.edit(&"xy".into(), None, &open);
        entry.commit(false, None, &open);
        entry.sync(None, &busy);
        assert_eq!(shown(&entry, &busy), None);
        assert_eq!(
            entry.edit(&"2:30 pm".into(), None, &busy),
            Some(HALF_PAST_TWO)
        );
        entry.edit(&"xy".into(), None, &busy);
        entry.commit(false, None, &busy);
        entry.sync(None, &open);
        assert_eq!(shown(&entry, &open).map(|e| e.0), Some("unreadable"));
        entry.sync(None, &disabled);
        assert_eq!(entry.pending(), None);
        assert_eq!(entry.edit(&"2:30 pm".into(), None, &disabled), None);
        assert_eq!(entry.commit(true, None, &disabled), None);
    }
}
