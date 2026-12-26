//! What a composer's input holds, apart from any window: the text with its
//! chips and the value it stands for, the query a caret is in and the
//! messages sent before (Astryx's `useChatComposerTokens`,
//! `findActiveTrigger` and the history of `ChatComposerInput`).

use std::{collections::HashMap, ops::Range};

use gpui::{
    SharedString,
    base::input::{InlineToken, InputContent},
};

use super::ChatComposerToken;

/// Set after an inserted chip, with the caret behind it.
pub(super) const CHIP_SPACE: &str = "\u{a0}";

/// How long a query with spaces may grow, in UTF-16 units.
const MAX_MULTI_WORD_QUERY: usize = 64;

/// The space JavaScript's `\s` and `trim` know.
fn is_space(c: char) -> bool {
    c == '\u{feff}' || (c != '\u{85}' && c.is_whitespace())
}

pub(super) fn trim(text: &str) -> &str {
    text.trim_matches(is_space)
}

/// The length JavaScript gives `text`.
pub(super) fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

/// The tokens behind the chips of one editor. The editor knows a chip by its
/// ID and one line of text; the token holds what it stands for, which may be
/// many lines.
#[derive(Default)]
pub(super) struct DraftTokens {
    tokens: HashMap<SharedString, ChatComposerToken>,
    next: usize,
}

impl DraftTokens {
    pub(super) fn get(&self, id: &str) -> Option<&ChatComposerToken> {
        self.tokens.get(id)
    }

    /// Keeps `token` and makes the chip that stands for it. Undo can bring a
    /// deleted chip back, so its token stays until the text is replaced.
    pub(super) fn add(&mut self, token: ChatComposerToken) -> InlineToken {
        let id = SharedString::from(format!("token-{}", self.next));
        self.next += 1;
        let chip = InlineToken::new(id.clone(), chip_text(token.text()));
        self.tokens.insert(id, token);
        chip
    }

    /// The value `content` stands for: its text, with each chip's value in
    /// the chip's place.
    pub(super) fn serialize(&self, content: &InputContent) -> String {
        let text = content.text();
        let mut value = String::with_capacity(text.len());
        let mut at = 0;
        for span in content.tokens() {
            let range = span.range();
            value.push_str(&text[at..range.start]);
            match self.get(span.token().id()) {
                Some(token) => value.push_str(token.value()),
                None => value.push_str(&text[range.clone()]),
            }
            at = range.end;
        }
        value.push_str(&text[at..]);
        value
    }

    /// The content that shows `value`, each word `deserialize` knows as a
    /// chip. It replaces the editor's text and history, so the tokens kept
    /// so far go.
    pub(super) fn restore(
        &mut self,
        value: &str,
        deserialize: impl Fn(&str) -> Option<ChatComposerToken>,
    ) -> InputContent {
        self.tokens.clear();
        let mut text = String::with_capacity(value.len());
        let mut chips = Vec::new();
        for (word, is_word) in words(value) {
            // A token that stands for something else would change the draft.
            let token = is_word
                .then(|| deserialize(word))
                .flatten()
                .filter(|token| token.value().as_ref() == word);
            let Some(token) = token else {
                text.push_str(word);
                continue;
            };
            let chip = self.add(token);
            let start = text.len();
            text.push_str(chip.text());
            chips.push((start..text.len(), chip));
        }
        let mut content = InputContent::new(text);
        for (range, chip) in chips {
            match content.clone().with_token(range, chip) {
                Ok(with_chip) => content = with_chip,
                // The editor cannot hold this chip: show the draft as text.
                Err(_) => return InputContent::new(value.to_owned()),
            }
        }
        content
    }
}

/// One line of text for a chip, which the editor needs.
fn chip_text(text: &str) -> String {
    if text.is_empty() {
        return "\u{fffc}".to_owned();
    }
    text.chars()
        .map(|c| {
            if c.is_control() || matches!(c, '\u{2028}' | '\u{2029}') {
                ' '
            } else {
                c
            }
        })
        .collect()
}

/// `text` cut into runs of space and of anything else, the latter marked.
fn words(text: &str) -> impl Iterator<Item = (&str, bool)> {
    let mut rest = text;
    std::iter::from_fn(move || {
        let space = is_space(rest.chars().next()?);
        let end = rest.find(|c| is_space(c) != space).unwrap_or(rest.len());
        let (run, after) = rest.split_at(end);
        rest = after;
        Some((run, !space))
    })
}

/// The draft as the last chip put in left it.
pub(super) struct Inserted {
    /// The caret's place, behind the chip and its space.
    pub(super) caret: usize,
    pub(super) text: SharedString,
}

/// The chip in front of `caret` with the space set after it, which one
/// Backspace deletes together. A space with text after it is the text's,
/// unless the chip was `inserted` before that text just now.
pub(super) fn chip_before(
    content: &InputContent,
    caret: usize,
    inserted: Option<&Inserted>,
) -> Option<Range<usize>> {
    let chip = content
        .tokens()
        .iter()
        .find(|span| span.range().end + CHIP_SPACE.len() == caret)?
        .range();
    (chip_end(content, &chip, inserted) == caret).then_some(chip.start..caret)
}

/// Where the chip at `chip` ends, with the space set after it.
pub(super) fn chip_end(
    content: &InputContent,
    chip: &Range<usize>,
    inserted: Option<&Inserted>,
) -> usize {
    let after = chip.end + CHIP_SPACE.len();
    let text = content.text();
    let its_own = text[chip.end..].starts_with(CHIP_SPACE)
        && (after == text.len()
            || content.tokens().iter().any(|t| t.range().start == after)
            || inserted.is_some_and(|i| i.caret == after && i.text == *text));
    if its_own { after } else { chip.end }
}

/// A trigger as [`find_query`] sees it.
#[derive(Clone, Copy)]
pub(super) struct TriggerRule {
    pub(super) character: char,
    pub(super) multi_word: bool,
}

/// The query a caret is in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Query {
    /// The trigger's place among those given.
    pub(super) trigger: usize,
    pub(super) character: char,
    /// Where the trigger's character is in the draft.
    pub(super) start: usize,
    /// The text after it.
    pub(super) text: String,
}

/// The query at `caret`, if a trigger's character opens one before it. The
/// text counts from the last chip, which no query runs across.
pub(super) fn query_at(
    content: &InputContent,
    caret: usize,
    triggers: &[TriggerRule],
) -> Option<Query> {
    let from = content
        .tokens()
        .iter()
        .map(|span| span.range().end)
        .filter(|end| *end <= caret)
        .max()
        .unwrap_or(0);
    let mut query = find_query(&content.text()[from..caret], triggers)?;
    query.start += from;
    Some(query)
}

/// A trigger's character opens a query at the start of `before` or after a
/// space, tab or line break. A query of one word ends at a space. One of
/// several ends at a line break, past its longest length or where its own
/// character opens another; other triggers' characters are text in it.
fn find_query(before: &str, triggers: &[TriggerRule]) -> Option<Query> {
    struct Active {
        trigger: usize,
        start: usize,
        start_utf16: usize,
    }
    let mut active: Option<Active> = None;
    let mut previous = None;
    let mut at_utf16 = 0;
    for (at, c) in before.char_indices() {
        let boundary = matches!(previous, None | Some(' ' | '\t' | '\n'));
        let here = at_utf16;
        previous = Some(c);
        at_utf16 += c.len_utf16();

        if c == '\n' {
            active = None;
            continue;
        }
        if let Some(open) = &active {
            if !triggers[open.trigger].multi_word {
                if matches!(c, ' ' | '\t') {
                    active = None;
                }
                continue;
            }
            if here - open.start_utf16 > MAX_MULTI_WORD_QUERY {
                active = None;
            }
        }
        if !boundary {
            continue;
        }
        let Some(trigger) = triggers.iter().position(|t| t.character == c) else {
            continue;
        };
        if active
            .as_ref()
            .is_some_and(|open| triggers[open.trigger].character != c)
        {
            continue;
        }
        active = Some(Active {
            trigger,
            start: at,
            start_utf16: here,
        });
    }
    let Active { trigger, start, .. } = active?;
    let rule = triggers[trigger];
    let text = &before[start + rule.character.len_utf8()..];
    if rule.multi_word && utf16_len(text) > MAX_MULTI_WORD_QUERY {
        return None;
    }
    Some(Query {
        trigger,
        character: rule.character,
        start,
        text: text.to_owned(),
    })
}

/// The messages sent from an input, stepped through with the arrow keys, and
/// the draft left to look at them.
#[derive(Default)]
pub(super) struct History {
    sent: Vec<String>,
    shown: Option<usize>,
    draft: String,
}

impl History {
    pub(super) fn push(&mut self, message: String) {
        self.sent.push(message);
        self.shown = None;
        self.draft.clear();
    }

    /// The message before the one shown, or the last one, which keeps
    /// `draft` to come back to. The first message has none before it and
    /// shows again.
    pub(super) fn previous(&mut self, draft: impl FnOnce() -> String) -> Option<String> {
        let last = self.sent.len().checked_sub(1)?;
        let ix = match self.shown {
            Some(ix) => ix.saturating_sub(1),
            None => {
                self.draft = draft();
                last
            }
        };
        self.shown = Some(ix);
        Some(self.sent[ix].clone())
    }

    /// The message after the one shown, or past the last one, the draft.
    pub(super) fn next(&mut self) -> Option<String> {
        let ix = self.shown? + 1;
        if let Some(message) = self.sent.get(ix) {
            self.shown = Some(ix);
            return Some(message.clone());
        }
        self.shown = None;
        Some(self.draft.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AT: TriggerRule = TriggerRule {
        character: '@',
        multi_word: false,
    };
    const PEOPLE: TriggerRule = TriggerRule {
        character: '@',
        multi_word: true,
    };
    const SLASH: TriggerRule = TriggerRule {
        character: '/',
        multi_word: false,
    };

    fn mention(word: &str) -> Option<ChatComposerToken> {
        let name = word.strip_prefix('@').filter(|name| !name.is_empty())?;
        Some(ChatComposerToken::new(word.to_owned(), name.to_uppercase()))
    }

    fn query(before: &str, triggers: &[TriggerRule]) -> Option<(usize, String)> {
        find_query(before, triggers).map(|q| (q.start, q.text))
    }

    #[test]
    fn a_draft_restores_to_chips_and_back() {
        let mut tokens = DraftTokens::default();
        for value in ["", "hi @ada,  ok\n@bob", "@ada @ada", " \n", "é@ada"] {
            let content = tokens.restore(value, mention);
            assert_eq!(tokens.serialize(&content), value);
        }
        let content = tokens.restore("hi @ada\n@bob", mention);
        assert_eq!(content.text().as_ref(), "hi ADA\nBOB");
        assert_eq!(content.tokens().len(), 2);
    }

    #[test]
    fn a_token_that_stands_for_something_else_is_not_restored() {
        let mut tokens = DraftTokens::default();
        let other = |_: &str| Some(ChatComposerToken::new("@other", "Other"));
        let content = tokens.restore("@ada", other);
        assert!(content.tokens().is_empty());
        assert_eq!(content.text().as_ref(), "@ada");
    }

    #[test]
    fn a_chip_holds_one_line_for_a_value_of_many() {
        let mut tokens = DraftTokens::default();
        let chip = tokens.add(ChatComposerToken::custom("one\ntwo", |_, _| "x"));
        assert_eq!(chip.text().as_ref(), "one two");
        let content = InputContent::new("a one two b")
            .with_token(2..9, chip)
            .expect("the chip fits");
        assert_eq!(tokens.serialize(&content), "a one\ntwo b");
        let blank = tokens.add(ChatComposerToken::new("x", ""));
        assert!(!blank.text().is_empty());
    }

    #[test]
    fn backspace_takes_a_chip_with_the_space_set_after_it() {
        let mut tokens = DraftTokens::default();
        let mut content = |text: &str| {
            let chip = tokens.add(ChatComposerToken::new("@ada", "Ada"));
            InputContent::new(text.to_owned())
                .with_token(1..4, chip)
                .expect("the chip fits")
        };
        assert_eq!(chip_before(&content(" Ada\u{a0}"), 6, None), Some(1..6));
        assert_eq!(chip_before(&content(" Ada\u{a0}"), 4, None), None);
        assert_eq!(chip_before(&content(" Ada\u{a0}hi"), 6, None), None);
        assert_eq!(chip_before(&content(" Ada hi"), 5, None), None);
        assert_eq!(chip_end(&content(" Ada\u{a0}"), &(1..4), None), 6);
        assert_eq!(chip_end(&content(" Ada\u{a0}hi"), &(1..4), None), 4);

        let inserted = Inserted {
            caret: 6,
            text: " Ada\u{a0}hi".into(),
        };
        let mut before = |text| chip_before(&content(text), 6, Some(&inserted));
        assert_eq!(before(" Ada\u{a0}hi"), Some(1..6));
        assert_eq!(before(" Ada\u{a0}hip"), None, "typed since");
    }

    #[test]
    fn a_one_word_query_ends_at_a_space() {
        assert_eq!(query("@", &[AT]), Some((0, String::new())));
        assert_eq!(query("hé @ad", &[AT]), Some((4, "ad".into())));
        assert_eq!(query("a\n@ad", &[AT]), Some((2, "ad".into())));
        assert_eq!(query("@ad ", &[AT]), None);
        assert_eq!(query("me@ad", &[AT]), None);
        assert_eq!(query("@a@b", &[AT]), Some((0, "a@b".into())));
        assert_eq!(query("/x", &[AT]), None);
        assert_eq!(query("@a /b", &[AT, SLASH]), Some((3, "b".into())));
    }

    #[test]
    fn a_query_of_several_words_runs_on() {
        let both = [PEOPLE, SLASH];
        assert_eq!(query("@ada b", &both), Some((0, "ada b".into())));
        assert_eq!(query("@ada /b", &both), Some((0, "ada /b".into())));
        assert_eq!(query("@ada @b", &both), Some((5, "b".into())));
        assert_eq!(query("@ada\nb", &both), None);
        let longest = format!("@{}", "a".repeat(64));
        assert_eq!(query(&longest, &both), Some((0, "a".repeat(64))));
        assert_eq!(query(&format!("{longest}a"), &both), None);
        assert_eq!(
            query(&format!("{longest}a /b"), &both),
            Some((67, "b".into()))
        );
    }

    #[test]
    fn no_query_runs_across_a_chip() {
        let mut tokens = DraftTokens::default();
        let content = tokens.restore("@x @ada @b", |word| {
            (word == "@ada").then(|| ChatComposerToken::new("@ada", "Ada"))
        });
        assert_eq!(content.text().as_ref(), "@x Ada @b");
        let found = query_at(&content, 9, &[PEOPLE]).expect("a query");
        assert_eq!((found.start, found.text.as_str()), (7, "b"));
        assert_eq!(query_at(&content, 6, &[PEOPLE]), None);
    }

    #[test]
    fn history_steps_back_and_returns_to_the_draft() {
        let mut history = History::default();
        assert_eq!(history.previous(|| "draft".into()), None);
        assert_eq!(history.next(), None);
        history.push("one".into());
        history.push("two".into());
        assert_eq!(history.previous(|| "draft".into()).as_deref(), Some("two"));
        assert_eq!(history.previous(|| "no".into()).as_deref(), Some("one"));
        assert_eq!(history.previous(|| "no".into()).as_deref(), Some("one"));
        assert_eq!(history.next().as_deref(), Some("two"));
        assert_eq!(history.next().as_deref(), Some("draft"));
        assert_eq!(history.next(), None);
    }

    #[test]
    fn space_is_what_javascript_calls_space() {
        assert_eq!(trim("\u{feff} \u{a0}hi\n"), "hi");
        assert_eq!(trim("\u{85}hi"), "\u{85}hi");
        assert_eq!(utf16_len("a😀"), 3);
    }
}
