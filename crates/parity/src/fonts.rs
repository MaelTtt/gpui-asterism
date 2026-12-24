//! Which fonts GPUI really drew with. A pass-through platform text system
//! records each font GPUI resolves and the fonts the shaper used for each
//! line, fallbacks included (a glyph the first family lacks).

use std::{
    borrow::Cow,
    collections::{BTreeMap, HashMap, HashSet},
    sync::{Arc, Mutex},
};

use gpui_asterism::{
    Bounds, DevicePixels, Font, FontId, FontMetrics, FontRun, FontWeight, GlyphId, Hsla,
    LineLayout, MissingGlyphSink, Pixels, PlatformTextSystem, RenderGlyphParams, Result, Size,
    TextRenderingMode, font,
};

/// The weights a font's static files name in their family, as Chrome
/// reports them ("JetBrains Mono Medium"). Regular and bold files keep the
/// plain family name.
const NAMED_WEIGHTS: [(FontWeight, &str); 7] = [
    (FontWeight::THIN, "Thin"),
    (FontWeight::EXTRA_LIGHT, "ExtraLight"),
    (FontWeight::LIGHT, "Light"),
    (FontWeight::MEDIUM, "Medium"),
    (FontWeight::SEMIBOLD, "SemiBold"),
    (FontWeight::EXTRA_BOLD, "ExtraBold"),
    (FontWeight::BLACK, "Black"),
];

fn weight_name(weight: FontWeight) -> Option<&'static str> {
    NAMED_WEIGHTS
        .iter()
        .find(|(named, _)| *named == weight)
        .map(|(_, name)| *name)
}

/// GPUI's fonts under the names Chrome has for them: a face GPUI drew at
/// another weight ("Figtree SemiBold") is its plain family where Chrome
/// reports no such face, as for a variable font, and so is one of a family's
/// cuts by size ("Fraunces 24pt"), which Chrome draws from one file. A face
/// Chrome names and GPUI did not draw stays missing.
pub(crate) fn named_as_web<T: Clone>(
    gpui: &BTreeMap<String, T>,
    web: &BTreeMap<String, u32>,
) -> BTreeMap<String, T> {
    let mut named = BTreeMap::new();
    for (name, value) in gpui {
        let family = NAMED_WEIGHTS
            .iter()
            .find_map(|(_, weight)| name.strip_suffix(weight)?.strip_suffix(' '))
            .filter(|_| !web.contains_key(name))
            .unwrap_or(name);
        let family = asterism_fonts::family_of_cut(family).map_or(family, |f| f.name);
        named
            .entry(family.to_owned())
            .or_insert_with(|| value.clone());
    }
    named
}

/// A shaped line: its text and the font of each glyph, by the glyph's byte
/// offset in the text, in offset order.
type Shaped = (String, Vec<(usize, FontId)>);

pub(crate) struct RecordingTextSystem {
    inner: Arc<dyn PlatformTextSystem>,
    families: Mutex<HashMap<FontId, String>>,
    /// The lines shaped since `start_recording`.
    recorded: Mutex<Vec<Shaped>>,
    /// The fonts added, by their bytes. Every capture is an app of its own
    /// on this one text system, and each adds its themes' fonts; an address
    /// a freed buffer gave another font would pass for one already added.
    added: Mutex<HashSet<u64>>,
}

impl RecordingTextSystem {
    pub(crate) fn new(inner: Arc<dyn PlatformTextSystem>) -> Self {
        Self {
            inner,
            families: Mutex::default(),
            recorded: Mutex::default(),
            added: Mutex::default(),
        }
    }

    /// Forgets the lines shaped so far. GPUI shapes a line only when its
    /// window's layout cache misses, so a caller records a case by drawing
    /// frames without it first.
    pub(crate) fn start_recording(&self) {
        self.recorded.lock().expect("recorded").clear();
    }

    /// The fonts of the lines shaped since `start_recording`, each with its
    /// count of visible characters, and each font's ascent and descent per
    /// em.
    pub(crate) fn recorded_fonts(&self) -> (BTreeMap<String, u32>, BTreeMap<String, [f32; 2]>) {
        let recorded = self.recorded.lock().expect("recorded");
        let mut families = self.families.lock().expect("families");
        // The characters each font drew, which name a fallback face.
        let mut drawn: HashMap<FontId, Vec<char>> = HashMap::new();
        for (text, glyphs) in recorded.iter() {
            for (offset, ch) in text.char_indices() {
                if !is_visible(ch) {
                    continue;
                }
                if let Some(id) = font_at(glyphs, offset) {
                    let chars = drawn.entry(id).or_default();
                    if chars.len() < PROBED && !chars.contains(&ch) {
                        chars.push(ch);
                    }
                }
            }
        }
        let mut counts = BTreeMap::new();
        let mut metrics = BTreeMap::new();
        for (text, glyphs) in recorded.iter() {
            for (offset, ch) in text.char_indices() {
                if !is_visible(ch) {
                    continue;
                }
                let Some(id) = font_at(glyphs, offset) else {
                    continue;
                };
                let drawn = drawn.get(&id).map_or(&[][..], Vec::as_slice);
                let family = self.family(&mut families, id, drawn);
                *counts.entry(family.clone()).or_insert(0) += 1;
                metrics.entry(family).or_insert_with(|| {
                    let m = self.inner.font_metrics(id);
                    let em = m.units_per_em as f32;
                    [m.ascent / em, m.descent.abs() / em]
                });
            }
        }
        (counts, metrics)
    }

    /// The family of a font the shaper used. Fonts GPUI was asked for are
    /// known; a fallback font was found by the shaper, and is named after
    /// the installed family with the same face at regular or bold, whose
    /// files have its plain name. On Linux GPUI gives a face the shaper
    /// found an id of its own, and another when asked for it by name, so the
    /// face is told by its measurements, `drawn` the characters it drew.
    fn family(&self, families: &mut HashMap<FontId, String>, id: FontId, drawn: &[char]) -> String {
        if let Some(name) = families.get(&id) {
            return name.clone();
        }
        let wanted = self.measurements(id, drawn);
        let name = self
            .inner
            .all_font_names()
            .into_iter()
            .find(|name| {
                [FontWeight::NORMAL, FontWeight::BOLD]
                    .into_iter()
                    .any(|weight| {
                        let face = Font {
                            weight,
                            ..font(name.clone())
                        };
                        self.inner.font_id(&face).is_ok_and(|found| {
                            found == id || self.measurements(found, drawn) == wanted
                        })
                    })
            })
            .or_else(|| files::family_of(&self.inner, id, drawn))
            .unwrap_or_else(|| format!("{id:?}"));
        families.insert(id, name.clone());
        name
    }

    /// What tells a face from the others installed: its metrics, and the
    /// glyph and advance it has for some letters and for the characters it
    /// has `drawn`, since a symbols font may have none of the letters.
    fn measurements(&self, id: FontId, drawn: &[char]) -> (String, Vec<Option<(GlyphId, String)>>) {
        const FIXED: &str = "aglmW08&↑∙";
        let glyphs = FIXED
            .chars()
            .chain(drawn.iter().copied().filter(|ch| !FIXED.contains(*ch)))
            .map(|ch| {
                let glyph = self.inner.glyph_for_char(id, ch)?;
                Some((glyph, format!("{:?}", self.inner.advance(id, glyph).ok())))
            })
            .collect();
        (format!("{:?}", self.inner.font_metrics(id)), glyphs)
    }
}

/// Whether a character draws something. A mark that only sets the direction
/// of the text after it does not, whichever font the shaper found it in.
fn is_visible(ch: char) -> bool {
    !ch.is_whitespace() && !matches!(ch, '\u{200e}' | '\u{200f}')
}

/// Of the characters a face drew, at most this many probe another.
const PROBED: usize = 16;

/// The font the glyph at byte `offset` in a line belongs to. A character
/// without a glyph of its own (the tail of a ligature) is drawn by the font
/// of the glyph before it.
fn font_at(glyphs: &[(usize, FontId)], offset: usize) -> Option<FontId> {
    glyphs
        .partition_point(|&(index, _)| index <= offset)
        .checked_sub(1)
        .and_then(|ix| glyphs.get(ix))
        .map(|&(_, id)| id)
}

/// FNV-1a, which tells a font's bytes apart without keeping them.
fn hash(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

/// The family of a fallback face from its file. GPUI's loader skips a
/// family without Latin letters as a primary font, so the symbols fonts a
/// fallback for an arrow or a key cap comes from cannot be resolved by
/// name; on Linux, where the installed fonts' files are known, the face is
/// told from them instead. Elsewhere such a face stays unnamed.
#[cfg(target_os = "linux")]
mod files {
    use std::sync::Arc;

    use fontconfig::{FC_FAMILY, FC_FILE, FC_INDEX, Fontconfig, ObjectSet, Pattern, list_fonts};
    use gpui_asterism::{FontId, PlatformTextSystem};
    use skrifa::{
        FontRef, MetadataProvider,
        instance::{LocationRef, Size},
    };

    /// A character, with the glyph a face has for it and its advance.
    pub(super) type Probe = (char, Option<(u32, u32)>);

    /// The fontconfig family of the installed face `id` draws with, told by
    /// the characters it has `drawn`. None when no file has that face, or
    /// files of more than one family do.
    pub(super) fn family_of(
        inner: &Arc<dyn PlatformTextSystem>,
        id: FontId,
        drawn: &[char],
    ) -> Option<String> {
        let em = inner.font_metrics(id).units_per_em;
        let probes: Vec<Probe> = drawn
            .iter()
            .map(|&ch| {
                let glyph = inner.glyph_for_char(id, ch);
                let advance = glyph.and_then(|glyph| inner.advance(id, glyph).ok());
                let known = glyph.zip(advance);
                (ch, known.map(|(g, a)| (g.0, a.width.round() as u32)))
            })
            .collect();
        let fc = Fontconfig::new()?;
        let pattern = Pattern::new(&fc).ok()?;
        let mut asked = ObjectSet::new(&fc).ok()?;
        for object in [FC_FAMILY, FC_FILE, FC_INDEX] {
            asked.add(object).ok()?;
        }
        let fonts = list_fonts(&pattern, Some(&asked)).ok()?;
        only(fonts.iter().filter_map(|font| {
            let family = font.get_string(FC_FAMILY).ok()?.to_owned();
            // The rest numbers a variable font's named instances.
            let index = u32::try_from(font.face_index().ok()?).ok()? & 0xffff;
            let data = std::fs::read(font.filename().ok()?).ok()?;
            has_face(&data, index, em, &probes).then_some(family)
        }))
    }

    /// Whether the font `index` of a file has this em square and, for every
    /// character probed, this glyph and advance.
    pub(super) fn has_face(data: &[u8], index: u32, em: u32, probes: &[Probe]) -> bool {
        FontRef::from_index(data, index).is_ok_and(|face| {
            units_per_em(&face) == em
                && probes
                    .iter()
                    .all(|probed| probe(&face, probed.0) == *probed)
        })
    }

    pub(super) fn units_per_em(face: &FontRef<'_>) -> u32 {
        let metrics = face.metrics(Size::unscaled(), LocationRef::default());
        metrics.units_per_em.into()
    }

    pub(super) fn probe(face: &FontRef<'_>, ch: char) -> Probe {
        let widths = face.glyph_metrics(Size::unscaled(), LocationRef::default());
        let known = face.charmap().map(ch).and_then(|glyph| {
            let advance = widths.advance_width(glyph)?;
            Some((glyph.to_u32(), advance.round() as u32))
        });
        (ch, known)
    }

    /// The one family among `names`, if they are all the same.
    pub(super) fn only(mut names: impl Iterator<Item = String>) -> Option<String> {
        let first = names.next()?;
        names.all(|name| name == first).then_some(first)
    }
}

#[cfg(not(target_os = "linux"))]
mod files {
    use std::sync::Arc;

    use gpui_asterism::{FontId, PlatformTextSystem};

    pub(super) fn family_of(
        _: &Arc<dyn PlatformTextSystem>,
        _: FontId,
        _: &[char],
    ) -> Option<String> {
        None
    }
}

impl PlatformTextSystem for RecordingTextSystem {
    fn add_fonts(&self, mut fonts: Vec<Cow<'static, [u8]>>) -> Result<()> {
        let mut added = self.added.lock().expect("added");
        fonts.retain(|font| added.insert(hash(font)));
        if fonts.is_empty() {
            return Ok(());
        }
        self.inner.add_fonts(fonts)
    }

    fn set_missing_glyph_sink(&self, sink: Option<Arc<dyn MissingGlyphSink>>) {
        self.inner.set_missing_glyph_sink(sink);
    }

    fn all_font_names(&self) -> Vec<String> {
        self.inner.all_font_names()
    }

    fn font_id(&self, descriptor: &Font) -> Result<FontId> {
        let id = self.inner.font_id(descriptor)?;
        self.families
            .lock()
            .expect("families")
            .entry(id)
            .or_insert_with(|| {
                let regular = self.inner.font_id(&Font {
                    weight: FontWeight::NORMAL,
                    ..descriptor.clone()
                });
                let family = &descriptor.family;
                match weight_name(descriptor.weight) {
                    Some(weight) if regular.is_ok_and(|regular| regular != id) => {
                        format!("{family} {weight}")
                    }
                    _ => family.to_string(),
                }
            });
        Ok(id)
    }

    fn prewarm_fonts(&self, font_ids: &[FontId]) {
        self.inner.prewarm_fonts(font_ids);
    }

    fn font_metrics(&self, font_id: FontId) -> FontMetrics {
        self.inner.font_metrics(font_id)
    }

    fn typographic_bounds(&self, font_id: FontId, glyph_id: GlyphId) -> Result<Bounds<f32>> {
        self.inner.typographic_bounds(font_id, glyph_id)
    }

    fn advance(&self, font_id: FontId, glyph_id: GlyphId) -> Result<Size<f32>> {
        self.inner.advance(font_id, glyph_id)
    }

    fn glyph_for_char(&self, font_id: FontId, ch: char) -> Option<GlyphId> {
        self.inner.glyph_for_char(font_id, ch)
    }

    fn glyph_raster_bounds(&self, params: &RenderGlyphParams) -> Result<Bounds<DevicePixels>> {
        self.inner.glyph_raster_bounds(params)
    }

    fn rasterize_glyph(
        &self,
        params: &RenderGlyphParams,
        raster_bounds: Bounds<DevicePixels>,
    ) -> Result<(Size<DevicePixels>, Vec<u8>)> {
        self.inner.rasterize_glyph(params, raster_bounds)
    }

    fn layout_line(&self, text: &str, font_size: Pixels, runs: &[FontRun]) -> LineLayout {
        let layout = self.inner.layout_line(text, font_size, runs);
        let mut glyphs: Vec<(usize, FontId)> = layout
            .runs
            .iter()
            .flat_map(|run| run.glyphs.iter().map(|g| (g.index, run.font_id)))
            .collect();
        glyphs.sort_by_key(|&(index, _)| index);
        self.recorded
            .lock()
            .expect("recorded")
            .push((text.to_owned(), glyphs));
        layout
    }

    fn recommended_rendering_mode(&self, font_id: FontId, font_size: Pixels) -> TextRenderingMode {
        self.inner.recommended_rendering_mode(font_id, font_size)
    }

    fn glyph_dilation_for_color(&self, color: Hsla) -> u8 {
        self.inner.glyph_dilation_for_color(color)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_face_is_named_as_chrome_names_it() {
        let named = |gpui: &[&str], web: &[&str]| {
            let of = |names: &[&str]| names.iter().map(|n| ((*n).to_owned(), 1)).collect();
            named_as_web::<u32>(&of(gpui), &of(web))
                .into_keys()
                .collect::<Vec<_>>()
        };
        let mono = ["Mono", "Mono Medium"];
        assert_eq!(named(&mono, &mono), mono);
        // Chrome gives a variable font's weights one name.
        assert_eq!(named(&["Sans", "Sans SemiBold"], &["Sans"]), ["Sans"]);
        // Nor does it name the size a font's letters are drawn for.
        assert_eq!(
            named(&["Fraunces 24pt SemiBold", "Fraunces 10pt"], &["Fraunces"]),
            ["Fraunces"]
        );
        // A medium face GPUI drew as regular is not made up.
        assert_eq!(named(&["Mono"], &mono), ["Mono"]);
    }

    #[test]
    fn only_what_draws_something_counts_for_its_font() {
        for ch in ['a', '.', 'ש', '\u{2026}', '⌫'] {
            assert!(is_visible(ch), "{ch:?}");
        }
        for ch in [' ', '\u{a0}', '\u{200e}', '\u{200f}'] {
            assert!(!is_visible(ch), "{ch:?}");
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_fallback_face_is_told_by_its_file() {
        use super::files::{has_face, only, probe, units_per_em};

        let file = |family| asterism_fonts::files(family).expect("a bundled family")[0];
        let (outfit, figtree) = (file("Outfit"), file("Figtree"));
        let face = skrifa::FontRef::new(outfit).expect("a font");
        let em = units_per_em(&face);
        let drawn = [probe(&face, 'W'), probe(&face, 'i')];
        assert!(has_face(outfit, 0, em, &drawn));
        assert!(!has_face(figtree, 0, em, &drawn));
        // Another em square, advance or a character the face lacks.
        assert!(!has_face(outfit, 0, em + 1, &drawn));
        let [(ch, Some((glyph, advance))), _] = drawn else {
            unreachable!()
        };
        assert!(!has_face(
            outfit,
            0,
            em,
            &[(ch, Some((glyph, advance + 1)))]
        ));
        assert!(!has_face(outfit, 0, em, &[('⌫', Some((glyph, advance)))]));

        // A face two families have names neither.
        let of = |names: &[&str]| only(names.iter().map(|name| (*name).to_owned()));
        assert_eq!(of(&["Symbols", "Symbols"]).as_deref(), Some("Symbols"));
        assert_eq!(of(&["Symbols", "Math"]), None);
        assert_eq!(of(&[]), None);
    }
}
