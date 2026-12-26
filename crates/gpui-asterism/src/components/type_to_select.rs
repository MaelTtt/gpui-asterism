//! Moving to a row by typing the start of its label, as Astryx's
//! `useTypeahead`, and the matching it shares (`utils/typeaheadMatch.ts`):
//! case, accents and stroked letters do not count, in any language.

use std::{
    cell::RefCell,
    time::{Duration, Instant},
};

use gpui::KeyDownEvent;
use icu_normalizer::{ComposingNormalizerBorrowed, DecomposingNormalizerBorrowed};

/// How long after a character the next one goes on with the same search.
const RESET: Duration = Duration::from_millis(750);

/// The search so far, when it was last typed, and how long it is kept.
pub(super) struct TypeToSelect(RefCell<(String, Option<Instant>)>, Duration);

impl Default for TypeToSelect {
    fn default() -> Self {
        Self::kept_for(RESET)
    }
}

impl TypeToSelect {
    /// A search that starts over `reset` after its last character.
    pub(super) fn kept_for(reset: Duration) -> Self {
        Self(RefCell::default(), reset)
    }

    pub(super) fn clear(&self) {
        self.0.borrow_mut().0.clear();
    }

    /// Adds `typed` to the search and finds the next of `count` rows whose
    /// `label` (none for a row to skip) starts with it, searching on from the
    /// `current` row and around. Typing one character again moves through the
    /// rows starting with it.
    pub(super) fn find<'a>(
        &self,
        typed: &str,
        count: usize,
        current: Option<usize>,
        label: impl Fn(usize) -> Option<&'a str>,
    ) -> Option<usize> {
        let now = Instant::now();
        let mut search = self.0.borrow_mut();
        if search.1.is_none_or(|at| now.duration_since(at) > self.1) {
            search.0.clear();
        }
        search.1 = Some(now);
        let letter = fold(typed);
        if search.0.is_empty() && letter.is_empty() {
            return None;
        }
        if search
            .0
            .chars()
            .all(|c| fold(c.encode_utf8(&mut [0; 4])) == letter)
        {
            search.0.clear();
        }
        search.0.push_str(typed);
        let query = search.0.as_str();
        // A fresh or repeated character moves past the current row; a longer
        // search may still match it.
        let fresh = query == typed;
        let start = current.map_or(0, |i| if fresh { i + 1 } else { i });
        let next = |matches: &dyn Fn(&str) -> bool| {
            (0..count)
                .map(|offset| (start + offset) % count)
                .find(|&i| label(i).is_some_and(|label| matches(label.trim())))
        };
        let folded = fold(query);
        let exact = || {
            let query = fold_case(query);
            next(&|label| fold_case(label).starts_with(&query))
        };
        has_mark(query)
            .then(exact)
            .flatten()
            .or_else(|| next(&|label| fold(label).starts_with(&folded)))
    }
}

/// `text` without case, accents, or the stroke of the letters that have one.
pub(super) fn fold(text: &str) -> String {
    let bare: String = DecomposingNormalizerBorrowed::new_nfd()
        .normalize(text)
        .chars()
        .filter(|c| !is_accent(*c))
        .map(|c| match c {
            'đ' | 'Đ' => 'd',
            'ł' | 'Ł' => 'l',
            'ø' | 'Ø' => 'o',
            'ħ' | 'Ħ' => 'h',
            'ŧ' | 'Ŧ' => 't',
            'ƀ' | 'Ƀ' => 'b',
            'ı' => 'i',
            c => c,
        })
        .collect();
    ComposingNormalizerBorrowed::new_nfc()
        .normalize(&bare)
        .to_lowercase()
}

/// `text` without case, I and ı paired the Turkish way.
fn fold_case(text: &str) -> String {
    ComposingNormalizerBorrowed::new_nfc()
        .normalize(text)
        .replace('I', "ı")
        .replace('İ', "i")
        .to_lowercase()
}

/// Whether `typed` has an accent or a stroke, which a label with the same is
/// preferred for.
fn has_mark(typed: &str) -> bool {
    DecomposingNormalizerBorrowed::new_nfd()
        .normalize(typed)
        .chars()
        .any(|c| is_accent(c) || "đĐłŁøØħĦŧŦƀɃı".contains(c))
}

fn is_accent(c: char) -> bool {
    ('\u{300}'..='\u{36f}').contains(&c)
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

#[cfg(test)]
mod tests {
    use super::*;

    const LABELS: [&str; 6] = ["Echo", "Équipe", "Łódź", "Lima", "Istanbul", "İzmir"];

    fn after(current: Option<usize>, typed: &str) -> Option<&'static str> {
        let search = TypeToSelect::default();
        let mut found = current;
        for letter in typed.split_inclusive(|_| true) {
            found = search.find(letter, LABELS.len(), found, |i| Some(LABELS[i]));
        }
        found.map(|i| LABELS[i])
    }

    #[test]
    fn plain_letters_find_accented_labels() {
        assert_eq!(after(None, "eq"), Some("Équipe"));
        assert_eq!(after(None, "lo"), Some("Łódź"));
        assert_eq!(after(None, "iz"), Some("İzmir"));
        assert_eq!(after(None, "x"), None);
    }

    #[test]
    fn a_typed_accent_prefers_the_same_one() {
        assert_eq!(after(None, "é"), Some("Équipe"));
        assert_eq!(after(None, "ł"), Some("Łódź"));
        assert_eq!(after(None, "ĺ"), Some("Łódź"), "else the letter counts");
        assert_eq!(after(None, "ı"), Some("Istanbul"));
        assert_eq!(after(None, "\u{301}"), None, "an accent is no letter");
    }

    #[test]
    fn a_letter_again_goes_on_to_the_next() {
        assert_eq!(after(None, "e"), Some("Echo"));
        assert_eq!(after(None, "ee"), Some("Équipe"));
        assert_eq!(after(None, "eé"), Some("Équipe"), "however it is typed");
        assert_eq!(after(None, "eee"), Some("Echo"));
        assert_eq!(after(Some(2), "l"), Some("Lima"));
    }
}
