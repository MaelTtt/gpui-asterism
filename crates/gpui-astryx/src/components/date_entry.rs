//! What a date field remembers of the text typed in it, and when it reports
//! or rejects it (the state of Astryx's `useTypedDateField` in
//! `DateInput/useTypedDate.ts`, with `Field/useValueReplacesEntry.ts`).

use gpui::SharedString;
use jiff::civil::Date;

use super::{
    EntryErrorBehavior,
    date_grid::DateConstraints,
    date_parse::{DateInputEntryError, Reading, Rules, read},
};

/// What one render judges a typed text by.
pub(super) struct EntryRules {
    pub(super) locale: String,
    pub(super) today: Date,
    pub(super) constraints: DateConstraints,
    pub(super) behavior: EntryErrorBehavior,
    /// A disabled or busy field ignores typing, Enter and blur, and hides a
    /// rejection without forgetting it.
    pub(super) locked: bool,
}

impl EntryRules {
    fn read(&self, text: &str) -> Reading {
        read(
            text,
            &Rules {
                locale: &self.locale,
                today: self.today,
                allows: &|date| self.constraints.allows(date, None),
            },
        )
    }

    /// The rejection `reading` shows: that of text Enter or blur committed,
    /// or of a complete date where the field does not wait for them.
    fn rejection(
        &self,
        reading: Reading,
        text: &str,
        committed: bool,
    ) -> Option<DateInputEntryError> {
        let shows = |complete: bool| {
            committed || (complete && self.behavior == EntryErrorBehavior::Complete)
        };
        let text = text.to_owned();
        match reading {
            Reading::Unreadable if committed => Some(DateInputEntryError::Unreadable { text }),
            Reading::Incomplete if committed => Some(DateInputEntryError::Incomplete { text }),
            Reading::Nonexistent { complete } if shows(complete) => {
                Some(DateInputEntryError::Nonexistent { text })
            }
            Reading::Refused { date, complete } if shows(complete) => {
                Some(if self.constraints.in_bounds(date) {
                    DateInputEntryError::Unavailable { text, date }
                } else {
                    DateInputEntryError::OutOfRange { text, date }
                })
            }
            _ => None,
        }
    }
}

/// What Enter or blur did with the typed text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Commit {
    /// There was nothing to commit, or the text stays with its rejection.
    Kept,
    /// The text gives way to the value, after reporting a date, if any.
    Done(Option<Date>),
    /// The text was emptied.
    Cleared,
}

#[derive(Clone, Copy, Debug)]
struct Seen {
    value: Option<Date>,
    kept_commits: u32,
    locked: bool,
}

/// The typed entry of a date field.
#[derive(Debug, Default)]
pub(super) struct DateEntry {
    /// The typed text; `None` shows the value.
    pending: Option<SharedString>,
    /// Whether Enter or blur kept the text though it is rejected.
    committed: bool,
    /// Counts each Enter or blur that keeps rejected text.
    kept_commits: u32,
    /// Rejected text whose rejection stays shown while an edit leaves the
    /// entry rejected or unfinished.
    kept_text: Option<SharedString>,
    pub(super) focused: bool,
    /// The date typing last reported, so that one typing session reports
    /// each date once.
    last_reported: Option<Date>,
    seen: Option<Seen>,
}

fn is_blank(text: &str) -> bool {
    text.trim().is_empty()
}

impl DateEntry {
    pub(super) fn pending(&self) -> Option<&SharedString> {
        self.pending.as_ref()
    }

    /// Drops the typed text, as after a date is picked another way.
    pub(super) fn reset(&mut self) {
        self.pending = None;
        self.committed = false;
        self.kept_text = None;
    }

    /// Brings the entry up to a render's props.
    pub(super) fn sync(&mut self, value: Option<Date>, rules: &EntryRules) {
        let seen = self.seen.replace(Seen {
            value,
            kept_commits: self.kept_commits,
            locked: rules.locked,
        });
        let Some(seen) = seen else {
            return;
        };
        if seen.value != value {
            // A value from outside lets a retyped date report again.
            let from_outside = value != self.last_reported;
            if from_outside {
                self.last_reported = None;
            }
            // One that comes with the Enter or blur that kept a rejected
            // text is the caller restoring its own, which leaves the text.
            if seen.kept_commits == self.kept_commits && (from_outside || value.is_none()) {
                self.reset();
            }
        }
        // Typing already reported this date: once the field is editable
        // again it shows its value, unless the person is still typing.
        if seen.locked
            && !rules.locked
            && !self.focused
            && let Some(Reading::Value { date, .. }) =
                self.pending.as_ref().map(|text| rules.read(text))
            && self.last_reported == Some(date)
        {
            self.last_reported = None;
            self.reset();
        }
    }

    /// The rejection the field shows.
    pub(super) fn shown(&self, rules: &EntryRules) -> Option<DateInputEntryError> {
        let text = self.pending.as_ref().filter(|text| !is_blank(text))?;
        if rules.locked {
            return None;
        }
        let reading = rules.read(text);
        rules.rejection(reading, text, self.committed).or_else(|| {
            let kept = self.kept_text.as_ref()?;
            if matches!(reading, Reading::Value { complete: true, .. }) {
                return None;
            }
            rules.rejection(rules.read(kept), kept, true)
        })
    }

    /// Whether `date` is news to the caller, noting that it is reported.
    fn report(&mut self, date: Date, value: Option<Date>) -> Option<Date> {
        if Some(date) == value || Some(date) == self.last_reported {
            return None;
        }
        self.last_reported = Some(date);
        Some(date)
    }

    /// Keeps an edit, and returns the date it completes, if it is new.
    pub(super) fn edit(
        &mut self,
        text: &SharedString,
        value: Option<Date>,
        rules: &EntryRules,
    ) -> Option<Date> {
        if rules.locked {
            return None;
        }
        let reading = rules.read(text);
        let accepted = match reading {
            Reading::Value {
                date,
                complete: true,
            } => Some(date),
            _ => None,
        };
        let settled =
            is_blank(text) || accepted.is_some() || rules.rejection(reading, text, false).is_some();
        // An edit that leaves the entry rejected or unfinished keeps the
        // shown rejection.
        self.kept_text = if settled {
            None
        } else {
            self.shown(rules)
                .map(|error| error.text().to_owned().into())
        };
        self.pending = Some(text.clone());
        self.committed = false;
        accepted.and_then(|date| self.report(date, value))
    }

    /// Commits the typed text, on Enter or blur.
    pub(super) fn commit(&mut self, value: Option<Date>, rules: &EntryRules) -> Commit {
        let Some(text) = self.pending.clone().filter(|_| !rules.locked) else {
            return Commit::Kept;
        };
        if is_blank(&text) {
            self.reset();
            return Commit::Cleared;
        }
        let Reading::Value { date, .. } = rules.read(&text) else {
            self.committed = true;
            self.kept_commits = self.kept_commits.wrapping_add(1);
            self.kept_text = None;
            return Commit::Kept;
        };
        let reported = self.report(date, value);
        // A new typing session reports a retyped date again.
        self.last_reported = None;
        self.reset();
        Commit::Done(reported)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MARCH_21: Date = Date::constant(2026, 3, 21);

    fn rules() -> EntryRules {
        EntryRules {
            locale: "en".into(),
            today: Date::constant(2026, 1, 1),
            constraints: DateConstraints::default(),
            behavior: EntryErrorBehavior::Complete,
            locked: false,
        }
    }

    fn until_january() -> EntryRules {
        EntryRules {
            constraints: DateConstraints {
                max: Some(Date::constant(2026, 1, 31)),
                ..Default::default()
            },
            ..rules()
        }
    }

    fn entry(value: Option<Date>, rules: &EntryRules) -> DateEntry {
        let mut entry = DateEntry {
            focused: true,
            ..Default::default()
        };
        entry.sync(value, rules);
        entry
    }

    fn kind(entry: &DateEntry, rules: &EntryRules) -> Option<&'static str> {
        entry.shown(rules).map(|error| error.kind())
    }

    #[test]
    fn a_complete_date_reports_once_a_typing_session() {
        let rules = rules();
        let mut entry = entry(None, &rules);
        assert_eq!(entry.edit(&"3/21/202".into(), None, &rules), None);
        let text: SharedString = "3/21/2026".into();
        assert_eq!(entry.edit(&text, None, &rules), Some(MARCH_21));
        // The caller keeps its own value: the text stays, and says it again
        // only once a commit ends the session.
        entry.sync(None, &rules);
        assert_eq!(entry.edit(&text, None, &rules), None);
        assert_eq!(entry.commit(None, &rules), Commit::Done(None));
        assert_eq!(entry.pending(), None);
        assert_eq!(entry.edit(&text, None, &rules), Some(MARCH_21));
    }

    #[test]
    fn the_reported_value_leaves_the_text_and_another_replaces_it() {
        let rules = rules();
        let mut entry = entry(None, &rules);
        entry.edit(&"3/21/2026".into(), None, &rules);
        entry.sync(Some(MARCH_21), &rules);
        assert_eq!(entry.pending().map(AsRef::as_ref), Some("3/21/2026"));
        entry.sync(Some(Date::constant(2026, 4, 2)), &rules);
        assert_eq!(entry.pending(), None);
    }

    #[test]
    fn a_value_cleared_outside_drops_the_text() {
        let rules = rules();
        let mut entry = entry(Some(MARCH_21), &rules);
        entry.edit(&"3/2".into(), Some(MARCH_21), &rules);
        entry.sync(None, &rules);
        assert_eq!(entry.pending(), None);
    }

    #[test]
    fn complete_dates_are_rejected_while_typed_and_other_text_at_a_commit() {
        let rules = until_january();
        let mut entry = entry(None, &rules);
        for (text, typed, committed) in [
            ("2/30/2026", Some("nonexistent"), "nonexistent"),
            ("2/3/2026", Some("outOfRange"), "outOfRange"),
            ("xy", None, "unreadable"),
        ] {
            entry.reset();
            assert_eq!(entry.edit(&text.into(), None, &rules), None, "{text}");
            assert_eq!(kind(&entry, &rules), typed, "{text}");
            assert_eq!(entry.commit(None, &rules), Commit::Kept, "{text}");
            assert_eq!(kind(&entry, &rules), Some(committed), "{text}");
            assert_eq!(entry.pending().map(AsRef::as_ref), Some(text));
        }
    }

    #[test]
    fn a_date_a_constraint_rules_out_is_unavailable() {
        let rules = EntryRules {
            constraints: DateConstraints {
                tests: vec![std::rc::Rc::new(|date: &Date| date.day() != 21)],
                ..Default::default()
            },
            ..rules()
        };
        let mut entry = entry(None, &rules);
        entry.edit(&"3/21/2026".into(), None, &rules);
        assert_eq!(kind(&entry, &rules), Some("unavailable"));
    }

    #[test]
    fn a_waiting_field_rejects_at_a_commit_and_keeps_the_error_until_fixed() {
        let rules = EntryRules {
            behavior: EntryErrorBehavior::BlurOrEnter,
            ..until_january()
        };
        let mut entry = entry(None, &rules);
        entry.edit(&"2/30/2026".into(), None, &rules);
        assert_eq!(entry.shown(&rules), None);
        entry.commit(None, &rules);
        assert_eq!(kind(&entry, &rules), Some("nonexistent"));

        // Still wrong, another way: the error shown stays that of the text
        // that was committed, until the next commit.
        entry.edit(&"2/3/2026".into(), None, &rules);
        assert_eq!(kind(&entry, &rules), Some("nonexistent"));
        entry.commit(None, &rules);
        assert_eq!(kind(&entry, &rules), Some("outOfRange"));

        entry.edit(&"1/3/2026".into(), None, &rules);
        assert_eq!(entry.shown(&rules), None);

        entry.edit(&"xy".into(), None, &rules);
        entry.commit(None, &rules);
        entry.edit(&"".into(), None, &rules);
        assert_eq!(entry.shown(&rules), None);
        assert_eq!(entry.commit(None, &rules), Commit::Cleared);
    }

    #[test]
    fn a_value_restored_with_the_commit_keeps_the_rejected_text() {
        let rules = rules();
        let mut entry = entry(Some(MARCH_21), &rules);
        entry.edit(&"xy".into(), Some(MARCH_21), &rules);
        entry.commit(Some(MARCH_21), &rules);
        let other = Some(Date::constant(2026, 4, 2));
        entry.sync(other, &rules);
        assert_eq!(kind(&entry, &rules), Some("unreadable"));
        entry.sync(Some(MARCH_21), &rules);
        assert_eq!(entry.pending(), None);
    }

    #[test]
    fn a_locked_field_hides_the_rejection_and_ignores_the_person() {
        let open = rules();
        let locked = EntryRules {
            locked: true,
            ..rules()
        };
        let mut entry = entry(None, &open);
        entry.edit(&"xy".into(), None, &open);
        entry.commit(None, &open);
        entry.sync(None, &locked);
        assert_eq!(entry.shown(&locked), None);
        assert_eq!(entry.edit(&"3/21/2026".into(), None, &locked), None);
        assert_eq!(entry.commit(None, &locked), Commit::Kept);
        entry.sync(None, &open);
        assert_eq!(kind(&entry, &open), Some("unreadable"));
    }

    #[test]
    fn an_unlocked_field_gives_a_reported_date_back_to_the_value() {
        let open = rules();
        let locked = EntryRules {
            locked: true,
            ..rules()
        };
        for (focused, kept) in [(true, true), (false, false)] {
            let mut entry = entry(None, &open);
            entry.edit(&"3/21/2026".into(), None, &open);
            entry.focused = focused;
            entry.sync(None, &locked);
            entry.sync(None, &open);
            assert_eq!(entry.pending().is_some(), kept, "focused: {focused}");
        }
    }
}
