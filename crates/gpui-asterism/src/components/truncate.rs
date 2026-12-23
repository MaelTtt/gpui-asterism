//! One line of text cut with an ellipsis where Chrome cuts it.

use gpui::{
    App, AvailableSpace, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, LayoutId,
    Pixels, ShapedLine, SharedString, Style, TextAlign, Window, px, size,
};
use unicode_segmentation::UnicodeSegmentation as _;

const ELLIPSIS: &str = "\u{2026}";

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
    TruncatedLine { text }
}

pub(crate) struct TruncatedLine {
    text: SharedString,
}

/// Where a line cut to `width` ends: the last character boundary at which
/// the text so far (`x_for_index`) and the ellipsis fit. Chrome keeps the
/// first character even when the ellipsis then overflows (and is clipped),
/// so the cut is never before it.
fn cut(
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

impl Element for TruncatedLine {
    type RequestLayoutState = (ShapedLine, Pixels);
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
        _: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let (line, line_height) = shape(self.text.clone(), window);
        // As a text element does: rounded up to a whole pixel, and at most
        // as wide as the room given, so a flex item that may shrink is cut
        // rather than overflowing.
        let width = line.width().ceil();
        let layout =
            window.request_measured_layout(Style::default(), move |known, available, _, _| {
                let room = match available.width {
                    AvailableSpace::Definite(room) => width.min(room),
                    _ => width,
                };
                size(
                    known.width.unwrap_or(room),
                    known.height.unwrap_or(line_height),
                )
            });
        (layout, (line, line_height))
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
        (line, line_height): &mut Self::RequestLayoutState,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        // Layout rounds to device pixels; a line that measured as fitting
        // still fits.
        let fits = line.width() <= bounds.size.width + px(0.5 / window.scale_factor());
        let line = if fits {
            line.clone()
        } else {
            let (ellipsis, _) = shape(ELLIPSIS.into(), window);
            let end = cut(&self.text, bounds.size.width, ellipsis.width(), |ix| {
                line.x_for_index(ix)
            });
            shape(format!("{}{ELLIPSIS}", &self.text[..end]).into(), window).0
        };
        _ = line.paint(
            bounds.origin,
            *line_height,
            TextAlign::Left,
            None,
            window,
            cx,
        );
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
