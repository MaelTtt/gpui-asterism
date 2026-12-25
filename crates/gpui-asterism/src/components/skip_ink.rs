//! The gaps CSS's `text-decoration-skip-ink: auto` leaves in an underline
//! around the letters that cross it.

use std::{borrow::Cow, cell::RefCell, collections::HashMap, ops::Range, rc::Rc};

use gpui::{App, Font, FontId, FontStyle, Global, GlyphId, Pixels, ScaledPixels, Window, px};
use skrifa::{
    FontRef, MetadataProvider, OutlineGlyph,
    attribute::Style,
    instance::{LocationRef, Size},
    outline::{DrawSettings, OutlinePen},
    raw::TableProvider,
};

/// The widest gap Chrome leaves on each side of a letter, in device pixels
/// (`kDecorationClipMaxDilation` in text_painter.cc).
const MAX_GAP: f32 = 13.0;

/// The outlines of the letters of a font, which GPUI does not give: they are
/// read again from the font's file.
#[derive(Clone)]
pub(crate) struct Outlines(Rc<FontFile>);

struct FontFile {
    data: Cow<'static, [u8]>,
    /// Of the font in a file that has several.
    index: u32,
}

/// The [`Outlines`] of the fonts underlined so far, or none where their file
/// was not found.
#[derive(Default)]
struct Known(HashMap<FontId, Option<Outlines>>);

impl Global for Known {}

impl Outlines {
    /// Those of the file GPUI draws `font` from: a bundled one, or on Linux
    /// an installed one. None for a font the app gives GPUI itself, or an
    /// installed one elsewhere; an underline then runs through every letter.
    pub(crate) fn of(font: &Font, window: &Window, cx: &mut App) -> Option<Self> {
        let font_id = window.text_system().resolve_font(font);
        if let Some(known) = cx
            .try_global::<Known>()
            .and_then(|known| known.0.get(&font_id))
        {
            return known.clone();
        }
        let drawn = |face: &FontRef<'_>| {
            draws_with(face, |c| {
                let advance = window.text_system().advance(font_id, px(1.0), c);
                advance.ok().map(|advance| advance.width.into())
            })
        };
        let outlines = nearest(bundled(font), font, drawn)
            .or_else(|| nearest(installed(font), font, drawn))
            .map(|file| Self(Rc::new(file)));
        cx.default_global::<Known>()
            .0
            .insert(font_id, outlines.clone());
        outlines
    }

    /// Where an underline `thickness` thick breaks off, across the window, for
    /// the `glyphs` of a line that starts at `left`: its thickness away on
    /// each side of a letter that reaches into `stroke`, the depths below the
    /// baseline it lies between, by more than half a pixel
    /// (`ClipDecorationLine` in Blink's text_painter.cc). `stroke` and
    /// `thickness` are in device pixels.
    pub(crate) fn gaps(
        &self,
        font_size: Pixels,
        left: Pixels,
        glyphs: &[(GlyphId, Pixels)],
        stroke: Range<f32>,
        thickness: f32,
        scale: f32,
    ) -> Vec<Range<ScaledPixels>> {
        let em = f32::from(font_size) * scale;
        let left = f32::from(left) * scale;
        let around = thickness.min(MAX_GAP);
        let glyphs: Vec<_> = glyphs
            .iter()
            .map(|&(glyph, x)| (glyph, x / font_size))
            .collect();
        self.ink_spans(&glyphs, (stroke.start + 0.5) / em..(stroke.end - 0.5) / em)
            .into_iter()
            .map(|ink| {
                // Chrome clips without antialiasing.
                let [start, end] = [ink.start * em - around, ink.end * em + around];
                ScaledPixels((left + start).round())..ScaledPixels((left + end).round())
            })
            .collect()
    }

    /// The spans that `glyphs` cover of a band below the baseline, in ems: a
    /// glyph is its number and its place on the line, and the band what is
    /// between two depths. One span for each glyph that crosses it, around
    /// all of what does, as in Skia (`calculate_path_gap` in SkGlyph.cpp).
    fn ink_spans(&self, glyphs: &[(GlyphId, f32)], band: Range<f32>) -> Vec<Range<f32>> {
        let Some(face) = self.0.face() else {
            return Vec::new();
        };
        let em = units_per_em(&face);
        let band = -band.end * em..-band.start * em;
        let outlines = face.outline_glyphs();
        glyphs
            .iter()
            .filter_map(|&(glyph, x)| {
                let outline = outlines.get(skrifa::GlyphId::new(glyph.0))?;
                let ink = ink_in(&outline, band.clone())?;
                Some(x + ink.start / em..x + ink.end / em)
            })
            .collect()
    }
}

thread_local! {
    /// The [`char_widths`] of the installed fonts asked for so far.
    static WIDTHS: RefCell<HashMap<Font, Option<(f32, f32)>>> = RefCell::default();
}

/// How wide the average character of an installed font is, in ems, and the
/// box that holds any of them, which GPUI does not tell. None where the file
/// it draws the font from is not found, as everywhere but on Linux.
pub(crate) fn char_widths(font: &Font, cx: &App) -> Option<(f32, f32)> {
    if let Some(known) = WIDTHS.with_borrow(|known| known.get(font).copied()) {
        return known;
    }
    let text = cx.text_system();
    let font_id = text.resolve_font(font);
    let drawn = |face: &FontRef<'_>| {
        draws_with(face, |c| {
            let advance = text.advance(font_id, px(1.0), c);
            advance.ok().map(|advance| advance.width.into())
        })
    };
    let widths = nearest(installed(font), font, drawn).and_then(|file| {
        let face = file.face()?;
        let (em, head) = (units_per_em(&face), face.head().ok()?);
        let average = f32::from(face.os2().ok()?.x_avg_char_width());
        let widest = f32::from(head.x_max()) - f32::from(head.x_min());
        Some((average / em, widest / em))
    });
    WIDTHS.with_borrow_mut(|known| known.insert(font.clone(), widths));
    widths
}

impl FontFile {
    fn face(&self) -> Option<FontRef<'_>> {
        let face = FontRef::from_index(&self.data, self.index).ok()?;
        (units_per_em(&face) > 0.0).then_some(face)
    }
}

/// How many of a font's units an em is, or 0 where the font does not say.
fn units_per_em(face: &FontRef<'_>) -> f32 {
    face.head().map_or(0.0, |head| head.units_per_em().into())
}

/// The width of a character in ems, or none where the font lacks it.
fn advances(face: &FontRef<'_>) -> impl Fn(char) -> Option<f32> {
    let em = units_per_em(face);
    let glyphs = face.charmap();
    let widths = face.glyph_metrics(Size::unscaled(), LocationRef::default());
    move |c| Some(widths.advance_width(glyphs.map(c)?)? / em)
}

fn is_slanted(face: &FontRef<'_>) -> bool {
    // Some italic fonts only say so with their angle.
    face.attributes().style != Style::Normal
        || face
            .post()
            .is_ok_and(|post| post.italic_angle().to_f64() != 0.0)
}

/// Whether the letters that go below the line are as wide in `face` as GPUI
/// draws them, `advance` ems. Two files can hold one family and weight.
fn draws_with(face: &FontRef<'_>, advance: impl Fn(char) -> Option<f32>) -> bool {
    let own = advances(face);
    "gjpqyQ".chars().all(|c| match (own(c), advance(c)) {
        (Some(own), Some(drawn)) => (own - drawn).abs() < 1e-3,
        (own, drawn) => own.is_none() && drawn.is_none(),
    })
}

/// The one of `files` that is `drawn` and nearest to the slant and weight of
/// `font`.
fn nearest(
    files: impl IntoIterator<Item = FontFile>,
    font: &Font,
    drawn: impl Fn(&FontRef<'_>) -> bool,
) -> Option<FontFile> {
    let slanted = font.style != FontStyle::Normal;
    files
        .into_iter()
        .filter_map(|file| {
            let face = file.face().filter(&drawn)?;
            let weight = face.attributes().weight.value();
            let off = (weight - font.weight.0).abs().round() as u32;
            let key = (is_slanted(&face) != slanted, off);
            Some((key, file))
        })
        .min_by_key(|(key, _)| *key)
        .map(|(_, file)| file)
}

#[cfg(feature = "fonts")]
fn bundled(font: &Font) -> impl Iterator<Item = FontFile> + use<> {
    let files = asterism_fonts::files(&font.family).unwrap_or_default();
    files.iter().map(|&data| FontFile {
        data: Cow::Borrowed(data),
        index: 0,
    })
}

#[cfg(not(feature = "fonts"))]
fn bundled(_: &Font) -> impl Iterator<Item = FontFile> + use<> {
    std::iter::empty()
}

/// The files of `font`'s family that fontconfig knows, where GPUI finds the
/// fonts it draws with on Linux.
#[cfg(target_os = "linux")]
fn installed(font: &Font) -> impl Iterator<Item = FontFile> + use<> {
    use fontconfig::{FC_FAMILY, FC_FILE, FC_INDEX, Fontconfig, ObjectSet, Pattern, list_fonts};

    let places = || -> Option<Vec<(String, u32)>> {
        let family = match font.family.as_ref() {
            // What GPUI draws its name for the system's font with on Linux.
            ".SystemUIFont" => "IBM Plex Sans",
            family => family,
        };
        let family = std::ffi::CString::new(family).ok()?;
        let fc = Fontconfig::new()?;
        let mut pattern = Pattern::new(&fc).ok()?;
        pattern.add_string(FC_FAMILY, &family).ok()?;
        let mut asked = ObjectSet::new(&fc).ok()?;
        asked.add(FC_FILE).ok()?;
        asked.add(FC_INDEX).ok()?;
        let fonts = list_fonts(&pattern, Some(&asked)).ok()?;
        let mut places: Vec<_> = fonts
            .iter()
            .filter_map(|font| {
                let index = u32::try_from(font.face_index().ok()?).ok()?;
                // The rest numbers a variable font's named instances.
                Some((font.filename().ok()?.to_owned(), index & 0xffff))
            })
            .collect();
        places.sort();
        places.dedup();
        Some(places)
    };
    places()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|(path, index)| {
            let data = Cow::Owned(std::fs::read(path).ok()?);
            Some(FontFile { data, index })
        })
}

#[cfg(not(target_os = "linux"))]
fn installed(_: &Font) -> impl Iterator<Item = FontFile> + use<> {
    std::iter::empty()
}

/// How far across a glyph reaches within `band`, in font units from the
/// baseline up.
fn ink_in(outline: &OutlineGlyph<'_>, band: Range<f32>) -> Option<Range<f32>> {
    let mut ink = Ink::new(band);
    let unscaled = DrawSettings::unhinted(Size::unscaled(), LocationRef::default());
    outline.draw(unscaled, &mut ink).ok()?;
    (ink.span.start < ink.span.end).then_some(ink.span)
}

struct Ink {
    band: Range<f32>,
    /// Where the contour drawn began.
    start: (f32, f32),
    at: (f32, f32),
    span: Range<f32>,
}

impl Ink {
    fn new(band: Range<f32>) -> Self {
        Self {
            band,
            start: (0.0, 0.0),
            at: (0.0, 0.0),
            span: f32::MAX..f32::MIN,
        }
    }

    fn cover(&mut self, x: f32) {
        self.span.start = self.span.start.min(x);
        self.span.end = self.span.end.max(x);
    }

    /// The points of a curve inside the band, its control points included as
    /// Skia does.
    fn cover_points(&mut self, points: &[(f32, f32)]) {
        for &(x, y) in points {
            if self.band.start < y && y < self.band.end {
                self.cover(x);
            }
        }
    }

    /// Where a straight line crosses the edges of the band.
    fn cover_crossings(&mut self, from: (f32, f32), to: (f32, f32)) {
        for edge in [self.band.start, self.band.end] {
            let t = (edge - from.1) / (to.1 - from.1);
            if (0.0..=1.0).contains(&t) {
                self.cover(from.0 + t * (to.0 - from.0));
            }
        }
    }
}

impl OutlinePen for Ink {
    fn move_to(&mut self, x: f32, y: f32) {
        self.start = (x, y);
        self.at = self.start;
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let (from, to) = (self.at, (x, y));
        self.cover_crossings(from, to);
        self.cover_points(&[from, to]);
        self.at = to;
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (from, control, to) = (self.at, (x1, y1), (x, y));
        // (1 - t)²·from + 2t(1 - t)·control + t²·to, as a·t² + 2b·t + c.
        let a = from.1 - 2.0 * control.1 + to.1;
        let b = control.1 - from.1;
        for edge in [self.band.start, self.band.end] {
            let c = from.1 - edge;
            let root = (b * b - a * c).sqrt();
            // The form of the roots that holds for a curve close to a line.
            let q = -(b + root.copysign(b));
            for t in [q / a, c / q] {
                if (0.0..=1.0).contains(&t) {
                    let (s, e) = ((1.0 - t) * (1.0 - t), t * t);
                    self.cover(s * from.0 + 2.0 * t * (1.0 - t) * control.0 + e * to.0);
                }
            }
        }
        self.cover_points(&[from, control, to]);
        self.at = to;
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        // As the lines between points along it, which lie far less than a
        // device pixel from the curve at the size of a letter.
        const STEPS: u8 = 32;
        let points = [self.at, (x1, y1), (x2, y2), (x, y)];
        let mut from = self.at;
        for step in 1..=STEPS {
            let t = f32::from(step) / f32::from(STEPS);
            let s = 1.0 - t;
            let shares = [s * s * s, 3.0 * s * s * t, 3.0 * s * t * t, t * t * t];
            let to = points
                .iter()
                .zip(shares)
                .fold((0.0, 0.0), |(x, y), (point, share)| {
                    (x + share * point.0, y + share * point.1)
                });
            self.cover_crossings(from, to);
            from = to;
        }
        self.cover_points(&points);
        self.at = (x, y);
    }

    /// A contour that ends elsewhere than it began is closed by a line that
    /// is not drawn on its own.
    fn close(&mut self) {
        if self.at != self.start {
            self.line_to(self.start.0, self.start.1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ink(band: Range<f32>, draw: impl Fn(&mut Ink)) -> Range<f32> {
        let mut ink = Ink::new(band);
        ink.move_to(0.0, 0.0);
        draw(&mut ink);
        ink.span
    }

    #[test]
    fn a_curve_is_covered_where_it_crosses_the_band() {
        // Down to -50 at x 50 and back up.
        let quad = |ink: &mut Ink| ink.quad_to(50.0, -100.0, 100.0, 0.0);
        // The same curve, as a font with cubic outlines has it.
        let cubic = |ink: &mut Ink| {
            let (near, far) = (100.0 / 3.0, 200.0 / 3.0);
            ink.curve_to(near, -far, far, -far, 100.0, 0.0);
        };
        for crossed in [ink(-60.0..-32.0, quad), ink(-60.0..-32.0, cubic)] {
            assert!((crossed.start - 20.0).abs() < 0.1, "{crossed:?}");
            assert!((crossed.end - 80.0).abs() < 0.1, "{crossed:?}");
        }
        for missed in [ink(-90.0..-68.0, quad), ink(-90.0..-68.0, cubic)] {
            assert!(missed.start > missed.end);
        }
    }

    #[test]
    fn the_line_that_closes_a_contour_is_covered() {
        // A triangle whose last side, from (100, -100) back to the start, is
        // left to `close`.
        let open = |ink: &mut Ink| {
            ink.line_to(0.0, -100.0);
            ink.line_to(100.0, -100.0);
        };
        let closed = |ink: &mut Ink| {
            open(ink);
            ink.close();
        };
        assert_eq!(ink(-60.0..-40.0, open), 0.0..0.0);
        assert_eq!(ink(-60.0..-40.0, closed), 0.0..60.0);
    }

    #[cfg(feature = "fonts")]
    mod bundled {
        use gpui::{FontWeight, font};
        use skrifa::string::StringId;

        use super::*;

        fn glyph(face: &FontRef<'_>, c: char) -> GlyphId {
            GlyphId(face.charmap().map(c).unwrap().to_u32())
        }

        fn outlines(font: &Font) -> Outlines {
            Outlines(Rc::new(nearest(bundled(font), font, |_| true).unwrap()))
        }

        /// The spans the letters of `text` cover of `band`.
        fn spans(family: &'static str, text: &str, band: Range<f32>) -> Vec<(char, Range<f32>)> {
            let outlines = outlines(&font(family));
            let face = outlines.0.face().unwrap();
            text.chars()
                .flat_map(|c| {
                    let spans = outlines.ink_spans(&[(glyph(&face, c), 0.0)], band.clone());
                    spans.into_iter().map(move |span| (c, span))
                })
                .collect()
        }

        /// The band of a 14px underline at 2x.
        const UNDERLINE: Range<f32> = 2.5 / 28.0..4.3 / 28.0;

        #[test]
        fn only_letters_below_the_baseline_cross_an_underline() {
            let crossing = |family, text| -> String {
                let spans = spans(family, text, UNDERLINE);
                spans.into_iter().map(|(c, _)| c).collect()
            };
            for family in ["Albert Sans", "Figtree", "Poppins", "Fraunces 14pt"] {
                assert_eq!(crossing(family, "Documentation"), "", "{family}");
                assert_eq!(crossing(family, "Projects"), "j", "{family}");
                assert_eq!(crossing(family, "gypsy jumps"), "gypyjp", "{family}");
            }
        }

        #[test]
        fn a_span_is_what_crosses_the_band_and_not_the_whole_letter() {
            let outlines = outlines(&font("Albert Sans"));
            let face = outlines.0.face().unwrap();
            let bounds = face
                .glyph_metrics(Size::unscaled(), LocationRef::default())
                .bounds(face.charmap().map('p').unwrap())
                .unwrap();
            let em = units_per_em(&face);
            let whole = (bounds.x_max - bounds.x_min) / em;
            let [(_, stem)] = &spans("Albert Sans", "p", UNDERLINE)[..] else {
                panic!("p crosses it once");
            };
            assert!(stem.start >= bounds.x_min / em);
            assert!(stem.end - stem.start < whole / 3.0, "{stem:?} of {whole}");
        }

        #[test]
        fn a_span_moves_with_its_glyph() {
            let outlines = outlines(&font("Albert Sans"));
            let j = glyph(&outlines.0.face().unwrap(), 'j');
            let [first, second] = &outlines.ink_spans(&[(j, 0.0), (j, 2.0)], UNDERLINE)[..] else {
                panic!("each j crosses it");
            };
            assert!((second.start - first.start - 2.0).abs() < 1e-5);
            assert!((second.end - first.end - 2.0).abs() < 1e-5);
        }

        #[test]
        fn a_font_is_read_at_its_weight() {
            let weight_of = |face: FontRef<'_>| face.attributes().weight.value();
            for (weight, read) in [
                (400.0, 400.0),
                (500.0, 500.0),
                (700.0, 700.0),
                (900.0, 700.0),
            ] {
                let font = Font {
                    weight: FontWeight(weight),
                    ..font("Albert Sans")
                };
                let outlines = outlines(&font);
                assert_eq!(weight_of(outlines.0.face().unwrap()), read);
            }
            // Each size of a family has files of its own.
            let name = |family| {
                let outlines = outlines(&font(family));
                let mut names = outlines
                    .0
                    .face()
                    .unwrap()
                    .localized_strings(StringId::FULL_NAME);
                names.any(|name| name.to_string().starts_with(family))
            };
            assert!(name("Fraunces 10pt") && name("Fraunces 42pt"));
        }

        #[test]
        fn a_file_that_gpui_does_not_draw_with_is_passed_over() {
            let bold = Font {
                weight: FontWeight::BOLD,
                ..font("Albert Sans")
            };
            let outlines = outlines(&bold);
            let face = outlines.0.face().unwrap();
            // GPUI draws with the bold file, whatever weight is asked for.
            let drawn = |face_asked: &FontRef<'_>| draws_with(face_asked, advances(&face));
            let regular = font("Albert Sans");
            let file = nearest(bundled(&regular), &regular, drawn).unwrap();
            assert_eq!(file.face().unwrap().attributes().weight.value(), 700.0);
            assert!(nearest(bundled(&regular), &regular, |_| false).is_none());
        }
    }
}
