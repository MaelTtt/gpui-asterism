//! The code a `CodeBlock` shows, read once from its source: its lines, what
//! each is in a diff (`splitDiffLines` in Astryx's `CodeBlock/tokenizer.ts`),
//! and the ranges its syntax colors apply to.

use std::ops::Range;

use gpui::SharedString;

use super::{CodeLanguage, code_tokens::TokenKind};

/// The columns between tab stops (Astryx's `tabSize`).
const TAB_SIZE: usize = 2;

/// What a line of a unified diff does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DiffLine {
    Added,
    Removed,
    /// A hunk (`@@`) or a file (`---` and `+++`) starts.
    Header,
    Context,
}

/// A code string as it is shown.
#[derive(Default)]
pub(crate) struct CodeLines {
    /// The text, without the `+`, `-` or space that starts a diff's lines.
    pub(crate) text: SharedString,
    /// Where each line starts in it.
    starts: Vec<usize>,
    /// What each line of a diff is; empty for other code.
    pub(crate) diff: Vec<DiffLine>,
    /// In order, each within a line.
    tokens: Vec<(Range<usize>, TokenKind)>,
}

impl CodeLines {
    pub(crate) fn read(source: &SharedString, language: &CodeLanguage, is_diff: bool) -> Self {
        let lines = shown(source);
        let (text, diff) = if is_diff {
            let (text, diff) = split_diff(lines);
            (text.into(), diff)
        } else if lines.len() == source.len() {
            (source.clone(), Vec::new())
        } else {
            (SharedString::from(lines.to_owned()), Vec::new())
        };
        let text = spaced(text);
        let tokens = if is_diff {
            diff_tokens(&text, &diff, language)
        } else {
            language.tokens(&text)
        };
        let breaks = text.match_indices('\n').map(|(at, _)| at + 1);
        Self {
            starts: std::iter::once(0).chain(breaks).collect(),
            text,
            diff,
            tokens,
        }
    }

    pub(crate) fn count(&self) -> usize {
        self.starts.len()
    }

    /// The text of `lines`, but for the break that ends the last.
    pub(crate) fn range(&self, lines: Range<usize>) -> Range<usize> {
        let end = self.starts.get(lines.end);
        self.starts[lines.start]..end.map_or(self.text.len(), |start| start - 1)
    }

    /// The tokens in `range`, which starts and ends with lines, from its
    /// start.
    pub(crate) fn tokens(
        &self,
        range: Range<usize>,
    ) -> impl Iterator<Item = (Range<usize>, TokenKind)> {
        let first = self
            .tokens
            .partition_point(|(token, _)| token.start < range.start);
        self.tokens[first..]
            .iter()
            .take_while(move |(token, _)| token.start < range.end)
            .map(move |(token, kind)| (token.start - range.start..token.end - range.start, *kind))
    }
}

/// The lines Astryx shows: a last line break ends its line, and does not
/// start another.
pub(crate) fn shown(source: &str) -> &str {
    source.strip_suffix('\n').unwrap_or(source)
}

/// `code` with spaces up to the next stop in place of its tabs, which GPUI
/// draws four columns wide wherever they are.
fn spaced(code: SharedString) -> SharedString {
    if !code.contains('\t') {
        return code;
    }
    let mut spaced = String::with_capacity(code.len() * 2);
    let mut column = 0;
    for c in code.chars() {
        match c {
            '\t' => {
                let width = TAB_SIZE - column % TAB_SIZE;
                spaced.extend(std::iter::repeat_n(' ', width));
                column += width;
            }
            '\n' => {
                spaced.push(c);
                column = 0;
            }
            _ => {
                spaced.push(c);
                column += 1;
            }
        }
    }
    spaced.into()
}

/// A diff's code without the character that starts each changed or
/// unchanged line, and what each line is.
fn split_diff(code: &str) -> (String, Vec<DiffLine>) {
    let lines: Vec<_> = code.split('\n').collect();
    let mut text = String::with_capacity(code.len());
    let mut kinds = Vec::with_capacity(lines.len());
    // How many of the next lines are a file's header.
    let mut file_header = 0;
    for (i, line) in lines.iter().enumerate() {
        if let [old, new, hunk, ..] = &lines[i..]
            && old.starts_with("--- ")
            && new.starts_with("+++ ")
            && hunk.starts_with("@@")
        {
            file_header = 2;
        }
        let (kind, content) = if file_header > 0 || line.starts_with("@@") {
            (DiffLine::Header, *line)
        } else if let Some(content) = line.strip_prefix('+') {
            (DiffLine::Added, content)
        } else if let Some(content) = line.strip_prefix('-') {
            (DiffLine::Removed, content)
        } else {
            // One that starts with no space keeps all of its text.
            (DiffLine::Context, line.strip_prefix(' ').unwrap_or(line))
        };
        file_header = usize::saturating_sub(file_header, 1);
        if i > 0 {
            text.push('\n');
        }
        text.push_str(content);
        kinds.push(kind);
    }
    (text, kinds)
}

/// The tokens of a diff's `text`: `language`'s, which reads a header as an
/// empty line, and the headers themselves, whole.
fn diff_tokens(
    text: &str,
    diff: &[DiffLine],
    language: &CodeLanguage,
) -> Vec<(Range<usize>, TokenKind)> {
    let mut code = String::with_capacity(text.len());
    // Where each line starts in `code`, and in `text`.
    let mut starts = Vec::with_capacity(diff.len());
    let mut headers = Vec::new();
    let mut at = 0;
    for (i, line) in text.split('\n').enumerate() {
        if i > 0 {
            code.push('\n');
        }
        starts.push((code.len(), at));
        if diff.get(i) == Some(&DiffLine::Header) {
            headers.push((at..at + line.len(), TokenKind::Punctuation));
        } else {
            code.push_str(line);
        }
        at += line.len() + 1;
    }
    let mut tokens = language.tokens(&code);
    for (range, _) in &mut tokens {
        let line = starts.partition_point(|(start, _)| *start <= range.start) - 1;
        let (from, to) = starts[line];
        *range = range.start - from + to..range.end - from + to;
    }
    tokens.extend(headers);
    tokens.sort_by_key(|(range, _)| range.start);
    tokens
}

#[cfg(test)]
mod tests {
    use super::{DiffLine::*, *};

    fn plain(source: &'static str) -> SharedString {
        CodeLines::read(&source.into(), &"plaintext".into(), false).text
    }

    fn diff(source: &'static str) -> (SharedString, Vec<DiffLine>) {
        let lines = CodeLines::read(&source.into(), &"plaintext".into(), true);
        (lines.text, lines.diff)
    }

    #[test]
    fn one_last_line_break_shows_no_line() {
        assert_eq!(plain("a\n\n"), "a\n");
        assert_eq!(plain("a"), "a");
    }

    #[test]
    fn a_tab_reaches_the_next_stop() {
        assert_eq!(plain("\ta\tb\n\t\tcd\te"), "  a b\n    cd  e");
    }

    #[test]
    fn a_diff_is_read_without_its_first_column() {
        assert_eq!(
            diff("@@ -1 +1 @@\n a\n-  b\n+  c\nd\n+\n"),
            (
                "@@ -1 +1 @@\na\n  b\n  c\nd\n".into(),
                vec![Header, Context, Removed, Added, Context, Added]
            )
        );
    }

    #[test]
    fn only_two_lines_before_a_hunk_are_a_files_header() {
        assert_eq!(
            diff("--- a.sql\n+++ b.sql\n@@ -1 +1 @@\n--- old note\n+++ i"),
            (
                "--- a.sql\n+++ b.sql\n@@ -1 +1 @@\n-- old note\n++ i".into(),
                vec![Header, Header, Header, Removed, Added]
            )
        );
        assert_eq!(diff("--- a\n+++ b").1, [Removed, Added]);
        assert_eq!(diff("---i;\n+++ b\n@@").1, [Removed, Added, Header]);
    }

    /// A tab after the first column starts at the code's own edge.
    #[test]
    fn a_diffs_tabs_and_tokens_are_the_codes() {
        let lines = CodeLines::read(
            &"@@ let @@\n+\tlet a\n-let b\n".into(),
            &"rust".into(),
            true,
        );
        assert_eq!(lines.text, "@@ let @@\n  let a\nlet b");
        let read: Vec<_> = lines
            .tokens
            .iter()
            .map(|(range, kind)| (&lines.text[range.clone()], *kind))
            .collect();
        assert_eq!(
            read,
            [
                ("@@ let @@", TokenKind::Punctuation),
                ("let", TokenKind::Keyword),
                ("let", TokenKind::Keyword),
            ]
        );
        assert_eq!(lines.diff, [Header, Added, Removed]);
    }

    #[test]
    fn a_header_is_an_empty_line_to_its_language() {
        let lines = CodeLines::read(&" a\n@@ x @@\n 1".into(), &"rust".into(), true);
        assert_eq!(
            lines.tokens,
            [(2..9, TokenKind::Punctuation), (10..11, TokenKind::Number),]
        );
    }
}
