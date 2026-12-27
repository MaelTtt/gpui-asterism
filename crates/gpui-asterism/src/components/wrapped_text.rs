//! Text wrapped where Chrome wraps it.

use std::{cell::OnceCell, ops::Range, rc::Rc};

use gpui::{
    AnyElement, App, AvailableSpace, Bounds, Display, Element, ElementId, FontId, GlobalElementId,
    InspectorElementId, IntoElement, LayoutId, Pixels, Role, ShapedLine, SharedString, Size, Style,
    TextLayout, TextOverflow, TextRun, TextStyleRefinement, WhiteSpace, Window, accesskit::Node,
    px, relative, size,
};
use icu_segmenter::LineSegmenter;

use super::{
    PopoverPlacement,
    cut_text::{CutText, FullText},
    decoration::{Decoration, DecorationLine, ShownLine, aligned, paint_decoration},
    truncate::{
        CutLine, ELLIPSIS, cut, exact_width, joined_index, joins_words, letters_around,
        right_to_left, with_joined_words,
    },
};
use crate::{
    aria::{drew, read_id},
    mirror,
};

/// Chrome lays out in 64ths of a device pixel (`LayoutUnit` in Blink).
pub(super) fn layout_unit(scale: f32) -> Pixels {
    px(1.0 / 64.0 / scale)
}

/// The width Chrome gives a line of text `width` wide.
pub(super) fn layout_width(width: Pixels, scale: f32) -> Pixels {
    let unit = layout_unit(scale);
    unit * (width / unit).ceil()
}

/// `text` wrapped in the inherited text style as CSS wraps it: the space a
/// line breaks at hangs past the line's end, so a word that just fits stays
/// on it. GPUI's own wrapping makes room for that space too, moving the word
/// to the next line, and counts it when it centers the line.
///
/// Right-to-left text, and text in a parent that truncates it, is left to
/// GPUI.
pub(crate) fn wrapped_text(text: impl Into<SharedString>) -> WrappedText {
    WrappedText {
        text: text.into(),
        max_lines: None,
        aside: Pixels::ZERO,
        fit: Fit::Rounded,
        own_direction: false,
        decoration: None,
        full_text: FullText::default(),
        read: None,
        said_elsewhere: false,
    }
}

/// [`wrapped_text`] for a short text that stays on one line, as wide as it is
/// on the web. GPUI rounds the width it measures of any other text up to a
/// device pixel, which adds up in a row of them.
pub(crate) fn exact_line(text: impl Into<SharedString>) -> WrappedText {
    WrappedText {
        fit: Fit::ExactLine,
        ..wrapped_text(text)
    }
}

/// [`wrapped_text`] that takes exactly its width on the web while it stays
/// on one line, where a layout turns on less than a device pixel of it. It
/// costs two layout nodes more.
pub(crate) fn exact_text(text: impl Into<SharedString>) -> WrappedText {
    WrappedText {
        fit: Fit::Exact,
        ..wrapped_text(text)
    }
}

/// An app's `content`, wrapped as [`wrapped_text`] when it is plain text.
pub(crate) fn wrapped_content(content: impl IntoElement) -> AnyElement {
    content_text(content, |text| text)
}

/// [`wrapped_content`], its text read out by screen readers.
pub(crate) fn read_content(
    content: impl IntoElement,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    content_text(content, |text| text.read(window, cx))
}

/// [`read_content`], its text in its
/// [own direction](WrappedText::own_direction).
pub(crate) fn own_direction_content(
    content: impl IntoElement,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    content_text(content, |text| text.own_direction().read(window, cx))
}

/// [`wrapped_content`], its text
/// [said another way](WrappedText::said_elsewhere).
pub(crate) fn unread_content(content: impl IntoElement) -> AnyElement {
    content_text(content, WrappedText::said_elsewhere)
}

fn content_text(
    content: impl IntoElement,
    with: impl FnOnce(WrappedText) -> WrappedText,
) -> AnyElement {
    let mut content = content.into_any_element();
    let text = if let Some(text) = content.downcast_mut::<SharedString>() {
        text.clone()
    } else if let Some(text) = content.downcast_mut::<&'static str>() {
        SharedString::from(*text)
    } else {
        return content;
    };
    with(wrapped_text(text)).into_any_element()
}

/// [`wrapped_text`] with CSS's `-webkit-line-clamp`: when it takes more than
/// `max_lines` lines, the last one shown ends with an ellipsis. Chrome breaks
/// the lines first, so the ellipsis follows that line's own words, which are
/// only cut to make room for it. GPUI's own clamp instead fills the line from
/// the next word, by the sum of its characters' widths rather than the
/// line's.
pub(crate) fn clamped_lines(text: impl Into<SharedString>, max_lines: usize) -> WrappedText {
    WrappedText {
        max_lines: Some(max_lines.max(1)),
        ..wrapped_text(text)
    }
}

/// How a text wraps in a width.
pub(crate) struct Wrapping {
    pub(crate) lines: usize,
    /// The width of its widest line.
    pub(crate) widest: Pixels,
    pub(crate) last: Pixels,
    pub(crate) line_height: Pixels,
}

/// How [`wrapped_text`] wraps `text` in `width`, or unwrapped, in the
/// inherited text style.
pub(crate) fn wrapping(
    text: &SharedString,
    width: Option<Pixels>,
    window: &mut Window,
    cx: &mut App,
) -> Wrapping {
    let lines = Lines::new(text.clone(), None, mirror::is_rtl(), window, cx);
    let shaped = lines.shaped(window);
    let widths: Vec<Pixels> = lines
        .rows(width, window)
        .shown
        .iter()
        .map(|row| shaped[row.line].x(row.bytes.end) - shaped[row.line].x(row.bytes.start))
        .collect();
    Wrapping {
        lines: widths.len(),
        widest: layout_width(
            widths.iter().copied().fold(Pixels::ZERO, Pixels::max),
            lines.scale,
        ),
        last: widths.last().copied().unwrap_or_default(),
        line_height: lines.line_height,
    }
}

/// The lines [`wrapped_text`] shows of `text` in a box of `size`, or its
/// lines unwrapped, for an element that draws the text some other way.
pub(crate) fn shown_lines(
    text: &SharedString,
    size: Option<Size<Pixels>>,
    window: &mut Window,
    cx: &mut App,
) -> Vec<ShownLine> {
    Lines::new(text.clone(), None, mirror::is_rtl(), window, cx).shown(size, window)
}

pub(crate) struct WrappedText {
    text: SharedString,
    max_lines: Option<usize>,
    /// The room the last line leaves at its end where `max_lines` cuts it.
    aside: Pixels,
    fit: Fit,
    own_direction: bool,
    decoration: Option<Decoration>,
    full_text: FullText,
    read: Option<ElementId>,
    said_elsewhere: bool,
}

impl WrappedText {
    /// Reads the text out to screen readers. For a text on its own: one in
    /// a control is the control's name.
    pub(crate) fn read(mut self, window: &mut Window, cx: &mut App) -> Self {
        self.read = read_id(&self.text, None, window, cx);
        self
    }

    /// [`Self::read`] with the [`read_id`] of the text, where the window is
    /// out of reach.
    pub(crate) fn read_with(mut self, id: Option<ElementId>) -> Self {
        self.read = id;
        self
    }

    /// For a text screen readers get in other words, or that only
    /// decorates: a key's glyph, the initials of a named avatar, a
    /// separator.
    pub(crate) fn said_elsewhere(mut self) -> Self {
        self.said_elsewhere = true;
        self
    }

    /// Ends the last line `room` before the others where `max_lines` cuts
    /// it, for a "more" link beside its ellipsis.
    pub(crate) fn aside(mut self, room: Pixels) -> Self {
        self.aside = room;
        self
    }

    /// Astryx's `withTextDirection`: a text without a right-to-left letter
    /// runs left to right on a right-to-left page too, so its full stop
    /// stays after its last word. It keeps the page's alignment.
    pub(crate) fn own_direction(mut self) -> Self {
        self.own_direction = true;
        self
    }

    pub(crate) fn decoration(mut self, decoration: Option<Decoration>) -> Self {
        self.decoration = decoration;
        self
    }

    /// Shows the full text in a tooltip on this side where `max_lines` cuts
    /// it.
    pub(crate) fn full_text(mut self, side: Option<PopoverPlacement>) -> Self {
        self.full_text = FullText::on(side);
        self
    }
}

/// How a [`WrappedText`]'s width is measured. GPUI rounds the size any
/// element measures up to a device pixel.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Fit {
    Rounded,
    /// Exactly, for a text that never wraps.
    ExactLine,
    /// Exactly, by a node beside the text that has its width.
    Exact,
}

/// A text and all its size depends on besides the width.
pub(crate) struct Lines {
    text: SharedString,
    run: TextRun,
    font_id: FontId,
    font_size: Pixels,
    line_height: Pixels,
    max_lines: Option<usize>,
    aside: Pixels,
    wraps: bool,
    scale: f32,
    /// Whether it is shaped [`with_joined_words`].
    joined: bool,
    /// Whether its lines run right to left.
    rtl: bool,
    /// The text's lines before wrapping, shaped when it is first measured or
    /// painted: text in a hidden element never is.
    shaped: OnceCell<Vec<Line>>,
}

struct Line {
    text: SharedString,
    /// The text shaped, [`with_joined_words`] when `joined`: its bytes are
    /// then further along than the text's, a space being one byte there and
    /// two here.
    shaped: ShapedLine,
    joined: bool,
    /// Whether it runs right to left.
    rtl: bool,
    /// Where each cluster of glyphs starts, in the text and across the line,
    /// in text order. A right-to-left line's are as if they followed each
    /// other in that order.
    clusters: OnceCell<Vec<(usize, Pixels)>>,
}

/// Bytes of one of the text's lines shown on a line of their own.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Row {
    line: usize,
    bytes: Range<usize>,
}

struct Rows {
    shown: Vec<Row>,
    /// Whether `max_lines` hides some of the text.
    cut: bool,
}

/// Whether two texts have the same size at every width, so a frame can use
/// what the one before measured.
impl PartialEq for Lines {
    fn eq(&self, other: &Self) -> bool {
        self.text == other.text
            && self.font_id == other.font_id
            && self.run.font == other.run.font
            && self.font_size == other.font_size
            && self.line_height == other.line_height
            && self.max_lines == other.max_lines
            && self.aside == other.aside
            && self.wraps == other.wraps
            && self.scale == other.scale
            && self.rtl == other.rtl
    }
}

impl Line {
    fn clusters(&self) -> &[(usize, Pixels)] {
        self.clusters.get_or_init(|| {
            let mut clusters: Vec<(usize, Pixels)> = self
                .shaped
                .runs
                .iter()
                .flat_map(|run| run.glyphs.iter())
                .map(|glyph| (glyph.index, glyph.position.x))
                .collect();
            if self.rtl {
                clusters = in_text_order(clusters, self.shaped.width());
            }
            clusters.dedup_by_key(|(index, _)| *index);
            if self.joined {
                unjoin(&self.text, &mut clusters);
            }
            clusters
        })
    }

    /// Where byte `index` of the text is in the shaped one.
    fn shaped_index(&self, index: usize) -> usize {
        if self.joined {
            joined_index(&self.text, index)
        } else {
            index
        }
    }

    fn x(&self, index: usize) -> Pixels {
        x_at(self.clusters(), index, self.shaped.width())
    }

    fn rows(&self, width: Option<Pixels>) -> Vec<Range<usize>> {
        match width {
            Some(width) if self.shaped.width() > width => {
                break_rows(&self.text, self.clusters(), self.shaped.width(), width)
            }
            _ => std::iter::once(0..self.text.len()).collect(),
        }
    }
}

/// `clusters`, each a byte of the text and where it is drawn across a line
/// `width` wide, moved to where they would be if they were drawn in the order
/// of the text.
fn in_text_order(mut clusters: Vec<(usize, Pixels)>, width: Pixels) -> Vec<(usize, Pixels)> {
    clusters.sort_by_key(|(_, x)| *x);
    let mut right = width;
    for (_, x) in clusters.iter_mut().rev() {
        let left = std::mem::replace(&mut right, *x);
        *x = left - *x;
    }
    clusters.sort_by_key(|(index, _)| *index);
    let mut start = Pixels::ZERO;
    for (_, x) in &mut clusters {
        let advance = std::mem::replace(x, start);
        start += advance;
    }
    clusters
}

/// Moves `clusters`, in order, from the bytes of `text`
/// [`with_joined_words`] to its own.
fn unjoin(text: &str, clusters: &mut [(usize, Pixels)]) {
    let mut spaces = text.match_indices(' ').map(|(at, _)| at).enumerate();
    let mut next = spaces.next();
    let mut passed = 0;
    for (index, _) in clusters {
        while let Some((before, at)) = next
            && at + before < *index
        {
            passed = before + 1;
            next = spaces.next();
        }
        *index -= passed;
    }
}

/// Whether some of `text` may run right to left: it has a character of a
/// block Unicode gives those scripts, or a mark that turns text around.
pub(super) fn runs_right_to_left(text: &str) -> bool {
    !text.is_ascii()
        && text.chars().any(|c| {
            matches!(c,
                '\u{590}'..='\u{8ff}'
                | '\u{200f}' | '\u{202b}' | '\u{202e}' | '\u{2067}'
                | '\u{fb1d}'..='\u{fdff}'
                | '\u{fe70}'..='\u{feff}'
                | '\u{10800}'..='\u{10fff}'
                | '\u{1e800}'..='\u{1efff}')
        })
}

/// Where the text from byte `index` starts across the line.
fn x_at(clusters: &[(usize, Pixels)], index: usize, line_width: Pixels) -> Pixels {
    let next = clusters.partition_point(|(start, _)| *start < index);
    clusters.get(next).map_or(line_width, |(_, x)| *x)
}

/// `row` without the spaces it ends with.
fn trimmed(text: &str, row: Range<usize>) -> Range<usize> {
    let shown = text[row.clone()].trim_end_matches([' ', '\t']);
    row.start..row.start + shown.len()
}

/// Whether `row` of `text` starts or ends inside a word. Chrome then shapes
/// it on its own: a font can draw the characters either side of the break as
/// one (the hyphens of `--` in JetBrains Mono), or letters otherwise in the
/// middle of a word than at its ends.
pub(super) fn cuts_word(text: &str, row: &Range<usize>) -> bool {
    [row.start, row.end].into_iter().any(|at| {
        let (before, after) = text.split_at(at);
        !(before.is_empty() || after.is_empty() || before.ends_with(' ') || after.starts_with(' '))
    })
}

/// Where a line of `text` may end, its end included. Shaping can join
/// characters across an opportunity (a ligature), which then cannot be
/// taken.
fn opportunities(text: &str, clusters: &[(usize, Pixels)]) -> impl Iterator<Item = usize> {
    LineSegmenter::new_for_non_complex_scripts(Default::default())
        .segment_str(text)
        .filter(|index| {
            *index > 0
                && (*index == text.len()
                    || clusters
                        .binary_search_by_key(index, |(start, _)| *start)
                        .is_ok())
        })
}

/// A node without a height that asks for exactly `width`, or for `least`
/// where its parent asks how narrow it can be. GPUI rounds a size it
/// measures and a length in a style up to device pixels, but not a width
/// that follows from a height: here, that of a node as wide as `least`, and
/// a limit on a node around one that asks for `width` rounded up.
fn strut(least: Pixels, width: Pixels, window: &mut Window, cx: &mut App) -> LayoutId {
    let hairline = px(1.0 / window.scale_factor());
    let least = window.request_layout(exact_width(least, hairline), [], cx);
    let asks = window.request_measured_layout(Style::default(), move |known, available, _, _| {
        let asked = match available.width {
            AvailableSpace::MinContent => Pixels::ZERO,
            _ => width,
        };
        size(known.width.unwrap_or(asked), hairline)
    });
    let mut limit = Style {
        display: Display::Block,
        ..Style::default()
    };
    if width > Pixels::ZERO {
        limit.max_size.height = hairline.into();
        limit.aspect_ratio = Some(width / hairline);
    }
    let limit = window.request_layout(limit, [asks], cx);
    let mut flat = Style {
        display: Display::Block,
        ..Style::default()
    };
    flat.size.height = Pixels::ZERO.into();
    window.request_layout(flat, [least, limit], cx)
}

/// The bytes of `text` on each line it breaks into at `width`, each without
/// the spaces it broke at. A word wider than a whole line breaks between
/// characters, as in GPUI.
fn break_rows(
    text: &str,
    clusters: &[(usize, Pixels)],
    line_width: Pixels,
    width: Pixels,
) -> Vec<Range<usize>> {
    break_rows_from(text, clusters, line_width, width, 0)
}

/// [`break_rows`] for the text from byte `start` on.
fn break_rows_from(
    text: &str,
    clusters: &[(usize, Pixels)],
    line_width: Pixels,
    width: Pixels,
    mut start: usize,
) -> Vec<Range<usize>> {
    let x = |index| x_at(clusters, index, line_width);
    let mut rows = Vec::new();
    let mut word = start;
    let from = start;
    for end in opportunities(text, clusters).filter(|end| *end > from) {
        let shown = trimmed(text, word..end).end;
        while x(shown) - x(start) > width {
            let at = if word > start {
                word
            } else {
                let after = clusters.partition_point(|(index, _)| *index <= start);
                let fitting = clusters[after..]
                    .iter()
                    .take_while(|(_, right)| *right - x(start) <= width)
                    .count();
                let Some(&(at, _)) = clusters.get(after + fitting.saturating_sub(1)) else {
                    break;
                };
                at
            };
            if at >= shown {
                break;
            }
            rows.push(trimmed(text, start..at));
            start = at;
        }
        word = end;
    }
    rows.push(trimmed(text, start..text.len()));
    rows
}

impl Lines {
    fn new(
        text: SharedString,
        max_lines: Option<usize>,
        rtl: bool,
        window: &Window,
        cx: &mut App,
    ) -> Self {
        let style = window.text_style();
        let rem = window.rem_size();
        let font_size = style.font_size.to_pixels(rem);
        let run = style.to_run(0);
        Self {
            joined: text.contains(' ') && joins_words(&run, window, cx),
            text,
            font_id: window.text_system().resolve_font(&run.font),
            font_size,
            line_height: window.pixel_snap(style.line_height.to_pixels(font_size.into(), rem)),
            max_lines,
            aside: Pixels::ZERO,
            wraps: style.white_space == WhiteSpace::Normal,
            scale: window.scale_factor(),
            rtl,
            run,
            shaped: OnceCell::new(),
        }
    }

    fn shape(&self, text: SharedString, window: &Window) -> ShapedLine {
        let run = TextRun {
            len: text.len(),
            ..self.run.clone()
        };
        window
            .text_system()
            .shape_line(text, self.font_size, &[run], None)
    }

    /// Shapes the `row` of `text`, one of the element's own lines, as a line.
    fn shape_part(&self, text: &SharedString, row: Range<usize>, window: &Window) -> ShapedLine {
        let around = if self.rtl {
            letters_around(text, &row)
        } else {
            [""; 2]
        };
        let text = if row == (0..text.len()) {
            text.clone()
        } else {
            text[row].to_owned().into()
        };
        let text = if self.joined {
            with_joined_words(&text)
        } else {
            text
        };
        let line = self.shape(text, window);
        if self.rtl {
            right_to_left(line, around, |text| self.shape(text, window))
        } else {
            line
        }
    }

    fn shaped(&self, window: &Window) -> &[Line] {
        self.shaped.get_or_init(|| {
            let line = |text: SharedString| Line {
                shaped: self.shape_part(&text, 0..text.len(), window),
                text,
                joined: self.joined,
                rtl: self.rtl,
                clusters: OnceCell::new(),
            };
            if self.text.contains('\n') {
                self.text
                    .split('\n')
                    .map(|text| line(text.to_owned().into()))
                    .collect()
            } else {
                vec![line(self.text.clone())]
            }
        })
    }

    /// The text's line where it has one and `width` holds it, as most text:
    /// what [`rows`](Self::rows) gives, without its lists, which every text
    /// of every frame would allocate.
    fn only_line(&self, width: Option<Pixels>, window: &Window) -> Option<&Line> {
        let [line] = self.shaped(window) else {
            return None;
        };
        let holds = |width| line.shaped.width() <= width + layout_unit(self.scale);
        (!self.wraps || width.is_none_or(holds)).then_some(line)
    }

    fn rows(&self, width: Option<Pixels>, window: &Window) -> Rows {
        // Chrome lets text exceed the line by one layout unit.
        let width = width
            .filter(|_| self.wraps)
            .map(|width| width + layout_unit(self.scale));
        let mut shown: Vec<Row> = self
            .shaped(window)
            .iter()
            .enumerate()
            .flat_map(|(line, shaped)| {
                shaped
                    .rows(width)
                    .into_iter()
                    .map(move |bytes| Row { line, bytes })
            })
            .collect();
        let max_lines = self.max_lines.unwrap_or(usize::MAX);
        let cut = shown.len() > max_lines;
        shown.truncate(max_lines);
        if cut
            && self.aside > Pixels::ZERO
            && let (Some(width), Some(last)) = (width, shown.last_mut())
        {
            let line = &self.shaped(window)[last.line];
            let beside = (width - self.aside).max(Pixels::ZERO);
            let from = last.bytes.start;
            let rest = break_rows_from(
                &line.text,
                line.clusters(),
                line.shaped.width(),
                beside,
                from,
            );
            if let Some(first) = rest.into_iter().next() {
                last.bytes = first;
            }
        }
        Rows { shown, cut }
    }

    /// The last line shown of text cut by `max_lines`.
    fn cut_line(&self, row: &ShapedLine, width: Option<Pixels>, window: &Window) -> CutLine {
        let ellipsis = self.shape(ELLIPSIS.into(), window);
        let width = width.map(|width| (width - self.aside).max(Pixels::ZERO));
        if self.rtl {
            return CutLine::right_to_left(row, width, ellipsis);
        }
        let end = match width {
            Some(width) if row.width() + ellipsis.width() > width => {
                cut(&row.text, width, ellipsis.width(), |ix| row.x_for_index(ix))
            }
            _ => row.text.len(),
        };
        CutLine::new(row, end, ellipsis)
    }

    fn size(&self, width: Option<Pixels>, window: &Window) -> Size<Pixels> {
        let (natural, rows) = if let Some(line) = self.only_line(width, window) {
            (line.shaped.width(), 1)
        } else {
            let rows = self.rows(width, window);
            let lines = self.shaped(window);
            let mut natural = rows
                .shown
                .iter()
                .map(|row| lines[row.line].shaped.width())
                .fold(Pixels::ZERO, Pixels::max);
            if rows.cut
                && let Some(row) = rows.shown.last()
            {
                let line = &lines[row.line];
                let row = if self.rtl {
                    self.shape_part(&line.text, 0..row.bytes.end, window)
                } else {
                    line.shaped.split_at(line.shaped_index(row.bytes.end)).0
                };
                natural = natural.max(self.cut_line(&row, None, window).width());
            }
            (natural, rows.shown.len())
        };
        // Rounded up to Chrome's layout unit, where a GPUI text element
        // rounds up to a whole pixel and pushes what follows it. In the room
        // given: a line that wraps fills it.
        let natural = layout_width(natural, self.scale);
        size(
            width.map_or(natural, |width| natural.min(width)),
            self.line_height * rows as f32,
        )
    }

    /// The width of its widest word: the least it takes without breaking one
    /// (CSS's `min-content`).
    fn longest_word(&self, window: &Window) -> Pixels {
        let widest = self
            .shaped(window)
            .iter()
            .flat_map(|line| {
                let mut start = 0;
                opportunities(&line.text, line.clusters()).map(move |end| {
                    let word = trimmed(&line.text, start..end);
                    start = end;
                    line.x(word.end) - line.x(word.start)
                })
            })
            .fold(Pixels::ZERO, Pixels::max);
        layout_width(widest, self.scale)
    }

    /// The rows measured for `bounds`, whose width was rounded to device
    /// pixels since: where the text breaks elsewhere for that, the nearest
    /// width at which it takes the height it was given.
    fn rows_in(&self, bounds: Size<Pixels>, window: &Window) -> Rows {
        let rows = self.rows(Some(bounds.width), window);
        let fits = |rows: &Rows| {
            (self.line_height * rows.shown.len() as f32 - bounds.height).abs() < px(0.5)
        };
        if fits(&rows) {
            return rows;
        }
        [-0.5, 0.5, -1.0, 1.0]
            .into_iter()
            .map(|off| self.rows(Some(bounds.width + px(off / self.scale)), window))
            .find(fits)
            .unwrap_or(rows)
    }

    /// Gives `each` the piece of the text on each of its lines in a box of
    /// `size`, or unwrapped, from the first, and what is drawn in its place
    /// where `max_lines` cuts it.
    fn each_piece(
        &self,
        size: Option<Size<Pixels>>,
        window: &mut Window,
        mut each: impl FnMut(&Line, &Row, &ShapedLine, Option<CutLine>, &mut Window),
    ) {
        let rows = match size {
            Some(size) => self.rows_in(size, window),
            None => self.rows(None, window),
        };
        let last = rows.shown.len().saturating_sub(1);
        for (line, of) in self.shaped(window).iter().enumerate() {
            let shaped = &of.shaped;
            let mut cursor = None;
            let of_line = |(_, row): &(usize, &Row)| row.line == line;
            for (n, row) in rows.shown.iter().enumerate().filter(of_line) {
                let whole = row.bytes == (0..of.text.len());
                let piece = if whole {
                    shaped.clone()
                } else if self.rtl || cuts_word(&of.text, &row.bytes) {
                    self.shape_part(&of.text, row.bytes.clone(), window)
                } else {
                    let cursor = cursor.get_or_insert_with(|| shaped.cursor());
                    cursor.take_until(of.shaped_index(row.bytes.start));
                    cursor.take_until(of.shaped_index(row.bytes.end))
                };
                let cut = (rows.cut && n == last)
                    .then(|| self.cut_line(&piece, size.map(|size| size.width), window));
                each(of, row, &piece, cut, window);
            }
        }
    }

    fn shown(&self, size: Option<Size<Pixels>>, window: &mut Window) -> Vec<ShownLine> {
        let align = window.text_style().text_align;
        let mut shown = Vec::new();
        self.each_piece(size, window, |line, row, piece, cut, _| {
            let room = size.map_or(piece.width(), |size| size.width);
            shown.push(if let Some(cut) = cut {
                cut.shown(self.font_id, align, room)
            } else {
                let left = aligned(align, piece.width(), room);
                let bytes = trimmed(&line.text, row.bytes.clone());
                let width = line.x(bytes.end) - line.x(bytes.start);
                if self.rtl {
                    ShownLine::right_to_left(piece, self.font_id, left, width)
                } else {
                    ShownLine::new(piece, self.font_id, left, width)
                }
            });
        });
        shown
    }

    fn paint(&self, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
        let align = window.text_style().text_align;
        let (width, height) = (bounds.size.width, self.line_height);
        let mut origin = bounds.origin;
        let paint = |piece: &ShapedLine, origin, window: &mut Window, cx: &mut App| {
            _ = piece.paint_background(origin, height, align, Some(width), window, cx);
            _ = piece.paint(origin, height, align, Some(width), window, cx);
        };
        // As `rows_in`, only where it took the height of one line.
        if (height - bounds.size.height).abs() < px(0.5)
            && let Some(line) = self.only_line(Some(width), window)
        {
            return paint(&line.shaped, origin, window, cx);
        }
        self.each_piece(Some(bounds.size), window, |_, _, piece, cut, window| {
            if let Some(cut) = cut {
                cut.paint(origin, height, align, width, window, cx);
            } else {
                paint(piece, origin, window, cx);
            }
            origin.y += height;
        });
    }
}

/// How a [`WrappedText`] is laid out: by this module, or by GPUI's own text
/// element.
pub(crate) enum WrappedLayout {
    Lines(Rc<Lines>),
    Gpui(TextLayout),
}

impl Element for WrappedText {
    type RequestLayoutState = WrappedLayout;
    type PrepaintState = Option<CutText>;

    fn id(&self) -> Option<ElementId> {
        self.read.clone()
    }

    fn a11y_role(&self) -> Option<Role> {
        self.read.is_some().then_some(Role::Label)
    }

    fn write_a11y_info(&self, node: &mut Node) {
        node.set_value(self.text.as_ref());
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.full_text.request_layout(&self.text, window, cx);
        let style = window.text_style();
        let truncated = style.text_overflow.is_some() || style.line_clamp.is_some();
        if truncated || (!mirror::is_rtl() && runs_right_to_left(&self.text)) {
            let clamp = self.max_lines.map(|max_lines| TextStyleRefinement {
                line_clamp: Some(max_lines),
                text_overflow: Some(TextOverflow::Truncate(ELLIPSIS.into())),
                ..Default::default()
            });
            let (layout, state) = window.with_text_style(clamp, |window| {
                self.text.request_layout(id, inspector_id, window, cx)
            });
            return (layout, WrappedLayout::Gpui(state));
        }
        let rtl = mirror::is_rtl() && (!self.own_direction || runs_right_to_left(&self.text));
        let lines = Rc::new(Lines {
            aside: self.aside,
            ..Lines::new(self.text.clone(), self.max_lines, rtl, window, cx)
        });
        let measured = lines.clone();
        let fit = self.fit;
        let style = if fit == Fit::ExactLine {
            let natural = lines.size(None, window);
            exact_width(natural.width, window.pixel_snap(natural.height))
        } else {
            Style::default()
        };
        let layout = window.request_keyed_measured_layout(
            style,
            lines.clone(),
            move |known, available, window, _| {
                let width = known.width.or(match available.width {
                    AvailableSpace::Definite(room) => Some(room),
                    AvailableSpace::MinContent if fit != Fit::ExactLine && measured.wraps => {
                        Some(measured.longest_word(window))
                    }
                    _ => None,
                });
                let natural = measured.size(width, window);
                let taken = if fit == Fit::Exact {
                    // Within the exact width, which the strut has.
                    let scale = measured.scale;
                    px((f32::from(natural.width) * scale).floor() / scale)
                } else {
                    natural.width
                };
                size(
                    known.width.unwrap_or(taken),
                    known.height.unwrap_or(natural.height),
                )
            },
        );
        if fit != Fit::Exact {
            return (layout, WrappedLayout::Lines(lines));
        }
        let (least, natural) = (lines.longest_word(window), lines.size(None, window).width);
        let strut = strut(least, natural, window, cx);
        let mut around = Style {
            display: Display::Block,
            ..Style::default()
        };
        around.max_size.width = relative(1.0).into();
        let layout = window.request_layout(around, [strut, layout], cx);
        (layout, WrappedLayout::Lines(lines))
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        state: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<CutText> {
        if let WrappedLayout::Gpui(layout) = state {
            self.text
                .prepaint(id, inspector_id, bounds, layout, window, cx);
        }
        let is_cut = |window: &mut Window| match state {
            WrappedLayout::Lines(lines) => lines.rows_in(bounds.size, window).cut,
            WrappedLayout::Gpui(layout) => layout.text() != *self.text,
        };
        self.full_text
            .prepaint(&self.text, is_cut, bounds, window, cx)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        state: &mut Self::RequestLayoutState,
        cut: &mut Option<CutText>,
        window: &mut Window,
        cx: &mut App,
    ) {
        if !self.said_elsewhere {
            drew(&self.text);
        }
        if let Some(cut) = cut {
            cut.paint(window);
        }
        let decoration = self
            .decoration
            .as_ref()
            .filter(|decoration| decoration.is_shown(window))
            .map(|decoration| {
                let size = Some(bounds.size);
                let lines = match state {
                    WrappedLayout::Lines(lines) => lines.shown(size, window),
                    WrappedLayout::Gpui(_) => shown_lines(&self.text, size, window, cx),
                };
                (decoration.line, lines)
            });
        let decorate = |line, window: &mut Window, cx: &mut App| {
            if let Some((of, lines)) = &decoration
                && *of == line
            {
                paint_decoration(lines, bounds, line, window, cx);
            }
        };
        decorate(DecorationLine::Underline, window, cx);
        match state {
            WrappedLayout::Lines(lines) => lines.paint(bounds, window, cx),
            WrappedLayout::Gpui(layout) => {
                self.text
                    .paint(id, inspector_id, bounds, layout, &mut (), window, cx);
            }
        }
        decorate(DecorationLine::LineThrough, window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `text` broken at `width` characters of 10px each.
    fn rows(text: &str, width: f32) -> Vec<&str> {
        let clusters: Vec<_> = text
            .char_indices()
            .enumerate()
            .map(|(n, (index, _))| (index, px(n as f32 * 10.0)))
            .collect();
        let line_width = px(clusters.len() as f32 * 10.0);
        break_rows(text, &clusters, line_width, px(width * 10.0))
            .into_iter()
            .map(|row| &text[row])
            .collect()
    }

    #[test]
    fn the_space_after_a_word_hangs() {
        assert_eq!(rows("one two six", 7.0), ["one two", "six"]);
        assert_eq!(rows("one two six", 6.9), ["one", "two", "six"]);
        assert_eq!(rows("one two   six", 7.0), ["one two", "six"]);
        assert_eq!(rows("one two ", 7.0), ["one two"]);
    }

    #[test]
    fn a_word_wider_than_the_line_breaks_between_characters() {
        assert_eq!(rows("a abcdefgh b", 4.0), ["a", "abcd", "efgh", "b"]);
        assert_eq!(rows("abcdef gh", 4.0), ["abcd", "ef", "gh"]);
        assert_eq!(rows("abcde gh", 4.0), ["abcd", "e gh"]);
        assert_eq!(rows("abc", 0.5), ["a", "b", "c"]);
    }

    #[test]
    fn lines_break_where_unicode_allows() {
        assert_eq!(rows("well-known fact", 6.0), ["well-", "known", "fact"]);
        assert_eq!(rows("né à Nîmes", 4.0), ["né à", "Nîme", "s"]);
        assert_eq!(rows("a\u{a0}b c", 3.0), ["a\u{a0}b", "c"]);
    }

    #[test]
    fn a_line_is_shaped_anew_where_it_breaks_inside_a_word() {
        let text = "cargo clippy --workspace";
        assert!(cuts_word(text, &(0..14)), "between the hyphens");
        assert!(cuts_word(text, &(14..24)));
        assert!(!cuts_word(text, &(0..12)), "before a space");
        assert!(!cuts_word(text, &(13..24)), "after a space");
        assert!(!cuts_word(text, &(0..24)));
    }

    #[test]
    fn right_to_left_text_is_told_by_its_characters() {
        for text in ["Save", "Résumé, 12 €", "日本語", "a\u{200e}b"] {
            assert!(!runs_right_to_left(text), "{text}");
        }
        for text in ["שלום", "Save مرحبا", "a\u{202e}b"] {
            assert!(runs_right_to_left(text), "{text}");
        }
    }

    #[test]
    fn joined_words_keep_their_place_in_the_text() {
        // A no-break space of the text's own is not one that stands for a
        // space.
        for text in ["one two", " a  b\u{a0}c é d ", "one", ""] {
            let joined = with_joined_words(text);
            let mut clusters: Vec<_> = joined.char_indices().map(|(at, _)| (at, px(0.0))).collect();
            unjoin(text, &mut clusters);
            let at: Vec<_> = clusters.into_iter().map(|(at, _)| at).collect();
            let expected: Vec<_> = text.char_indices().map(|(at, _)| at).collect();
            assert_eq!(at, expected, "{text:?}");
        }
    }

    #[test]
    fn a_right_to_left_line_is_measured_in_the_order_of_its_text() {
        // "ab." drawn as ".ab": the full stop 5px wide, "a" 10px, "b" 20px.
        let drawn = vec![(2, px(0.0)), (0, px(5.0)), (1, px(15.0))];
        assert_eq!(
            in_text_order(drawn, px(35.0)),
            [(0, px(0.0)), (1, px(10.0)), (2, px(30.0))]
        );
    }

    #[test]
    fn a_ligature_across_an_opportunity_is_kept_whole() {
        // "a-" and "b" joined in one cluster.
        let clusters = [(0, px(0.0)), (3, px(20.0))];
        assert_eq!(
            break_rows("a-bc", &clusters, px(30.0), px(20.0)),
            [0..3, 3..4]
        );
    }
}
