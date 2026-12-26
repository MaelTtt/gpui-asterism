//! Text of several styles laid out as CSS lays out inline content: wrapped as
//! one run of text, its parts on a common baseline, with boxes (a citation,
//! an image) between its words.

use std::{
    cell::{Cell, RefCell},
    ops::Range,
    rc::Rc,
};

use gpui::{
    AnyElement, App, AvailableSpace, BorderStyle, Bounds, ClickEvent, Corners, CursorStyle,
    DispatchPhase, Element, ElementId, Font, FontWeight, GlobalElementId, Hitbox, HitboxBehavior,
    Hsla, InspectorElementId, InteractiveElement as _, IntoElement, LayoutId, MouseButton,
    MouseDownEvent, Pixels, Point, Role, ShapedLine, SharedString, Size,
    StatefulInteractiveElement as _, Style, Styled as _, StyledText, Subscription, TextAlign,
    TextLayout, TextRun, TextStyleRefinement, Window, point, prelude::FluentBuilder as _, px, size,
};

use crate::mirror::{self, div};
use gpui_kit::base::{TextSelectionHandle, TextSelectionRegistration, TextSelectionRun};
use unicode_bidi::{BidiInfo, Level};
use unicode_segmentation::UnicodeSegmentation as _;

use crate::{
    components::{
        chrome_line::ChromeLine,
        decoration::{DecorationLine, ShownLine, Stroke},
        focus::ControlFocus,
        href::MiddleClick as _,
        line_break::break_opportunities,
        selection::link_menu,
        truncate::{joined_index, joins_words, put_in_order, right_to_left, with_joined_words},
        wrapped_text::{cuts_word, runs_right_to_left},
    },
    theme::{ActiveTheme as _, ColorExt as _, FontStack},
};

/// What stands for a box in the flow's text, as Chrome has it when it looks
/// for places to break the line.
const OBJECT: char = '\u{fffc}';

/// A font at a size, with the line height of the text set in it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct FlowFont {
    pub font: Font,
    pub size: f32,
    pub line_height: f32,
}

impl FlowFont {
    /// The font of the text around what is drawn.
    pub(super) fn around(window: &Window) -> Self {
        let style = window.text_style();
        let rem = window.rem_size();
        Self {
            font: style.font(),
            size: f32::from(style.font_size.to_pixels(rem)),
            line_height: f32::from(style.line_height.to_pixels(style.font_size, rem)),
        }
    }
}

/// What a run of code has behind it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Fill {
    pub color: Hsla,
    pub radius: f32,
    /// Before its first character and after its last.
    pub padding: f32,
}

/// How visible the next `len` bytes of a text are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Shade {
    pub len: usize,
    pub opacity: f32,
}

/// Text in one style.
#[derive(Clone, Debug)]
pub(super) struct TextPiece {
    pub text: SharedString,
    /// The parts of the text that is fading in, or none.
    pub shades: Vec<Shade>,
    pub font: FlowFont,
    pub color: Hsla,
    /// The lines through or under it, each in the color of the element that
    /// draws it.
    pub decorations: Vec<(DecorationLine, Hsla)>,
    /// The link it is part of, by its place in the flow's links.
    pub link: Option<usize>,
    pub fill: Option<Fill>,
}

/// Where a box sits on its line, as CSS `vertical-align`.
#[derive(Clone, Debug)]
pub(super) enum BoxAlign {
    /// Its bottom on the baseline.
    Baseline,
    /// Its center half an x-height above the baseline.
    Middle,
    /// At the top of a line of the block's own font, for a box as tall as
    /// one (`top`, which would also follow a taller line).
    Line,
    /// The baseline of the one line of text centered in it, in this font, on
    /// the line's own.
    Text(FlowFont),
    /// As [`Text`](Self::Text), raised as a footnote mark.
    Super(FlowFont),
}

pub(super) enum BoxContent {
    Element(AnyElement),
    /// An image, which is no wider than the flow: made at its natural size,
    /// or at the one given.
    Image(Rc<dyn Fn(Option<Size<Pixels>>) -> AnyElement>),
}

/// A box between words.
pub(super) struct BoxPiece {
    pub content: BoxContent,
    pub align: BoxAlign,
    pub link: Option<usize>,
    /// What it copies as.
    pub text: SharedString,
}

pub(super) enum Piece {
    Text(TextPiece),
    Box(BoxPiece),
    /// A hard line break.
    Break,
}

/// A link over some of the flow's pieces.
#[derive(Clone)]
pub(super) struct FlowLink {
    /// Its accessible name.
    pub name: SharedString,
    /// What its menu copies.
    pub address: SharedString,
    /// Whether it leads out of the app, where a middle click goes too.
    pub leaves_app: bool,
    pub on_click: Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>,
}

/// The element: see the module's documentation.
pub(super) struct Flow {
    id: ElementId,
    /// The block's own font, whose line every row is at least as tall as.
    font: FlowFont,
    pieces: Vec<Piece>,
    links: Vec<FlowLink>,
    align: TextAlign,
    selectable: bool,
    rtl: bool,
    /// Its text for assistive technology.
    name: SharedString,
    measured: Option<(Rc<Measured>, Vec<BoxContent>)>,
    /// The width it wraps at, over that of its bounds, which layout rounds
    /// to device pixels.
    room: Option<f32>,
}

impl Flow {
    pub(super) fn new(
        id: impl Into<ElementId>,
        font: FlowFont,
        pieces: Vec<Piece>,
        links: Vec<FlowLink>,
    ) -> Self {
        // A box and a link are told on their own too, as the web's are.
        let name: String = pieces
            .iter()
            .map(|piece| match piece {
                Piece::Text(text) => text.text.as_ref(),
                Piece::Box(piece) => piece.text.as_ref(),
                Piece::Break => "\n",
            })
            .collect();
        Self {
            name: name.into(),
            id: id.into(),
            font,
            pieces,
            links,
            align: TextAlign::Left,
            selectable: true,
            rtl: mirror::is_rtl(),
            measured: None,
            room: None,
        }
    }

    /// Measures it ahead of its layout, for an element that sizes it.
    pub(super) fn measure_ahead(&mut self, window: &mut Window, cx: &mut App) -> Rc<Measured> {
        let (measured, boxes) = self.measure(window, cx);
        let measured = Rc::new(measured);
        self.measured = Some((measured.clone(), boxes));
        measured
    }

    pub(super) fn set_room(&mut self, room: f32) {
        self.room = Some(room);
    }

    #[must_use]
    pub(super) fn align(mut self, align: TextAlign) -> Self {
        self.align = align;
        self
    }

    /// Whether the pointer selects its text, as it does by default.
    #[must_use]
    pub(super) fn selectable(mut self, selectable: bool) -> Self {
        self.selectable = selectable;
        self
    }
}

/// The room text takes about the baseline: the font's own ascent and
/// descent as Chrome rounds them, and those of its line.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Metrics {
    ascent: f32,
    descent: f32,
    above: f32,
    below: f32,
}

impl Metrics {
    fn new(font: &FlowFont, window: &Window) -> Self {
        let line = ChromeLine::of(&font.font, px(font.size), font.line_height, window);
        Self {
            ascent: line.ascent,
            descent: line.descent,
            above: line.baseline,
            below: layout_unit(font.line_height, window.scale_factor()) - line.baseline,
        }
    }
}

/// A length as Chrome's layout holds it, in 64ths of a device pixel.
fn layout_unit(length: f32, scale: f32) -> f32 {
    (length * scale * 64.0 + 1e-3).floor() / 64.0 / scale
}

/// A piece as it was measured.
struct Item {
    /// Its bytes of the flow's text.
    range: Range<usize>,
    /// How deep its text is in turned text, odd where it runs right to left.
    level: Level,
    link: Option<usize>,
    kind: ItemKind,
}

enum ItemKind {
    Text {
        piece: TextPiece,
        parts: Vec<TextPart>,
        /// Whether it starts and ends the piece, some of which may run the
        /// other way.
        ends: [bool; 2],
        /// Where each byte of its text starts, and where the text ends, from
        /// the side it starts at.
        starts: Vec<f32>,
        /// Whether its lines are shaped [`with_joined_words`].
        joined: bool,
        metrics: Metrics,
    },
    Box {
        /// Its place among the flow's boxes.
        index: usize,
        size: Size<f32>,
        align: BoxAlignment,
        shrinks: bool,
        text: SharedString,
    },
}

/// The part of an item's text of one opacity.
struct TextPart {
    /// Its bytes of the item's text.
    range: Range<usize>,
    opacity: f32,
    /// The whole of the item's text at that opacity: GPUI shapes text of two
    /// colors apart, which would lose the kerning between them. Its bytes are
    /// those of the text [`with_joined_words`] where the item is `joined`.
    line: ShapedLine,
}

/// A [`BoxAlign`] resolved against its fonts.
#[derive(Clone, Copy)]
enum BoxAlignment {
    Baseline,
    /// How far its center is above the baseline.
    Middle(f32),
    /// How far its top is above the baseline.
    Line(f32),
    /// How far its text's baseline is above the line's, and what of its
    /// height is below its text's line box's center.
    Super {
        raised: f32,
        line: Metrics,
    },
}

impl Item {
    /// The padding before its first character and after its last.
    fn padding(&self) -> [f32; 2] {
        match &self.kind {
            ItemKind::Text { piece, ends, .. } => {
                let padding = piece.fill.map_or(0.0, |fill| fill.padding);
                ends.map(|end| if end { padding } else { 0.0 })
            }
            ItemKind::Box { .. } => [0.0; 2],
        }
    }

    /// A box's size in a flow `room` wide.
    fn box_size(&self, room: Option<f32>) -> Size<f32> {
        match (&self.kind, room) {
            (
                &ItemKind::Box {
                    size: natural,
                    shrinks: true,
                    ..
                },
                Some(room),
            ) if natural.width > room && natural.width > 0.0 => {
                size(room, natural.height * room / natural.width)
            }
            (&ItemKind::Box { size, .. }, _) => size,
            (ItemKind::Text { .. }, _) => size(0.0, 0.0),
        }
    }

    /// The width of `range`, which is within the item's, with the padding
    /// at the ends it reaches.
    fn width(&self, range: &Range<usize>, room: Option<f32>) -> f32 {
        match &self.kind {
            ItemKind::Text { starts, .. } => {
                let text =
                    starts[range.end - self.range.start] - starts[range.start - self.range.start];
                let [before, after] = self.padding();
                let before = if range.start == self.range.start {
                    before
                } else {
                    0.0
                };
                let after = if range.end == self.range.end {
                    after
                } else {
                    0.0
                };
                text + before + after
            }
            ItemKind::Box { .. } => self.box_size(room).width,
        }
    }

    /// How far it reaches above and below the baseline.
    fn reach(&self, room: Option<f32>) -> (f32, f32) {
        match &self.kind {
            ItemKind::Text { metrics, .. } => (metrics.above, metrics.below),
            ItemKind::Box { align, .. } => {
                let height = self.box_size(room).height;
                let above = match *align {
                    BoxAlignment::Baseline => height,
                    BoxAlignment::Middle(center) => height / 2.0 + center,
                    BoxAlignment::Line(above) => above,
                    BoxAlignment::Super { raised, line } => {
                        (height - line.above - line.below) / 2.0 + line.above + raised
                    }
                };
                (above, height - above)
            }
        }
    }
}

/// The part of an item on one row.
#[derive(Clone, Debug, PartialEq)]
struct Fragment {
    item: usize,
    /// Its bytes of the flow's text, without the spaces that end the row.
    range: Range<usize>,
    /// Its left edge from the flow's, padding included.
    x: f32,
    width: f32,
}

#[derive(Clone, Debug, PartialEq)]
struct Row {
    /// Its bytes of the flow's text, with the spaces and the break it ends
    /// with.
    range: Range<usize>,
    top: f32,
    height: f32,
    /// From the row's top.
    baseline: f32,
    /// From left to right.
    fragments: Vec<Fragment>,
}

impl Row {
    fn bottom(&self) -> f32 {
        self.top + self.height
    }
}

#[derive(Default)]
struct Rows {
    rows: Vec<Row>,
    width: f32,
    height: f32,
}

/// The flow's text and pieces, measured once a frame, then wrapped at each
/// width it is asked for.
pub(super) struct Measured {
    text: String,
    items: Vec<Item>,
    strut: Metrics,
    breaks: Vec<usize>,
    align: TextAlign,
    rtl: bool,
    /// The window's scale factor.
    scale: f32,
}

impl Measured {
    /// The items `range` covers, with what it covers of each.
    fn covered(&self, range: Range<usize>) -> impl Iterator<Item = (usize, Range<usize>)> + '_ {
        let first = self
            .items
            .partition_point(|item| item.range.end <= range.start);
        self.items[first..]
            .iter()
            .enumerate()
            .take_while(move |(_, item)| item.range.start < range.end)
            .map(move |(ix, item)| {
                (
                    first + ix,
                    item.range.start.max(range.start)..item.range.end.min(range.end),
                )
            })
    }

    fn width(&self, range: Range<usize>, room: Option<f32>) -> f32 {
        self.covered(range)
            .map(|(ix, part)| self.items[ix].width(&part, room))
            .sum()
    }

    /// `range` without the spaces and the break it ends with, which hang
    /// past the end of the row.
    fn without_hanging(&self, range: &Range<usize>) -> Range<usize> {
        let text = self.text[range.clone()].trim_end_matches([' ', '\n']);
        range.start..range.start + text.len()
    }

    /// The width of a row of `range`: a fill whose end hangs keeps its
    /// padding.
    fn row_width(&self, range: &Range<usize>, room: Option<f32>) -> f32 {
        let shown = self.without_hanging(range);
        let hanging = self.text[shown.end..range.end].trim_end_matches('\n').len();
        self.width(range.start..shown.end + hanging, room)
            - self.space_width(shown.end..shown.end + hanging)
    }

    fn space_width(&self, range: Range<usize>) -> f32 {
        self.covered(range)
            .map(|(ix, part)| match &self.items[ix].kind {
                ItemKind::Text { starts, .. } => {
                    let start = self.items[ix].range.start;
                    starts[part.end - start] - starts[part.start - start]
                }
                ItemKind::Box { .. } => 0.0,
            })
            .sum()
    }

    /// The width of its widest word, which `overflow-wrap: break-word` does
    /// not narrow. An image, whose `max-width` is a percentage, has none.
    pub(super) fn min_width(&self) -> f32 {
        let mut from = 0;
        let mut width = 0.0_f32;
        for &at in &self.breaks {
            width = width.max(self.row_width(&(from..at), Some(0.0)));
            from = at;
        }
        width
    }

    /// Its width on as few rows as it has.
    pub(super) fn max_width(&self) -> f32 {
        self.wrap(None).width
    }

    /// Its height wrapped at `room`.
    pub(super) fn height(&self, room: f32) -> f32 {
        self.wrap(Some(room)).height
    }

    /// The end of the row that starts at `start` and is at most `room` wide.
    fn row_end(&self, start: usize, room: Option<f32>) -> usize {
        let hard = self.text[start..]
            .find('\n')
            .map_or(self.text.len(), |at| start + at + 1);
        let Some(room) = room else {
            return hard;
        };
        // Layout rounds to 64ths of a pixel; a row measured as fitting fits.
        let fits = |end: usize| self.row_width(&(start..end), Some(room)) <= room + 1.0 / 32.0;
        let first = self.breaks.partition_point(|&at| at <= start);
        let end = self.breaks[first..]
            .iter()
            .copied()
            .take_while(|&at| at <= hard)
            .take_while(|&at| fits(at))
            .last();
        if let Some(end) = end {
            return end;
        }
        // The first word alone does not fit, so it breaks between characters.
        let word = self.breaks.get(first).copied().unwrap_or(hard).min(hard);
        self.text[start..word]
            .grapheme_indices(true)
            .map(|(at, grapheme)| start + at + grapheme.len())
            .enumerate()
            .take_while(|&(ix, at)| ix == 0 || fits(at))
            .last()
            .map_or(word, |(_, at)| at)
    }

    fn wrap(&self, room: Option<f32>) -> Rows {
        let mut out = Rows::default();
        let mut start = 0;
        while start < self.text.len() {
            let end = self.row_end(start, room);
            let range = start..end;
            let shown = self.without_hanging(&range);
            let width = self.row_width(&range, room);
            let mut above = self.strut.above;
            let mut below = self.strut.below;
            let mut fragments = Vec::new();
            for (item, part) in self.covered(range.clone()) {
                let (over, under) = self.items[item].reach(room);
                above = above.max(over);
                below = below.max(under);
                let seen = part.start.min(shown.end)..part.end.min(shown.end);
                let width = if seen.end == part.end {
                    self.items[item].width(&part, room)
                } else if seen.is_empty() {
                    0.0
                } else {
                    self.items[item].width(&part, room) - self.space_width(seen.end..part.end)
                };
                if !seen.is_empty() {
                    fragments.push(Fragment {
                        item,
                        range: seen,
                        x: 0.0,
                        width,
                    });
                }
            }
            put_in_order(&mut fragments, |fragment| self.items[fragment.item].level);
            let mut x = 0.0;
            for fragment in &mut fragments {
                fragment.x = x;
                x += fragment.width;
            }
            let height = layout_unit(above + below, self.scale);
            out.rows.push(Row {
                range,
                top: out.height,
                height,
                baseline: above,
                fragments,
            });
            out.width = out.width.max(width);
            out.height += height;
            start = end;
        }
        if let Some(room) = room {
            for row in &mut out.rows {
                let width = row.fragments.last().map_or(0.0, |last| last.x + last.width);
                let shift = match self.align {
                    TextAlign::Left => 0.0,
                    TextAlign::Center => (room - width) / 2.0,
                    TextAlign::Right => room - width,
                };
                // What does not fit reaches past the side text ends at.
                let shift = if self.rtl {
                    shift.min(room - width)
                } else {
                    shift.max(0.0)
                };
                for fragment in &mut row.fragments {
                    fragment.x += shift;
                }
            }
        }
        out
    }

    /// Where the byte `at` of `fragment`'s text starts, from the flow's left
    /// edge: at its right where the text runs right to left.
    fn x_of(&self, fragment: &Fragment, at: usize) -> f32 {
        let item = &self.items[fragment.item];
        let passed = match &item.kind {
            ItemKind::Text { starts, .. } => {
                let from = fragment.range.start;
                let padding = if from == item.range.start {
                    item.padding()[0]
                } else {
                    0.0
                };
                padding + starts[at - item.range.start] - starts[from - item.range.start]
            }
            ItemKind::Box { .. } if at > fragment.range.start => fragment.width,
            ItemKind::Box { .. } => 0.0,
        };
        if item.level.is_rtl() {
            fragment.x + fragment.width - passed
        } else {
            fragment.x + passed
        }
    }

    /// The left and right edges of `range` of `fragment`'s text.
    fn edges_of(&self, fragment: &Fragment, range: &Range<usize>) -> [f32; 2] {
        let (start, end) = (
            self.x_of(fragment, range.start),
            self.x_of(fragment, range.end),
        );
        [start.min(end), start.max(end)]
    }

    /// The place in the text nearest to `at`, from the flow's corner.
    fn offset_at(&self, rows: &[Row], at: Point<f32>) -> usize {
        self.offset_where(rows, at, f32::midpoint)
    }

    /// The start of the first character of the row at `at` that has `at`
    /// before its `edge`, given where it starts and ends.
    fn offset_where(&self, rows: &[Row], at: Point<f32>, edge: fn(f32, f32) -> f32) -> usize {
        // A click's own selection starts and ends exactly at a row's top.
        let y = at.y + 0.01;
        let Some(row) = rows.iter().rev().find(|row| row.top <= y) else {
            return 0;
        };
        if y >= row.bottom() {
            return self.text.len();
        }
        for fragment in &row.fragments {
            if at.x >= fragment.x + fragment.width {
                continue;
            }
            let rtl = self.items[fragment.item].level.is_rtl();
            let text = &self.text[fragment.range.clone()];
            let mut from = self.x_of(fragment, fragment.range.start);
            for (ix, grapheme) in text.grapheme_indices(true) {
                let start = fragment.range.start + ix;
                let to = self.x_of(fragment, start + grapheme.len());
                let edge = edge(from, to);
                if if rtl { at.x > edge } else { at.x < edge } {
                    return start;
                }
                from = to;
            }
            return fragment.range.end;
        }
        if self.rtl {
            row.range.start
        } else {
            row.range.end
        }
    }

    /// The text `range` covers as it is copied: each box as its own text.
    fn copied(&self, range: Range<usize>) -> String {
        let mut out = String::new();
        let mut at = range.start;
        for (ix, part) in self.covered(range.clone()) {
            // Breaks belong to no item.
            out.push_str(&self.text[at..part.start]);
            match &self.items[ix].kind {
                ItemKind::Text { .. } => out.push_str(&self.text[part.clone()]),
                ItemKind::Box { text, .. } => out.push_str(text),
            }
            at = part.end;
        }
        out.push_str(&self.text[at..range.end]);
        out
    }

    /// The word with the character at `at`, or nothing off words.
    fn word_at(&self, at: usize) -> Range<usize> {
        let (before, after) = self.text.split_at(at);
        let is_other = |c: char| !(c.is_alphanumeric() || c == '_');
        let end = after.find(is_other).unwrap_or(after.len());
        if end == 0 {
            return at..at;
        }
        let start = before
            .char_indices()
            .rfind(|&(_, c)| is_other(c))
            .map_or(0, |(ix, c)| ix + c.len_utf8());
        start..at + end
    }

    /// The line between hard breaks that the byte `at` is on.
    fn line_at(&self, at: usize) -> Range<usize> {
        let start = self.text[..at].rfind('\n').map_or(0, |ix| ix + 1);
        let end = self.text[at..]
            .find('\n')
            .map_or(self.text.len(), |ix| at + ix);
        start..end
    }
}

/// `text` as CSS `white-space: normal` shows it after a character that is
/// (`after_space`) or is not a space: every run of spaces and line ends is one
/// space, and none starts a line.
fn collapse_spaces(text: &str, after_space: &mut bool) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if matches!(c, ' ' | '\t' | '\n' | '\r' | '\u{c}') {
            if !*after_space {
                out.push(' ');
            }
            *after_space = true;
        } else {
            out.push(c);
            *after_space = false;
        }
    }
    out
}

/// Where each byte of `line`'s text starts, and where the text ends.
fn byte_starts(line: &ShapedLine) -> Vec<f32> {
    let mut starts = vec![f32::NAN; line.text.len() + 1];
    for glyph in line.runs.iter().flat_map(|run| run.glyphs.iter()) {
        if let Some(start) = starts.get_mut(glyph.index) {
            let x = f32::from(glyph.position.x);
            // Several glyphs can draw one character.
            *start = if start.is_nan() { x } else { start.min(x) };
        }
    }
    let mut next = f32::from(line.width());
    for start in starts.iter_mut().rev() {
        if start.is_nan() {
            *start = next;
        }
        next = *start;
    }
    starts[line.text.len()] = f32::from(line.width());
    starts
}

/// The [`byte_starts`] of `text`, from those of it [`with_joined_words`].
fn unjoined(text: &str, starts: &[f32]) -> Vec<f32> {
    let mut passed = 0;
    let mut out: Vec<f32> = text
        .bytes()
        .enumerate()
        .map(|(ix, byte)| {
            let start = starts[ix + passed];
            passed += usize::from(byte == b' ');
            start
        })
        .collect();
    out.extend(starts.last());
    out
}

/// The [`byte_starts`] of a `line` that runs right to left, from its right.
fn byte_starts_from_right(line: &ShapedLine) -> Vec<f32> {
    let width = f32::from(line.width());
    let mut lefts = vec![f32::NAN; line.text.len()];
    for glyph in line.runs.iter().flat_map(|run| run.glyphs.iter()) {
        if let Some(left) = lefts.get_mut(glyph.index) {
            let x = f32::from(glyph.position.x);
            *left = if left.is_nan() { x } else { left.min(x) };
        }
    }
    // A character starts where the one before it ends.
    let mut starts = Vec::with_capacity(lefts.len() + 1);
    let mut end = 0.0;
    for left in lefts {
        starts.push(end);
        if !left.is_nan() {
            end = width - left;
        }
    }
    starts.push(width);
    starts
}

/// `text` in the runs that `levels`, of each of its bytes, make of it.
fn runs_of(text: &str, levels: &[Level]) -> Vec<(Range<usize>, Level)> {
    let mut start = 0;
    levels[..text.len()]
        .chunk_by(|a, b| a == b)
        .map(|run| {
            let range = start..start + run.len();
            start = range.end;
            (range, run[0])
        })
        .collect()
}

/// What a flow keeps from its layout to its painting.
pub(super) struct FlowLayout {
    measured: Rc<Measured>,
    /// The rows at the last width asked for.
    rows: Rc<RefCell<(Option<f32>, Rows)>>,
    boxes: Vec<BoxContent>,
}

/// A flow's selection, across frames.
struct FlowSelection {
    handle: TextSelectionHandle,
    /// The text selected when it was last painted.
    copied: Rc<RefCell<String>>,
    /// The word or line several clicks selected.
    unit: Rc<Cell<Option<(usize, usize)>>>,
    // A drag changes the selection without a frame of its own.
    _refresh: Subscription,
}

pub(super) struct FlowPrepaint {
    hitbox: Hitbox,
    boxes: Vec<AnyElement>,
    links: Vec<AnyElement>,
    /// Around each part of the link with the keyboard's focus.
    focused: Vec<Bounds<Pixels>>,
    /// The text a double click finds its word in.
    runs: Vec<TextSelectionRun>,
}

impl Flow {
    /// The level of each byte of its text, or `None` where all of it runs
    /// left to right.
    fn levels(&self) -> Option<Vec<Level>> {
        let turned = |piece: &Piece| match piece {
            Piece::Text(piece) => runs_right_to_left(&piece.text),
            Piece::Box(_) | Piece::Break => false,
        };
        if !self.rtl && !self.pieces.iter().any(turned) {
            return None;
        }
        let mut text = String::new();
        let mut after_space = true;
        for piece in &self.pieces {
            match piece {
                Piece::Break => {
                    text.push('\n');
                    after_space = true;
                }
                Piece::Text(piece) => {
                    text.push_str(&collapse_spaces(&piece.text, &mut after_space));
                }
                Piece::Box(_) => {
                    text.push(OBJECT);
                    after_space = false;
                }
            }
        }
        let base = if self.rtl { Level::rtl() } else { Level::ltr() };
        Some(BidiInfo::new(&text, Some(base)).levels)
    }

    fn measure(&mut self, window: &mut Window, cx: &mut App) -> (Measured, Vec<BoxContent>) {
        let strut = Metrics::new(&self.font, window);
        let levels = self.levels();
        let mut text = String::new();
        let mut items = Vec::new();
        let mut boxes = Vec::new();
        let mut after_space = true;
        for piece in std::mem::take(&mut self.pieces) {
            let start = text.len();
            match piece {
                Piece::Break => {
                    text.push('\n');
                    after_space = true;
                }
                Piece::Text(piece) => {
                    let whole = [Shade {
                        len: piece.text.len(),
                        opacity: 1.0,
                    }];
                    let shades = if piece.shades.is_empty() {
                        &whole[..]
                    } else {
                        &piece.shades
                    };
                    let mut shown = String::with_capacity(piece.text.len());
                    let mut ranges = Vec::with_capacity(shades.len());
                    let mut rest = piece.text.as_ref();
                    for shade in shades {
                        let (part, after) = rest.split_at(shade.len);
                        rest = after;
                        let from = shown.len();
                        shown.push_str(&collapse_spaces(part, &mut after_space));
                        if shown.len() > from {
                            ranges.push((from..shown.len(), shade.opacity));
                        }
                    }
                    if shown.is_empty() {
                        continue;
                    }
                    text.push_str(&shown);
                    let joins = shown.contains(' ')
                        && joins_words(&text_run(0, &piece.font, piece.color), window, cx);
                    let metrics = Metrics::new(&piece.font, window);
                    let runs = match &levels {
                        Some(levels) => runs_of(&shown, &levels[start..]),
                        None => vec![(0..shown.len(), Level::ltr())],
                    };
                    for (run, level) in runs {
                        let text = &shown[run.clone()];
                        let mut piece = piece.clone();
                        if level.is_rtl() {
                            piece.font.font.weight = drawn_weight(&piece.font.font, text, cx);
                        }
                        let joined = joins && !level.is_rtl();
                        let shaped = if joined {
                            with_joined_words(text)
                        } else {
                            SharedString::from(text.to_owned())
                        };
                        let parts: Vec<TextPart> = ranges
                            .iter()
                            .filter_map(|(range, opacity)| {
                                let range = range.start.max(run.start)..range.end.min(run.end);
                                let color = piece.color.opacity(*opacity);
                                (!range.is_empty()).then(|| TextPart {
                                    range: range.start - run.start..range.end - run.start,
                                    opacity: *opacity,
                                    line: shape(shaped.clone(), &piece.font, color, level, window),
                                })
                            })
                            .collect();
                        let mut starts = if level.is_rtl() {
                            byte_starts_from_right(&parts[0].line)
                        } else {
                            byte_starts(&parts[0].line)
                        };
                        if joined {
                            starts = unjoined(text, &starts);
                        }
                        items.push(Item {
                            range: start + run.start..start + run.end,
                            level,
                            link: piece.link,
                            kind: ItemKind::Text {
                                starts,
                                joined,
                                parts,
                                ends: [run.start == 0, run.end == shown.len()],
                                metrics,
                                piece,
                            },
                        });
                    }
                }
                Piece::Box(mut piece) => {
                    text.push(OBJECT);
                    after_space = false;
                    let room = size(AvailableSpace::MaxContent, AvailableSpace::MaxContent);
                    let (natural, shrinks) = match &mut piece.content {
                        BoxContent::Element(element) => {
                            (element.layout_as_root(room, window, cx), false)
                        }
                        BoxContent::Image(build) => {
                            (build(None).layout_as_root(room, window, cx), true)
                        }
                    };
                    let natural = natural.map(f32::from);
                    let align = match &piece.align {
                        BoxAlign::Baseline => BoxAlignment::Baseline,
                        BoxAlign::Middle => {
                            let text_system = window.text_system();
                            let id = text_system.resolve_font(&self.font.font);
                            let x_height = f32::from(text_system.x_height(id, px(self.font.size)));
                            BoxAlignment::Middle(x_height / 2.0)
                        }
                        BoxAlign::Line => BoxAlignment::Line(strut.above),
                        BoxAlign::Text(font) => BoxAlignment::Super {
                            raised: 0.0,
                            line: Metrics::new(font, window),
                        },
                        BoxAlign::Super(font) => BoxAlignment::Super {
                            // `ComputeBaselineShift` in Blink, whose pixel is
                            // a device's.
                            raised: self.font.size / 3.0 + 1.0 / window.scale_factor(),
                            line: Metrics::new(font, window),
                        },
                    };
                    items.push(Item {
                        range: start..text.len(),
                        level: levels.as_ref().map_or(Level::ltr(), |levels| levels[start]),
                        link: piece.link,
                        kind: ItemKind::Box {
                            index: boxes.len(),
                            size: natural,
                            align,
                            shrinks,
                            text: piece.text,
                        },
                    });
                    boxes.push(piece.content);
                }
            }
        }
        let breaks = break_opportunities(&text);
        (
            Measured {
                text,
                items,
                strut,
                breaks,
                align: self.align,
                rtl: self.rtl,
                scale: window.scale_factor(),
            },
            boxes,
        )
    }

    /// The button over each part of each link, and what the outline of the
    /// one with keyboard focus goes around. Only a link's first part takes
    /// focus and is told to assistive technology.
    fn prepaint_links(
        &self,
        measured: &Measured,
        rows: &[Row],
        bounds: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) -> (Vec<AnyElement>, Vec<Bounds<Pixels>>) {
        let mut buttons = Vec::new();
        let mut focused = Vec::new();
        for (ix, link) in self.links.iter().enumerate() {
            let areas: Vec<Bounds<Pixels>> = rows
                .iter()
                .filter_map(|row| link_area(measured, row, ix, &self.font, bounds.origin, window))
                .collect();
            let id = ElementId::from(("link", ix));
            let focus = ControlFocus::new(&id, false, window, cx);
            if focus.visible {
                focused.clone_from(&areas);
            }
            for (part, area) in areas.into_iter().enumerate() {
                let on_click = link.on_click.clone();
                let on_middle_click = link.leaves_app.then(|| on_click.clone());
                let address = link.address.clone();
                let mut button = if part == 0 {
                    let button = mirror::Button::new(id.clone())
                        .track_focus(&focus.handle)
                        .role(Role::Link)
                        .accessibility_label(link.name.clone())
                        .size_full()
                        .cursor(CursorStyle::PointingHand)
                        .when_some(on_middle_click, |this, open| {
                            this.on_middle_click(move |event, window, cx| open(event, window, cx))
                        })
                        .on_click(move |event, window, cx| on_click(event, window, cx));
                    link_menu(id.clone(), button, address, window, cx).into_any_element()
                } else {
                    let id = ElementId::from((id.clone(), part.to_string()));
                    let area = div()
                        .id(id.clone())
                        .size_full()
                        .cursor(CursorStyle::PointingHand)
                        .when_some(on_middle_click, |this, open| {
                            this.on_middle_click(move |event, window, cx| open(event, window, cx))
                        })
                        .on_click(move |event, window, cx| on_click(event, window, cx));
                    link_menu(id, area, address, window, cx).into_any_element()
                };
                button.layout_as_root(area.size.map(AvailableSpace::Definite), window, cx);
                button.prepaint_at(area.origin, window, cx);
                buttons.push(button);
            }
        }
        (buttons, focused)
    }
}

/// What the link `ix` covers of `row`: its text's content area and its boxes.
fn link_area(
    measured: &Measured,
    row: &Row,
    ix: usize,
    font: &FlowFont,
    origin: Point<Pixels>,
    window: &Window,
) -> Option<Bounds<Pixels>> {
    let parts: Vec<&Fragment> = row
        .fragments
        .iter()
        .filter(|fragment| measured.items[fragment.item].link == Some(ix))
        .collect();
    let (first, last) = (parts.first()?, parts.last()?);
    let own = Metrics::new(font, window);
    let (above, below) = parts
        .iter()
        .filter(|fragment| matches!(measured.items[fragment.item].kind, ItemKind::Box { .. }))
        .map(|fragment| {
            let item = &measured.items[fragment.item];
            // A box shrunk to its room keeps the ratio of its sides.
            item.reach(Some(fragment.width))
        })
        .fold((own.ascent, own.descent), |(above, below), reach| {
            (above.max(reach.0), below.max(reach.1))
        });
    Some(Bounds::new(
        origin + point(px(first.x), px(row.top + row.baseline - above)),
        size(px(last.x + last.width - first.x), px(above + below)),
    ))
}

/// The bytes of the flow's text the window's selection covers.
fn selected_range(
    selection: &FlowSelection,
    measured: &Measured,
    rows: &[Row],
    origin: Point<Pixels>,
    cx: &App,
) -> Option<Range<usize>> {
    let points = selection.handle.snapshot(cx)?.window_points()?;
    let at = |point: Point<Pixels>| measured.offset_at(rows, (point - origin).map(f32::from));
    let (anchor, cursor) = (at(points.anchor()), at(points.cursor()));
    let mut range = anchor.min(cursor)..anchor.max(cursor);
    if let Some((start, end)) = selection.unit.get() {
        range = range.start.min(start)..range.end.max(end.min(measured.text.len()));
    }
    (!range.is_empty()).then_some(range)
}

impl Element for Flow {
    type RequestLayoutState = FlowLayout;
    type PrepaintState = FlowPrepaint;

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn a11y_role(&self) -> Option<Role> {
        Some(Role::Label)
    }

    fn write_a11y_info(&self, node: &mut gpui::accesskit::Node) {
        node.set_value(self.name.to_string());
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, FlowLayout) {
        let (measured, boxes) = self.measured.take().unwrap_or_else(|| {
            let (measured, boxes) = self.measure(window, cx);
            (Rc::new(measured), boxes)
        });
        let rows = Rc::new(RefCell::new((None, measured.wrap(None))));
        let fixed = self.room;
        let layout = window.request_measured_layout(Style::default(), {
            let (measured, rows) = (measured.clone(), rows.clone());
            move |known, available, window, _| {
                let room = fixed.or_else(|| match (known.width, available.width) {
                    (Some(width), _) | (None, AvailableSpace::Definite(width)) => {
                        Some(f32::from(width))
                    }
                    (None, AvailableSpace::MinContent) => Some(measured.min_width()),
                    (None, AvailableSpace::MaxContent) => None,
                });
                let mut rows = rows.borrow_mut();
                if rows.0 != room {
                    *rows = (room, measured.wrap(room));
                }
                // GPUI rounds a measured size up to a device pixel, Chrome
                // paints to the nearest one.
                let scale = window.scale_factor();
                let height = (rows.1.height * scale).round() / scale;
                size(
                    known.width.unwrap_or(px(rows.1.width).ceil()),
                    known.height.unwrap_or(px(height)),
                )
            }
        });
        (
            layout,
            FlowLayout {
                measured,
                rows,
                boxes,
            },
        )
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut FlowLayout,
        window: &mut Window,
        cx: &mut App,
    ) -> FlowPrepaint {
        let measured = layout.measured.clone();
        let room = self.room.unwrap_or(f32::from(bounds.size.width));
        {
            let mut rows = layout.rows.borrow_mut();
            if rows.0 != Some(room) {
                *rows = (Some(room), measured.wrap(Some(room)));
            }
        }
        let rows = layout.rows.borrow();
        let rows = &rows.1.rows;
        let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
        let mut places = vec![None; layout.boxes.len()];
        let mut runs = Vec::new();
        let seen = window.content_mask().bounds;
        for row in rows {
            let top = bounds.top() + px(row.top);
            let visible = top < seen.bottom() && top + px(row.height) > seen.top();
            for fragment in &row.fragments {
                match &measured.items[fragment.item].kind {
                    ItemKind::Box { index, .. } => {
                        let item = &measured.items[fragment.item];
                        let (above, _) = item.reach(Some(room));
                        places[*index] = Some((
                            bounds.origin
                                + point(px(fragment.x), px(row.top + row.baseline - above)),
                            item.box_size(Some(room)).map(px),
                        ));
                    }
                    ItemKind::Text { piece, .. } if visible => {
                        let [left, _] = measured.edges_of(fragment, &fragment.range);
                        let origin = point(bounds.left() + px(left), top);
                        let text = SharedString::from(&measured.text[fragment.range.clone()]);
                        let layout = text_layout(&text, piece, row.height, origin, window, cx);
                        let area = Bounds::new(origin, size(px(fragment.width), px(row.height)));
                        runs.push(
                            TextSelectionRun::new(text, layout, area)
                                .with_document_order(fragment.range.start as u64),
                        );
                    }
                    ItemKind::Text { .. } => {}
                }
            }
        }
        let boxes = std::mem::take(&mut layout.boxes)
            .into_iter()
            .zip(places)
            .filter_map(|(content, place)| {
                let (origin, size) = place?;
                let mut element = match content {
                    BoxContent::Element(element) => element,
                    BoxContent::Image(build) => {
                        let mut element = build(Some(size));
                        element.layout_as_root(size.map(AvailableSpace::Definite), window, cx);
                        element
                    }
                };
                element.prepaint_at(origin, window, cx);
                Some(element)
            })
            .collect();
        let (links, focused) = self.prepaint_links(&measured, rows, bounds, window, cx);
        FlowPrepaint {
            hitbox,
            boxes,
            links,
            focused,
            runs,
        }
    }

    fn paint(
        &mut self,
        global_id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut FlowLayout,
        prepaint: &mut FlowPrepaint,
        window: &mut Window,
        cx: &mut App,
    ) {
        let measured = &layout.measured;
        let rows = layout.rows.borrow();
        let rows = &rows.1.rows;
        let selection = global_id
            .filter(|_| self.selectable)
            .map(|id| flow_selection(id, window, cx));
        let selected = selection.as_ref().and_then(|selection| {
            let text_bounds = prepaint.runs.iter().map(TextSelectionRun::bounds).collect();
            let registration = TextSelectionRegistration::new(prepaint.hitbox.clone(), bounds)
                .with_text_bounds(text_bounds)
                .with_rendered_element(&selection.handle, window, cx)
                .in_paint_order();
            selection.handle.register(registration, window, cx);
            // For what a double click selects; the projection is its own.
            _ = selection.handle.update_runs(&prepaint.runs, cx);
            let selected = selected_range(selection, measured, rows, bounds.origin, cx);
            *selection.copied.borrow_mut() = selected
                .clone()
                .map_or_else(String::new, |range| measured.copied(range));
            selected
        });
        if self.selectable {
            window.set_cursor_style(CursorStyle::IBeam, &prepaint.hitbox);
        }

        let seen = window.content_mask().bounds;
        let visible = |row: &&Row| {
            let top = bounds.top() + px(row.top);
            top < seen.bottom() && top + px(row.height) > seen.top()
        };
        for row in rows.iter().filter(visible) {
            paint_fills(measured, row, bounds.origin, window);
            if let Some(selected) = &selected {
                paint_selection(measured, row, selected, bounds.origin, window, cx);
            }
            paint_text(measured, row, &self.font, bounds.origin, window, cx);
        }
        for element in prepaint.boxes.iter_mut().chain(&mut prepaint.links) {
            element.paint(window, cx);
        }
        if !prepaint.focused.is_empty() {
            let focus = cx.tokens().focus;
            for area in &prepaint.focused {
                window.paint_quad(gpui::quad(
                    area.dilate(px(focus.outline_offset + focus.outline_width)),
                    px(0.0),
                    gpui::transparent_black(),
                    px(focus.outline_width),
                    focus.outline_color.hsla(),
                    BorderStyle::Solid,
                ));
            }
        }
        if let Some(selection) = selection {
            select_unit_on_clicks(
                selection.unit,
                measured.clone(),
                rows.clone(),
                prepaint.hitbox.clone(),
                window,
            );
        }
    }
}

fn text_run(len: usize, font: &FlowFont, color: Hsla) -> TextRun {
    TextRun {
        len,
        font: font.font.clone(),
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    }
}

/// The weight to ask `font` for so that `text`, in a script it may lack, is
/// drawn by the fallback family a browser takes ([`FontStack::weight_for`]).
fn drawn_weight(font: &Font, text: &str, cx: &App) -> FontWeight {
    let Some(fallbacks) = &font.fallbacks else {
        return font.weight;
    };
    let stack = FontStack {
        family: font.family.clone(),
        fallbacks: fallbacks.clone(),
    };
    FontWeight(stack.weight_for(text, font.weight.0, cx))
}

/// `text`, all at `level`, on one line.
fn shape(
    text: SharedString,
    font: &FlowFont,
    color: Hsla,
    level: Level,
    window: &Window,
) -> ShapedLine {
    let shape = |text: SharedString| {
        let run = text_run(text.len(), font, color);
        window
            .text_system()
            .shape_line(text, px(font.size), &[run], None)
    };
    let line = shape(text);
    if level.is_rtl() {
        right_to_left(line, [""; 2], shape)
    } else {
        line
    }
}

/// `text`, all on the row, laid out for the window's selection to hit-test.
fn text_layout(
    text: &SharedString,
    piece: &TextPiece,
    height: f32,
    origin: Point<Pixels>,
    window: &mut Window,
    cx: &mut App,
) -> TextLayout {
    let run = text_run(text.len(), &piece.font, piece.color);
    let styled = StyledText::new(text.clone()).with_runs(vec![run]);
    let layout = styled.layout().clone();
    let style = TextStyleRefinement {
        font_size: Some(px(piece.font.size).into()),
        line_height: Some(px(height).into()),
        ..TextStyleRefinement::default()
    };
    window.with_text_style(Some(style), |window| {
        let mut element = styled.into_any_element();
        let room = size(AvailableSpace::MaxContent, AvailableSpace::MaxContent);
        element.layout_as_root(room, window, cx);
        element.prepaint_at(origin, window, cx);
    });
    layout
}

/// The selection kept for the flow `id`.
fn flow_selection(id: &GlobalElementId, window: &mut Window, cx: &mut App) -> FlowSelection {
    window.with_element_state(id, |kept: Option<FlowSelection>, window| {
        let kept = kept.unwrap_or_else(|| {
            let handle = TextSelectionHandle::new(String::new(), cx);
            let copied = Rc::new(RefCell::new(String::new()));
            handle.copy_with(
                {
                    let copied = copied.clone();
                    move |_| copied.borrow().clone()
                },
                cx,
            );
            let refresh = handle.refresh_window_on_change(window, cx);
            FlowSelection {
                handle,
                copied,
                unit: Rc::default(),
                _refresh: refresh,
            }
        });
        let shared = FlowSelection {
            handle: kept.handle.clone(),
            copied: kept.copied.clone(),
            unit: kept.unit.clone(),
            _refresh: Subscription::new(|| {}),
        };
        (shared, kept)
    })
}

/// Selects the whole word on a double click and the whole line on a triple
/// one, across their styles: GPUI Kit's own selection stops at the text it was
/// given in one style.
fn select_unit_on_clicks(
    unit: Rc<Cell<Option<(usize, usize)>>>,
    measured: Rc<Measured>,
    rows: Vec<Row>,
    hitbox: Hitbox,
    window: &mut Window,
) {
    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, _| {
        if phase != DispatchPhase::Capture || event.button != MouseButton::Left {
            return;
        }
        let clicked = event.click_count >= 2 && hitbox.is_hovered(window);
        let next = clicked.then(|| {
            let at = (event.position - hitbox.bounds.origin).map(f32::from);
            let range = if event.click_count == 2 {
                measured.word_at(measured.offset_where(&rows, at, |_, right| right))
            } else {
                measured.line_at(measured.offset_at(&rows, at))
            };
            (range.start, range.end)
        });
        let next = next.filter(|(start, end)| start < end);
        if unit.replace(next) != next {
            window.refresh();
        }
    });
}

fn paint_fills(measured: &Measured, row: &Row, origin: Point<Pixels>, window: &mut Window) {
    for fragment in &row.fragments {
        let item = &measured.items[fragment.item];
        let ItemKind::Text {
            piece,
            metrics,
            ends,
            ..
        } = &item.kind
        else {
            continue;
        };
        let Some(fill) = piece.fill else {
            continue;
        };
        let round = |rounds: bool| px(if rounds { fill.radius } else { 0.0 });
        let mut left = round(ends[0] && fragment.range.start == item.range.start);
        let mut right = round(ends[1] && fragment.range.end == item.range.end);
        if item.level.is_rtl() {
            std::mem::swap(&mut left, &mut right);
        }
        window.paint_quad(gpui::quad(
            Bounds::new(
                origin + point(px(fragment.x), px(row.top + row.baseline - metrics.ascent)),
                size(px(fragment.width), px(metrics.ascent + metrics.descent)),
            ),
            Corners {
                top_left: left,
                bottom_left: left,
                top_right: right,
                bottom_right: right,
            },
            fill.color,
            px(0.0),
            gpui::transparent_black(),
            BorderStyle::Solid,
        ));
    }
}

fn paint_selection(
    measured: &Measured,
    row: &Row,
    selected: &Range<usize>,
    origin: Point<Pixels>,
    window: &mut Window,
    cx: &App,
) {
    let color = gpui_kit::base::Theme::global(cx).tokens.colors.selection;
    // What is selected in text of both directions can show in several places.
    let mut areas: Vec<[f32; 2]> = Vec::new();
    for fragment in &row.fragments {
        let start = fragment.range.start.max(selected.start);
        let end = fragment.range.end.min(selected.end);
        if start < end {
            let [mut left, mut right] = measured.edges_of(fragment, &(start..end));
            // Code's padding is selected with what is on its other side.
            let mut before = selected.start < fragment.range.start;
            let mut after = selected.end > fragment.range.end;
            if measured.items[fragment.item].level.is_rtl() {
                std::mem::swap(&mut before, &mut after);
            }
            if before {
                left = fragment.x;
            }
            if after {
                right = fragment.x + fragment.width;
            }
            match areas.last_mut() {
                Some(last) if left - last[1] < 0.01 => last[1] = right,
                _ => areas.push([left, right]),
            }
        }
    }
    for [left, right] in areas {
        window.paint_quad(gpui::fill(
            Bounds::new(
                origin + point(px(left), px(row.top)),
                size(px(right - left), px(row.height)),
            ),
            color,
        ));
    }
}

fn paint_text(
    measured: &Measured,
    row: &Row,
    font: &FlowFont,
    origin: Point<Pixels>,
    window: &mut Window,
    cx: &mut App,
) {
    let baseline = origin.y + px(row.top + row.baseline);
    // Halfway between two device pixels Chrome draws letters on the lower
    // one, GPUI on the upper.
    let scale = window.scale_factor();
    let letters_baseline = px((f32::from(baseline) * scale + 0.5).floor() / scale);
    // Decorations are placed by the font of the element that draws them,
    // which is the flow's own: only code has another, and draws none.
    let ascent = Metrics::new(font, window).ascent;
    for fragment in &row.fragments {
        let item = &measured.items[fragment.item];
        let ItemKind::Text {
            piece,
            parts,
            joined,
            ..
        } = &item.kind
        else {
            continue;
        };
        let text = &measured.text[item.range.clone()];
        let shaped = |index: usize| {
            if *joined {
                joined_index(text, index)
            } else {
                index
            }
        };
        let shown = fragment.range.start - item.range.start..fragment.range.end - item.range.start;
        for TextPart {
            range,
            opacity,
            line,
        } in parts
        {
            let part = range.start.max(shown.start)..range.end.min(shown.end);
            if part.is_empty() {
                continue;
            }
            // Chrome decorates the characters alone, not the padding of code.
            let [left, right] = measured.edges_of(
                fragment,
                &(item.range.start + part.start..item.range.start + part.end),
            );
            let width = right - left;
            let rtl = item.level.is_rtl();
            let line = if part == (0..text.len()) {
                line.clone()
            } else if rtl {
                // GPUI cuts a line where it would run left to right.
                let color = piece.color.opacity(*opacity);
                let part = text[part].to_owned().into();
                shape(part, &piece.font, color, item.level, window)
            } else if cuts_word(text, &shown) {
                let color = piece.color.opacity(*opacity);
                let line = if *joined {
                    with_joined_words(&text[shown.clone()])
                } else {
                    text[shown.clone()].to_owned().into()
                };
                let run = text_run(line.len(), &piece.font, color);
                let from = shaped(shown.start);
                window
                    .text_system()
                    .shape_line(line, px(piece.font.size), &[run], None)
                    .split_at(shaped(part.end) - from)
                    .0
                    .split_at(shaped(part.start) - from)
                    .1
            } else {
                line.split_at(shaped(part.end))
                    .0
                    .split_at(shaped(part.start))
                    .1
            };
            let decorate = |decoration: DecorationLine, window: &mut Window, cx: &mut App| {
                let mut colors = piece
                    .decorations
                    .iter()
                    .filter(|(kind, _)| *kind == decoration)
                    .map(|(_, color)| color.opacity(*opacity))
                    .peekable();
                if colors.peek().is_none() {
                    return;
                }
                let letters = &piece.font.font;
                let font_id = window.text_system().resolve_font(letters);
                let shown = if rtl {
                    ShownLine::right_to_left(&line, font_id, px(left), px(width))
                } else {
                    ShownLine::new(&line, font_id, px(left), px(width))
                };
                let stroke = Stroke::new(decoration, letters, px(font.size), ascent, window, cx);
                for color in colors {
                    let origin = point(origin.x, baseline);
                    stroke.paint(&shown, origin, shown.width, color, window);
                }
            };
            decorate(DecorationLine::Underline, window, cx);
            let height = line.ascent + line.descent;
            _ = line.paint(
                point(origin.x + px(left), letters_baseline - line.ascent),
                height,
                TextAlign::Left,
                None,
                window,
                cx,
            );
            decorate(DecorationLine::LineThrough, window, cx);
        }
    }
}
