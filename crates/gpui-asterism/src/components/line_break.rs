//! Where Chrome may break a line of text.
//!
//! Chrome follows UAX #14 except between two printable ASCII characters,
//! which it looks up in a table of its own (Blink's
//! text_break_iterator.cc): a path does not break after `/`, and an opening
//! bracket after a symbol starts a new line. `tests` checks the rules below
//! against breaks measured in the pinned Chrome.

/// The byte offsets of `text` a line may end at, in order, the end of the
/// text last. Spaces belong to the line before the break.
pub(crate) fn break_opportunities(text: &str) -> Vec<usize> {
    let mut standard = unicode_linebreak::linebreaks(text)
        .map(|(offset, _)| offset)
        .peekable();
    let mut breaks = Vec::new();
    let mut before = None;
    let mut last = None;
    for (offset, next) in text.char_indices() {
        while standard.next_if(|&at| at < offset).is_some() {}
        let standard = standard.next_if_eq(&offset).is_some();
        if last.is_some_and(|last| breaks_between(before, last, next, standard)) {
            breaks.push(offset);
        }
        before = last;
        last = Some(next);
    }
    if !text.is_empty() {
        breaks.push(text.len());
    }
    breaks
}

/// Whether a line may end between `last` and `next`, given what UAX #14 says
/// of it (`standard`) and the character `before` them.
fn breaks_between(before: Option<char>, last: char, next: char, standard: bool) -> bool {
    if last.is_ascii_graphic() && next.is_ascii_graphic() {
        return ascii_breaks_between(before, last, next);
    }
    // The crate implements Unicode 15; the rules below changed since.
    use unicode_linebreak::BreakClass::{
        Alphabetic, ClosePunctuation, NonBreakingGlue, OpenPunctuation, Postfix, Prefix, Quotation,
    };
    let class = |c: char| unicode_linebreak::break_property(c.into());
    // LB30 leaves full-width brackets out.
    if is_wide_opening(next) {
        return standard
            || match class(last) {
                NonBreakingGlue | OpenPunctuation | Quotation => false,
                Prefix | Postfix => before.is_none_or(|c| !c.is_numeric()),
                _ => true,
            };
    }
    // LB20a: a dash that starts a word stays with it.
    if matches!(last, '-' | '\u{2010}' | '\u{2013}') && class(next) == Alphabetic {
        return standard && before.is_some_and(|c| !c.is_whitespace());
    }
    // LB25: closing punctuation holds a currency or percent sign only after
    // a number.
    if class(last) == ClosePunctuation && matches!(class(next), Prefix | Postfix) {
        return standard || before.is_none_or(|c| !c.is_numeric());
    }
    standard
}

fn ascii_breaks_between(before: Option<char>, last: char, next: char) -> bool {
    match last {
        '$' | '\'' | '(' | '/' | '<' | '@' | '[' | '^' | '_' | '`' | '{' => false,
        '-' if next.is_ascii_digit() => before.is_some_and(|c| c.is_ascii_alphanumeric()),
        '-' => !matches!(
            next,
            '!' | '$' | ')' | ',' | '.' | '/' | ':' | ';' | '?' | ']' | '}'
        ),
        '?' => !matches!(
            next,
            '!' | '"' | '\'' | ')' | ',' | '.' | '/' | ':' | ';' | '?' | ']' | '}'
        ),
        _ if last.is_ascii_alphanumeric() => false,
        _ => matches!(next, '(' | '<' | '[' | '{'),
    }
}

fn is_wide_opening(c: char) -> bool {
    matches!(
        c,
        '〈' | '《' | '「' | '『' | '【' | '〔' | '〖' | '〘' | '〚' | '（' | '［' | '｛' | '｟'
    )
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    /// `text` with a `|` at each place a line may end.
    fn marked(text: &str) -> String {
        let mut out = String::new();
        let mut from = 0;
        for at in break_opportunities(text) {
            out.push_str(&text[from..at]);
            if at < text.len() {
                out.push('|');
            }
            from = at;
        }
        out
    }

    #[test]
    fn breaks_after_spaces_and_hyphens() {
        assert_eq!(marked("one two  three"), "one |two  |three");
        assert_eq!(marked("well-known"), "well-|known");
        assert_eq!(marked("from 1-2 to -3"), "from |1-|2 |to |-3");
        assert_eq!(marked(""), "");
    }

    #[test]
    fn a_path_stays_whole_and_a_query_breaks() {
        assert_eq!(marked("https://a.com/b/c"), "https://a.com/b/c");
        assert_eq!(marked("a.com/b?c=d"), "a.com/b?|c=d");
        assert_eq!(marked("call(x)[y]"), "call(x)|[y]");
    }

    #[test]
    fn wide_text_breaks_between_characters() {
        assert_eq!(marked("日本語"), "日|本|語");
        assert_eq!(marked("a「b」"), "a|「b」");
        assert_eq!(marked("a\u{a0}b"), "a\u{a0}b");
    }

    /// The pairs of characters `tools/token-export/line-breaks.mjs` measured
    /// in Chrome.
    #[test]
    fn pairs_break_as_in_chrome() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../parity/line-breaks.json");
        let measured: BTreeMap<String, BTreeMap<String, String>> =
            serde_json::from_str(&std::fs::read_to_string(path).expect("parity/line-breaks.json"))
                .expect("the measured breaks");
        assert_eq!(measured.len(), 3);
        for (side, rows) in &measured {
            assert!(rows.len() > 100);
            for (last, expected) in rows {
                for next in rows.keys() {
                    let text = format!("{side}{last}{next}{side}");
                    assert_eq!(
                        break_opportunities(&text).contains(&(side.len() + last.len())),
                        expected.contains(next.as_str()),
                        "{last:?} then {next:?} in {text:?}"
                    );
                }
            }
        }
    }
}
