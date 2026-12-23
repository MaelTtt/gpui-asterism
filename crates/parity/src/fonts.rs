//! Which fonts GPUI really drew with. A pass-through platform text system
//! records each font GPUI resolves and the fonts the shaper used for each
//! line, fallbacks included (a glyph the first family lacks).

use std::{
    borrow::Cow,
    collections::{BTreeMap, HashMap},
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
/// reports no such face, as for a variable font. A face Chrome names and
/// GPUI did not draw stays missing.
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
}

impl RecordingTextSystem {
    pub(crate) fn new(inner: Arc<dyn PlatformTextSystem>) -> Self {
        Self {
            inner,
            families: Mutex::default(),
            recorded: Mutex::default(),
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
        let mut counts = BTreeMap::new();
        let mut metrics = BTreeMap::new();
        for (text, glyphs) in recorded.iter() {
            for (offset, ch) in text.char_indices() {
                if ch.is_whitespace() {
                    continue;
                }
                // A character without a glyph of its own (the tail of a
                // ligature) is drawn by the font of the glyph before it.
                let Some(&(_, id)) = glyphs
                    .partition_point(|&(index, _)| index <= offset)
                    .checked_sub(1)
                    .and_then(|ix| glyphs.get(ix))
                else {
                    continue;
                };
                let family = self.family(&mut families, id);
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
    /// known; a fallback font was found by the shaper, and is named by
    /// looking up every installed family (GPUI answers with the same font id
    /// for the same face).
    fn family(&self, families: &mut HashMap<FontId, String>, id: FontId) -> String {
        if !families.contains_key(&id) {
            for name in self.inner.all_font_names() {
                if let Ok(found) = self.inner.font_id(&font(name.clone())) {
                    families.entry(found).or_insert(name);
                }
            }
        }
        families
            .get(&id)
            .cloned()
            .unwrap_or_else(|| format!("{id:?}"))
    }
}
impl PlatformTextSystem for RecordingTextSystem {
    fn add_fonts(&self, fonts: Vec<Cow<'static, [u8]>>) -> Result<()> {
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
        // A medium face GPUI drew as regular is not made up.
        assert_eq!(named(&["Mono"], &mono), ["Mono"]);
    }
}
