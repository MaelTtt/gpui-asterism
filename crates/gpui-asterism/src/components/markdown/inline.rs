//! Reads a block's text into [`Inline`]s, as Astryx's `parseInlineImpl` and
//! what it calls (`Markdown/parser.ts`): CommonMark 0.31's code spans, links,
//! images and emphasis, with citations and math that Astryx adds.

use std::{cell::OnceCell, collections::HashMap, sync::LazyLock};

use regex::Regex;

use super::{
    ast::{Inline, plain_text},
    parser::Context,
    text::{
        char_at, character_reference, is_blank, is_space, run_length, safe_url, trim, unescape,
    },
};

/// The longest link label CommonMark reads, in JavaScript's UTF-16 units.
const MAX_LABEL: usize = 999;
/// The deepest an image description is read as inline content; reading one
/// reads every image nested in it again.
const MAX_ALT_DEPTH: usize = 10;
/// The deepest emphasis nests, so that no source builds a tree too deep to
/// walk.
const MAX_EMPHASIS_DEPTH: usize = 100;

/// Link destinations by [normalized label](normalize_label), `None` for a
/// refused one, which still hides a later definition of its label.
pub(super) type Definitions = HashMap<String, Option<String>>;

pub(super) fn is_label_too_long(label: &str) -> bool {
    label.len() > MAX_LABEL && label.encode_utf16().count() > MAX_LABEL
}

/// `label` as references match it: without outer whitespace or case, each
/// run of whitespace one space.
pub(super) fn normalize_label(label: &str) -> String {
    label
        .split(is_space)
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// A block's text, with bare addresses linked if `autolink` is on.
pub(super) fn parse(text: &str, cx: &Context<'_>, in_table: bool) -> Vec<Inline> {
    let nodes = parse_inline(text, cx, in_table);
    let nodes = if cx.options.autolink {
        super::autolink::link_addresses(nodes)
    } else {
        nodes
    };
    join_text(nodes)
}

/// `nodes` with each run of text in one node.
fn join_text(nodes: Vec<Inline>) -> Vec<Inline> {
    let mut out: Vec<Inline> = Vec::with_capacity(nodes.len());
    for node in nodes {
        match node {
            Inline::Text(value) => push_text(&mut out, &value),
            Inline::Strong(content) => out.push(Inline::Strong(join_text(content))),
            Inline::Emphasis(content) => out.push(Inline::Emphasis(join_text(content))),
            Inline::Delete(content) => out.push(Inline::Delete(join_text(content))),
            Inline::Link { url, content } => out.push(Inline::Link {
                url,
                content: join_text(content),
            }),
            node => out.push(node),
        }
    }
    out
}

fn push_text(nodes: &mut Vec<Inline>, value: &str) {
    if let Some(Inline::Text(last)) = nodes.last_mut() {
        last.push_str(value);
    } else {
        nodes.push(Inline::Text(value.to_owned()));
    }
}

/// The nodes read so far, the runs of `*` and `_` among them set apart.
#[derive(Default)]
struct Nodes {
    nodes: Vec<Inline>,
    runs: Vec<Run>,
}

impl Nodes {
    fn push(&mut self, node: Inline) {
        self.nodes.push(node);
    }

    /// Joins `value` to the text before it, unless that is a run.
    fn push_text(&mut self, value: &str) {
        if self
            .runs
            .last()
            .is_some_and(|run| run.node + 1 == self.nodes.len())
        {
            self.nodes.push(Inline::Text(value.to_owned()));
        } else {
            push_text(&mut self.nodes, value);
        }
    }
}

fn parse_inline(text: &str, cx: &Context<'_>, in_table: bool) -> Vec<Inline> {
    let bytes = text.as_bytes();
    let index = InlineIndex::new(text, cx.definitions.as_deref());
    let mut out = Nodes::default();
    let mut at = 0;
    while at < bytes.len() {
        match bytes[at] {
            b'\\' => {
                let line_ending = match bytes.get(at + 1) {
                    Some(b'\r') if bytes.get(at + 2) == Some(&b'\n') => 2,
                    Some(b'\n') => 1,
                    _ => 0,
                };
                if line_ending > 0 {
                    out.push(Inline::Break);
                    at += 1 + line_ending;
                    continue;
                }
                if let Some(next) = bytes.get(at + 1).filter(|b| b.is_ascii_punctuation()) {
                    // Its own node, so that no address is found across it.
                    out.push(Inline::Text(char::from(*next).to_string()));
                    at += 2;
                    continue;
                }
            }
            b'`' => {
                let ticks = run_length(text, at, b'`');
                let open = at + ticks;
                match index.backtick_closer(open, ticks) {
                    Some(close) => {
                        let code = &text[open..close];
                        out.push(Inline::Code(if in_table {
                            code.replace("\\|", "|")
                        } else {
                            code.to_owned()
                        }));
                        at = close + ticks;
                    }
                    None => {
                        out.push_text(&text[at..open]);
                        at = open;
                    }
                }
                continue;
            }
            b'$' if cx.options.math => {
                if let Some(close) = math_end(text, at) {
                    out.push(Inline::Math(text[at + 1..close].to_owned()));
                    at = close + 1;
                    continue;
                }
            }
            b'!' if bytes.get(at + 1) == Some(&b'[') => {
                if let Some((node, end)) = image(text, at, cx, &index, in_table) {
                    out.push(node);
                    at = end;
                    continue;
                }
            }
            b'[' => {
                if let Some((source, end)) = bracket_citation(text, at, cx) {
                    out.push(Inline::Citation(source.to_owned()));
                    at = end;
                    continue;
                }
                if let Some((node, end)) = link(text, at, cx, &index, in_table) {
                    out.push(node);
                    at = end;
                    continue;
                }
            }
            byte @ (b'*' | b'_') => {
                let end = at + run_length(text, at, byte);
                let run = Run::new(byte, text, at..end, out.nodes.len());
                if run.can_open || run.can_close {
                    out.push(Inline::Text(text[at..end].to_owned()));
                    out.runs.push(run);
                } else {
                    out.push_text(&text[at..end]);
                }
                at = end;
                continue;
            }
            b'~' if bytes.get(at + 1) == Some(&b'~') => {
                if let Some(length) = text[at + 2..].find("~~") {
                    let close = at + 2 + length;
                    out.push(Inline::Delete(parse_inline(
                        &text[at + 2..close],
                        cx,
                        in_table,
                    )));
                    at = close + 2;
                    continue;
                }
            }
            b'&' => {
                if let Some((value, length)) = character_reference(&text[at..]) {
                    out.push_text(&value);
                    at += length;
                    continue;
                }
            }
            _ => {
                if let Some((source, end)) = fullwidth_citation(text, at, cx) {
                    out.push(Inline::Citation(source.to_owned()));
                    at = end;
                    continue;
                }
            }
        }

        let first = char_at(text, at).map_or(1, char::len_utf8);
        let end = text[at + first..]
            .find(|c| {
                matches!(
                    c,
                    '*' | '_' | '~' | '`' | '[' | '!' | '\\' | '\n' | '【' | '&'
                ) || (c == '$' && cx.options.math)
            })
            .map_or(text.len(), |length| at + first + length);
        let content = &text[at..end];
        if bytes.get(end) == Some(&b'\n') {
            let line = content.strip_suffix('\r').unwrap_or(content);
            let kept = line.trim_end_matches(' ');
            if line.len() - kept.len() >= 2 {
                if !kept.is_empty() {
                    out.push_text(kept);
                }
                out.push(Inline::Break);
                at = end + 1;
                continue;
            }
        }
        out.push_text(content);
        at = end;
    }
    resolve_emphasis(out)
}

/// The citation `【id】` at `at` and where it ends.
fn fullwidth_citation<'a>(text: &'a str, at: usize, cx: &Context<'_>) -> Option<(&'a str, usize)> {
    let rest = text[at..].strip_prefix('【')?;
    let id = &rest[..rest.find('】')?];
    let start = at + '【'.len_utf8();
    is_source(id, cx).then_some((id, start + id.len() + '】'.len_utf8()))
}

/// The citation `[id]` at `at` and where it ends, unless it is a link's text.
fn bracket_citation<'a>(text: &'a str, at: usize, cx: &Context<'_>) -> Option<(&'a str, usize)> {
    if cx.options.sources.is_empty() {
        return None;
    }
    let rest = &text[at + 1..];
    let id = &rest[..rest.find(']')?];
    let end = at + 1 + id.len() + 1;
    (is_source(id, cx) && !text[end..].starts_with('(')).then_some((id, end))
}

fn is_source(id: &str, cx: &Context<'_>) -> bool {
    !id.is_empty() && cx.options.sources.contains(id)
}

/// The link that opens at the `[` at `at`, and where it ends. One to a
/// refused scheme is the text of its source.
fn link(
    text: &str,
    at: usize,
    cx: &Context<'_>,
    index: &InlineIndex<'_>,
    in_table: bool,
) -> Option<(Inline, usize)> {
    let close = index.opener_close(at)?;
    let content = &text[at + 1..close];
    let (url, end) = match index.destination(close) {
        Some((destination, end)) => {
            let Some(url) = safe_url(&unescape(destination)) else {
                return Some((Inline::Text(text[at..end].to_owned()), end));
            };
            (url, end)
        }
        None => index.reference(content, close)?,
    };
    let content = parse_inline(content, cx, in_table);
    Some((Inline::Link { url, content }, end))
}

/// The image that opens at the `!` at `at`, as [`link`] reads a link.
fn image(
    text: &str,
    at: usize,
    cx: &Context<'_>,
    index: &InlineIndex<'_>,
    in_table: bool,
) -> Option<(Inline, usize)> {
    let close = index.opener_close(at + 1)?;
    let content = &text[at + 2..close];
    let (url, end) = match index.destination(close) {
        Some((destination, end)) => {
            let Some(url) = safe_url(&unescape(destination)) else {
                return Some((Inline::Text(text[at..end].to_owned()), end));
            };
            (url, end)
        }
        None => index.reference(content, close)?,
    };
    let alt = image_alt(content, cx, in_table);
    Some((Inline::Image { url, alt }, end))
}

/// An image's alternative text: its description read as inline content, then
/// as plain text.
pub(super) fn image_alt(description: &str, cx: &Context<'_>, in_table: bool) -> String {
    if cx.alt_depth >= MAX_ALT_DEPTH {
        return unescape(description);
    }
    let mut nodes = parse_inline(description, &cx.in_alt(), in_table);
    breaks_to_text(&mut nodes);
    plain_text(&nodes)
}

fn breaks_to_text(nodes: &mut [Inline]) {
    for node in nodes {
        match node {
            Inline::Break => *node = Inline::Text("\n".to_owned()),
            Inline::Strong(content)
            | Inline::Emphasis(content)
            | Inline::Delete(content)
            | Inline::Link { content, .. } => breaks_to_text(content),
            _ => {}
        }
    }
}

/// Whether an odd number of backslashes stands before `at`.
pub(super) fn is_escaped(text: &str, at: usize) -> bool {
    text.as_bytes()[..at]
        .iter()
        .rev()
        .take_while(|&&b| b == b'\\')
        .count()
        % 2
        == 1
}

/// Whether inline math can open at `at`: a lone `$` that no digit precedes
/// and no whitespace follows, so that `$20 and $30` stays text.
pub(super) fn is_math_start(text: &str, at: usize) -> bool {
    let bytes = text.as_bytes();
    let before = at.checked_sub(1).map(|before| bytes[before]);
    bytes[at] == b'$'
        && before != Some(b'$')
        && !before.is_some_and(|b| b.is_ascii_digit())
        && char_at(text, at + 1).is_some_and(|c| c != '$' && !is_space(c))
        && !is_escaped(text, at)
}

/// The `$` that closes the inline math opening at `at`. The next unescaped
/// `$` either does or leaves both as text.
pub(super) fn math_end(text: &str, at: usize) -> Option<usize> {
    if !is_math_start(text, at) {
        return None;
    }
    let bytes = text.as_bytes();
    for index in at + 1..bytes.len() {
        match bytes[index] {
            b'\n' => return None,
            b'$' if !is_escaped(text, index) => {
                let hugged = text[..index].chars().next_back().is_some_and(is_space);
                let next = bytes.get(index + 1);
                let refused = bytes[index - 1] == b'$'
                    || hugged
                    || next.is_some_and(|b| *b == b'$' || b.is_ascii_digit());
                return (!refused).then_some(index);
            }
            _ => {}
        }
    }
    None
}

/// The destination in a link's parentheses: `<…>` or one without spaces,
/// then an optional title.
static DESTINATION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?s)^\s*(?:<((?:[^<>\n\\]|\\.)*)>|([^\s<]\S*?))",
        r#"(?:\s+(?:"(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'|\((?:[^()\\]|\\.)*\)))?\s*$"#,
    ))
    .expect("a valid pattern")
});

/// The destination `content` gives, without its title; all of it when it has
/// another shape.
pub(super) fn destination(content: &str) -> &str {
    DESTINATION
        .captures(content)
        .and_then(|found| found.get(1).or(found.get(2)))
        .map_or(content, |found| found.as_str())
}

/// Where a destination that opens with `<` ends.
enum AngleClose {
    /// It does not open with `<`.
    None,
    /// It opens with `<` but is no destination.
    Refused,
    /// At this `)`.
    At(usize),
}

/// Reads the destination after the `(` at `open`, which must be a whole
/// `<…>` if it starts with `<`; parentheses inside the brackets are plain.
fn angle_destination_close(text: &str, open: usize) -> AngleClose {
    let bytes = text.as_bytes();
    let skip_spaces = |at: usize| text.len() - text[at..].trim_start_matches(is_space).len();
    let mut at = open + 1;
    while matches!(bytes.get(at), Some(b' ' | b'\t')) {
        at += 1;
    }
    if bytes.get(at) != Some(&b'<') {
        return AngleClose::None;
    }
    loop {
        at += 1;
        match bytes.get(at) {
            Some(b'\\') if !matches!(bytes.get(at + 1), Some(b'\n' | b'\r')) => at += 1,
            None | Some(b'\n' | b'\r' | b'<') => return AngleClose::Refused,
            Some(b'>') => break,
            Some(_) => {}
        }
    }
    at = skip_spaces(at + 1);
    if let Some(&quote @ (b'"' | b'\'' | b'(')) = bytes.get(at) {
        let closer = if quote == b'(' { b')' } else { quote };
        at += 1;
        while let Some(&byte) = bytes.get(at).filter(|&&b| b != closer) {
            if byte == b'\\' {
                at += 1;
            } else if quote == b'(' && byte == b'(' {
                return AngleClose::Refused;
            }
            at += 1;
        }
        if at >= bytes.len() {
            return AngleClose::Refused;
        }
        at = skip_spaces(at + 1);
    }
    match bytes.get(at) {
        Some(b')') => AngleClose::At(at),
        _ => AngleClose::Refused,
    }
}

/// What reading one text asks about it again and again, each answer indexed
/// when first asked so that no question scans the text twice.
struct InlineIndex<'a> {
    text: &'a str,
    definitions: Option<&'a Definitions>,
    /// Where the runs of backticks of each length start, in order.
    backticks: OnceCell<HashMap<usize, Vec<usize>>>,
    /// The brackets `]` that can close, in order.
    brackets: OnceCell<Vec<usize>>,
    /// The `)` that closes each `(`.
    parens: OnceCell<HashMap<usize, usize>>,
    /// The `]` that closes each `[` that opens a link or an image.
    openers: OnceCell<HashMap<usize, usize>>,
}

impl<'a> InlineIndex<'a> {
    fn new(text: &'a str, definitions: Option<&'a Definitions>) -> Self {
        Self {
            text,
            definitions,
            backticks: OnceCell::new(),
            brackets: OnceCell::new(),
            parens: OnceCell::new(),
            openers: OnceCell::new(),
        }
    }

    /// The first run of exactly `length` backticks from `from` on.
    fn backtick_closer(&self, from: usize, length: usize) -> Option<usize> {
        let runs = self
            .backticks
            .get_or_init(|| {
                let mut runs: HashMap<usize, Vec<usize>> = HashMap::new();
                let mut at = 0;
                while let Some(found) = self.text[at..].find('`') {
                    let start = at + found;
                    let length = run_length(self.text, start, b'`');
                    runs.entry(length).or_default().push(start);
                    at = start + length;
                }
                runs
            })
            .get(&length)?;
        runs.get(runs.partition_point(|&start| start < from))
            .copied()
    }

    /// Past the code span or the run of backticks at `at`.
    fn after_backticks(&self, at: usize) -> usize {
        let length = run_length(self.text, at, b'`');
        self.backtick_closer(at + length, length)
            .map_or(at + length, |close| close + length)
    }

    /// The first `]` from `from` on that no backslash or code span holds.
    fn closing_bracket(&self, from: usize) -> Option<usize> {
        let brackets = self.brackets.get_or_init(|| {
            let bytes = self.text.as_bytes();
            let mut brackets = Vec::new();
            let mut at = 0;
            while at < bytes.len() {
                match bytes[at] {
                    b'\\' => at += 2,
                    b'`' => at = self.after_backticks(at),
                    b']' => {
                        brackets.push(at);
                        at += 1;
                    }
                    _ => at += 1,
                }
            }
            brackets
        });
        brackets
            .get(brackets.partition_point(|&at| at < from))
            .copied()
    }

    /// The `)` that closes the `(` at `open`, by nesting.
    fn closing_paren(&self, open: usize) -> Option<usize> {
        self.parens
            .get_or_init(|| {
                let bytes = self.text.as_bytes();
                let mut pairs = HashMap::new();
                let mut opens = Vec::new();
                let mut at = 0;
                while at < bytes.len() {
                    match bytes[at] {
                        b'\\' => at += 1,
                        b'(' => opens.push(at),
                        b')' => {
                            if let Some(open) = opens.pop() {
                                pairs.insert(open, at);
                            }
                        }
                        _ => {}
                    }
                    at += 1;
                }
                pairs
            })
            .get(&open)
            .copied()
    }

    /// The `)` of the destination that follows the `]` at `close`.
    fn destination_close(&self, close: usize) -> Option<usize> {
        let open = close + 1;
        if self.text.as_bytes().get(open) != Some(&b'(') {
            return None;
        }
        match angle_destination_close(self.text, open) {
            AngleClose::None => self.closing_paren(open),
            AngleClose::Refused => None,
            AngleClose::At(at) => Some(at),
        }
    }

    /// The destination in parentheses after the `]` at `close`, and where
    /// the link ends.
    fn destination(&self, close: usize) -> Option<(&'a str, usize)> {
        let end = self.destination_close(close)?;
        Some((destination(&self.text[close + 2..end]), end + 1))
    }

    fn defined(&self, label: &str) -> Option<&'a String> {
        self.definitions?.get(&normalize_label(label))?.as_ref()
    }

    /// The definition `[content]`, closed by the `]` at `close`, refers to
    /// (`[content][label]`, `[content][]` or `[content]`), and where the
    /// reference ends.
    fn reference(&self, content: &str, close: usize) -> Option<(String, usize)> {
        if self.text.as_bytes().get(close + 1) == Some(&b'[')
            && let Some(end) = self.closing_bracket(close + 2)
        {
            let label = &self.text[close + 2..end];
            let label = if label.is_empty() { content } else { label };
            if let Some(url) = self.defined(label) {
                return Some((url.clone(), end + 1));
            }
        }
        if is_blank(content) {
            return None;
        }
        Some((self.defined(content)?.clone(), close + 1))
    }

    /// Where the link or image that opens at `open` and closes at `close`
    /// ends, if what follows makes one.
    fn link_end(&self, open: usize, close: usize) -> Option<usize> {
        if let Some(end) = self.destination_close(close) {
            return Some(end + 1);
        }
        let content = &self.text[open + 1..close];
        if self.definitions.is_none() || is_label_too_long(content) {
            return None;
        }
        if self.text.as_bytes().get(close + 1) == Some(&b'[')
            && let Some(end) = self.closing_bracket(close + 2)
        {
            let label = &self.text[close + 2..end];
            if !is_label_too_long(label)
                && self
                    .defined(if label.is_empty() { content } else { label })
                    .is_some()
            {
                return Some(end + 1);
            }
        }
        (!is_blank(content) && self.defined(content).is_some()).then_some(close + 1)
    }

    /// The `]` that closes the link or image the `[` at `open` starts. Each
    /// `]` closes the nearest `[` before it, and once that makes a link,
    /// every `[` still open before it cannot: links never nest.
    fn opener_close(&self, open: usize) -> Option<usize> {
        self.openers
            .get_or_init(|| {
                let bytes = self.text.as_bytes();
                let mut closes = HashMap::new();
                let mut openers: Vec<(usize, bool)> = Vec::new();
                let mut inactive_below = 0;
                let mut at = 0;
                while at < bytes.len() {
                    match bytes[at] {
                        b'\\' => at += 2,
                        b'`' => at = self.after_backticks(at),
                        b'!' if bytes.get(at + 1) == Some(&b'[') => {
                            openers.push((at + 1, true));
                            at += 2;
                        }
                        b'[' => {
                            openers.push((at, false));
                            at += 1;
                        }
                        b']' => {
                            let close = at;
                            at += 1;
                            let Some((open, is_image)) = openers.pop() else {
                                continue;
                            };
                            let position = openers.len();
                            let active = is_image || position >= inactive_below;
                            inactive_below = inactive_below.min(position);
                            if !active {
                                continue;
                            }
                            let Some(end) = self.link_end(open, close) else {
                                continue;
                            };
                            closes.insert(open, close);
                            if !is_image {
                                inactive_below = openers.len();
                            }
                            at = end;
                        }
                        _ => at += 1,
                    }
                }
                closes
            })
            .get(&open)
            .copied()
    }
}

/// A run of `*` or `_`: what it can do, and how many are left.
struct Run {
    /// Its text's place among the nodes.
    node: usize,
    byte: u8,
    original: usize,
    length: usize,
    can_open: bool,
    can_close: bool,
}

/// CommonMark's Unicode punctuation: categories P and S.
fn is_punctuation(c: char) -> bool {
    static PUNCTUATION: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^[\p{P}\p{S}]$").expect("a valid pattern"));
    if c.is_ascii() {
        return c.is_ascii_punctuation();
    }
    PUNCTUATION.is_match(c.encode_utf8(&mut [0; 4]))
}

fn is_flanking_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}' | '\u{202f}' | '\u{205f}' | '\u{3000}'
    )
}

impl Run {
    fn new(byte: u8, text: &str, range: std::ops::Range<usize>, node: usize) -> Self {
        let before = text[..range.start].chars().next_back();
        let after = char_at(text, range.end);
        let space_before = before.is_none_or(is_flanking_space);
        let space_after = after.is_none_or(is_flanking_space);
        let punctuation_before = before.is_some_and(is_punctuation);
        let punctuation_after = after.is_some_and(is_punctuation);
        let left = !space_after && (!punctuation_after || space_before || punctuation_before);
        let right = !space_before && (!punctuation_before || space_after || punctuation_after);
        // An underscore inside a word is text.
        let (can_open, can_close) = if byte == b'*' {
            (left, right)
        } else {
            (
                left && (!right || punctuation_before),
                right && (!left || punctuation_after),
            )
        };
        Self {
            node,
            byte,
            original: range.len(),
            length: range.len(),
            can_open,
            can_close,
        }
    }
}

/// A doubly linked list over the indices of a slice.
struct Links {
    previous: Vec<Option<usize>>,
    next: Vec<Option<usize>>,
}

impl Links {
    fn new(length: usize) -> Self {
        Self {
            previous: (0..length).map(|i| i.checked_sub(1)).collect(),
            next: (0..length)
                .map(|i| (i + 1 < length).then_some(i + 1))
                .collect(),
        }
    }

    fn join(&mut self, previous: Option<usize>, next: Option<usize>) {
        if let Some(previous) = previous {
            self.next[previous] = next;
        }
        if let Some(next) = next {
            self.previous[next] = previous;
        }
    }

    fn remove(&mut self, index: usize) {
        self.join(self.previous[index], self.next[index]);
    }
}

/// Pairs the runs of `*` and `_` into emphasis and strong, as CommonMark's
/// process-emphasis procedure does. Unlike it, `***x***` keeps strong
/// outside emphasis, as Astryx draws it. A run left over is text.
fn resolve_emphasis(Nodes { nodes, mut runs }: Nodes) -> Vec<Inline> {
    if runs.is_empty() {
        return nodes;
    }
    // The first entry holds nothing: it only precedes the others.
    let mut entries: Vec<Option<Inline>> = std::iter::once(None)
        .chain(nodes.into_iter().map(Some))
        .collect();
    let mut is_run = vec![false; entries.len()];
    for run in &mut runs {
        run.node += 1;
        is_run[run.node] = true;
    }
    let mut order = Links::new(entries.len());
    let mut stack = Links::new(runs.len());
    // The deepest emphasis among the nodes after each run, up to the next.
    let mut depth_after = vec![0; runs.len()];
    // No run at or before this index opens for a closer of each kind.
    let mut openers_bottom: HashMap<(u8, bool, usize), usize> = HashMap::new();
    // The entry of the last strong, and the runs it was made of.
    let mut last_strong: Option<(usize, usize, usize)> = None;

    let leave = |stack: &mut Links, depth_after: &mut [usize], index: usize| {
        if let Some(previous) = stack.previous[index] {
            depth_after[previous] = depth_after[previous].max(depth_after[index]);
        }
        stack.remove(index);
    };

    let mut next_closer = Some(0);
    while let Some(closer) = next_closer {
        let Run {
            byte,
            original,
            length,
            can_open,
            can_close,
            ..
        } = runs[closer];
        if !can_close || length == 0 {
            next_closer = stack.next[closer];
            continue;
        }
        let kind = (byte, can_open, original % 3);
        // One past the bottom, so that 0 is none.
        let bottom = openers_bottom.get(&kind).copied().unwrap_or(0);
        let mut candidate = stack.previous[closer];
        let opener = loop {
            let Some(index) = candidate.filter(|&index| index >= bottom) else {
                break None;
            };
            let run = &runs[index];
            // The rule of three.
            let is_odd = (can_open || run.can_close)
                && (run.original + original).is_multiple_of(3)
                && !(run.original.is_multiple_of(3) && original.is_multiple_of(3));
            if run.byte == byte && run.can_open && run.length > 0 && !is_odd {
                break Some(index);
            }
            candidate = stack.previous[index];
        };
        let Some(opener) = opener else {
            openers_bottom.insert(kind, closer);
            next_closer = stack.next[closer];
            if !can_open {
                leave(&mut stack, &mut depth_after, closer);
            }
            continue;
        };
        // The runs between can no longer pair.
        let mut inner_depth = depth_after[opener];
        let mut between = stack.next[opener];
        while let Some(index) = between.filter(|&index| index != closer) {
            inner_depth = inner_depth.max(depth_after[index]);
            between = stack.next[index];
        }
        stack.join(Some(opener), Some(closer));
        depth_after[opener] = inner_depth;
        if inner_depth >= MAX_EMPHASIS_DEPTH {
            next_closer = stack.next[closer];
            leave(&mut stack, &mut depth_after, opener);
            runs[closer].can_close = false;
            if !can_open {
                leave(&mut stack, &mut depth_after, closer);
            }
            continue;
        }

        let (opener_entry, closer_entry) = (runs[opener].node, runs[closer].node);
        let used = if runs[opener].length >= 2 && length >= 2 {
            2
        } else {
            1
        };
        let mut children = Vec::new();
        let mut only_child = None;
        let mut entry = order.next[opener_entry];
        while let Some(index) = entry.filter(|&index| index != closer_entry) {
            only_child = Some(index);
            children.extend(entries[index].take());
            entry = order.next[index];
        }
        let wrapper = entries.len();
        let node = if used == 2 {
            last_strong = Some((wrapper, opener, closer));
            Inline::Strong(children)
        } else if children.len() == 1
            && only_child.is_some_and(|only| last_strong == Some((only, opener, closer)))
            && let Some(Inline::Strong(inner)) = children.first_mut()
        {
            Inline::Strong(vec![Inline::Emphasis(std::mem::take(inner))])
        } else {
            Inline::Emphasis(children)
        };
        entries.push(Some(node));
        order.previous.push(None);
        order.next.push(None);
        order.join(Some(opener_entry), Some(wrapper));
        order.join(Some(wrapper), Some(closer_entry));
        depth_after[opener] = inner_depth + 1;

        for run in [opener, closer] {
            runs[run].length -= used;
            let left = runs[run].length;
            entries[runs[run].node] = Some(Inline::Text(char::from(byte).to_string().repeat(left)));
        }
        if runs[opener].length == 0 {
            order.remove(opener_entry);
            leave(&mut stack, &mut depth_after, opener);
        }
        if runs[closer].length == 0 {
            order.remove(closer_entry);
            next_closer = stack.next[closer];
            leave(&mut stack, &mut depth_after, closer);
        }
    }

    let mut out: Vec<Inline> = Vec::new();
    let mut after_leftover = false;
    let mut entry = order.next[0];
    while let Some(index) = entry {
        let is_leftover = is_run.get(index) == Some(&true);
        entry = order.next[index];
        match (entries[index].take(), out.last_mut()) {
            // The text after it joins too, which decides what an address
            // can span.
            (Some(Inline::Text(value)), Some(Inline::Text(last)))
                if is_leftover || after_leftover =>
            {
                last.push_str(&value);
                after_leftover = true;
            }
            (node, _) => {
                out.extend(node);
                after_leftover = is_leftover;
            }
        }
    }
    out
}

/// The pattern of a link reference definition's line, `[label]: url "title"`.
/// A label that starts with `^` is a footnote's.
static DEFINITION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"^ {0,3}\[([^\]^](?:\\[^\n\r\x{2028}\x{2029}]|[^\]\\])*)\]:[ \t]*",
        r"(?:<([^<>\n]*)>|(\S+))",
        r#"([ \t]+(?:"[^"\n]*"|'[^'\n]*'|\([^()\n]*\)))?[ \t]*$"#,
    ))
    .expect("a valid pattern")
});

/// A line that is only a title, which the definition before it may take.
static TITLE_LINE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"^ {0,3}(?:"[^"\n]*"|'[^'\n]*'|\([^()\n]*\))[ \t]*$"#).expect("a valid pattern")
});

pub(super) fn is_title_line(line: &str) -> bool {
    TITLE_LINE.is_match(line)
}

/// A link reference definition.
pub(super) struct Definition {
    pub label: String,
    pub url: Option<String>,
    pub has_title: bool,
}

pub(super) fn definition(line: &str) -> Option<Definition> {
    // Most lines are none, and the pattern takes longer to say so.
    if !line.trim_start_matches(' ').starts_with('[') {
        return None;
    }
    let found = DEFINITION.captures(line)?;
    let label = found.get(1)?.as_str();
    if is_label_too_long(label) || trim(label).is_empty() {
        return None;
    }
    Some(Definition {
        label: normalize_label(label),
        url: safe_url(&unescape(found.get(2).or(found.get(3))?.as_str())),
        has_title: found.get(4).is_some(),
    })
}
