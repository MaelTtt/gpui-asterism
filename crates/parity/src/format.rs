//! The parity format both renderers write: what one case paints, in CSS
//! pixels relative to the case's top-left corner, colors as `#RRGGBBAA` with
//! opacity folded into the alpha. `tools/parity-web/extract.js` writes it for
//! Astryx web; `render.rs` writes it from GPUI's scene.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// `parity/cases/<component>.json`: the cases both renderers draw.
#[derive(Debug, Deserialize)]
pub(crate) struct CaseFile {
    /// The Astryx export name, such as `Button`.
    pub component: String,
    pub cases: Vec<Case>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Case {
    pub name: String,
    /// Astryx web props, by their web names.
    #[serde(default)]
    pub props: Map<String, Value>,
    /// Children: text, or `{"component", "props", "children"}` objects
    /// (one or a list) for components that hold other components.
    #[serde(default)]
    pub children: Option<Value>,
    /// A fixed width for the case, for components that fill their container.
    #[serde(default)]
    pub width: Option<f32>,
    /// Clicks before the state is applied, each `[x, y]` CSS pixels from the
    /// case's top-left corner: the first day picked of a Calendar's range,
    /// which a hover then previews.
    #[serde(default)]
    pub clicks: Vec<[f32; 2]>,
    #[serde(default)]
    pub state: Option<State>,
    /// Keys pressed after the state is applied, by their web names, such as
    /// `Escape` to dismiss a hint focus opens.
    #[serde(default)]
    pub keys: Vec<String>,
    /// Captured with `prefers-reduced-motion: reduce` (GPUI: Base's reduced
    /// motion); otherwise both sides allow motion.
    #[serde(default, rename = "reducedMotion")]
    pub reduced_motion: bool,
    /// Laid out right to left: the web case has `dir="rtl"` and Astryx's
    /// direction set, GPUI Base's `LayoutDirection`.
    #[serde(default)]
    pub rtl: bool,
    /// The case opens an overlay (a popover) over the page. It is captured
    /// alone, in a viewport of `VIEWPORT` on both sides, so that no other
    /// case dismisses or covers it; what paints outside the case belongs to
    /// it, and its screenshot covers the overlay too (`overlay_shot`).
    #[serde(default)]
    pub overlay: bool,
    /// Where an overlay case's top-left corner lies in the viewport, in CSS
    /// pixels, to give its overlay room on a side; by default the page's
    /// padding, `[24, 24]`.
    #[serde(default)]
    pub at: Option<[f32; 2]>,
    /// Pointer target for `hover`/`pressed` as `[x, y]` CSS pixels from the
    /// case's top-left corner; defaults to the case's center.
    #[serde(default)]
    pub pointer: Option<[f32; 2]>,
    /// More differing screenshot pixels than the default allows, and why.
    #[serde(default)]
    pub fuzzy: Option<Fuzzy>,
}

/// A case's declared screenshot difference, as a web-platform-tests reftest
/// declares `fuzzy` (`maxDifference`, `totalPixels`), and where it lies.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(crate) struct Fuzzy {
    /// Differing screenshot pixels allowed inside `rect`.
    pub pixels: u32,
    /// The largest channel difference each of them may have.
    pub max_delta: u8,
    /// `[x, y, width, height]` in CSS pixels from the case's top-left
    /// corner. Outside it the undeclared budget holds.
    pub rect: [f32; 4],
    pub reason: String,
}

/// An interaction state the case is captured in.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum State {
    Hover,
    Pressed,
    /// Keyboard focus, so focus rings show.
    Focus,
    /// A right-click, which opens a context menu.
    ContextMenu,
    /// A file from outside the window held over it.
    Drag,
}

/// One renderer's capture of every case under one theme and mode.
#[derive(Debug, Deserialize, Serialize)]
pub(crate) struct Capture {
    pub component: String,
    pub theme: String,
    pub mode: String,
    /// Room around each case in its screenshot.
    pub margin: f32,
    pub cases: Vec<CasePaint>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CasePaint {
    #[serde(default)]
    pub name: String,
    pub size: [f32; 2],
    pub boxes: Vec<PaintBox>,
    pub shadows: Vec<PaintShadow>,
    /// Glyphs and icons: the pixels a rasterizer inks.
    pub ink: Vec<Ink>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub decorations: Vec<Decoration>,
    /// Elements drawn through a CSS mask (web only).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub masks: Vec<Mask>,
    /// Where nothing under shows (web only): an opaque box painted over
    /// glyphs, and the part of a masked element its mask makes fully
    /// transparent.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hidden: Vec<[f32; 4]>,
    /// Each text element's unrounded width (web only).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub runs: Vec<RunWidth>,
    /// Paint the capture saw but could not measure; a case with warnings
    /// cannot pass.
    #[serde(default)]
    pub warnings: Vec<String>,
    /// The font families that drew the text, by glyph count: on the web, the
    /// text that shows; in GPUI, all it shaped.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fonts: BTreeMap<String, u32>,
    /// On the web, `fonts` with those of text that does not show, such as a
    /// label for screen readers. In GPUI, those of the text shaped while the
    /// case took its state: what shows in it, and what came and went on the
    /// way (a hint `Escape` dismissed).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub laid_out: BTreeMap<String, u32>,
    /// Ascent and descent per em of each font GPUI used (GPUI only).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub font_metrics: BTreeMap<String, [f32; 2]>,
    /// The font family Chrome drew each text run with, where it drew the
    /// run's element with one (web only).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub run_fonts: BTreeMap<u32, String>,
    pub shot: String,
    /// The part of `shot` that is the case's, `[x, y, width, height]` in
    /// device pixels, when it holds several cases (web only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shot_rect: Option<[u32; 4]>,
    /// Where the screenshot's top-left corner lies, in CSS pixels from the
    /// case's: `overlay_shot`'s origin for an overlay case. Without it the
    /// screenshot is the case grown by the capture's margin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shot_origin: Option<[f32; 2]>,
}

impl CasePaint {
    /// Every font family the web side laid text out with.
    pub(crate) fn web_fonts(&self) -> BTreeMap<String, u32> {
        let mut fonts = self.laid_out.clone();
        fonts.extend(self.fonts.clone());
        fonts
    }

    /// The paint `by` CSS pixels further right.
    pub(crate) fn moved(mut self, by: f32) -> Self {
        let Self {
            boxes,
            shadows,
            ink,
            decorations,
            masks,
            hidden,
            runs,
            shot_origin,
            ..
        } = &mut self;
        let rects = (boxes.iter_mut().map(|b| &mut b.rect))
            .chain(shadows.iter_mut().map(|s| &mut s.cast))
            .chain(ink.iter_mut().flat_map(|i| {
                std::iter::once(&mut i.rect)
                    .chain(i.ligatures.iter_mut().map(|(_, rect)| rect))
                    .chain(&mut i.shown)
            }))
            .chain(
                (decorations.iter_mut())
                    .flat_map(|d| std::iter::once(&mut d.rect).chain(&mut d.shown)),
            )
            .chain(masks.iter_mut().map(|m| &mut m.rect))
            .chain(hidden)
            .chain(runs.iter_mut().filter_map(|r| r.rect.as_mut()));
        for [x, ..] in rects {
            *x += by;
        }
        for [x, _] in masks.iter_mut().flat_map(|m| &mut m.stops) {
            *x += by;
        }
        if let Some([x, _]) = shot_origin {
            *x += by;
        }
        self
    }

    /// Where the screenshot's top-left corner lies, from the case's.
    pub(crate) fn shot_origin(&self, margin: f32) -> [f32; 2] {
        self.shot_origin.unwrap_or([-margin, -margin])
    }
}

/// The CSS viewport both sides draw an overlay case in, as run.mjs sets
/// Chrome's: where a popover opens depends on the room it has.
pub(crate) const VIEWPORT: [f32; 2] = [1000.0, 800.0];

/// An overlay case's screenshot, `[x, y, width, height]` in CSS pixels from
/// the case's top-left corner: the case and every box and ink it paints,
/// out to whole pixels, grown by `margin`, and kept within the viewport, as
/// nothing past it shows (a dialog at the window's edge). `origin` is the case's place on the page. Shadows
/// spread into the margin as they do around any case. `captureRect` in
/// tools/parity-web/run.mjs is the same function.
pub(crate) fn overlay_shot(paint: &CasePaint, margin: f32, origin: [f32; 2]) -> [f32; 4] {
    let rects = paint
        .boxes
        .iter()
        .map(|b| b.rect)
        .chain(paint.ink.iter().map(|i| i.rect))
        .filter(|r| r[2] > 0.0 && r[3] > 0.0);
    let [mut left, mut top, mut right, mut bottom] = [0.0, 0.0, paint.size[0], paint.size[1]];
    for [x, y, w, h] in rects {
        left = f32::min(left, x);
        top = f32::min(top, y);
        right = f32::max(right, x + w);
        bottom = f32::max(bottom, y + h);
    }
    let left = (left.floor() - margin).max(-origin[0].floor());
    let top = (top.floor() - margin).max(-origin[1].floor());
    let (right, bottom) = (
        (right.ceil() + margin).min(VIEWPORT[0] - origin[0].ceil()),
        (bottom.ceil() + margin).min(VIEWPORT[1] - origin[1].ceil()),
    );
    [left, top, right - left, bottom - top]
}

#[expect(clippy::trivially_copy_pass_by_ref, reason = "serde passes one")]
fn is_zero(v: &f32) -> bool {
    *v == 0.0
}

/// A text element's advance width as the browser laid it out: its widest
/// line, before any rounding.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub(crate) struct RunWidth {
    /// The `TextLine::run` it measures.
    pub run: u32,
    pub width: f32,
    /// How much of it is kerning across spaces, usually negative, when it is
    /// one line.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub kern: f32,
    /// How much of it is kerning where a line may break inside a word.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub split: f32,
    /// Where the run is laid out. It places a run that paints nothing
    /// (transparent text); a painted one is placed by its glyphs' ink, up to
    /// where this starts and ends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rect: Option<[f32; 4]>,
}

/// A text decoration. Chrome draws one inside the decorated element where
/// the page cannot measure it, so the web side reports that element's box
/// and the decoration's color; GPUI's side reports each stroke it painted.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct Decoration {
    pub rect: [f32; 4],
    pub color: String,
    pub what: String,
    /// The piece of `rect` that GPUI's stroke shows, when it is not all of
    /// it: a line that breaks off around letters is several of them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shown: Option<[f32; 4]>,
}

/// An element drawn through a CSS `mask-image`: its border box, as an
/// ancestor's clip leaves it, and the mask.
#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct Mask {
    pub rect: [f32; 4],
    pub image: String,
    /// The stops of a sideways gradient, from left to right: where each lies
    /// across the case, and how much of the element it lets through. None for
    /// another image.
    #[serde(default)]
    pub stops: Vec<[f32; 2]>,
    pub what: String,
}

impl Mask {
    /// How much of the element shows at `x` across the case.
    pub(crate) fn opacity(&self, x: f32) -> f32 {
        let after = self.stops.iter().position(|[at, _]| *at > x);
        match (after, self.stops.last()) {
            (Some(0), _) => self.stops[0][1],
            (Some(k), _) => {
                let ([from, a], [to, b]) = (self.stops[k - 1], self.stops[k]);
                a + (b - a) * (x - from) / (to - from)
            }
            (None, Some([_, last])) => *last,
            (None, None) => 1.0,
        }
    }
}

/// A filled or bordered rectangle.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PaintBox {
    pub rect: [f32; 4],
    pub background: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gradient: Option<String>,
    /// Top, right, bottom, left.
    pub border: [f32; 4],
    pub border_color: Option<String>,
    /// Top-left, top-right, bottom-right, bottom-left, after CSS's overlap
    /// scaling.
    pub radii: [f32; 4],
    pub what: String,
    /// The opacity folded into the colors when below 1, written by the web
    /// side only: GPUI has no group opacity to report.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opacity: Option<f32>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PaintShadow {
    /// The shape the shadow is cast from: the box moved by the offset and
    /// grown by the spread (an inset shadow's hole).
    pub cast: [f32; 4],
    pub radii: [f32; 4],
    /// The casting box's own radii (web only): GPUI does not grow radii with
    /// the spread.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub element_radii: Option<[f32; 4]>,
    /// The CSS blur radius (twice the Gaussian's standard deviation).
    pub blur: f32,
    pub color: String,
    pub inset: bool,
    pub what: String,
    /// The opacity folded into an inset shadow's color when below 1 (web
    /// only), as a box's: it paints over the box's fill in the faded group.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opacity: Option<f32>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct Ink {
    pub rect: [f32; 4],
    pub color: String,
    pub what: String,
    /// The line a glyph sits on (web only).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<TextLine>,
    /// A whole word, of a script whose letters run into one another (web
    /// only).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub word: bool,
    /// The ink of each ligature the font may draw for this character and
    /// those after it, by how many it joins, where that is not their own ink
    /// side by side (web only).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ligatures: Vec<(usize, [f32; 4])>,
    /// A glyph sprite (GPUI only; the web side marks glyphs with `text`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub glyph: bool,
    /// The opacity folded into the color when below 1 (web only), as a
    /// box's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opacity: Option<f32>,
    /// A glyph partly or wholly under an opaque box painted after it (web
    /// only): what its pixels show is that box.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub covered: bool,
    /// The part of `rect` its clip lets show, when the clip cuts it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shown: Option<[f32; 4]>,
}

impl Ink {
    /// Text, as opposed to an icon or image.
    pub(crate) fn is_glyph(&self) -> bool {
        self.glyph || self.text.is_some()
    }
}

/// A glyph's font size and line, in CSS pixels, as the browser laid it out.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TextLine {
    pub size: f32,
    /// None for `line-height: normal`.
    pub line_height: Option<f32>,
    /// The font's ascent and descent as the browser rounded them.
    pub ascent: f32,
    pub descent: f32,
    /// Where the browser put the line's baseline, from the case's top.
    #[serde(default)]
    pub baseline: Option<f32>,
    /// Which text element the glyph belongs to, numbered within its case.
    #[serde(default)]
    pub run: u32,
    /// How far kerning across the spaces before the glyph moved it on its
    /// line: left when negative.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub kern: f32,
    /// How far kerning where a line may break inside a word moved it too.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub split: f32,
}

/// CSS shrinks all radii by one factor when adjacent radii overlap; GPUI's
/// shader clamps them. Both sides go through this so they compare.
pub(crate) fn normalize_radii(r: [f32; 4], w: f32, h: f32) -> [f32; 4] {
    let ratio = |side: f32, a: f32, b: f32| {
        if a + b > 0.0 {
            side / (a + b)
        } else {
            f32::INFINITY
        }
    };
    let f = 1f32
        .min(ratio(w, r[0], r[1]))
        .min(ratio(w, r[3], r[2]))
        .min(ratio(h, r[0], r[3]))
        .min(ratio(h, r[1], r[2]));
    r.map(|v| round2(v * f))
}

pub(crate) fn round2(v: f32) -> f32 {
    (v * 100.0).round() / 100.0
}

pub(crate) fn hex(rgba: gpui_kit::Rgba) -> String {
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!(
        "#{:02X}{:02X}{:02X}{:02X}",
        b(rgba.r),
        b(rgba.g),
        b(rgba.b),
        b(rgba.a)
    )
}

/// A two-stop linear gradient in the captures' shared form,
/// `linear-gradient(<angle>deg, #RRGGBBAA <stop>%, #RRGGBBAA <stop>%)`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Gradient {
    pub angle: f32,
    pub stops: [(String, f32); 2],
}

impl Gradient {
    pub(crate) fn text(&self) -> String {
        let [(a, p), (b, q)] = &self.stops;
        format!(
            "linear-gradient({}deg, {a} {}%, {b} {}%)",
            self.angle.rem_euclid(360.0).round(),
            p.round(),
            q.round()
        )
    }

    pub(crate) fn parse(text: &str) -> Option<Self> {
        let inner = text.strip_prefix("linear-gradient(")?.strip_suffix(')')?;
        let mut parts = inner.split(", ");
        let angle = parts.next()?.strip_suffix("deg")?.parse().ok()?;
        let mut stop = || -> Option<(String, f32)> {
            let (color, at) = parts.next()?.split_once(' ')?;
            parse_hex(color)?;
            Some((color.to_owned(), at.strip_suffix('%')?.parse().ok()?))
        };
        let stops = [stop()?, stop()?];
        parts.next().is_none().then_some(Self { angle, stops })
    }
}

pub(crate) fn parse_hex(color: &str) -> Option<[u8; 4]> {
    let h = color.strip_prefix('#')?;
    if h.len() != 8 {
        return None;
    }
    let byte = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?, byte(6)?])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gradients_read_back_what_they_write() {
        let g = Gradient {
            angle: -90.0,
            stops: [("#0000001A".into(), 0.0), ("#00000000".into(), 100.0)],
        };
        let text = g.text();
        assert_eq!(
            text,
            "linear-gradient(270deg, #0000001A 0%, #00000000 100%)"
        );
        let back = Gradient::parse(&text).expect("parses");
        assert_eq!(back.angle, 270.0);
        assert_eq!(back.stops, g.stops);
        assert!(Gradient::parse("linear-gradient(to left, red, blue)").is_none());
    }

    fn paint_box(rect: [f32; 4]) -> PaintBox {
        PaintBox {
            rect,
            background: Some("#FFFFFFFF".into()),
            gradient: None,
            border: [0.0; 4],
            border_color: None,
            radii: [0.0; 4],
            what: "box".into(),
            opacity: None,
        }
    }

    #[test]
    fn an_overlay_shot_covers_the_case_and_what_it_paints() {
        let ink = |rect| Ink {
            rect,
            color: "#000000FF".into(),
            what: "glyph".into(),
            text: None,
            word: false,
            ligatures: Vec::new(),
            glyph: true,
            opacity: None,
            covered: false,
            shown: None,
        };
        let cases: [(&str, CasePaint, [f32; 4]); 4] = [
            (
                "the case alone is the case grown by the margin",
                CasePaint {
                    size: [80.5, 32.0],
                    ..CasePaint::default()
                },
                [-12.0, -12.0, 105.0, 56.0],
            ),
            (
                "a popover below and to the right widens it to whole pixels",
                CasePaint {
                    size: [80.0, 32.0],
                    boxes: vec![paint_box([0.0, 36.0, 120.25, 60.0])],
                    ..CasePaint::default()
                },
                [-12.0, -12.0, 145.0, 120.0],
            ),
            (
                "a popover above moves its origin",
                CasePaint {
                    size: [80.0, 32.0],
                    boxes: vec![paint_box([-20.5, -64.0, 120.0, 60.0])],
                    ink: vec![ink([-10.0, -50.0, 6.0, 9.0])],
                    ..CasePaint::default()
                },
                [-33.0, -76.0, 145.0, 120.0],
            ),
            (
                "an empty box takes no room",
                CasePaint {
                    size: [80.0, 32.0],
                    boxes: vec![paint_box([300.0, 300.0, 0.0, 10.0])],
                    ..CasePaint::default()
                },
                [-12.0, -12.0, 104.0, 56.0],
            ),
        ];
        for (what, paint, shot) in cases {
            assert_eq!(overlay_shot(&paint, 12.0, [200.0, 200.0]), shot, "{what}");
        }
        let at_the_edge = CasePaint {
            size: [80.0, 32.0],
            boxes: vec![paint_box([-24.0, 56.0, 400.0, 52.0])],
            ..CasePaint::default()
        };
        assert_eq!(
            overlay_shot(&at_the_edge, 12.0, [24.0, 24.0]),
            [-24.0, -12.0, 412.0, 132.0],
            "a dialog at the page's edge keeps the shot on the page"
        );
        let fullscreen = CasePaint {
            size: [80.0, 32.0],
            boxes: vec![paint_box([-24.0, -24.0, 1000.0, 800.0])],
            ..CasePaint::default()
        };
        assert_eq!(
            overlay_shot(&fullscreen, 12.0, [24.0, 24.0]),
            [-24.0, -24.0, 1000.0, 800.0],
            "a surface filling the window keeps the shot in the window"
        );
    }

    #[test]
    fn a_shot_without_an_origin_is_grown_by_the_margin() {
        let mut paint = CasePaint::default();
        assert_eq!(paint.shot_origin(12.0), [-12.0, -12.0]);
        paint.shot_origin = Some([-30.0, -12.0]);
        assert_eq!(paint.shot_origin(12.0), [-30.0, -12.0]);
    }
}
