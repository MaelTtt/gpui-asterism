//! One line of text cut with an ellipsis where Chrome cuts it.

use std::{cell::RefCell, collections::HashMap, rc::Rc};

use gpui::{
    App, AvailableSpace, Bounds, Element, ElementId, FontId, Global, GlobalElementId,
    InspectorElementId, LayoutId, Pixels, Point, ShapedLine, SharedString, Style, TextAlign,
    TextRun, Window, px, relative, size,
};
use unicode_segmentation::UnicodeSegmentation as _;

use super::{
    decoration::{Decoration, DecorationLine, ShownLine, aligned, paint_decoration},
    wrapped_text::{layout_unit, layout_width},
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
        decoration: None,
    }
}

pub(crate) struct TruncatedLine {
    text: SharedString,
    decoration: Option<Decoration>,
}

impl TruncatedLine {
    pub(crate) fn decoration(mut self, decoration: Option<Decoration>) -> Self {
        self.decoration = decoration;
        self
    }

    /// Where the text drawn as `line` ends, before the spaces it ends with.
    fn shown_width(&self, line: &ShapedLine) -> Pixels {
        // Each is as many bytes in `line` as one of the spaces drawn.
        let spaces = self.text.len() - self.text.trim_end_matches(' ').len();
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

/// A line cut short, and the ellipsis after it. The two are shaped apart, as
/// in Chrome: the letters keep the shapes they have in the whole text, which
/// in a connected script differ at the end of a word.
pub(super) struct CutLine {
    line: ShapedLine,
    /// The width of the line before the cut.
    whole: Pixels,
    ellipsis: ShapedLine,
}

impl CutLine {
    pub(super) fn new(whole: &ShapedLine, end: usize, ellipsis: ShapedLine) -> Self {
        Self {
            line: whole.split_at(end).0,
            whole: whole.width(),
            ellipsis,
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
        for line in [&self.line, &self.ellipsis] {
            _ = line.paint(origin, line_height, TextAlign::Left, None, window, cx);
            origin.x += line.width();
        }
    }

    /// Where it starts in a box `width` wide: Chrome aligns the line, then
    /// cuts it, and the ellipsis may end past the box.
    fn left(&self, align: TextAlign, width: Pixels) -> Pixels {
        aligned(align, self.whole, width)
    }

    /// The text before the ellipsis, in a box `width` wide.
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
}

impl Element for TruncatedLine {
    type RequestLayoutState = TruncatedLayout;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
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
        let joined =
            self.text.contains(' ') && joins_words(&window.text_style().to_run(0), window, cx);
        let text = if joined {
            with_joined_words(&self.text)
        } else {
            self.text.clone()
        };
        let (line, line_height) = shape(text, window);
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
        if window.text_style().text_align != TextAlign::Left {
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
            given,
        };
        (layout, state)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Self::RequestLayoutState,
        _: &mut Window,
        _: &mut App,
    ) {
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        state: &mut Self::RequestLayoutState,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let scale = window.scale_factor();
        let width = state.width(bounds.size.width, scale);
        let (line, line_height) = (&state.line, &state.line_height);
        let mut origin = bounds.origin;
        // Chrome lets text exceed its box by one layout unit.
        let cut_line =
            (line.width() > layout_width(width, scale) + layout_unit(scale)).then(|| {
                let (ellipsis, _) = shape(ELLIPSIS.into(), window);
                let end = cut(&line.text, width, ellipsis.width(), |ix| {
                    line.x_for_index(ix)
                });
                CutLine::new(line, end, ellipsis)
            });
        // Text too wide for its box starts at its left.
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
                    Some(cut) => cut.shown(font_id, TextAlign::Left, width),
                    None => ShownLine::new(line, font_id, left, self.shown_width(line)),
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
        let align = TextAlign::Left;
        match &cut_line {
            Some(cut) => cut.paint(origin, *line_height, align, width, window, cx),
            None => _ = line.paint(origin, *line_height, align, None, window, cx),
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
    fn the_cut_keeps_whole_characters() {
        // "é" as e + combining acute is one character of two code points.
        let text = "ae\u{301}b";
        let x = |ix: usize| px(ix as f32 * 10.0);
        assert_eq!(cut(text, px(30.0), px(10.0), x), 1);
        assert_eq!(cut(text, px(50.0), px(10.0), x), 4);
    }
}
