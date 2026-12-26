//! Reads a Markdown source into [`Block`]s, as Astryx's `parseMarkdownImpl`
//! and what it calls (`Markdown/parser.ts`). It follows that parser rather
//! than CommonMark where they part, which `parity/markdown.json` checks: no
//! setext heading, indented code or HTML, and tighter link definitions.

use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    rc::Rc,
};

use super::{
    ast::{Align, Block, List, ListItem, Table},
    inline::{self, Definitions},
    text::{is_blank, rest_of_line, run_length, safe_url, trim, trim_start, unescape},
};

/// The deepest lists and quotes nest; what is deeper is a paragraph.
const MAX_NESTING: usize = 100;

/// What a source is read with.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ParseOptions {
    /// The ids of the sources that `[id]` and `【id】` may cite.
    pub sources: HashSet<String>,
    /// Whether bare addresses are links.
    pub autolink: bool,
    /// Whether `$…$` and `$$…$$` are math.
    pub math: bool,
}

/// Where in the document a piece of source is read.
#[derive(Clone)]
pub(super) struct Context<'a> {
    pub options: &'a ParseOptions,
    pub definitions: Option<Rc<Definitions>>,
    /// How many image descriptions enclose it.
    pub alt_depth: usize,
    /// How many lists and quotes enclose it.
    depth: usize,
    /// Whether it is read only to see if it ends in a paragraph.
    probing: bool,
    /// What such readings found, by depth and source: a reading one level up
    /// has already answered for the levels below it.
    probes: &'a RefCell<HashMap<(usize, String), bool>>,
}

impl Context<'_> {
    /// Inside one more image description.
    pub(super) fn in_alt(&self) -> Self {
        Self {
            alt_depth: self.alt_depth + 1,
            ..self.clone()
        }
    }

    fn nested(&self) -> Self {
        Self {
            depth: self.depth + 1,
            ..self.clone()
        }
    }
}

pub(crate) fn parse(source: &str, options: &ParseOptions) -> Vec<Block> {
    parse_defined(source, options, None)
}

/// The link definitions at the top level of `source`.
pub(super) fn definitions(source: &str, math: bool) -> Definitions {
    take_definitions(source.split('\n').collect(), math).0
}

/// A part of a document, whose references `definitions` resolve too.
pub(super) fn parse_defined(
    source: &str,
    options: &ParseOptions,
    definitions: Option<Rc<Definitions>>,
) -> Vec<Block> {
    let probes = RefCell::default();
    parse_blocks(
        source,
        &Context {
            options,
            definitions,
            alt_depth: 0,
            depth: 0,
            probing: false,
            probes: &probes,
        },
    )
}

/// `source` as inline content alone.
pub(crate) fn parse_inline(source: &str, options: &ParseOptions) -> Vec<super::ast::Inline> {
    let probes = RefCell::default();
    let cx = Context {
        options,
        definitions: None,
        alt_depth: 0,
        depth: 0,
        probing: false,
        probes: &probes,
    };
    inline::parse(source, &cx, false)
}

pub(super) fn indent(line: &str) -> usize {
    line.len() - line.trim_start_matches(' ').len()
}

/// `line` without up to three spaces, if it has no more.
fn unindented(line: &str) -> Option<&str> {
    let indent = indent(line);
    (indent <= 3).then(|| &line[indent..])
}

/// Three or more of one of `-`, `*` and `_`, with spaces between or not.
fn is_rule(line: &str) -> bool {
    let line = trim(line);
    let Some(&marker @ (b'-' | b'*' | b'_')) = line.as_bytes().first() else {
        return false;
    };
    let mut count = 0;
    line.ends_with(char::from(marker))
        && line.bytes().all(|b| {
            count += usize::from(b == marker);
            b == marker || b == b' '
        })
        && count >= 3
}

/// The fence a line opens a code block with, and the line's text before and
/// after it.
#[derive(Clone, Copy)]
struct Fence {
    indent: usize,
    byte: u8,
    length: usize,
}

impl Fence {
    fn of(line: &str) -> Option<Self> {
        let text = unindented(line)?;
        let byte = *text.as_bytes().first().filter(|b| b"`~".contains(b))?;
        let length = run_length(text, 0, byte);
        (length >= 3).then_some(Self {
            indent: line.len() - text.len(),
            byte,
            length,
        })
    }

    fn is_closed_by(self, line: &str) -> bool {
        Self::of(line).is_some_and(|close| {
            let after = &line[close.indent + close.length..];
            close.byte == self.byte
                && close.length >= self.length
                && after
                    .strip_suffix('\r')
                    .unwrap_or(after)
                    .bytes()
                    .all(|b| b == b' ' || b == b'\t')
        })
    }
}

/// The language the text after a fence names, and whether the code is a diff
/// of it: `diff` is one of plain text, and `diff-rust` of Rust.
fn fence_language(info: &str) -> (Option<String>, bool) {
    let name = |text: &str| {
        let end = text
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(text.len());
        (end > 0).then(|| text[..end].to_owned())
    };
    let word = info.split_whitespace().next().unwrap_or_default();
    match word.strip_prefix("diff") {
        Some("") => (None, true),
        Some(rest) if rest.len() > 1 && rest.starts_with('-') => (name(&rest[1..]), true),
        _ => (name(info), false),
    }
}

/// How a line starts a list item: a bullet, or a number and `.` or `)`,
/// after up to nine spaces and before one.
#[derive(Clone, Copy)]
pub(super) struct Marker<'a> {
    pub indent: usize,
    /// The number, in an ordered list.
    number: Option<&'a str>,
    /// The bullet, or what follows the number.
    delimiter: u8,
    /// Where the item's text starts, after one space.
    pub end: usize,
}

impl<'a> Marker<'a> {
    pub(super) fn of(line: &'a str) -> Option<Self> {
        let indent = indent(line);
        let text = &line[indent..];
        let digits = text.bytes().take_while(u8::is_ascii_digit).count();
        let delimiter = *text.as_bytes().get(digits)?;
        let is_marker = if digits > 0 {
            b".)".contains(&delimiter)
        } else {
            b"-*+".contains(&delimiter)
        };
        (indent <= 9 && is_marker && text.as_bytes().get(digits + 1) == Some(&b' ')).then_some(
            Self {
                indent,
                number: (digits > 0).then(|| &text[..digits]),
                delimiter,
                end: indent + digits + 2,
            },
        )
    }

    /// Whether it may end a paragraph: a bullet, or the number 1.
    fn interrupts(&self) -> bool {
        self.number
            .is_none_or(|number| number.trim_start_matches('0') == "1")
    }

    /// Where its item's content starts: past the spaces after it, unless
    /// there are enough of them to indent the content.
    fn content(&self, line: &str) -> usize {
        match indent(&line[self.end..]) {
            spaces @ 0..4 => self.end + spaces,
            _ => self.end,
        }
    }
}

/// The depth and text of a heading line. Its `#`s need a space after them.
fn heading(line: &str) -> Option<(u8, &str)> {
    let text = unindented(line)?;
    let depth = run_length(text, 0, b'#');
    let rest = &text[depth..];
    ((1..=6).contains(&depth) && rest.starts_with(' '))
        .then(|| (depth as u8, rest_of_line(rest.trim_start_matches(' '))))
}

/// Whether the scans outside the block parser see a heading or a rule, which
/// a tab may follow and which may be empty.
fn is_heading_or_rule(line: &str) -> bool {
    is_rule(line)
        || unindented(line).is_some_and(|text| {
            let depth = run_length(text, 0, b'#');
            (1..=6).contains(&depth)
                && matches!(text.as_bytes().get(depth), None | Some(b' ' | b'\t'))
        })
}

pub(super) fn is_quote(line: &str) -> bool {
    unindented(line).is_some_and(|text| text.starts_with('>'))
}

/// A quoted line's text, after the marker and the space or tab after it.
pub(super) fn quoted(line: &str) -> &str {
    let text = unindented(line)
        .and_then(|text| text.strip_prefix('>'))
        .unwrap_or(line);
    text.strip_prefix([' ', '\t']).unwrap_or(text)
}

/// The row under a table's header: only dashes, with colons for alignment.
pub(super) fn is_table_separator(line: &str) -> bool {
    let mut cells = line
        .split('|')
        .map(trim)
        .filter(|cell| !cell.is_empty())
        .peekable();
    line.contains('|')
        && cells.peek().is_some()
        && cells.all(|cell| {
            let cell = cell.strip_prefix(':').unwrap_or(cell);
            let dashes = cell.strip_suffix(':').unwrap_or(cell);
            !dashes.is_empty() && dashes.bytes().all(|b| b == b'-')
        })
}

/// Whether a line could start a block, which ends the paragraph before it.
fn starts_block(line: &str) -> bool {
    heading(line).is_some()
        || Fence::of(line).is_some()
        || is_rule(line)
        || is_quote(line)
        || Marker::of(line).is_some_and(|marker| marker.interrupts())
        || line.contains('|')
}

/// Whether the line at `at` can continue a paragraph from inside a quote or
/// a list item without that container's marker or indentation.
fn continues_lazily(lines: &[&str], at: usize, in_list: bool) -> bool {
    let line = lines[at];
    if is_blank(line)
        || heading(line).is_some()
        || Fence::of(line).is_some()
        || is_rule(line)
        || is_quote(line)
        || Marker::of(line).is_some_and(|marker| in_list || marker.interrupts())
    {
        return false;
    }
    !(line.contains('|')
        && lines
            .get(at + 1)
            .is_some_and(|next| is_table_separator(next)))
}

fn ends_in_paragraph(blocks: &[Block]) -> bool {
    match blocks.last() {
        Some(Block::Paragraph(_)) => true,
        Some(Block::Quote(blocks)) => ends_in_paragraph(blocks),
        Some(Block::List(list)) => list
            .items
            .last()
            .is_some_and(|item| ends_in_paragraph(&item.blocks)),
        _ => false,
    }
}

fn source_ends_in_paragraph(source: String, cx: &Context<'_>) -> bool {
    let known = cx
        .probes
        .borrow()
        .get(&(cx.depth + 1, source.clone()))
        .copied();
    known.unwrap_or_else(|| {
        let cx = Context {
            probing: true,
            ..cx.nested()
        };
        ends_in_paragraph(&parse_blocks(&source, &cx))
    })
}

/// The math block that starts at line `at`, and the line after it: `$$…$$`
/// on one line or with its `$$` on lines of their own.
fn math_block(lines: &[&str], at: usize) -> Option<(String, usize)> {
    let line = trim(lines[at]);
    if line.len() > 4
        && let Some(value) = line.strip_prefix("$$").and_then(|l| l.strip_suffix("$$"))
    {
        return (!is_blank(value)).then(|| (value.to_owned(), at + 1));
    }
    if line != "$$" {
        return None;
    }
    let length = lines[at + 1..].iter().position(|line| trim(line) == "$$")?;
    let value = lines[at + 1..at + 1 + length].join("\n");
    (!is_blank(&value)).then_some((value, at + length + 2))
}

/// What a line does to the fences at a document's top level.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum FenceEvent {
    Open,
    Close,
    None,
}

/// Follows the fences that open at a document's top level, a line at a time,
/// for the scans outside the block parser. One indented into a list item is
/// that item's: it neither opens nor closes one at the top level.
#[derive(Default)]
pub(super) struct TopLevelFences {
    fence: Option<Fence>,
    item: Option<OpenItem>,
    /// Whether a paragraph is open, which no number but 1 can interrupt.
    in_paragraph: bool,
}

struct OpenItem {
    indent: usize,
    content: usize,
    had_blank: bool,
    fence: Option<Fence>,
    ends_in_paragraph: bool,
}

impl OpenItem {
    /// Reads one of its lines, without its indentation.
    fn read(&mut self, text: &str) {
        self.ends_in_paragraph = false;
        if let Some(fence) = self.fence {
            if fence.is_closed_by(text) {
                self.fence = None;
            }
        } else {
            self.fence = Fence::of(text);
            self.ends_in_paragraph =
                self.fence.is_none() && !is_blank(text) && !is_heading_or_rule(text);
        }
    }
}

impl TopLevelFences {
    pub(super) fn is_open(&self) -> bool {
        self.fence.is_some()
    }

    pub(super) fn read(&mut self, lines: &[&str], at: usize) -> FenceEvent {
        let line = lines[at];
        if let Some(fence) = self.fence {
            if !fence.is_closed_by(line) {
                return FenceEvent::None;
            }
            self.fence = None;
            return FenceEvent::Close;
        }
        if is_blank(line) {
            if let Some(item) = &mut self.item {
                item.had_blank = true;
            }
            self.in_paragraph = false;
            return FenceEvent::None;
        }
        let indent = indent(line);
        if let Some(item) = &mut self.item
            && if item.had_blank {
                indent >= item.content
            } else {
                indent > item.indent
            }
        {
            item.read(&line[indent.min(item.content)..]);
            return FenceEvent::None;
        }
        if let Some(marker) = Marker::of(line).filter(|marker| {
            !is_rule(line) && (marker.interrupts() || !self.in_paragraph || self.item.is_some())
        }) {
            let content = marker.content(line);
            let mut item = OpenItem {
                indent: marker.indent,
                content,
                had_blank: false,
                fence: None,
                ends_in_paragraph: false,
            };
            item.read(&line[content..]);
            self.item = Some(item);
            self.in_paragraph = false;
            return FenceEvent::None;
        }
        if let Some(fence) = Fence::of(line) {
            self.item = None;
            self.in_paragraph = false;
            self.fence = Some(fence);
            return FenceEvent::Open;
        }
        if self
            .item
            .as_ref()
            .is_some_and(|item| !item.had_blank && item.ends_in_paragraph)
            && continues_lazily(lines, at, false)
        {
            return FenceEvent::None;
        }
        self.item = None;
        self.in_paragraph = !is_heading_or_rule(line);
        FenceEvent::None
    }
}

/// The link definitions among `lines`, and the lines without them. One is
/// read only where a block could start.
fn take_definitions(lines: Vec<&str>, math: bool) -> (Definitions, Vec<&str>) {
    let mut definitions = Definitions::new();
    let mut taken = vec![false; lines.len()];
    let mut fences = TopLevelFences::default();
    let mut at_boundary = true;
    let mut at = 0;
    while at < lines.len() {
        let line = lines[at];
        if fences.is_open() {
            at_boundary = fences.read(&lines, at) == FenceEvent::Close;
            at += 1;
            continue;
        }
        if math && let Some((_, next)) = math_block(&lines, at) {
            at = next;
            at_boundary = true;
            continue;
        }
        if fences.read(&lines, at) == FenceEvent::Open {
            at_boundary = false;
        } else if is_blank(line) {
            at_boundary = true;
        } else if let Some(found) = inline::definition(line).filter(|_| at_boundary) {
            definitions.entry(found.label).or_insert(found.url);
            taken[at] = true;
            // Its title may stand on the next line.
            if !found.has_title && lines.get(at + 1).is_some_and(|l| inline::is_title_line(l)) {
                taken[at + 1] = true;
                at += 1;
            }
        } else {
            at_boundary = is_heading_or_rule(line);
        }
        at += 1;
    }
    if definitions.is_empty() {
        return (definitions, lines);
    }
    let kept = lines
        .into_iter()
        .zip(taken)
        .filter_map(|(line, taken)| (!taken).then_some(line))
        .collect();
    (definitions, kept)
}

fn table_row(line: &str) -> Vec<String> {
    let line = line.trim_start_matches([' ', '\t']);
    let line = line
        .strip_prefix('|')
        .map_or(line, |line| line.trim_start_matches(' '));
    let line = line.trim_end_matches(' ');
    let line = line.strip_suffix('|').unwrap_or(line);
    let mut cells = Vec::new();
    let mut start = 0;
    let mut at = 0;
    let bytes = line.as_bytes();
    while at < bytes.len() {
        match bytes[at] {
            b'\\' if bytes.get(at + 1) == Some(&b'|') => at += 1,
            b'|' => {
                cells.push(trim(&line[start..at]).to_owned());
                start = at + 1;
            }
            _ => {}
        }
        at += 1;
    }
    cells.push(trim(&line[start..]).to_owned());
    cells
}

/// The table whose header is at line `at`, and the line after it.
fn table(lines: &[&str], at: usize, cx: &Context<'_>) -> (Table, usize) {
    let row = |line| -> Vec<_> {
        table_row(line)
            .iter()
            .map(|cell| inline::parse(cell, cx, true))
            .collect()
    };
    let align = table_row(lines[at + 1])
        .iter()
        .map(|cell| match (cell.starts_with(':'), cell.ends_with(':')) {
            (true, true) => Some(Align::Center),
            (true, false) => Some(Align::Left),
            (false, true) => Some(Align::Right),
            (false, false) => None,
        })
        .collect();
    let body = lines[at + 2..]
        .iter()
        .take_while(|line| line.contains('|'))
        .count();
    let end = at + 2 + body;
    let table = Table {
        align,
        header: row(lines[at]),
        rows: lines[at + 2..end].iter().map(|line| row(line)).collect(),
    };
    (table, end)
}

/// A list item's own source: its text, then its lines without the
/// indentation they share. A lazy line loses all of its own.
struct ItemSource<'a> {
    text: &'a str,
    /// Its other lines, and whether each is lazy.
    lines: Vec<(&'a str, bool)>,
}

impl ItemSource<'_> {
    fn build(&self) -> String {
        let shared = self
            .lines
            .iter()
            .filter(|(line, lazy)| !lazy && !is_blank(line))
            .map(|(line, _)| indent(line))
            .min()
            .unwrap_or(0);
        let mut source = self.text.to_owned();
        for &(line, lazy) in &self.lines {
            source.push('\n');
            if !is_blank(line) {
                source.push_str(&line[if lazy { indent(line) } else { shared }..]);
            }
        }
        source
    }
}

/// The list that starts at line `at` with `first`, and the line after it.
fn list(lines: &[&str], mut at: usize, first: Marker<'_>, cx: &Context<'_>) -> (List, usize) {
    // Another bullet, or `)` after `.`, starts another list.
    let marker_of = |line| {
        Marker::of(line).filter(|marker| {
            marker.indent == first.indent
                && marker.delimiter == first.delimiter
                && marker.number.is_some() == first.number.is_some()
                && !is_rule(line)
        })
    };
    let mut items = Vec::new();
    while let Some(marker) = lines.get(at).and_then(|line| marker_of(line)) {
        let line = lines[at];
        let text = &line[marker.end..];
        let content = marker.content(line);
        let task = text.strip_prefix('[').and_then(|task| {
            let mut chars = task.chars();
            let checked = match chars.next()? {
                ' ' => false,
                'x' | 'X' => true,
                _ => return None,
            };
            let text = chars.as_str().strip_prefix("] ")?;
            Some((checked, rest_of_line(text)))
        });
        let mut source = ItemSource {
            text: task.map_or(text, |(_, text)| text),
            lines: Vec::new(),
        };
        at += 1;

        // Whether its last block is a paragraph that a line can continue
        // without indentation, once that is known.
        let mut in_paragraph = continues_lazily(&[source.text], 0, true).then_some(true);
        while let Some(&line) = lines.get(at).filter(|line| !is_blank(line)) {
            let lazy = indent(line) <= first.indent;
            if lazy {
                if !continues_lazily(lines, at, true) {
                    break;
                }
                let open =
                    in_paragraph.unwrap_or_else(|| source_ends_in_paragraph(source.build(), cx));
                in_paragraph = Some(open);
                if !open {
                    break;
                }
            } else if in_paragraph == Some(true) && !continues_lazily(&[trim_start(line)], 0, false)
            {
                in_paragraph = None;
            }
            source.lines.push((line, lazy));
            at += 1;
        }

        // After blank lines, only what is indented to its content is its.
        loop {
            let blanks = lines[at..].iter().take_while(|line| is_blank(line)).count();
            if blanks == 0
                || lines
                    .get(at + blanks)
                    .is_none_or(|line| indent(line) < content)
            {
                break;
            }
            source.lines.extend((0..blanks).map(|_| ("", false)));
            at += blanks;
            while let Some(&line) = lines
                .get(at)
                .filter(|line| !is_blank(line) && indent(line) >= content)
            {
                source.lines.push((line, false));
                at += 1;
            }
        }

        items.push(ListItem {
            checked: task.map(|(checked, _)| checked),
            blocks: parse_blocks(&source.build(), &cx.nested()),
        });

        let blanks = lines[at..].iter().take_while(|line| is_blank(line)).count();
        if lines
            .get(at + blanks)
            .is_some_and(|line| marker_of(line).is_some())
        {
            at += blanks;
        }
    }
    let start = first
        .number
        .map(|number| number.parse().unwrap_or(u64::MAX));
    let list = List {
        start,
        marker: (first.indent, first.delimiter),
        items,
    };
    (list, at)
}

/// The quote that starts at line `at`, and the line after it.
fn quote(lines: &[&str], mut at: usize, cx: &Context<'_>) -> (Vec<Block>, usize) {
    let mut inner: Vec<&str> = Vec::new();
    let mut in_paragraph = None;
    while let Some(&line) = lines.get(at) {
        if is_quote(line) {
            let text = quoted(line);
            inner.push(text);
            if is_blank(text) {
                in_paragraph = Some(false);
            } else if in_paragraph == Some(false)
                || (in_paragraph == Some(true) && !continues_lazily(&[text], 0, false))
            {
                in_paragraph = None;
            }
        } else {
            if inner.last().is_some_and(|line| is_blank(line))
                || !continues_lazily(lines, at, false)
            {
                break;
            }
            let open =
                in_paragraph.unwrap_or_else(|| source_ends_in_paragraph(inner.join("\n"), cx));
            in_paragraph = Some(open);
            if !open {
                break;
            }
            inner.push(line);
        }
        at += 1;
    }
    (parse_blocks(&inner.join("\n"), &cx.nested()), at)
}

/// The image `line` is alone, if its URL is safe.
fn image(line: &str, cx: &Context<'_>) -> Option<Block> {
    let rest = line.strip_prefix("![")?;
    let (alt, rest) = rest.split_once(']')?;
    let content = trim(rest).strip_prefix('(')?.strip_suffix(')')?;
    if rest.starts_with('(') && !content.is_empty() && !content.contains(')') {
        let url = safe_url(&unescape(inline::destination(content)))?;
        let alt = inline::image_alt(alt, cx, false);
        return Some(Block::Image { url, alt });
    }
    None
}

fn parse_blocks(source: &str, cx: &Context<'_>) -> Vec<Block> {
    if cx.depth >= MAX_NESTING {
        let text = trim(source);
        return if text.is_empty() {
            Vec::new()
        } else {
            vec![Block::Paragraph(inline::parse(text, cx, false))]
        };
    }
    let (mut definitions, lines) = take_definitions(source.split('\n').collect(), cx.options.math);
    let mut cx = cx.clone();
    if !definitions.is_empty() {
        // Those of the document around it win.
        if let Some(outer) = &cx.definitions {
            definitions.extend(outer.iter().map(|(k, v)| (k.clone(), v.clone())));
        }
        cx.definitions = Some(Rc::new(definitions));
    }
    let cx = &cx;
    let math = cx.options.math;

    let mut blocks = Vec::new();
    let mut at = 0;
    while let Some(&line) = lines.get(at) {
        if is_blank(line) {
            at += 1;
        } else if let Some(fence) = Fence::of(line) {
            let info = trim(&line[fence.indent + fence.length..]);
            let (language, is_diff) = fence_language(info);
            at += 1;
            let length = lines[at..].iter().position(|line| fence.is_closed_by(line));
            let mut code: Vec<&str> = lines[at..at + length.unwrap_or(lines.len() - at)]
                .iter()
                .map(|line| &line[indent(line).min(fence.indent)..])
                .collect();
            at += code.len() + 1;
            // The line ending that ends the document starts no line of code.
            if length.is_none() && cx.depth == 0 && lines.last() == Some(&"") {
                code.pop();
            }
            blocks.push(Block::Code {
                language,
                is_diff,
                text: code.join("\n"),
            });
        } else if math && let Some((value, next)) = math_block(&lines, at) {
            blocks.push(Block::Math(value));
            at = next;
        } else if let Some((depth, text)) = heading(line) {
            blocks.push(Block::Heading {
                depth,
                content: inline::parse(text, cx, false),
            });
            at += 1;
        } else if is_rule(line) {
            blocks.push(Block::Rule);
            at += 1;
        } else if let Some(image) = image(line, cx) {
            blocks.push(image);
            at += 1;
        } else if line.contains('|') && lines.get(at + 1).is_some_and(|l| is_table_separator(l)) {
            let (table, next) = table(&lines, at, cx);
            blocks.push(Block::Table(table));
            at = next;
        } else if is_quote(line) {
            let (inner, next) = quote(&lines, at, cx);
            blocks.push(Block::Quote(inner));
            at = next;
        } else if let Some(marker) = Marker::of(line) {
            let (list, next) = list(&lines, at, marker, cx);
            blocks.push(Block::List(list));
            at = next;
        } else {
            let end = (at + 1..lines.len())
                .find(|&at| {
                    let line = lines[at];
                    starts_block(line)
                        || is_blank(line)
                        || (math && math_block(&lines, at).is_some())
                })
                .unwrap_or(lines.len());
            let text = lines[at..end].join("\n");
            blocks.push(Block::Paragraph(inline::parse(&text, cx, false)));
            at = end;
        }
    }
    if cx.probing {
        cx.probes
            .borrow_mut()
            .insert((cx.depth, source.to_owned()), ends_in_paragraph(&blocks));
    }
    blocks
}

#[cfg(test)]
mod tests {
    use super::fence_language;

    #[test]
    fn a_diff_fence_names_the_language_under_it() {
        let read = |info| {
            let (language, is_diff) = fence_language(info);
            (language.unwrap_or_default(), is_diff)
        };
        for (info, language, is_diff) in [
            ("", "", false),
            ("rust title", "rust", false),
            ("c++", "c", false),
            ("diff", "", true),
            ("diff title", "", true),
            ("diff-rust title", "rust", true),
            ("diff-c++", "c", true),
            ("diff-", "diff", false),
            ("diffs", "diffs", false),
        ] {
            assert_eq!(read(info), (language.to_owned(), is_diff), "{info}");
        }
    }
}
