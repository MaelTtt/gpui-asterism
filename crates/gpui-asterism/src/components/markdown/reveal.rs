//! Shows a source that comes in bursts at a steady pace, each new part of its
//! text fading in: Astryx's `useStreamingText` and `Markdown/streaming.ts`.

use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

use asterism_tokens::MotionTokens;
use gpui::SharedString;
use unicode_segmentation::GraphemeCursor;

use super::ast::{Block, Inline};
use crate::components::flow::Shade;

/// How much of the source each tick adds, in UTF-16 units.
const UNITS_PER_TICK: usize = 10;
/// How many parts fade at once at most.
const MAX_CHUNKS: usize = 12;

/// How long a tick is. Astryx's is a whole number of milliseconds.
fn tick(motion: &MotionTokens) -> Duration {
    let tick = (motion.duration.fast_min.as_secs_f64() * 100.0).round();
    Duration::from_millis((tick as u64).max(4))
}

/// Text that came with one tick.
struct Chunk {
    /// Where it starts in the document's text.
    start: usize,
    /// When it was first drawn. A tick may add only syntax, or what is held
    /// back until more comes.
    since: Option<Instant>,
}

/// How far a source has been shown, across frames.
#[derive(Default)]
pub(super) struct Reveal {
    /// In UTF-16 units of the source.
    revealed: usize,
    ticked: Option<Instant>,
    was_streaming: bool,
    chunks: VecDeque<Chunk>,
    /// How long the text last drawn was.
    drawn: usize,
}

impl Reveal {
    /// What to show of `source` now, and whether there is more to come.
    pub(super) fn advance(
        &mut self,
        source: &SharedString,
        streaming: bool,
        reduce_motion: bool,
        now: Instant,
        motion: &MotionTokens,
    ) -> (SharedString, bool) {
        let ended = self.was_streaming && !streaming;
        self.was_streaming = streaming;
        if !streaming || reduce_motion {
            if ended || streaming {
                self.revealed = source.encode_utf16().count();
            }
            self.chunks.clear();
            return (source.clone(), false);
        }
        if source.is_empty() {
            *self = Self {
                was_streaming: true,
                ..Self::default()
            };
            return (source.clone(), false);
        }
        let length = source.encode_utf16().count();
        match self.ticked {
            // The first frame shows nothing yet.
            None => self.ticked = Some(now),
            Some(ticked)
                if self.revealed < length
                    && now.saturating_duration_since(ticked) >= tick(motion) =>
            {
                self.ticked = Some(now);
                self.revealed = (self.revealed + UNITS_PER_TICK).min(length);
                self.start_chunk(motion);
            }
            Some(_) => {}
        }
        if self.revealed == 0 {
            self.chunks.clear();
            self.drawn = 0;
        }
        if self.revealed >= length {
            return (source.clone(), false);
        }
        let end = grapheme_start(source, self.revealed);
        (SharedString::from(&source[..end]), true)
    }

    fn start_chunk(&mut self, motion: &MotionTokens) {
        if self
            .chunks
            .back()
            .is_some_and(|last| self.drawn <= last.start)
        {
            return;
        }
        self.chunks.push_back(Chunk {
            start: self.drawn,
            since: None,
        });
        let ticks = motion.duration.fast_max.as_secs_f64() / tick(motion).as_secs_f64();
        while self.chunks.len() > (ticks.ceil() as usize).clamp(1, MAX_CHUNKS) {
            self.chunks.pop_front();
        }
    }

    /// How visible each part of a document's text is, which is `length` long
    /// this frame.
    pub(super) fn fade(&mut self, length: usize, now: Instant, motion: &MotionTokens) -> Fade {
        self.drawn = length;
        let (duration, ease) = (motion.duration.medium, motion.ease.standard);
        let chunks = self
            .chunks
            .iter_mut()
            .filter(|chunk| chunk.start < length)
            .map(|chunk| {
                let since = *chunk.since.get_or_insert(now);
                let elapsed = now.saturating_duration_since(since);
                let opacity = if elapsed >= duration {
                    1.0
                } else {
                    ease.ease(elapsed.as_secs_f32() / duration.as_secs_f32())
                };
                (chunk.start, opacity)
            })
            .collect();
        Fade { chunks, offset: 0 }
    }
}

/// The start of the character, as a reader sees it, that the UTF-16 unit `at`
/// of `text` is in.
fn grapheme_start(text: &str, at: usize) -> usize {
    let mut units = 0;
    let byte = text
        .char_indices()
        .find(|(_, c)| {
            units += c.len_utf16();
            units > at
        })
        .map_or(text.len(), |(ix, _)| ix);
    let mut cursor = GraphemeCursor::new(byte, text.len(), true);
    if cursor.is_boundary(text, 0) == Ok(true) {
        return byte;
    }
    cursor.prev_boundary(text, 0).ok().flatten().unwrap_or(byte)
}

/// How far a [`Fade`] goes over `blocks` as they are drawn.
pub(super) fn length_of(blocks: &[Block]) -> usize {
    blocks
        .iter()
        .map(|block| match block {
            Block::Paragraph(content) | Block::Heading { content, .. } => inline_length(content),
            Block::Code { text, .. } => text.len(),
            Block::Math(value) => value.len() + 4,
            Block::Quote(blocks) => length_of(blocks),
            Block::List(list) => list.items.iter().map(|item| length_of(&item.blocks)).sum(),
            Block::Table(table) => std::iter::once(&table.header)
                .chain(&table.rows)
                .flatten()
                .map(|cell| inline_length(cell))
                .sum(),
            Block::Rule => 0,
            Block::Image { alt, .. } => alt.len(),
        })
        .sum()
}

pub(super) fn inline_length(nodes: &[Inline]) -> usize {
    nodes
        .iter()
        .map(|node| match node {
            Inline::Text(text) | Inline::Code(text) => text.len(),
            Inline::Math(value) => value.len() + 2,
            Inline::Image { alt, .. } => alt.len(),
            Inline::Strong(content)
            | Inline::Emphasis(content)
            | Inline::Delete(content)
            | Inline::Link { content, .. } => inline_length(content),
            Inline::Citation(_) | Inline::Break => 1,
        })
        .sum()
}

/// Follows a document's text as it is drawn, to tell how visible it is.
#[derive(Default)]
pub(super) struct Fade {
    /// Where each part that fades starts, and its opacity.
    chunks: Vec<(usize, f32)>,
    /// How much text has been drawn.
    offset: usize,
}

impl Fade {
    pub(super) fn is_running(&self) -> bool {
        self.chunks.iter().any(|&(_, opacity)| opacity < 1.0)
    }

    /// Goes past `length` bytes of text that do not fade.
    pub(super) fn skip(&mut self, length: usize) {
        self.offset += length;
    }

    /// The parts of `text`, which comes next, or none if all of it is there.
    pub(super) fn shades(&mut self, text: &str) -> Vec<Shade> {
        let start = self.offset;
        self.offset += text.len();
        if text.is_empty() || !self.is_running() {
            return Vec::new();
        }
        let mut shades = Vec::new();
        let mut from = 0;
        let mut opacity = 1.0;
        for &(at, next) in &self.chunks {
            // What was held back can change the text before a chunk, whose
            // start may then be inside a character.
            let to = text.floor_char_boundary(at.saturating_sub(start));
            if to > from {
                shades.push(Shade {
                    len: to - from,
                    opacity,
                });
                from = to;
            }
            opacity = next;
        }
        if from < text.len() {
            shades.push(Shade {
                len: text.len() - from,
                opacity,
            });
        }
        shades
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn motion() -> MotionTokens {
        asterism_tokens::themes::DEFAULT.light.motion
    }

    #[test]
    fn a_burst_shows_ten_units_a_tick() {
        let (motion, start) = (motion(), Instant::now());
        let source = SharedString::from("0123456789abcdefghijKLM");
        let mut reveal = Reveal::default();
        let mut show = |ticks: u32, streaming| {
            let now = start + tick(&motion) * ticks;
            let (shown, more) = reveal.advance(&source, streaming, false, now, &motion);
            (shown.to_string(), more)
        };
        assert_eq!(show(0, true), (String::new(), true));
        assert_eq!(show(1, true), ("0123456789".into(), true));
        assert_eq!(show(1, true).0, "0123456789", "within the same tick");
        assert_eq!(show(9, true).0, "0123456789abcdefghij", "one tick a frame");
        assert_eq!(show(10, true), (source.to_string(), false));
        assert_eq!(show(10, false), (source.to_string(), false));
    }

    #[test]
    fn the_end_of_a_stream_and_reduced_motion_show_all_of_it() {
        let (motion, now) = (motion(), Instant::now());
        let source = SharedString::from("A long enough source");
        for (streaming, reduce_motion) in [(false, false), (true, true)] {
            let mut reveal = Reveal::default();
            reveal.advance(&source, true, false, now, &motion);
            let (shown, more) = reveal.advance(&source, streaming, reduce_motion, now, &motion);
            assert_eq!((shown, more), (source.clone(), false));
            // Nothing shown is taken back.
            let (shown, _) = reveal.advance(&source, true, false, now, &motion);
            assert_eq!(shown, source);
        }
    }

    #[test]
    fn no_character_is_cut() {
        let family = "👨‍👩‍👧";
        let text = format!("ab{family}c");
        for at in 2..2 + family.encode_utf16().count() {
            assert_eq!(grapheme_start(&text, at), 2, "{at}");
        }
        assert_eq!(
            grapheme_start(&text, 2 + family.encode_utf16().count()),
            2 + family.len()
        );
        assert_eq!(grapheme_start(&text, 1), 1);
    }

    #[test]
    fn each_tick_fades_in_on_its_own() {
        let (motion, start) = (motion(), Instant::now());
        let source = SharedString::from("0123456789abcdefghijKLM");
        let mut reveal = Reveal::default();
        let mut shades = |ticks: u32| {
            let now = start + tick(&motion) * ticks;
            let (shown, _) = reveal.advance(&source, true, false, now, &motion);
            reveal.fade(shown.len(), now, &motion).shades(&shown)
        };
        assert!(shades(0).is_empty());
        let first = shades(1);
        assert_eq!((first.len(), first[0].len, first[0].opacity), (1, 10, 0.0));
        let second = shades(2);
        assert_eq!(second.iter().map(|s| s.len).collect::<Vec<_>>(), [10, 10]);
        assert!(second[0].opacity > second[1].opacity);
        assert!(
            shades(1000)
                .iter()
                .all(|shade| shade.opacity == 1.0 || shade.len == 3)
        );
        assert!(shades(2000).is_empty(), "all of it is there");
    }

    #[test]
    fn a_chunk_inside_a_character_starts_with_it() {
        let mut fade = Fade {
            chunks: vec![(2, 0.5)],
            offset: 0,
        };
        let lengths: Vec<_> = fade.shades("aéb").iter().map(|shade| shade.len).collect();
        assert_eq!(lengths, [1, 3]);
    }
}
