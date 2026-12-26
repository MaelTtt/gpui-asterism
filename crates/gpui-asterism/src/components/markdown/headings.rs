//! The ids of a document's headings, and where they are in what scrolls it.

use std::{cell::RefCell, collections::HashMap, rc::Rc};

use gpui::{Pixels, Point, ScrollHandle, SharedString, Window, px};

use super::{
    ast::{Block, plain_text},
    parser::{self, ParseOptions},
};
use crate::components::OutlineItem;

/// Where the headings of a [`Markdown`](crate::Markdown) are in the container
/// that scrolls it, for an [`Outline`](crate::Outline) to follow and for the
/// document's own links to its headings (`[Usage](#usage)`) to go to.
///
/// Keep one next to the document's source, and give it to both:
///
/// ```no_run
/// # use gpui_asterism::*;
/// # let scroll = ScrollHandle::new();
/// # let source = "# Guide\n\n## Usage";
/// let headings = MarkdownHeadings::new(&scroll);
/// // In the container that tracks `scroll`:
/// Markdown::new("guide", source).headings(&headings);
/// // Beside it:
/// Outline::new("contents", OutlineItem::from_markdown(source)).headings(&headings);
/// ```
#[derive(Clone, Debug)]
pub struct MarkdownHeadings {
    scroll: ScrollHandle,
    /// Each heading's top in the window with nothing scrolled, by its id.
    tops: Rc<RefCell<HashMap<SharedString, Pixels>>>,
}

impl MarkdownHeadings {
    /// The headings of a document in the container `scroll` tracks.
    pub fn new(scroll: &ScrollHandle) -> Self {
        Self {
            scroll: scroll.clone(),
            tops: Rc::default(),
        }
    }

    /// Scrolls the heading `id` to the top, or as far as the content goes.
    /// Returns whether the document drawn last has it.
    pub fn scroll_to(&self, id: &str, window: &mut Window) -> bool {
        let Some(top) = self.top(id) else {
            return false;
        };
        let scrolled = scrolled_to(&self.scroll, top, 0.0);
        self.scroll
            .set_offset(Point::new(self.scroll.offset().x, px(-scrolled)));
        window.refresh();
        true
    }

    /// What the document's container tracks its scroll with.
    #[must_use]
    pub fn scroll_handle(&self) -> &ScrollHandle {
        &self.scroll
    }

    pub(crate) fn top(&self, id: &str) -> Option<Pixels> {
        self.tops.borrow().get(id).copied()
    }

    /// Forgets the headings that are not among `ids`.
    pub(super) fn keep(&self, ids: &[SharedString]) {
        self.tops.borrow_mut().retain(|id, _| ids.contains(id));
    }

    /// Notes that the heading `id` is drawn with its top at `top`.
    pub(super) fn place(&self, id: SharedString, top: Pixels) {
        let top = top - self.scroll.offset().y;
        self.tops.borrow_mut().insert(id, top);
    }
}

/// How far `handle`'s container scrolls to show what is at `top` with nothing
/// scrolled `offset` below its own top, or as near as the scroll goes.
pub(crate) fn scrolled_to(handle: &ScrollHandle, top: Pixels, offset: f32) -> f32 {
    let max = f32::from(handle.max_offset().y).max(0.0);
    (f32::from(top - handle.bounds().top()) - offset).clamp(0.0, max)
}

impl OutlineItem {
    /// The headings of a Markdown `source`, in document order, without those
    /// in its quotes and lists: Astryx's `parseOutlineFromMarkdown`. Their
    /// ids are the ones a [`Markdown`](crate::Markdown) of this source gives
    /// its [`headings`](crate::Markdown::headings).
    ///
    /// It reads the whole source: call it when the source changes rather
    /// than each time a view draws.
    pub fn from_markdown(source: &str) -> Vec<Self> {
        let blocks = parser::parse(source, &ParseOptions::default());
        let ids = heading_ids(&blocks);
        blocks
            .iter()
            .filter_map(|block| match block {
                Block::Heading { depth, content } => Some((*depth, content)),
                _ => None,
            })
            .zip(ids)
            .map(|((depth, content), id)| {
                Self::new(id, plain_text(content).trim().to_owned(), depth)
            })
            .collect()
    }
}

/// The id of each heading among `blocks` themselves, in order
/// (`projectMarkdownHeadings`).
pub(super) fn heading_ids(blocks: &[Block]) -> Vec<SharedString> {
    let mut counts = HashMap::new();
    blocks
        .iter()
        .filter_map(|block| match block {
            Block::Heading { content, .. } => {
                Some(unique_slug(slugify(&plain_text(content)), &mut counts))
            }
            _ => None,
        })
        .collect()
}

/// Astryx's `slugify`: the lowercase Latin letters and digits of `text`,
/// with a hyphen for each run of anything else but quotes.
fn slugify(text: &str) -> String {
    let mut slug = String::new();
    let mut gap = false;
    for c in text.to_lowercase().chars() {
        match c {
            '\'' | '"' => {}
            'a'..='z' | '0'..='9' => {
                if gap && !slug.is_empty() {
                    slug.push('-');
                }
                gap = false;
                slug.push(c);
            }
            _ => gap = true,
        }
    }
    slug
}

/// Astryx's `uniqueSlug`: `setup`, then `setup-1`, `setup-2`…
fn unique_slug(slug: String, counts: &mut HashMap<String, usize>) -> SharedString {
    let slug = if slug.is_empty() {
        "section".to_owned()
    } else {
        slug
    };
    let count = counts.entry(slug.clone()).or_default();
    *count += 1;
    match *count {
        1 => slug.into(),
        count => format!("{slug}-{}", count - 1).into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs_are_astryxs() {
        for (text, slug) in [
            ("Getting started", "getting-started"),
            ("  What's \"new\"?  ", "whats-new"),
            ("C++ & Rust -- 2.0", "c-rust-2-0"),
            ("Été", "t"),
            ("日本語", ""),
        ] {
            assert_eq!(slugify(text), slug, "{text}");
        }
    }

    #[test]
    fn an_outline_has_a_documents_own_headings() {
        let source = "# Guide\n\n## Set *up*\n\n> ## Quoted\n\n- # Listed\n\n```md\n# Code\n```\n\n\
                      ## Set up\n\n### `run`\n\n## 日本語\n";
        assert_eq!(
            OutlineItem::from_markdown(source),
            [
                OutlineItem::new("guide", "Guide", 1),
                OutlineItem::new("set-up", "Set up", 2),
                OutlineItem::new("set-up-1", "Set up", 2),
                OutlineItem::new("run", "run", 3),
                OutlineItem::new("section", "日本語", 2),
            ]
        );
    }
}
