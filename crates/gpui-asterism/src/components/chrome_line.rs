//! Where Chrome places a line of text, for what is drawn against it: a
//! decoration, an inline element's box, a trim.

use asterism_tokens::TypeStyle;
use gpui::{Font, FontWeight, Pixels, Window, px};

use crate::theme::is_bundled;

/// A line's baseline below its top, and its font's ascent and descent about
/// it, in CSS pixels, as Chrome lays them out on Linux.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ChromeLine {
    pub baseline: f32,
    pub ascent: f32,
    pub descent: f32,
}

impl ChromeLine {
    pub(super) fn of(font: &Font, font_size: Pixels, line_height: f32, window: &Window) -> Self {
        let text_system = window.text_system();
        let font_id = text_system.resolve_font(font);
        Self::new(
            line_height,
            f32::from(text_system.ascent(font_id, font_size)),
            f32::from(text_system.descent(font_id, font_size)).abs(),
            window.scale_factor(),
            is_bundled(&font.family),
        )
    }

    /// A line of the inherited font in `style`.
    pub(super) fn inherited(style: &TypeStyle, window: &Window) -> Self {
        let mut font = window.text_style().font();
        font.weight = FontWeight(style.weight);
        Self::of(&font, px(style.size), style.line_height(), window)
    }

    /// Chrome lays text out in device pixels: it rounds the ascent and
    /// descent to whole ones, cuts the line height to its 1/64px layout unit
    /// and puts the rounded-down half of the leading on top. For an installed
    /// font it also moves a pixel from the ascent to a descent that rounded
    /// down (`FontMetrics::AscentDescentWithHacks` in Blink), but not for a
    /// `web_font`, as the bundled ones are in Astryx.
    fn new(line_height: f32, ascent: f32, descent: f32, scale: f32, web_font: bool) -> Self {
        // Products such as `1.05 * 25.0` fall a hair short of their half.
        let round = |v: f32| (v + 1e-3).round();
        let exact_descent = descent * scale;
        let (mut ascent, mut descent) = (round(ascent * scale), round(exact_descent));
        if !web_font && descent < exact_descent && ascent >= 1.0 {
            ascent -= 1.0;
            descent += 1.0;
        }
        let line_height = (line_height * scale * 64.0 + 1e-3).floor() / 64.0;
        let baseline = ((line_height - ascent - descent) / 2.0).floor() + ascent;
        Self {
            baseline: baseline / scale,
            ascent: ascent / scale,
            descent: descent / scale,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(line_height: f32, font: [f32; 3], scale: f32, web_font: bool) -> [f32; 3] {
        let [ascent, descent, size] = font;
        let line = ChromeLine::new(line_height, ascent * size, descent * size, scale, web_font);
        [line.baseline, line.ascent, line.descent]
    }

    // Each line as Chrome 2x (`--force-device-scale-factor=2`) lays it out.
    #[test]
    fn lines_follow_chrome_in_device_pixels() {
        let figtree = |size| [0.95, 0.25, size];
        assert_eq!(
            line(24.0006, figtree(17.0), 2.0, true),
            [17.5, 16.0, 4.5],
            "a descent of 8.5 device pixels rounds up"
        );
        assert_eq!(
            line(35.9991, [1.0, 0.26, 27.0], 2.0, true),
            [27.5, 27.0, 7.0],
            "a line just short of 72 device pixels has 1px of leading on top"
        );
        assert_eq!(
            line(28.0, [1.0, 0.42, 20.0], 2.0, true),
            [19.5, 20.0, 8.5],
            "a font taller than its line rises above it"
        );
    }

    #[test]
    fn an_installed_fonts_descent_takes_the_pixel_it_lost() {
        let liberation = |size| [0.905_273_44, 0.211_914_06, size];
        assert_eq!(
            line(20.0004, liberation(14.0), 1.0, false),
            [15.0, 13.0, 3.0]
        );
        assert_eq!(line(24.0, liberation(16.0), 1.0, false), [16.0, 13.0, 4.0]);
        assert_eq!(line(24.0, liberation(16.0), 1.0, true), [17.0, 14.0, 3.0]);
        assert_eq!(
            line(24.0006, liberation(17.0), 2.0, false),
            [17.5, 15.0, 4.0]
        );
    }
}
