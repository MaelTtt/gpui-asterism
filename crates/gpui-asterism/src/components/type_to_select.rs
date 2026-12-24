//! Moving to a row by typing the start of its label, as Astryx's
//! `useTypeahead`.

use std::{
    cell::RefCell,
    time::{Duration, Instant},
};

use gpui::KeyDownEvent;

/// How long typed characters build one search.
const RESET: Duration = Duration::from_millis(500);

/// The search so far and when it was last typed.
#[derive(Default)]
pub(super) struct TypeToSelect(RefCell<(String, Option<Instant>)>);

impl TypeToSelect {
    pub(super) fn clear(&self) {
        self.0.borrow_mut().0.clear();
    }

    /// Adds `typed` to the search and finds the next of `count` rows whose
    /// `label` (lowercase; none for a row to skip) starts with it, searching
    /// on from the `current` row and around. Typing one character again
    /// moves through the rows starting with it.
    pub(super) fn find<'a>(
        &self,
        typed: &str,
        count: usize,
        current: Option<usize>,
        label: impl Fn(usize) -> Option<&'a str>,
    ) -> Option<usize> {
        let now = Instant::now();
        let mut search = self.0.borrow_mut();
        if search.1.is_none_or(|at| now.duration_since(at) > RESET) {
            search.0.clear();
        }
        search.0.push_str(&typed.to_lowercase());
        search.1 = Some(now);
        let query = search.0.as_str();
        let mut chars = query.chars();
        let first = chars.next()?;
        let repeated = chars.all(|c| c == first);
        // A fresh or repeated character moves past the current row; a longer
        // search may still match it.
        let start = current.map_or(0, |i| if repeated { i + 1 } else { i });
        (0..count)
            .map(|offset| (start + offset) % count)
            .find(|&i| {
                label(i).is_some_and(|label| {
                    label.starts_with(query) || (repeated && label.starts_with(first))
                })
            })
    }
}

/// The character a key press types, or a printable key's own name where the
/// platform reports no text for it; none for a shortcut or a space.
pub(super) fn printable_char(event: &KeyDownEvent) -> Option<&str> {
    let keystroke = &event.keystroke;
    let modifiers = &keystroke.modifiers;
    if modifiers.control || modifiers.alt || modifiers.platform || modifiers.function {
        return None;
    }
    keystroke
        .key_char
        .as_deref()
        .or(Some(keystroke.key.as_str()))
        .filter(|typed| typed.chars().count() == 1 && !typed.trim().is_empty())
}
