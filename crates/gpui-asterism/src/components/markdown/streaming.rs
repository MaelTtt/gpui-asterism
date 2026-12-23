//! Reads a source that is still being written, without showing the half of
//! its syntax that has arrived: Astryx's `trimStreamingArtifacts` and what
//! `parseMarkdownIncremental` holds back (`Markdown/parser.ts`).

use std::rc::Rc;

use super::{
    ast::Block,
    inline::{is_escaped, is_math_start, math_end},
    parser::{
        self, FenceEvent, Marker, ParseOptions, TopLevelFences, is_quote, is_table_separator,
        quoted,
    },
    text::{is_blank, is_space, trim, trim_end, trim_start},
};

/// The blocks of `source` as far as it has been written. Those that no later
/// text can change are read apart from the rest, as Astryx reads them.
pub(crate) fn parse_streaming(source: &str, options: &ParseOptions) -> Vec<Block> {
    let math = options.math;
    let source = trim_inline(source, math);
    let lines: Vec<&str> = source.split('\n').collect();
    let progress = Progress::of(&lines, math);
    let (settled, tail) = source.split_at(offset_of_line(&lines, progress.settled));
    let settled = settled.strip_suffix('\n').unwrap_or(settled);

    let mut definitions = parser::definitions(tail, math);
    definitions.extend(parser::definitions(settled, math));
    let definitions = (!definitions.is_empty()).then(|| Rc::new(definitions));

    let tail = without_blank_lines(tail);
    let tail = match progress.open {
        // Its lines are code: none looks like the start of a list or table.
        Some(OpenBlock::Fence) => tail.to_owned(),
        Some(OpenBlock::Math) => without_open_math(&trimmed(tail)).to_owned(),
        None => hold_back_blocks(&trimmed(tail)),
    };
    let mut blocks = parser::parse_defined(settled, options, definitions.clone());
    let mut rest = parser::parse_defined(&tail, options, definitions).into_iter();
    if let Some(first) = rest.next() {
        match (blocks.last_mut(), first) {
            (Some(Block::List(list)), Block::List(next))
                if list.start.is_some() == next.start.is_some() && list.marker == next.marker =>
            {
                list.items.extend(next.items);
            }
            (_, first) => blocks.push(first),
        }
    }
    blocks.extend(rest);
    blocks
}

fn offset_of_line(lines: &[&str], at: usize) -> usize {
    lines[..at].iter().map(|line| line.len() + 1).sum()
}

/// `source` without the blank lines it starts with.
fn without_blank_lines(mut source: &str) -> &str {
    while let Some((line, rest)) = source.split_once('\n') {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if !line.bytes().all(|b| b == b' ' || b == b'\t') {
            break;
        }
        source = rest;
    }
    source
}

/// `source` without the whitespace it ends with, but for the carriage return
/// that ends its last line.
fn trimmed(source: &str) -> String {
    let kept = trim_end(source);
    let ending = &source[kept.len()..];
    if !kept.is_empty() && (ending.contains("\r\n") || ending.ends_with('\r')) {
        format!("{kept}\r")
    } else {
        kept.to_owned()
    }
}

/// What a source ends inside of.
enum OpenBlock {
    Fence,
    Math,
}

/// How far a source has got.
struct Progress {
    open: Option<OpenBlock>,
    /// How many of its lines no later one can change the blocks of.
    settled: usize,
}

impl Progress {
    fn of(lines: &[&str], math: bool) -> Self {
        let mut fences = TopLevelFences::default();
        let mut open_math = OpenMath::default();
        let mut settled = 0;
        let mut settled_before_open = 0;
        for (at, line) in lines.iter().enumerate() {
            if fences.is_open() {
                fences.read(lines, at);
            } else if open_math.holds(line) {
            } else if math && open_math.opens(line) || fences.read(lines, at) == FenceEvent::Open {
                settled_before_open = settled;
            } else if is_blank(line) {
                open_math.is_text = false;
                // An indented line may continue a list item across it.
                if at > 0
                    && lines
                        .get(at + 1)
                        .is_some_and(|next| !next.is_empty() && !next.starts_with(is_space))
                {
                    settled = at;
                }
            }
        }
        let open = if fences.is_open() {
            Some(OpenBlock::Fence)
        } else {
            open_math.container.map(|_| OpenBlock::Math)
        };
        if open.is_some() {
            settled = settled_before_open;
        }
        Self { open, settled }
    }
}

/// `source` up to the display math it ends inside of.
fn without_open_math(source: &str) -> &str {
    let lines: Vec<&str> = source.split('\n').collect();
    let mut fences = TopLevelFences::default();
    let mut math = OpenMath::default();
    let mut start = 0;
    for (at, line) in lines.iter().enumerate() {
        if fences.is_open() {
            fences.read(&lines, at);
        } else if !math.holds(line) {
            math.is_text &= !is_blank(line);
            if fences.read(&lines, at) != FenceEvent::Open && math.opens(line) {
                start = at;
            }
        }
    }
    match math.container {
        Some(_) => trim_end(&source[..offset_of_line(&lines, start)]),
        None => source,
    }
}

/// Follows display math whose `$$` stand on lines of their own.
#[derive(Default)]
struct OpenMath {
    container: Option<MathContainer>,
    /// Whether the last one ended with its container, before it closed: its
    /// `$$` are text up to the next blank line.
    is_text: bool,
}

impl OpenMath {
    /// Whether `line` is in the open math or closes it.
    fn holds(&mut self, line: &str) -> bool {
        let Some(container) = &self.container else {
            return false;
        };
        let read = container.read(line);
        if read != MathLine::Inside {
            self.container = None;
        }
        self.is_text |= read == MathLine::Outside;
        read != MathLine::Outside
    }

    fn opens(&mut self, line: &str) -> bool {
        if !self.is_text {
            self.container = MathContainer::of(line);
        }
        self.container.is_some()
    }
}

/// The quotes and the list item a line `$$` is in, which its closing line
/// must be in too.
struct MathContainer {
    outer_quotes: usize,
    /// The indentation of the item's marker, and the quotes inside it.
    item: Option<(usize, usize)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MathLine {
    Close,
    Inside,
    Outside,
}

/// `line` without its quote markers, and how many there were.
fn without_quotes(mut line: &str) -> (&str, usize) {
    let mut depth = 0;
    while is_quote(line) {
        line = quoted_by_space(line);
        depth += 1;
    }
    (line, depth)
}

/// [`quoted`], but a tab after the marker is the text's.
fn quoted_by_space(line: &str) -> &str {
    let text = trim_start_spaces(line).strip_prefix('>').unwrap_or(line);
    if text.starts_with('\t') {
        text
    } else {
        quoted(line)
    }
}

fn trim_start_spaces(line: &str) -> &str {
    line.trim_start_matches(' ')
}

fn without_quote_depth(mut line: &str, depth: usize) -> Option<&str> {
    for _ in 0..depth {
        if !is_quote(line) {
            return None;
        }
        line = quoted_by_space(line);
    }
    Some(line)
}

impl MathContainer {
    fn of(line: &str) -> Option<Self> {
        let (text, outer_quotes) = without_quotes(line.strip_suffix('\r').unwrap_or(line));
        let (inner, item) = match Marker::of(text) {
            Some(marker) => {
                let item = trim_start_spaces(&text[marker.end..]);
                let task = ["[ ] ", "[x] ", "[X] "]
                    .iter()
                    .find_map(|task| item.strip_prefix(task));
                let (inner, quotes) = without_quotes(task.map_or(item, trim_start_spaces));
                (inner, Some((marker.indent, quotes)))
            }
            None => (text, None),
        };
        (trim(inner) == "$$").then_some(Self { outer_quotes, item })
    }

    fn read(&self, line: &str) -> MathLine {
        let inner = without_quote_depth(line, self.outer_quotes).and_then(|text| match self.item {
            None => Some(text),
            Some((base, quotes)) => (text.len() - trim_start(text).len() > base)
                .then(|| without_quote_depth(trim_start(text), quotes))
                .flatten(),
        });
        match inner {
            Some(text) if is_quote(text) => MathLine::Outside,
            Some(text) if trim(text) == "$$" => MathLine::Close,
            Some(_) => MathLine::Inside,
            None => MathLine::Outside,
        }
    }
}

/// `source` without the last lines that only start a block: a list marker
/// without text, or a table's header without the row under it.
fn hold_back_blocks(source: &str) -> String {
    let mut lines: Vec<&str> = source.split('\n').collect();
    while let Some((last, above)) = lines.split_last() {
        let header = above.last().is_some_and(|line| line.contains('|'));
        let held = is_blank(last)
            || Marker::of(last).is_some_and(|marker| marker.end == last.len())
            || if is_table_separator(last) {
                !header
            } else {
                has_unescaped_pipe(last)
                    && !above
                        .windows(2)
                        .any(|pair| pair[0].contains('|') && is_table_separator(pair[1]))
            };
        if !held {
            break;
        }
        lines.pop();
    }
    lines.join("\n")
}

fn has_unescaped_pipe(line: &str) -> bool {
    let mut bytes = line.bytes();
    while let Some(byte) = bytes.next() {
        match byte {
            b'\\' => {
                bytes.next();
            }
            b'|' => return true,
            _ => {}
        }
    }
    false
}

/// `source` without the unfinished inline syntax its last line ends with.
/// Emphasis still open is closed instead, so that its text shows as it comes.
pub(super) fn trim_inline(source: &str, math: bool) -> String {
    let source = if math {
        without_open_math(source)
    } else {
        source
    };
    let start = source.rfind('\n').map_or(0, |at| at + 1);
    let (before, tail) = source.split_at(start);
    let mut tail = tail.to_owned();
    if math {
        trim_math(&mut tail);
    }
    trim_link(&mut tail);
    trim_unopened(&mut tail, '`', usize::MAX);
    trim_unopened(&mut tail, '*', 3);
    close_emphasis(&mut tail);
    trim_strikethrough(&mut tail);
    format!("{before}{tail}")
}

/// Holds back inline math from the `$` that opens it, unless a later one
/// makes both text.
fn trim_math(tail: &mut String) {
    let bytes = tail.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == b'$' {
            let before = at.checked_sub(1).map(|before| bytes[before]);
            let is_last = at + 1 == bytes.len();
            if is_last
                && before != Some(b'$')
                && !before.is_some_and(|b| b.is_ascii_digit())
                && !is_escaped(tail, at)
            {
                tail.truncate(at);
                return;
            }
            if is_math_start(tail, at) {
                let later = || {
                    (at + 1..bytes.len())
                        .find(|&next| bytes[next] == b'$' && !is_escaped(tail, next))
                };
                match math_end(tail, at).or_else(later) {
                    Some(next) => at = next,
                    None => {
                        tail.truncate(at);
                        return;
                    }
                }
            }
        }
        at += 1;
    }
}

/// Removes the last link or image if its destination has not closed.
fn trim_link(tail: &mut String) {
    let Some(open) = tail.rfind('[') else { return };
    let link = &tail[open..];
    if !(link.contains("](") && link.contains(')')) {
        let is_image = tail[..open].ends_with('!');
        tail.truncate(open - usize::from(is_image));
    }
}

/// Removes the run of `marker` that ends `tail` if none like it precedes it.
fn trim_unopened(tail: &mut String, marker: char, longest: usize) {
    let before = tail.trim_end_matches(marker);
    let length = tail.len() - before.len();
    if length > 0
        && length <= longest
        && !before.is_empty()
        && !before.contains(&marker.to_string().repeat(length))
    {
        tail.truncate(before.len());
    }
}

/// Closes each run of `*` left open, before the spaces that end the text: a
/// closing run must follow a word.
fn close_emphasis(tail: &mut String) {
    let mut runs: Vec<(usize, usize)> = Vec::new();
    let mut at = 0;
    while let Some(found) = tail[at..].find('*') {
        let start = at + found;
        let length = super::text::run_length(tail, start, b'*');
        at = start + length;
        if length > 3 {
            continue;
        }
        runs.push((start, length));
    }
    let mut paired = vec![false; runs.len()];
    for i in 0..runs.len() {
        if !paired[i]
            && let Some(j) = (i + 1..runs.len()).find(|&j| !paired[j] && runs[j].1 == runs[i].1)
        {
            paired[i] = true;
            paired[j] = true;
        }
    }
    for (&(start, length), _) in runs.iter().zip(paired).rev().filter(|(_, paired)| !paired) {
        let end = start + length + trim_end(&tail[start + length..]).len();
        if end > start + length {
            tail.insert_str(end, &"*".repeat(length));
        } else {
            tail.truncate(start);
        }
    }
}

fn trim_strikethrough(tail: &mut String) {
    if tail.ends_with("~~") {
        if !tail[..tail.len() - 1].contains("~~") {
            tail.truncate(tail.len() - 2);
        }
    } else if tail.len() > 1 && tail.ends_with('~') {
        tail.pop();
    }
    let runs: Vec<usize> = tail.match_indices("~~").map(|(at, _)| at).collect();
    if let Some(&last) = runs.last().filter(|_| !runs.len().is_multiple_of(2)) {
        tail.truncate(last);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unfinished_syntax_is_held_back() {
        for (source, shown) in [
            ("see [a link](http", "see "),
            ("see ![a", "see "),
            ("some `", "some "),
            ("**bold te", "**bold te**"),
            ("**bold ", "**bold** "),
            ("a **", "a "),
            ("~~gone", ""),
            ("a ~~gone~~", "a ~~gone~~"),
            ("first\n*it", "first\n*it*"),
        ] {
            assert_eq!(trim_inline(source, false), shown, "{source:?}");
        }
        assert_eq!(trim_inline("where $x", true), "where ");
        assert_eq!(trim_inline("costs $5 or $6", true), "costs $5 or $6");
        assert_eq!(trim_inline("text\n\n$$\nx = 1", true), "text");
    }

    #[test]
    fn a_table_shows_once_its_second_row_has_come() {
        assert_eq!(hold_back_blocks("text\n| a | b |"), "text");
        assert_eq!(hold_back_blocks("| a |\n|---|"), "| a |\n|---|");
        assert_eq!(hold_back_blocks("a \\| b"), "a \\| b");
        assert_eq!(hold_back_blocks("- one\n- "), "- one");
    }

    /// What is settled is read apart from the rest, which may continue its
    /// last list.
    #[test]
    fn a_list_goes_on_across_a_blank_line() {
        let read = |source| parse_streaming(source, &ParseOptions::default());
        let items = |source| match &read(source)[..] {
            [Block::List(list)] => list.items.len(),
            blocks => panic!("{source:?} is {blocks:?}"),
        };
        assert_eq!(items("- a\n\n- b\n- c"), 3);
        assert_eq!(items("1. a\n\n2. b"), 2);
        assert_eq!(read("- a\n\n* b").len(), 2);
        assert_eq!(read("1. a\n\n2) b").len(), 2);
    }
}
