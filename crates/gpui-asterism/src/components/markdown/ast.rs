//! The tree a Markdown source parses to.

use unicode_bidi::{BidiClass, bidi_class};

/// A block of a document.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Block {
    Paragraph(Vec<Inline>),
    Heading {
        depth: u8,
        content: Vec<Inline>,
    },
    Code {
        language: Option<String>,
        /// Whether it is a diff of its language (`diff` and `diff-rust`).
        is_diff: bool,
        text: String,
    },
    /// Display math, without its `$$`.
    Math(String),
    Quote(Vec<Block>),
    List(List),
    Table(Table),
    Rule,
    /// An image alone on its line.
    Image {
        url: String,
        alt: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct List {
    /// The first item's number, in an ordered list.
    pub start: Option<u64>,
    /// Its markers' indentation, and the bullet or what follows the number:
    /// an item with others starts another list.
    pub marker: (usize, u8),
    pub items: Vec<ListItem>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct ListItem {
    /// Whether a task is done, for an item that is one.
    pub checked: Option<bool>,
    pub blocks: Vec<Block>,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Table {
    pub align: Vec<Option<Align>>,
    pub header: Vec<Vec<Inline>>,
    /// Its rows, which may have fewer or more cells than the header.
    pub rows: Vec<Vec<Vec<Inline>>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Align {
    Left,
    Center,
    Right,
}

/// A piece of a block's text.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Inline {
    Text(String),
    Code(String),
    /// Inline math, without its `$`.
    Math(String),
    Strong(Vec<Inline>),
    Emphasis(Vec<Inline>),
    Delete(Vec<Inline>),
    Link {
        url: String,
        content: Vec<Inline>,
    },
    Image {
        url: String,
        alt: String,
    },
    /// A reference to the source of this id.
    Citation(String),
    /// A hard line break.
    Break,
}

impl Table {
    /// The least characters a line of each column holds: its header on one
    /// line and its longest cell on two, within bounds
    /// (`computeTableColumnMinWidths` in Astryx's `Markdown.tsx`).
    pub(crate) fn column_floors(&self) -> Vec<usize> {
        self.header
            .iter()
            .enumerate()
            .map(|(ix, header)| {
                let header = text_length(header);
                let longest = self
                    .rows
                    .iter()
                    .filter_map(|row| row.get(ix))
                    .map(|cell| text_length(cell))
                    .fold(header, usize::max);
                longest.div_ceil(2).max(header.min(20)).clamp(4, 24)
            })
            .collect()
    }
}

/// The length of `nodes`' text in UTF-16 units, as JavaScript counts it.
fn text_length(nodes: &[Inline]) -> usize {
    nodes
        .iter()
        .map(|node| match node {
            Inline::Text(text) | Inline::Code(text) | Inline::Math(text) => {
                text.encode_utf16().count()
            }
            Inline::Image { alt, .. } => alt.encode_utf16().count(),
            Inline::Strong(content)
            | Inline::Emphasis(content)
            | Inline::Delete(content)
            | Inline::Link { content, .. } => text_length(content),
            Inline::Citation(_) | Inline::Break => 1,
        })
        .sum()
}

/// Whether a block of `nodes` reads right to left, by the first letter with
/// a direction: Astryx's `markdownBlockDirection`. `None` without one.
pub(crate) fn reads_rtl(nodes: &[Inline]) -> Option<bool> {
    nodes.iter().find_map(|node| match node {
        Inline::Text(text) | Inline::Code(text) => text.chars().find_map(|c| match bidi_class(c) {
            BidiClass::L => Some(false),
            BidiClass::R | BidiClass::AL => Some(true),
            _ => None,
        }),
        Inline::Strong(content)
        | Inline::Emphasis(content)
        | Inline::Delete(content)
        | Inline::Link { content, .. } => reads_rtl(content),
        Inline::Math(_) | Inline::Image { .. } | Inline::Citation(_) | Inline::Break => None,
    })
}

/// [`reads_rtl`] for all that `blocks` hold, nested lists included.
pub(crate) fn blocks_read_rtl(blocks: &[Block]) -> Option<bool> {
    blocks.iter().find_map(|block| match block {
        Block::Paragraph(content) | Block::Heading { content, .. } => reads_rtl(content),
        Block::Quote(blocks) => blocks_read_rtl(blocks),
        Block::List(list) => list
            .items
            .iter()
            .find_map(|item| blocks_read_rtl(&item.blocks)),
        Block::Code { .. }
        | Block::Math(_)
        | Block::Table(_)
        | Block::Rule
        | Block::Image { .. } => None,
    })
}

/// The text of `nodes` alone, as a heading's name and an image's alternative
/// text read it.
pub(crate) fn plain_text(nodes: &[Inline]) -> String {
    let mut text = String::new();
    push_plain_text(nodes, &mut text);
    text
}

fn push_plain_text(nodes: &[Inline], text: &mut String) {
    for node in nodes {
        match node {
            Inline::Text(value) | Inline::Code(value) | Inline::Math(value) => text.push_str(value),
            Inline::Strong(content)
            | Inline::Emphasis(content)
            | Inline::Delete(content)
            | Inline::Link { content, .. } => push_plain_text(content, text),
            Inline::Image { alt, .. } => text.push_str(alt),
            Inline::Citation(_) | Inline::Break => {}
        }
    }
}
