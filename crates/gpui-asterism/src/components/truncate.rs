//! One line of text cut with an ellipsis where Chrome cuts it.

use std::{
    cell::RefCell,
    collections::{BTreeMap, HashMap},
    ops::Range,
    rc::Rc,
    sync::Arc,
};

use gpui::{
    App, AvailableSpace, Bounds, Element, ElementId, FontId, Global, GlobalElementId,
    InspectorElementId, LayoutId, LineLayout, Pixels, Point, Role, ShapedGlyph, ShapedGlyphs,
    ShapedLine, ShapedRun, SharedString, Style, TextAlign, TextRun, Window, accesskit::Node, point,
    px, relative, size,
};
use unicode_bidi::{BidiInfo, Level};
use unicode_segmentation::UnicodeSegmentation as _;

use crate::{
    aria::{drew, read_id},
    mirror,
};

use super::{
    PopoverPlacement,
    cut_text::{CutText, FullText},
    decoration::{Decoration, DecorationLine, ShownLine, aligned, paint_decoration},
    wrapped_text::{layout_unit, layout_width, runs_right_to_left},
};

pub(super) const ELLIPSIS: &str = "\u{2026}";

/// One line of `text` in the inherited text style, as CSS's
/// `white-space: nowrap` with `text-overflow: ellipsis`: when it does not
/// fit, it ends at the last whole character that leaves room for an
/// ellipsis. GPUI's own truncation also drops the spaces and punctuation
/// before the ellipsis, which Chrome keeps.
pub(crate) fn truncated_line(text: impl Into<SharedString>) -> TruncatedLine {
    let text: SharedString = text.into();
    let text = if text.contains(['\n', '\r']) {
        text.replace(['\n', '\r'], " ").into()
    } else {
        text
    };
    TruncatedLine {
        text,
        own_direction: false,
        decoration: None,
        full_text: FullText::default(),
        read: None,
        said_elsewhere: false,
    }
}

pub(crate) struct TruncatedLine {
    text: SharedString,
    own_direction: bool,
    decoration: Option<Decoration>,
    full_text: FullText,
    read: Option<ElementId>,
    said_elsewhere: bool,
}

impl TruncatedLine {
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

    /// See [`WrappedText::said_elsewhere`](super::wrapped_text::WrappedText).
    pub(crate) fn said_elsewhere(mut self) -> Self {
        self.said_elsewhere = true;
        self
    }

    /// Astryx's `cutTextDirection` on a right-to-left page: a text without a
    /// right-to-left letter runs left to right, so it is cut at its end.
    pub(crate) fn own_direction(mut self) -> Self {
        self.own_direction = true;
        self
    }

    pub(crate) fn decoration(mut self, decoration: Option<Decoration>) -> Self {
        self.decoration = decoration;
        self
    }

    /// Shows the full text in a tooltip on this side where it is cut.
    pub(crate) fn full_text(mut self, side: Option<PopoverPlacement>) -> Self {
        self.full_text = FullText::on(side);
        self
    }

    /// Where the text drawn as `line` ends, before the spaces it ends with.
    fn shown_width(&self, line: &ShapedLine, rtl: bool) -> Pixels {
        // Each is as many bytes in `line` as one of the spaces drawn.
        let spaces = self.text.len() - self.text.trim_end_matches(' ').len();
        if rtl {
            let left = starts(line).get(spaces).copied();
            return line.width() - left.unwrap_or(line.width());
        }
        let space = line.text.chars().next_back().map_or(0, char::len_utf8);
        line.x_for_index(line.text.len() - spaces * space)
    }
}

/// Where a line cut to `width` ends: the last character boundary at which
/// the text so far (`x_for_index`) and the ellipsis fit. Chrome keeps the
/// first character even when the ellipsis then overflows (and is clipped),
/// so the cut is never before it.
pub(super) fn cut(
    text: &str,
    width: Pixels,
    ellipsis: Pixels,
    x_for_index: impl Fn(usize) -> Pixels,
) -> usize {
    text.grapheme_indices(true)
        .map(|(ix, _)| ix)
        .skip(1)
        .chain([text.len()])
        .enumerate()
        .take_while(|&(i, ix)| i == 0 || x_for_index(ix) + ellipsis <= width)
        .last()
        .map_or(0, |(_, ix)| ix)
}

/// A mark without a width that makes the line it starts run right to left,
/// whatever its letters: the full stop of "Saved." is then on its left.
const RIGHT_TO_LEFT: &str = "\u{200f}";

/// Whether `text` is drawn alike in a line that runs either way: one run of
/// left-to-right letters, which spaces, digits and signs inside it join.
fn runs_one_way(text: &str) -> bool {
    let letter = |c: Option<char>| c.is_some_and(char::is_alphabetic);
    let mut chars = text.chars();
    let first = chars.next();
    letter(first) && letter(chars.next_back().or(first)) && !runs_right_to_left(text)
}

/// [`RIGHT_TO_LEFT`]'s counterpart.
const LEFT_TO_RIGHT: &str = "\u{200e}";

/// The marks that stand for what of `text` comes before and after `row` when
/// it is shaped on its own: each the direction of the nearest letter there.
/// The browser orders a paragraph before it breaks it into lines, so a full
/// stop between two sentences stays after the first where that ends a line.
pub(super) fn letters_around(text: &str, row: &Range<usize>) -> [&'static str; 2] {
    let mark = |letter: Option<char>| match letter {
        Some(letter) if !runs_right_to_left(letter.encode_utf8(&mut [0; 4])) => LEFT_TO_RIGHT,
        _ => "",
    };
    [
        mark(text[..row.start].chars().rfind(|c| c.is_alphabetic())),
        mark(text[row.end..].chars().find(|c| c.is_alphabetic())),
    ]
}

/// `line` as it is where lines run right to left, [between](letters_around)
/// the text `around` it. `shape` shapes a text as `line` was.
pub(super) fn right_to_left(
    line: ShapedLine,
    [before, after]: [&str; 2],
    shape: impl FnOnce(SharedString) -> ShapedLine,
) -> ShapedLine {
    if line.text.is_empty() || runs_one_way(&line.text) {
        return line;
    }
    // The spaces that end a line always run its way, whatever comes next.
    let (shown, spaces) = line.text.split_at(line.text.trim_end().len());
    let marked = in_visual_order(shape(
        format!("{RIGHT_TO_LEFT}{before}{shown}{after}{spaces}").into(),
    ));
    // Without the marks, which few fonts have: the one they come from must
    // not move the line's baseline.
    let start = RIGHT_TO_LEFT.len() + before.len();
    with_glyphs(&line, marked.width(), &marked, |glyph| {
        let index = glyph.index.checked_sub(start)?;
        let index = if index < shown.len() {
            index
        } else {
            index
                .checked_sub(after.len())
                .filter(|index| *index >= shown.len())?
        };
        Some(ShapedGlyph {
            index,
            ..glyph.clone()
        })
    })
}

/// Puts a row's `items` in the order they are seen in, from left to right
/// (rule L2 of the Unicode Bidirectional Algorithm): each run of items at a
/// level or deeper turns around, from the deepest level.
pub(super) fn put_in_order<T>(items: &mut [T], level: impl Fn(&T) -> Level) {
    let deepest = items.iter().map(|item| level(item).number()).max();
    for depth in (1..=deepest.unwrap_or(0)).rev() {
        let turns = |item: &T| level(item).number() >= depth;
        for run in items.chunk_by_mut(|a, b| turns(a) == turns(b)) {
            if turns(&run[0]) {
                run.reverse();
            }
        }
    }
}

/// Whether `c` only tells the direction of what is around it.
fn is_direction_mark(c: char) -> bool {
    matches!(c, '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// `line`, which runs right to left, with its characters in order. GPUI
/// misplaces those of a right-to-left word that come from different fonts: a
/// full stop, which the page's font has, goes before a Hebrew word, which it
/// lacks.
fn in_visual_order(line: ShapedLine) -> ShapedLine {
    // Each character's glyphs, which are several where marks go on a letter.
    let mut characters: BTreeMap<usize, Vec<(FontId, ShapedGlyph)>> = BTreeMap::new();
    for run in &line.runs {
        for glyph in run.glyphs.iter() {
            // A mark, which draws nothing, is where the letter beside it is.
            if !line.text[glyph.index..].starts_with(is_direction_mark) {
                let glyphs = characters.entry(glyph.index).or_default();
                glyphs.push((run.font_id, glyph.clone()));
            }
        }
    }
    let left = |glyphs: &[(FontId, ShapedGlyph)]| {
        let lefts = glyphs.iter().map(|(_, glyph)| glyph.position.x);
        lefts.fold(Pixels::MAX, Pixels::min)
    };
    let mut lefts: Vec<(usize, Pixels)> = characters
        .iter()
        .map(|(index, glyphs)| (*index, left(glyphs)))
        .collect();
    let levels = BidiInfo::new(&line.text, Some(Level::rtl())).levels;
    let mut order: Vec<usize> = characters.keys().copied().collect();
    put_in_order(&mut order, |index| levels[*index]);
    lefts.sort_by_key(|(_, x)| *x);
    if lefts
        .iter()
        .map(|(index, _)| *index)
        .eq(order.iter().copied())
    {
        return line;
    }
    let ends = lefts.iter().skip(1).map(|(_, x)| *x).chain([line.width()]);
    let places: HashMap<usize, (Pixels, Pixels)> = lefts
        .iter()
        .zip(ends)
        .map(|((index, x), end)| (*index, (*x, end - *x)))
        .collect();
    let mut runs: Vec<(FontId, Vec<ShapedGlyph>)> = Vec::new();
    let mut x = px(0.0);
    for index in order {
        let (from, width) = places[&index];
        for (font_id, mut glyph) in characters.remove(&index).into_iter().flatten() {
            glyph.position.x += x - from;
            match runs.last_mut() {
                Some((font, glyphs)) if *font == font_id => glyphs.push(glyph),
                _ => runs.push((font_id, vec![glyph])),
            }
        }
        x += width;
    }
    let mut drawn = line.clone();
    *drawn = Arc::new(LineLayout {
        font_size: line.font_size,
        width: line.width(),
        ascent: line.ascent,
        descent: line.descent,
        runs: runs
            .into_iter()
            .map(|(font_id, glyphs)| ShapedRun {
                font_id,
                glyphs: ShapedGlyphs::from_vec(glyphs),
            })
            .collect(),
        len: line.len(),
    });
    drawn
}

/// `line` drawn `width` wide with the glyphs `keep` makes of those of `of`.
fn with_glyphs(
    line: &ShapedLine,
    width: Pixels,
    of: &ShapedLine,
    keep: impl Fn(&ShapedGlyph) -> Option<ShapedGlyph>,
) -> ShapedLine {
    let runs = of
        .runs
        .iter()
        .map(|run| ShapedRun {
            font_id: run.font_id,
            glyphs: ShapedGlyphs::from_vec(run.glyphs.iter().filter_map(&keep).collect()),
        })
        .collect();
    let mut drawn = line.clone();
    *drawn = Arc::new(LineLayout {
        font_size: line.font_size,
        width,
        ascent: line.ascent,
        descent: line.descent,
        runs,
        len: line.len(),
    });
    drawn
}

/// Where each character of `line` starts, from its left.
fn starts(line: &ShapedLine) -> Vec<Pixels> {
    let mut starts: Vec<(Pixels, usize)> = line
        .runs
        .iter()
        .flat_map(|run| run.glyphs.iter())
        .map(|glyph| (glyph.position.x, glyph.index))
        .collect();
    starts.sort_by_key(|(x, _)| *x);
    starts.dedup_by_key(|(_, index)| *index);
    starts.into_iter().map(|(x, _)| x).collect()
}

/// Where a right-to-left line cut to `width` now starts, from its left:
/// [`cut`] from the other side. `starts` are its characters'.
fn cut_left(starts: &[Pixels], line: Pixels, width: Pixels, ellipsis: Pixels) -> Pixels {
    starts
        .iter()
        .copied()
        .find(|x| line - *x + ellipsis <= width)
        .or(starts.last().copied())
        .unwrap_or(Pixels::ZERO)
}

/// What `line` shows from `left` on.
fn from_left(line: &ShapedLine, left: Pixels) -> ShapedLine {
    with_glyphs(line, line.width() - left, line, |glyph| {
        (glyph.position.x >= left).then(|| ShapedGlyph {
            position: point(glyph.position.x - left, glyph.position.y),
            ..glyph.clone()
        })
    })
}

/// A line cut short, and the ellipsis after it: on its left where the line
/// runs right to left. The two are shaped apart, as in Chrome: the letters
/// keep the shapes they have in the whole text, which in a connected script
/// differ at the end of a word.
pub(super) struct CutLine {
    line: ShapedLine,
    /// The width of the line before the cut.
    whole: Pixels,
    ellipsis: ShapedLine,
    rtl: bool,
}

impl CutLine {
    pub(super) fn new(whole: &ShapedLine, end: usize, ellipsis: ShapedLine) -> Self {
        Self {
            line: whole.split_at(end).0,
            whole: whole.width(),
            ellipsis,
            rtl: false,
        }
    }

    /// The right-to-left line `whole`, cut where it is wider than `width`.
    pub(super) fn right_to_left(
        whole: &ShapedLine,
        width: Option<Pixels>,
        ellipsis: ShapedLine,
    ) -> Self {
        let line = match width {
            Some(width) if whole.width() + ellipsis.width() > width => {
                let left = cut_left(&starts(whole), whole.width(), width, ellipsis.width());
                from_left(whole, left)
            }
            _ => whole.clone(),
        };
        Self {
            line,
            whole: whole.width(),
            ellipsis,
            rtl: true,
        }
    }

    pub(super) fn width(&self) -> Pixels {
        self.line.width() + self.ellipsis.width()
    }

    pub(super) fn paint(
        &self,
        mut origin: Point<Pixels>,
        line_height: Pixels,
        align: TextAlign,
        width: Pixels,
        window: &mut Window,
        cx: &mut App,
    ) {
        origin.x += self.left(align, width);
        let ellipsis = if self.rtl {
            -self.ellipsis.width()
        } else {
            self.line.width()
        };
        for (line, x) in [(&self.line, Pixels::ZERO), (&self.ellipsis, ellipsis)] {
            let origin = point(origin.x + x, origin.y);
            _ = line.paint(origin, line_height, TextAlign::Left, None, window, cx);
        }
    }

    /// Where its text starts in a box `width` wide: Chrome aligns the line,
    /// then cuts it, and the ellipsis may end past the box.
    fn left(&self, align: TextAlign, width: Pixels) -> Pixels {
        let left = aligned(align, self.whole, width);
        if self.rtl {
            left + self.whole - self.line.width()
        } else {
            left
        }
    }

    /// The text beside the ellipsis, in a box `width` wide.
    pub(super) fn shown(&self, font_id: FontId, align: TextAlign, width: Pixels) -> ShownLine {
        let left = self.left(align, width);
        ShownLine::new(&self.line, font_id, left, self.line.width())
    }
}

/// Which fonts kern a letter beside a space, by font.
#[derive(Default)]
struct SpaceKerning(HashMap<FontId, bool>);

impl Global for SpaceKerning {}

/// Whether to shape text in the font of `run` with no-break spaces for its
/// spaces ([`with_joined_words`]) to keep its kerning across them. GPUI's
/// text system on Linux and the web shapes each word on its own, where
/// Chrome, macOS and Windows shape the line. Only a font whose two spaces are
/// one glyph draws the same line either way.
pub(super) fn joins_words(run: &TextRun, window: &Window, cx: &mut App) -> bool {
    if cfg!(any(
        target_os = "macos",
        target_os = "ios",
        target_os = "windows"
    )) {
        return false;
    }
    let font_id = window.text_system().resolve_font(&run.font);
    if let Some(joins) = cx
        .try_global::<SpaceKerning>()
        .and_then(|fonts| fonts.0.get(&font_id))
    {
        return *joins;
    }
    // In hundredths of an em.
    let shape = |text: &str| {
        let run = TextRun {
            len: text.len(),
            ..run.clone()
        };
        let text = text.to_owned().into();
        window
            .text_system()
            .shape_line(text, px(100.0), &[run], None)
    };
    let glyph = |text: &str| {
        let line = shape(text);
        let run = line.runs.first()?;
        Some((run.font_id, run.glyphs.iter().next()?.id))
    };
    let space = glyph(" ");
    let joins = space.is_some() && space == glyph("\u{a0}") && {
        let space = shape("\u{a0}").width();
        ('!'..='~').any(|c| {
            let apart = shape(&c.to_string()).width() + space;
            [format!("{c}\u{a0}"), format!("\u{a0}{c}")]
                .iter()
                .any(|pair| (shape(pair).width() - apart).abs() > px(0.5))
        })
    };
    cx.default_global::<SpaceKerning>().0.insert(font_id, joins);
    joins
}

/// `text` with no-break spaces for its spaces, which GPUI shapes as one word.
pub(super) fn with_joined_words(text: &str) -> SharedString {
    text.replace(' ', "\u{a0}").into()
}

/// Where the byte `index` of `text` is in it [`with_joined_words`], whose
/// spaces take a byte more.
pub(super) fn joined_index(text: &str, index: usize) -> usize {
    index + text[..index].matches(' ').count()
}

/// How wide `text` is on one line in the font of `run`, its words joined
/// where [`TruncatedLine`] and `WrappedText` join them.
pub(super) fn line_width(
    text: &SharedString,
    run: TextRun,
    font_size: Pixels,
    window: &Window,
    cx: &mut App,
) -> Pixels {
    let text = if text.contains(' ') && joins_words(&run, window, cx) {
        with_joined_words(text)
    } else {
        text.clone()
    };
    let run = TextRun {
        len: text.len(),
        ..run
    };
    window
        .text_system()
        .shape_line(text, font_size, &[run], None)
        .width()
}

fn shape(text: SharedString, window: &mut Window) -> (ShapedLine, Pixels) {
    let style = window.text_style();
    let rem = window.rem_size();
    let run = style.to_run(text.len());
    let font_size = style.font_size.to_pixels(rem);
    let line = window
        .text_system()
        .shape_line(text, font_size, &[run], None);
    // As a text element's lines: snapped to device pixels, not rounded to
    // whole ones.
    let line_height = style.line_height.to_pixels(font_size.into(), rem);
    (line, window.pixel_snap(line_height))
}

/// The style of a line `height` tall, which is whole device pixels, and
/// exactly `width` wide. GPUI rounds the lengths in a style and the sizes it
/// measures to device pixels, but not a width that follows from a height.
pub(super) fn exact_width(width: Pixels, height: Pixels) -> Style {
    let mut style = Style::default();
    if width > Pixels::ZERO && height > Pixels::ZERO {
        style.size.height = height.into();
        style.aspect_ratio = Some(width / height);
    }
    style
}

/// A [`TruncatedLine`]'s line, and the widths layout gave it, each with the
/// width it took: layout then rounds the one it settles on to device pixels,
/// where Chrome cuts the line to the exact one.
pub(crate) struct TruncatedLayout {
    line: ShapedLine,
    line_height: Pixels,
    rtl: bool,
    given: Rc<RefCell<Vec<(Pixels, Pixels)>>>,
}

impl TruncatedLayout {
    /// The exact width behind `painted`, or `painted` where layout did not
    /// measure the line for it.
    fn width(&self, painted: Pixels, scale: f32) -> Pixels {
        let off = |taken: Pixels| (taken - painted).abs();
        self.given
            .borrow()
            .iter()
            .rev()
            .filter(|(taken, _)| off(*taken) < px(1.0 / scale))
            .min_by_key(|(taken, _)| off(*taken))
            .map_or(painted, |(_, given)| *given)
    }

    /// Whether the line is too wide for `width`: Chrome lets text exceed its
    /// box by one layout unit.
    fn is_cut(&self, width: Pixels, window: &Window) -> bool {
        let scale = window.scale_factor();
        self.line.width() > layout_width(width, scale) + layout_unit(scale)
    }
}

impl Element for TruncatedLine {
    type RequestLayoutState = TruncatedLayout;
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
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.full_text.request_layout(&self.text, window, cx);
        let joined =
            self.text.contains(' ') && joins_words(&window.text_style().to_run(0), window, cx);
        let text = if joined {
            with_joined_words(&self.text)
        } else {
            self.text.clone()
        };
        let page_rtl = mirror::is_rtl();
        let rtl = page_rtl && (!self.own_direction || runs_right_to_left(&self.text));
        let (mut line, line_height) = shape(text, window);
        if rtl {
            line = right_to_left(line, [""; 2], |text| shape(text, window).0);
        }
        // At most as wide as the room given, so a flex item that may shrink
        // is cut rather than overflowing.
        let width = layout_width(line.width(), window.scale_factor());
        let given = Rc::<RefCell<Vec<_>>>::default();
        let measured = given.clone();
        let mut style = exact_width(width, line_height);
        // With a height of its own, so the ratio does not take one from the
        // width and flatten a cut line.
        style.max_size = size(relative(1.0).into(), line_height.into());
        // Across its box, where the text's alignment places it.
        let start = if page_rtl {
            TextAlign::Right
        } else {
            TextAlign::Left
        };
        if window.text_style().text_align != start {
            style.aspect_ratio = None;
            style.size = size(relative(1.0).into(), line_height.into());
        }
        let layout = window.request_measured_layout(style, move |known, available, _, _| {
            let room = known.width.unwrap_or(match available.width {
                AvailableSpace::Definite(room) => room,
                _ => width,
            });
            let taken = known.width.unwrap_or(width.min(room));
            measured.borrow_mut().push((taken, room));
            size(taken, known.height.unwrap_or(line_height))
        });
        let state = TruncatedLayout {
            line,
            line_height,
            rtl,
            given,
        };
        (layout, state)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        state: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<CutText> {
        let is_cut = |window: &mut Window| {
            state.is_cut(
                state.width(bounds.size.width, window.scale_factor()),
                window,
            )
        };
        self.full_text
            .prepaint(&self.text, is_cut, bounds, window, cx)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        state: &mut Self::RequestLayoutState,
        cut_text: &mut Option<CutText>,
        window: &mut Window,
        cx: &mut App,
    ) {
        if !self.said_elsewhere {
            drew(&self.text);
        }
        if let Some(cut) = cut_text {
            cut.paint(window);
        }
        let scale = window.scale_factor();
        let width = state.width(bounds.size.width, scale);
        let (line, line_height) = (&state.line, &state.line_height);
        let mut origin = bounds.origin;
        let cut_line = state.is_cut(width, window).then(|| {
            let (ellipsis, _) = shape(ELLIPSIS.into(), window);
            if state.rtl {
                return CutLine::right_to_left(line, Some(width), ellipsis);
            }
            let end = cut(&line.text, width, ellipsis.width(), |ix| {
                line.x_for_index(ix)
            });
            CutLine::new(line, end, ellipsis)
        });
        // Text too wide for its box starts at its left, or at its right
        // where it runs right to left.
        let start = if state.rtl {
            TextAlign::Right
        } else {
            TextAlign::Left
        };
        let left = match &cut_line {
            Some(_) => Pixels::ZERO,
            None => aligned(window.text_style().text_align, line.width(), width),
        };
        let decoration = self
            .decoration
            .as_ref()
            .filter(|decoration| decoration.is_shown(window))
            .map(|decoration| {
                let font_id = window
                    .text_system()
                    .resolve_font(&window.text_style().font());
                let shown = match &cut_line {
                    Some(cut) => cut.shown(font_id, start, width),
                    None => {
                        let width = self.shown_width(line, state.rtl);
                        let of = if state.rtl {
                            ShownLine::right_to_left
                        } else {
                            ShownLine::new
                        };
                        of(line, font_id, left, width)
                    }
                };
                (decoration.line, shown)
            });
        let decorate = |of, window: &mut Window, cx: &mut App| {
            if let Some((line, shown)) = &decoration
                && *line == of
            {
                paint_decoration(std::slice::from_ref(shown), bounds, of, window, cx);
            }
        };
        decorate(DecorationLine::Underline, window, cx);
        origin.x += left;
        match &cut_line {
            Some(cut) => cut.paint(origin, *line_height, start, width, window, cx),
            None => _ = line.paint(origin, *line_height, TextAlign::Left, None, window, cx),
        }
        decorate(DecorationLine::LineThrough, window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cut_keeps_spaces_and_punctuation() {
        // Each character 10px wide, an ellipsis 10px.
        let x = |ix: usize| px(ix as f32 * 10.0);
        assert_eq!(cut("Hello, world", px(70.0), px(10.0), x), 6, "\"Hello,\"");
        assert_eq!(cut("Hello, world", px(80.0), px(10.0), x), 7, "\"Hello, \"");
        assert_eq!(cut("Hello", px(5.0), px(10.0), x), 1, "\"H\", as Chrome");
        assert_eq!(cut("", px(5.0), px(10.0), x), 0);
    }

    #[test]
    fn a_line_that_ends_in_letters_runs_one_way() {
        for text in ["Save", "a", "Page 2 of 5, more", "né à Nîmes"] {
            assert!(runs_one_way(text), "{text}");
        }
        for text in [
            "Saved.", "2 pages", "Page 2", "(a)", "…", "", "a ש b", "שלום",
        ] {
            assert!(!runs_one_way(text), "{text}");
        }
    }

    #[test]
    fn a_row_of_both_directions_is_put_in_order() {
        // "abc" right to left, "12" inside it.
        let level = |deep: &(char, u8)| Level::new(deep.1).unwrap();
        let mut row = [('a', 1), ('1', 2), ('2', 2), ('b', 1), ('c', 1)];
        put_in_order(&mut row, level);
        assert_eq!(row.map(|(c, _)| c), ['c', 'b', '1', '2', 'a']);
        let mut row = [('x', 0), ('a', 1), ('b', 1), ('y', 0)];
        put_in_order(&mut row, level);
        assert_eq!(row.map(|(c, _)| c), ['x', 'b', 'a', 'y']);
    }

    #[test]
    fn a_line_is_ordered_by_the_paragraph_around_it() {
        let text = "In one place. Then \u{5e9}\u{5dc}\u{5d5}\u{5dd}.";
        let around = |row: Range<usize>| letters_around(text, &row);
        assert_eq!(around(0..13), ["", LEFT_TO_RIGHT], "the first sentence");
        assert_eq!(around(14..18), [LEFT_TO_RIGHT, ""], "before Hebrew");
        assert_eq!(around(0..text.len()), ["", ""]);
    }

    #[test]
    fn a_right_to_left_line_is_cut_on_its_left() {
        // Five characters 10px wide each, an ellipsis 10px.
        let starts: Vec<_> = (0..5_u8).map(|n| px(f32::from(n) * 10.0)).collect();
        let left = |width| cut_left(&starts, px(50.0), px(width), px(10.0));
        assert_eq!(left(40.0), px(20.0), "three characters and the ellipsis");
        assert_eq!(left(39.0), px(30.0));
        assert_eq!(left(5.0), px(40.0), "always a character");
        assert_eq!(cut_left(&[], px(0.0), px(5.0), px(10.0)), px(0.0));
    }

    #[test]
    fn the_cut_keeps_whole_characters() {
        // "é" as e + combining acute is one character of two code points.
        let text = "ae\u{301}b";
        let x = |ix: usize| px(ix as f32 * 10.0);
        assert_eq!(cut(text, px(30.0), px(10.0), x), 1);
        assert_eq!(cut(text, px(50.0), px(10.0), x), 4);
    }
}
