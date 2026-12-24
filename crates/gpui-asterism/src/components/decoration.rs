//! A text's solid underline or line-through, drawn as Chrome draws it.

use std::rc::Rc;

use gpui::{
    App, Bounds, Font, FontId, GlyphId, Hsla, Pixels, Point, ShapedLine, TextAlign, Window, point,
    px,
};

use super::{chrome_line::ChromeLine, skip_ink::Outlines};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DecorationLine {
    Underline,
    LineThrough,
}

/// A line a text element draws with its text, while `shown` holds when it
/// paints.
#[derive(Clone)]
pub(crate) struct Decoration {
    pub(crate) line: DecorationLine,
    shown: Rc<dyn Fn(&Window) -> bool>,
}

impl Decoration {
    pub(crate) fn new(line: DecorationLine) -> Self {
        Self::when(line, |_| true)
    }

    pub(crate) fn when(line: DecorationLine, shown: impl Fn(&Window) -> bool + 'static) -> Self {
        Self {
            line,
            shown: Rc::new(shown),
        }
    }

    pub(crate) fn is_shown(&self, window: &Window) -> bool {
        (self.shown)(window)
    }
}

/// A line of a text as it is drawn, without the spaces or the ellipsis it
/// ends with, which Chrome does not underline.
pub(crate) struct ShownLine {
    /// From the left of the text's box.
    pub(crate) left: Pixels,
    pub(crate) width: Pixels,
    /// The glyphs of the text's own font, not those a fallback draws, and
    /// where each is from the line's left.
    pub(crate) glyphs: Vec<(GlyphId, Pixels)>,
}

impl ShownLine {
    /// The first `width` of `line`, drawn `left` into the text's box.
    pub(crate) fn new(line: &ShapedLine, font_id: FontId, left: Pixels, width: Pixels) -> Self {
        Self {
            left,
            width,
            glyphs: line
                .runs
                .iter()
                .filter(|run| run.font_id == font_id)
                .flat_map(|run| run.glyphs.iter())
                .map(|glyph| (glyph.id, glyph.position.x))
                .collect(),
        }
    }

    /// The last `width` of `line`, drawn `left` into the text's box: the
    /// spaces a right-to-left line ends with are on its left.
    pub(crate) fn right_to_left(
        line: &ShapedLine,
        font_id: FontId,
        left: Pixels,
        width: Pixels,
    ) -> Self {
        let spaces = line.width() - width;
        let mut shown = Self::new(line, font_id, left + spaces, width);
        for (_, x) in &mut shown.glyphs {
            *x -= spaces;
        }
        shown
    }
}

/// Where a line `width` wide starts in a box `room` wide.
pub(crate) fn aligned(align: TextAlign, width: Pixels, room: Pixels) -> Pixels {
    match align {
        TextAlign::Left => Pixels::ZERO,
        TextAlign::Center => (room - width) / 2.0,
        TextAlign::Right => room - width,
    }
}

/// How Chrome on Linux draws a decoration in a font: `text-decoration-thickness:
/// auto` is a tenth of the font size, `text-underline-offset: auto` puts an
/// underline that thickness's half (at least a pixel) below the baseline
/// (`ComputeUnderlineOffsetAuto` in Blink's text_decoration_offset.cc), a
/// line-through is centered two thirds of the font's rounded ascent below
/// the text's top (`SetLineThroughLineData` in text_decoration_info.cc), and
/// the rect is snapped to whole pixels with its thickness rounded down
/// (`SnapYAxis` in decoration_line_painter.cc), all in device pixels. An
/// underline stops its own thickness short of a letter that reaches into it
/// by more than half a pixel (`ClipDecorationLine` in text_painter.cc).
pub(crate) struct Stroke {
    font_size: Pixels,
    /// In device pixels, as is `offset`, from the baseline down to its top.
    thickness: f32,
    offset: f32,
    outlines: Option<Outlines>,
}

impl Stroke {
    /// One across letters of `font`, `font_size` tall. `ascent` is its
    /// element's font's, as Chrome rounds it.
    pub(crate) fn new(
        decoration: DecorationLine,
        font: &Font,
        font_size: Pixels,
        ascent: f32,
        window: &Window,
        cx: &mut App,
    ) -> Self {
        let scale = window.scale_factor();
        let thickness = (f32::from(font_size) * scale / 10.0).max(1.0);
        let (offset, outlines) = match decoration {
            DecorationLine::Underline => (
                (thickness / 2.0).ceil().max(1.0),
                Outlines::of(font, window, cx),
            ),
            DecorationLine::LineThrough => (-ascent * scale / 3.0 - thickness / 2.0, None),
        };
        Self {
            font_size,
            thickness,
            offset,
            outlines,
        }
    }

    /// Paints it along `line`, whose text's box starts at `origin.x` and is
    /// `room` wide, with its baseline at `origin.y`.
    pub(crate) fn paint(
        &self,
        line: &ShownLine,
        origin: Point<Pixels>,
        room: Pixels,
        color: Hsla,
        window: &mut Window,
    ) {
        if line.width <= Pixels::ZERO {
            return;
        }
        let scale = window.scale_factor();
        let left = origin.x + line.left;
        let baseline = f32::from(origin.y) * scale;
        let gaps = self.outlines.as_ref().map_or_else(Vec::new, |outlines| {
            outlines.gaps(
                self.font_size,
                left,
                &line.glyphs,
                self.offset..self.offset + self.thickness,
                self.thickness,
                scale,
            )
        });
        // gpui_renderer_wgpu's shader applies a straight underline's alpha
        // twice (`fs_underline`), so it gets the square root.
        let color = Hsla {
            a: color.a.sqrt(),
            ..color
        };
        window.paint_underline_with_exclusions(
            point(left, px((baseline + self.offset + 0.5).floor() / scale)),
            line.width.min(room),
            &gpui::UnderlineStyle {
                thickness: px(self.thickness.floor() / scale),
                color: Some(color),
                wavy: false,
            },
            &gaps,
        );
    }
}

/// Paints the decoration of a text's `lines`, in `bounds` and the current
/// text style.
pub(crate) fn paint_decoration(
    lines: &[ShownLine],
    bounds: Bounds<Pixels>,
    decoration: DecorationLine,
    window: &mut Window,
    cx: &mut App,
) {
    let style = window.text_style();
    let rem = window.rem_size();
    let font_size = style.font_size.to_pixels(rem);
    // Unrounded, as Chrome lays the lines out; GPUI's
    // `line_height_in_pixels` rounds to a whole pixel.
    let line_height = f32::from(style.line_height.to_pixels(style.font_size, rem));
    let font = style.font();
    let chrome = ChromeLine::of(&font, font_size, line_height, window);
    let stroke = Stroke::new(decoration, &font, font_size, chrome.ascent, window, cx);
    for (row, line) in lines.iter().enumerate() {
        let baseline = bounds.top() + px(row as f32 * line_height + chrome.baseline);
        let origin = point(bounds.left(), baseline);
        stroke.paint(line, origin, bounds.size.width, style.color, window);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_starts_where_its_alignment_puts_it() {
        let (width, room) = (px(60.0), px(100.0));
        assert_eq!(aligned(TextAlign::Left, width, room), px(0.0));
        assert_eq!(aligned(TextAlign::Center, width, room), px(20.0));
        assert_eq!(aligned(TextAlign::Right, width, room), px(40.0));
    }
}
