//! Compares the two captures case by case. Every difference beyond a
//! tolerance is a finding, named with both values; a case passes only with
//! no findings and no unmeasured paint.

use std::{cell::RefCell, collections::BTreeMap, fmt::Write as _, fs, path::Path};

use image::{DynamicImage, Rgba, RgbaImage, imageops};
use serde::Serialize;

use crate::{
    fonts::named_as_web,
    format::{
        Capture, Case, CasePaint, Decoration, Fuzzy, Gradient, Ink, Mask, PaintBox, PaintShadow,
        RunWidth, TextLine, parse_hex,
    },
    render::{MARGIN, SCALE, save_png},
};
use gpui_asterism::tokens::{Mode, themes};

/// How far two values may differ and still be the same paint. Layout and
/// color are exact up to float and 8-bit rounding; glyph ink allows a pixel
/// because each rasterizer rounds glyph bitmaps outward differently.
pub(crate) struct Tolerance {
    pub geometry: f32,
    pub radius: f32,
    pub border: f32,
    pub color: u8,
    pub glyph: f32,
    pub blur: f32,
    /// A screenshot pixel differs when a channel differs by more than this.
    pub pixel: u8,
    /// Differing screenshot pixels a case may have unless it declares
    /// `fuzzy`.
    pub differing_pixels: u32,
}

pub(crate) const TOLERANCE: Tolerance = Tolerance {
    geometry: 0.5,
    radius: 0.5,
    border: 0.25,
    color: 2,
    glyph: 0.75,
    blur: 0.5,
    pixel: 32,
    differing_pixels: 100,
};

#[derive(Debug, Serialize)]
pub(crate) struct CaseResult {
    pub theme: String,
    pub mode: String,
    pub case: String,
    pub pass: bool,
    pub findings: Vec<String>,
    /// Accepted platform differences, listed so they stay visible.
    pub notes: Vec<String>,
    /// Screenshot pixels that differ beyond rasterizer noise (`pixel_diff`).
    pub differing_pixels: u32,
    /// The largest channel difference among them.
    pub max_delta: u8,
    /// Where they lie: `[x, y, width, height]` in CSS pixels from the case's
    /// top-left corner, as a case's `fuzzy.rect`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diff_bounds: Option<[f32; 4]>,
    /// The side-by-side image, when a pixel differs or the case fails.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diff_image: Option<String>,
}

/// Reads the web side's screenshots from `dir`, keeping the last that held
/// several cases for the next of them.
pub(crate) struct WebShots<'a> {
    dir: &'a Path,
    page: Option<(String, RgbaImage)>,
}

impl<'a> WebShots<'a> {
    pub(crate) fn new(dir: &'a Path) -> Self {
        Self { dir, page: None }
    }

    fn get(&mut self, case: &CasePaint) -> Result<RgbaImage, String> {
        let Some([x, y, w, h]) = case.shot_rect else {
            return load(&self.dir.join(&case.shot));
        };
        if self
            .page
            .as_ref()
            .is_none_or(|(name, _)| *name != case.shot)
        {
            self.page = Some((case.shot.clone(), load(&self.dir.join(&case.shot))?));
        }
        let (_, page) = self.page.as_ref().expect("loaded above");
        Ok(imageops::crop_imm(page, x, y, w, h).to_image())
    }
}

/// Compares one case's two captures: `web`'s `index`th, whose screenshot is
/// among `shots`, and GPUI's with its screenshot.
pub(crate) fn compare(
    case: &Case,
    web: &Capture,
    index: usize,
    g: &CasePaint,
    mut gpui_shot: RgbaImage,
    shots: &mut WebShots<'_>,
) -> Result<CaseResult, String> {
    let w = &web.cases[index];
    let mut findings = Vec::new();
    let mut notes = Vec::new();
    let (mut w, g, unseen) = without_hidden(w, g, &mut notes);
    w.boxes.iter_mut().for_each(fill_side_rule);
    let (w, g, unseen) = (&w, &g, &unseen);
    let runs = TextRuns::new(&w.ink, &w.runs, &w.boxes);
    // CSS pixels from the case's corner to device pixels in its
    // screenshots, which start where the web side's does.
    let origin = w.shot_origin(web.margin);
    let to_shot = |[x, y, right, bottom]: [f32; 4]| {
        [
            x - origin[0],
            y - origin[1],
            right - origin[0],
            bottom - origin[1],
        ]
        .map(|v| v * SCALE)
    };
    // An overlay's screenshot runs from the whole pixel before what it
    // paints to the one after, so a box Chrome places 0.06px left of
    // GPUI's can start or end the web's a pixel further out. The boxes
    // are compared on their own; the screenshots over the same area.
    let gpui_origin = g.shot_origin(MARGIN);
    if (0..2).any(|k| (gpui_origin[k] - origin[k]).abs() > 1.0) {
        findings.push(format!(
            "screenshot origin: web {origin:?}, gpui {gpui_origin:?} from the case's corner"
        ));
    }
    compare_case(
        w,
        g,
        &runs,
        origin,
        page_color(&web.theme, &web.mode),
        &mut findings,
        &mut notes,
    );
    let web_shot = shots.get(w)?;
    if g.shot_origin.is_some() {
        #[expect(clippy::cast_possible_truncation, reason = "whole CSS pixels")]
        let by = [0, 1].map(|k| ((gpui_origin[k] - origin[k]) * SCALE).round() as i64);
        gpui_shot = reframe(&gpui_shot, by, web_shot.dimensions());
    }
    let masks = text_masks(w, g, &Faces::of(w, g));
    // A decoration's line crosses its text's masks; the glyphs' ink is
    // what lies off it.
    let bands = decoration_bands(&w.decorations, &g.decorations);
    let ink_masks: Vec<TextMask> = masks
        .iter()
        .map(|m| TextMask {
            areas: without_bands(&m.areas, &bands),
            covered: Vec::new(),
            text: m.text.clone(),
            ..*m
        })
        .collect();
    text_ink(
        &mut findings,
        &mut notes,
        &runs,
        &ink_masks,
        &web_shot,
        &gpui_shot,
        origin,
        case.fuzzy.as_ref(),
    );
    let glyphs = masks
        .iter()
        .flat_map(|m| m.areas.iter().chain(&m.covered))
        .chain(unseen)
        .map(|[x, y, width, height]| to_shot([*x, *y, x + width, y + height]))
        .collect::<Vec<_>>();
    // What text rounding moved may move as far in the screenshots,
    // there and nowhere else.
    let moved = runs
        .moved
        .borrow()
        .iter()
        .map(|&([x, y, width, height], by)| {
            let area = to_shot([x - 1.0, y - 1.0, x + width + by + 1.0, y + height + 1.0]);
            (area, [SHIFT.max((by * SCALE).ceil() as i64), SHIFT])
        })
        .chain(
            runs.lifted
                .borrow()
                .iter()
                .map(|&([x, y, width, height], by)| {
                    let area = to_shot([x - 1.0, y - 1.0, x + width + 1.0, y + height + by + 1.0]);
                    (area, [SHIFT, SHIFT.max((by * SCALE).ceil() as i64)])
                }),
        )
        .collect::<Vec<_>>();
    let fuzzy = case.fuzzy.as_ref();
    let fuzzy_rect = fuzzy.map(|f| {
        let [x, y, width, height] = f.rect;
        to_shot([x, y, x + width, y + height])
    });
    let diff = pixel_diff(&web_shot, &gpui_shot, &glyphs, &moved, fuzzy_rect);
    judge_pixels(&diff, fuzzy, &mut findings, &mut notes);
    // A case that matches pixel for pixel has nothing to look at.
    let path = shots.dir.join(format!("diff-{index}.png"));
    let _ = fs::remove_file(&path);
    let diff_image = (!findings.is_empty() || diff.pixels > 0)
        .then(|| {
            let sheet = diff_sheet(&web_shot, &gpui_shot, &diff, &glyphs, fuzzy_rect);
            save_png(&sheet, &path)?;
            Ok::<_, String>(path.display().to_string())
        })
        .transpose()?;
    Ok(CaseResult {
        theme: web.theme.clone(),
        mode: web.mode.clone(),
        case: w.name.clone(),
        pass: findings.is_empty(),
        findings,
        notes,
        differing_pixels: diff.pixels,
        max_delta: diff.max_delta,
        diff_bounds: diff.bounds.map(|[l, t, r, b]| {
            #[expect(clippy::cast_precision_loss, reason = "screenshot sizes")]
            let css = |v: u32, at: f32| v as f32 / SCALE + at;
            let (l, t) = (css(l, origin[0]), css(t, origin[1]));
            [l, t, css(r, origin[0]) - l, css(b, origin[1]) - t]
        }),
        diff_image,
    })
}

fn compare_case(
    w: &CasePaint,
    g: &CasePaint,
    runs: &TextRuns,
    origin: [f32; 2],
    page: [u8; 4],
    findings: &mut Vec<String>,
    notes: &mut Vec<String>,
) {
    let backdrop = Backdrop {
        page,
        boxes: &w.boxes,
    };
    for warning in &w.warnings {
        findings.push(format!("web: {warning}"));
    }
    for warning in &g.warnings {
        findings.push(format!("gpui: {warning}"));
    }
    runs.check(
        findings,
        notes,
        "size width",
        w.size[0],
        g.size[0],
        TOLERANCE.geometry,
        [0.0, runs.across([0.0, 0.0, w.size[0], w.size[1]])],
        // A wider case is a wider screenshot: its extra columns at the right.
        Some([
            w.size[0] - origin[0],
            origin[1],
            0.0,
            w.size[1] - 2.0 * origin[1],
        ]),
    );
    num(
        findings,
        "size height",
        w.size[1],
        g.size[1],
        TOLERANCE.geometry,
    );

    let gpui_boxes = unmasked(&w.masks, &g.boxes, notes);
    let g_boxes = &gpui_boxes;
    let pairs = match_by(&w.boxes, g_boxes, |b| b.rect, box_unlike);
    let faces = Faces::of(w, g);
    for (wi, gi) in &pairs.matched {
        let lift = baseline_anchor(&w.boxes[*wi], &w.ink, &faces);
        let behind = backdrop.behind(w.boxes[*wi].rect, *wi);
        let under = backdrop.faded_under(w.boxes[*wi].rect, *wi);
        let (mut web, gpui) = (w.boxes[*wi].clone(), &g_boxes[*gi]);
        let nested = web
            .opacity
            .zip(web.background.as_deref())
            .zip(gpui.background.as_deref())
            .and_then(|((o, ink), painted)| {
                backdrop.in_outer_group(web.rect, *wi, ink, o, painted)
            });
        if let Some((shown, outer)) = nested {
            notes.push(nested_fade(
                &format!("box {} background", web.what),
                web.background.as_deref(),
                &shown,
                outer,
            ));
            web.background = Some(shown);
            web.opacity = Some(outer);
        }
        compare_box(findings, notes, runs, &web, gpui, lift, under, behind);
    }
    for wi in &pairs.web_only {
        findings.push(format!(
            "missing in GPUI: box {}",
            describe_box(&w.boxes[*wi])
        ));
    }
    for gi in &pairs.gpui_only {
        findings.push(format!(
            "extra in GPUI: box {}",
            describe_box(&g_boxes[*gi])
        ));
    }

    let pairs = match_by(
        &w.shadows,
        &g.shadows,
        |s| s.cast,
        |a, b| (a.blur - b.blur).abs(),
    );
    for (wi, gi) in &pairs.matched {
        let shadow = &w.shadows[*wi];
        compare_shadow(
            findings,
            notes,
            runs,
            shadow,
            &g.shadows[*gi],
            backdrop.faded_under(shadow.cast, w.boxes.len()),
            backdrop.behind(shadow.cast, w.boxes.len()),
        );
    }
    for wi in &pairs.web_only {
        findings.push(format!(
            "missing in GPUI: shadow {}",
            describe_shadow(&w.shadows[*wi])
        ));
    }
    for gi in &pairs.gpui_only {
        findings.push(format!(
            "extra in GPUI: shadow {}",
            describe_shadow(&g.shadows[*gi])
        ));
    }

    // Glyph positions only mean something when both draw the same faces, so
    // a side that draws glyphs must say with which.
    for (side, paint) in [("web", w), ("gpui", g)] {
        let glyphs = paint.ink.iter().filter(|i| i.is_glyph()).count();
        if glyphs > 0 && paint.fonts.is_empty() {
            findings.push(format!(
                "fonts: {side} drew {glyphs} glyphs but recorded no font"
            ));
        }
    }
    let g_fonts = named_as_web(&g.fonts, &w.fonts);
    if !w.fonts.is_empty() && !g_fonts.is_empty() && !w.fonts.keys().eq(g_fonts.keys()) {
        findings.push(format!(
            "fonts: web {:?}, gpui {:?}",
            w.fonts.keys().collect::<Vec<_>>(),
            g_fonts.keys().collect::<Vec<_>>()
        ));
    }

    compare_ink(findings, notes, runs, &w.ink, &g.ink, &faces, &backdrop);
    compare_decorations(findings, &w.decorations, &g.decorations);
}

/// GPUI's strokes for the web decoration `d`: those centred on the
/// decorated element's rows and within a pixel of its sides.
fn decoration_strokes(d: &Decoration, g: &[Decoration]) -> Vec<usize> {
    let [x, y, width, height] = d.rect;
    (0..g.len())
        .filter(|&i| {
            let [sx, sy, sw, sh] = g[i].rect;
            let (cx, cy) = (sx + sw / 2.0, sy + sh / 2.0);
            cx >= x - 1.0 && cx <= x + width + 1.0 && cy >= y && cy <= y + height
        })
        .collect()
}

/// The band each decoration's strokes cover, grown by half a pixel for
/// the antialiased rows beside them, in CSS pixels.
fn decoration_bands(w: &[Decoration], g: &[Decoration]) -> Vec<[f32; 4]> {
    w.iter()
        .filter_map(|d| {
            let strokes = decoration_strokes(d, g);
            let rects = || strokes.iter().map(|&i| g[i].rect);
            let left = rects().map(|r| r[0]).reduce(f32::min)?;
            let top = rects().map(|r| r[1]).reduce(f32::min)? - 0.5;
            let right = rects().map(|r| r[0] + r[2]).reduce(f32::max)?;
            let bottom = rects().map(|r| r[1] + r[3]).reduce(f32::max)? + 0.5;
            Some([left, top, right - left, bottom - top])
        })
        .collect()
}

/// `areas` without the rows of each band they cross: a glyph's mask over a
/// decoration's line keeps what lies above and below it.
fn without_bands(areas: &[[f32; 4]], bands: &[[f32; 4]]) -> Vec<[f32; 4]> {
    let mut out = areas.to_vec();
    for &[bx, by, bw, bh] in bands {
        out = out
            .into_iter()
            .flat_map(|a @ [x, y, w, h]| {
                let crosses = x < bx + bw && bx < x + w && y < by + bh && by < y + h;
                if !crosses {
                    return vec![a];
                }
                let above = [x, y, w, by - y];
                let below = [x, by + bh, w, y + h - (by + bh)];
                [above, below].into_iter().filter(|r| r[3] > 0.0).collect()
            })
            .collect();
    }
    out
}

/// GPUI's strokes for each web decoration lie on the decorated element's
/// rows, span its text to within a pixel at each end (Chrome strokes from
/// and to whole pixels) and have its color: that of the most opaque stroke,
/// as the rest are the antialiased rows beside it. Where on those rows the
/// line lies, and how it is dashed, the screenshots compare.
fn compare_decorations(findings: &mut Vec<String>, w: &[Decoration], g: &[Decoration]) {
    let mut used = vec![false; g.len()];
    for d in w {
        let [x, _, width, _] = d.rect;
        let strokes = decoration_strokes(d, g);
        if strokes.is_empty() {
            findings.push(format!(
                "missing in GPUI: {} {:?} {}",
                d.what, d.rect, d.color
            ));
            continue;
        }
        for &i in &strokes {
            used[i] = true;
        }
        let left = strokes
            .iter()
            .map(|&i| g[i].rect[0])
            .fold(f32::MAX, f32::min);
        let right = strokes
            .iter()
            .map(|&i| g[i].rect[0] + g[i].rect[2])
            .fold(f32::MIN, f32::max);
        num(findings, &format!("{} left", d.what), x, left, 1.0);
        num(
            findings,
            &format!("{} right", d.what),
            x + width,
            right,
            1.0,
        );
        let alpha = |c: &str| parse_hex(c).map_or(0, |c| c[3]);
        let opaque = strokes
            .iter()
            .map(|&i| g[i].color.as_str())
            .max_by_key(|c| alpha(c));
        color(
            findings,
            &format!("{} color", d.what),
            Some(&d.color),
            opaque,
        );
    }
    let extra: Vec<&Decoration> = (0..g.len()).filter(|&i| !used[i]).map(|i| &g[i]).collect();
    if let Some(first) = extra.first() {
        findings.push(format!(
            "extra in GPUI: {} decoration stroke(s), the first {} {:?} {}",
            extra.len(),
            first.what,
            first.rect,
            first.color
        ));
    }
}

/// The fonts GPUI drew a case with, by family, with their ascent and
/// descent per em, and the family Chrome drew each text run with.
#[derive(Debug, Default)]
struct Faces {
    metrics: BTreeMap<String, [f32; 2]>,
    runs: BTreeMap<u32, String>,
}

impl Faces {
    fn of(w: &CasePaint, g: &CasePaint) -> Self {
        Self {
            metrics: named_as_web(&g.font_metrics, &w.fonts),
            runs: w.run_fonts.clone(),
        }
    }

    /// The metrics of the face that drew a glyph on `line`: the family
    /// Chrome drew its run with; else the only face; else the one whose
    /// ascent and descent Chrome rounds to those it measured for the line
    /// (as `baseline_shift` describes), when no face with other metrics
    /// rounds to them too.
    fn of_line(&self, line: &TextLine) -> Option<[f32; 2]> {
        if let Some(per_em) = self.runs.get(&line.run).and_then(|f| self.metrics.get(f)) {
            return Some(*per_em);
        }
        let metrics: Vec<&[f32; 2]> = self.metrics.values().collect();
        if let [only] = metrics.as_slice() {
            return Some(**only);
        }
        face_fitting(line, &metrics)
    }
}

fn face_fitting(line: &TextLine, metrics: &[&[f32; 2]]) -> Option<[f32; 2]> {
    let rounds_to_line = |per_em: &&&[f32; 2]| {
        let [ascent, descent] = per_em.map(|m| m * line.size);
        let (mut a, mut d) = (ascent.round(), descent.round());
        if d < descent && a >= 1.0 {
            a -= 1.0;
            d += 1.0;
        }
        a == line.ascent && d == line.descent
    };
    let mut fits = metrics.iter().filter(rounds_to_line);
    let face = fits.next()?;
    fits.all(|other| other == face).then_some(**face)
}

/// `img`, a screenshot that starts `by` device pixels right of and below
/// another, redrawn over that one's area, `size`. What it did not capture
/// repeats its edge: the margin's page background.
fn reframe(img: &RgbaImage, [dx, dy]: [i64; 2], (width, height): (u32, u32)) -> RgbaImage {
    let (w, h) = (i64::from(img.width()), i64::from(img.height()));
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "clamped to the image"
    )]
    RgbaImage::from_fn(width, height, |x, y| {
        let x = (i64::from(x) - dx).clamp(0, w - 1);
        let y = (i64::from(y) - dy).clamp(0, h - 1);
        *img.get_pixel(x as u32, y as u32)
    })
}

fn load(path: &Path) -> Result<RgbaImage, String> {
    let image = image::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    // Chrome's screenshots are RGB, which `into_rgba8` converts through the
    // image's color space, a pixel at a time.
    let DynamicImage::ImageRgb8(rgb) = image else {
        return Ok(image.into_rgba8());
    };
    let (width, height) = rgb.dimensions();
    let rgba = rgb
        .as_raw()
        .as_chunks::<3>()
        .0
        .iter()
        .flat_map(|&[r, g, b]| [r, g, b, 255])
        .collect();
    Ok(RgbaImage::from_raw(width, height, rgba).expect("four bytes for each pixel"))
}

fn num(findings: &mut Vec<String>, what: &str, web: f32, gpui: f32, tolerance: f32) {
    if (web - gpui).abs() > tolerance + 1e-3 {
        findings.push(format!(
            "{what}: web {web}, gpui {gpui} ({:+.2})",
            gpui - web
        ));
    }
}

const TEXT_WIDTH_NOTE: &str = "GPUI rounds each text element's width up to a whole pixel";

/// Where the web side's text elements are and how far GPUI's text rounding
/// can move what follows them. GPUI's text element rounds its width up to a
/// whole pixel (`elements/text.rs` in gpui), so a text element `w` wide
/// in the browser is `ceil(w)` wide in GPUI, and what follows it on its row
/// moves right by the difference. Nothing in a port can change that; any
/// move beyond it is a real difference.
struct TextRuns {
    /// Each text element's ink bounds (over the rows of a painted box it is
    /// alone in), with its run id and how much wider GPUI lays it out.
    runs: Vec<(u32, [f32; 4], f32)>,
    /// Areas whose rightward move was accepted, with the move, in CSS pixels:
    /// the screenshot comparison lets pixels there move as far.
    moved: RefCell<Vec<([f32; 4], f32)>>,
    /// Areas whose move up or down onto Chrome's baseline was accepted
    /// (`baseline_anchor`), with the move, in CSS pixels.
    lifted: RefCell<Vec<([f32; 4], f32)>>,
    /// The web side's painted boxes, which a box that fills one's width
    /// widens with (`stretch`).
    holders: Vec<[f32; 4]>,
}

/// How much wider GPUI lays out a text element the browser makes `width`
/// wide: `ceil(width) - width`. Chrome and GPUI shape the same text a few
/// hundredths of a pixel apart, so a width just under a whole pixel can
/// round up past it in GPUI.
fn rounding(width: Option<f32>) -> f32 {
    const SHAPING: f32 = 0.02;
    width.map_or(1.0, |w| (w + SHAPING).ceil() - w)
}

impl TextRuns {
    /// A text element alone in a painted box (a key, a badge) is that box in
    /// its row: the box moves what follows it on all the rows it spans, not
    /// only those its ink does. `boxes` are the web side's painted boxes.
    fn new(ink: &[Ink], widths: &[RunWidth], boxes: &[PaintBox]) -> Self {
        let mut runs = BTreeMap::<u32, [f32; 4]>::new();
        for ink in ink {
            let Some(text) = ink.text else { continue };
            let [x, y, w, h] = ink.rect;
            runs.entry(text.run)
                .and_modify(|r| {
                    let (right, bottom) = ((r[0] + r[2]).max(x + w), (r[1] + r[3]).max(y + h));
                    r[0] = r[0].min(x);
                    r[1] = r[1].min(y);
                    r[2] = right - r[0];
                    r[3] = bottom - r[1];
                })
                .or_insert(ink.rect);
        }
        // A run that paints nothing is placed by its layout box.
        for w in widths {
            if let Some(rect) = w.rect {
                runs.entry(w.run).or_insert(rect);
            }
        }
        let width = |run: u32| widths.iter().find(|w| w.run == run).map(|w| w.width);
        const SLACK: f32 = 0.5;
        let holds = |b: [f32; 4], r: [f32; 4]| {
            r[0] >= b[0] - SLACK
                && r[1] >= b[1] - SLACK
                && r[0] + r[2] <= b[0] + b[2] + SLACK
                && r[1] + r[3] <= b[1] + b[3] + SLACK
        };
        let rows = |run: u32, rect: [f32; 4]| {
            let alone = |b: &[f32; 4]| {
                runs.iter().all(|(other, o)| {
                    *other == run || {
                        let (cx, cy) = (o[0] + o[2] / 2.0, o[1] + o[3] / 2.0);
                        !(cx >= b[0] && cx <= b[0] + b[2] && cy >= b[1] && cy <= b[1] + b[3])
                    }
                })
            };
            let chip = boxes
                .iter()
                .map(|b| b.rect)
                .filter(|b| holds(*b, rect) && alone(b))
                .min_by(|a, b| (a[2] * a[3]).total_cmp(&(b[2] * b[3])));
            match chip {
                Some(b) => {
                    let (top, bottom) = (rect[1].min(b[1]), (rect[1] + rect[3]).max(b[1] + b[3]));
                    [rect[0], top, rect[2], bottom - top]
                }
                None => rect,
            }
        };
        Self {
            runs: runs
                .iter()
                .map(|(&run, &rect)| (run, rows(run, rect), rounding(width(run))))
                .collect(),
            moved: RefCell::new(Vec::new()),
            lifted: RefCell::new(Vec::new()),
            holders: boxes.iter().map(|b| b.rect).collect(),
        }
    }

    fn overlaps_rows(run: [f32; 4], top: f32, bottom: f32) -> bool {
        run[1] < bottom && top < run[1] + run[3]
    }

    /// How far the text elements wholly left of `x` on the rows from `top`
    /// to `bottom`, other than `own`, can move what starts at `x`.
    fn before(&self, x: f32, top: f32, bottom: f32, own: Option<u32>) -> f32 {
        // Ink can overhang its element's advance a little.
        const OVERHANG: f32 = 1.0;
        side_by_side(
            self.runs
                .iter()
                .filter(|(id, r, _)| {
                    Some(*id) != own
                        && r[0] + r[2] <= x + OVERHANG
                        && Self::overlaps_rows(*r, top, bottom)
                })
                .map(|(_, r, extra)| (*r, *extra)),
        )
    }

    /// How much the text elements side by side within `rect` can widen it:
    /// the most on any one row.
    fn across(&self, rect: [f32; 4]) -> f32 {
        const EDGE: f32 = 1.0;
        let inside: Vec<([f32; 4], f32)> = self
            .runs
            .iter()
            .map(|(_, r, extra)| (*r, *extra))
            .filter(|(r, _)| r[0] >= rect[0] - EDGE && r[0] + r[2] <= rect[0] + rect[2] + EDGE)
            .filter(|(r, _)| Self::overlaps_rows(*r, rect[1], rect[1] + rect[3]))
            .collect();
        inside
            .iter()
            .map(|(r, _)| {
                side_by_side(
                    inside
                        .iter()
                        .copied()
                        .filter(|(o, _)| Self::overlaps_rows(*o, r[1], r[1] + r[3])),
                )
            })
            .fold(0.0, f32::max)
    }

    /// How much GPUI's text rounding can widen `rect`: the text side by
    /// side in it, or, when it fills a painted box's width (the same inset
    /// on both sides, as a divider in a menu), the text that widens that box
    /// on any of its rows.
    fn stretch(&self, rect: [f32; 4]) -> f32 {
        const INSET: f32 = 0.5;
        let fills = |b: &&[f32; 4]| {
            let (left, right) = (rect[0] - b[0], b[0] + b[2] - rect[0] - rect[2]);
            b[2] > rect[2]
                && left >= -INSET
                && right >= -INSET
                && (left - right).abs() <= INSET
                && rect[1] >= b[1] - INSET
                && rect[1] + rect[3] <= b[1] + b[3] + INSET
        };
        self.holders
            .iter()
            .filter(fills)
            .map(|b| self.across(*b))
            .fold(self.across(rect), f32::max)
    }

    /// How far the text elements on the rows from `top` to `bottom` that
    /// reach past `x`, `own` among them, can move what starts at `x` left.
    /// Content anchored at a row's end (`margin-left: auto`, an end slot)
    /// grows to the left when GPUI widens it or what follows it.
    fn after(&self, x: f32, top: f32, bottom: f32) -> f32 {
        const OVERHANG: f32 = 1.0;
        self.runs
            .iter()
            .filter(|(_, r, _)| r[0] + r[2] > x + OVERHANG && Self::overlaps_rows(*r, top, bottom))
            .map(|(_, _, extra)| extra)
            .sum()
    }

    /// How much GPUI's text rounding can narrow `rect`, which GPUI starts
    /// at `gpui_x`: a box that fills what its row leaves (`flex: 1`
    /// between text cells) narrows by as much as its start was pushed right,
    /// plus what can pull its end left.
    fn narrows(&self, rect: [f32; 4], gpui_x: f32) -> f32 {
        let [x, y, width, height] = rect;
        let pushed = (gpui_x - x).clamp(0.0, self.before(x, y, y + height, None));
        pushed + self.after(x + width, y, y + height)
    }

    /// How far GPUI's text rounding can move a left edge at `x`: left and
    /// right.
    fn moves(&self, x: f32, top: f32, bottom: f32, own: Option<u32>) -> [f32; 2] {
        [self.after(x, top, bottom), self.before(x, top, bottom, own)]
    }

    /// Compares a left edge or width that GPUI's text rounding can push left
    /// or right (or widen) by up to `allowance` pixels (left, right) beyond
    /// `tolerance`. `area` is what moves when it does, for the screenshot
    /// comparison.
    fn check(
        &self,
        findings: &mut Vec<String>,
        notes: &mut Vec<String>,
        what: &str,
        web: f32,
        gpui: f32,
        tolerance: f32,
        [left, right]: [f32; 2],
        area: Option<[f32; 4]>,
    ) {
        let moved = gpui - web;
        let allowance = if moved < 0.0 { left } else { right };
        let rounded = allowance > 0.0 && moved.abs() <= tolerance.max(0.0) + allowance + 1e-3;
        // The screenshot comparison allows less movement than `tolerance`
        // (`SHIFT`), so a move text rounding explains is passed on to it
        // even when the edge itself is within tolerance.
        if rounded
            && moved.abs() > SHIFT as f32 / SCALE + 1e-3
            && let Some([x, y, width, height]) = area
        {
            // The screenshot comparison lets pixels move right from the
            // area; a leftward move starts that far further left.
            let start = x + moved.min(0.0);
            self.moved
                .borrow_mut()
                .push(([start, y, width, height], moved.abs()));
        }
        if rounded && moved.abs() > tolerance + 1e-3 {
            notes.push(format!(
                "{what}: web {web}, gpui {gpui} ({TEXT_WIDTH_NOTE}; up to {allowance:.2} on its row)"
            ));
        } else {
            num(findings, what, web, gpui, tolerance);
        }
    }
}
fn color(findings: &mut Vec<String>, what: &str, web: Option<&str>, gpui: Option<&str>) {
    // Channels compare premultiplied: what a color adds to the page. A faint
    // overlay's channels can differ a lot without a visible difference.
    let premultiplied = |c: [u8; 4]| {
        let a = f32::from(c[3]) / 255.0;
        [
            f32::from(c[0]) * a,
            f32::from(c[1]) * a,
            f32::from(c[2]) * a,
            f32::from(c[3]),
        ]
    };
    let same = match (web.and_then(parse_hex), gpui.and_then(parse_hex)) {
        (None, None) => true,
        (Some(a), Some(b)) => premultiplied(a)
            .iter()
            .zip(premultiplied(b))
            .all(|(x, y)| (x - y).abs() <= f32::from(TOLERANCE.color) + 0.5),
        _ => false,
    };
    if !same {
        findings.push(format!(
            "{what}: web {}, gpui {}",
            web.unwrap_or("none"),
            gpui.unwrap_or("none")
        ));
    }
}

/// A box faded with `opacity` paints its border over its own background and
/// then fades both together. This returns that border blended over the
/// background and faded, as a hex color.
fn group_border(border: Option<&str>, background: Option<&str>, opacity: f32) -> Option<String> {
    // A box with no background shows its border straight over what is
    // behind the group.
    let (b, f) = (
        parse_hex(border?)?,
        parse_hex(background.unwrap_or("#00000000"))?,
    );
    // An 8-bit alpha faded by half can unfade to a little over 1.
    let alpha = |c: [u8; 4]| (f32::from(c[3]) / 255.0 / opacity).min(1.0);
    let (ba, fa) = (alpha(b), alpha(f));
    let out = ba + fa * (1.0 - ba);
    if out <= 0.0 {
        return None;
    }
    let ch =
        |k: usize| ((f32::from(b[k]) * ba + f32::from(f[k]) * fa * (1.0 - ba)) / out).round() as u8;
    let a = (out * opacity * 255.0).round() as u8;
    Some(format!("#{:02X}{:02X}{:02X}{a:02X}", ch(0), ch(1), ch(2)))
}

/// The page color under a theme and mode's cases, `--color-background-body`.
fn page_color(theme: &str, mode: &str) -> [u8; 4] {
    let tokens =
        themes::by_name(theme)
            .zip(Mode::from_name(mode))
            .map(|(theme, mode)| match mode {
                Mode::Light => &theme.light,
                Mode::Dark => &theme.dark,
            });
    tokens.map_or([255; 4], |t| {
        let c = t.color.background_body;
        [c.r, c.g, c.b, c.a]
    })
}

/// What a faded group sits on: the opaque web boxes painted before it, over
/// the page.
pub(crate) struct Backdrop<'a> {
    page: [u8; 4],
    boxes: &'a [PaintBox],
}

impl Backdrop<'_> {
    /// The background of the faded box, among the first `before` web boxes,
    /// that holds `rect`: what the group shows under a translucent ink or
    /// box there before fading it.
    fn faded_under(&self, rect: [f32; 4], before: usize) -> Option<&str> {
        let [x, y, w, h] = rect;
        self.boxes[..before.min(self.boxes.len())]
            .iter()
            .rev()
            .filter(|b| b.opacity.is_some())
            .find(|b| {
                let [bx, by, bw, bh] = b.rect;
                bx <= x + 0.5 && by <= y + 0.5 && bx + bw >= x + w - 0.5 && by + bh >= y + h - 0.5
            })
            .and_then(|b| b.background.as_deref())
    }

    /// What `web`, an opaque color in a group faded to `opacity`, shows in
    /// the box around it that a group further out fades less, as that group
    /// fades it, and the outer group's opacity. The browser composites the
    /// inner group first, over that box. None when `gpui` did not paint it
    /// with the outer group's fade.
    fn in_outer_group(
        &self,
        rect: [f32; 4],
        before: usize,
        web: &str,
        opacity: f32,
        gpui: &str,
    ) -> Option<(String, f32)> {
        let [x, y, w, h] = rect;
        let ink = parse_hex(web)?;
        let opaque = |c: [u8; 4], opacity: f32| f32::from(c[3]) / 255.0 / opacity >= 0.97;
        if !opaque(ink, opacity) {
            return None;
        }
        let (under, outer) = self.boxes[..before.min(self.boxes.len())]
            .iter()
            .rev()
            .filter_map(|b| {
                let outer = b.opacity.filter(|outer| *outer > opacity + 0.01)?;
                let [bx, by, bw, bh] = b.rect;
                let holds = bx <= x + 0.5
                    && by <= y + 0.5
                    && bx + bw >= x + w - 0.5
                    && by + bh >= y + h - 0.5;
                let [r, g, b, a] = parse_hex(b.background.as_deref()?)?;
                (holds && opaque([r, g, b, a], outer)).then_some(([r, g, b, 255], outer))
            })
            .next()?;
        let alpha = (outer * 255.0).round() as u8;
        if parse_hex(gpui)?[3].abs_diff(alpha) > 1 {
            return None;
        }
        let [r, g, b, _] = parse_hex(&composited(ink, opacity / outer, under)?)?;
        Some((format!("#{r:02X}{g:02X}{b:02X}{alpha:02X}"), outer))
    }

    /// The opaque color behind `rect`: the unfaded boxes among the first
    /// `before` web boxes that hold it, blended in order over the page.
    fn behind(&self, rect: [f32; 4], before: usize) -> [u8; 4] {
        let [x, y, w, h] = rect;
        self.boxes[..before.min(self.boxes.len())]
            .iter()
            .filter(|b| b.opacity.is_none())
            .filter_map(|b| {
                let [bx, by, bw, bh] = b.rect;
                let holds = bx <= x + 0.5
                    && by <= y + 0.5
                    && bx + bw >= x + w - 0.5
                    && by + bh >= y + h - 0.5;
                let c = parse_hex(b.background.as_deref()?)?;
                holds.then_some(c)
            })
            .fold(self.page, |under, c| {
                composited(c, f32::from(c[3]) / 255.0, under)
                    .and_then(|shown| parse_hex(&shown))
                    .unwrap_or(under)
            })
    }
}

/// The note for a color [`Backdrop::in_outer_group`] resolves.
fn nested_fade(what: &str, web: Option<&str>, shown: &str, outer: f32) -> String {
    format!(
        "{what}: web {} in a faded group inside one faded to {outer} compared as {shown}, what the inner group shows there (GPUI has no group opacity)",
        web.unwrap_or("none")
    )
}

/// An opaque color faded with its group to `opacity` over `backdrop`, which
/// is what a browser composites: the color GPUI, which has no group opacity,
/// paints for it. None when the color was not opaque before the fade.
fn group_faded(web: &str, opacity: f32, backdrop: [u8; 4]) -> Option<String> {
    let c = parse_hex(web)?;
    if f32::from(c[3]) / 255.0 / opacity < 0.97 {
        return None;
    }
    composited(c, opacity, backdrop)
}

/// The opaque color `c` shows at `opacity` over an opaque `backdrop`.
fn composited(c: [u8; 4], opacity: f32, backdrop: [u8; 4]) -> Option<String> {
    if backdrop[3] < 255 {
        return None;
    }
    let ch = |k: usize| {
        (f32::from(c[k]) * opacity + f32::from(backdrop[k]) * (1.0 - opacity)).round() as u8
    };
    Some(format!("#{:02X}{:02X}{:02X}FF", ch(0), ch(1), ch(2)))
}

/// [`color`], also accepting what the web's color in a group faded to
/// `opacity` shows over `backdrop`, painted opaque (a note says so). A
/// translucent color shows over `under`, the group's own background there
/// (as faded on the web side), before the group fades.
fn faded_color(
    findings: &mut Vec<String>,
    notes: &mut Vec<String>,
    what: &str,
    web: Option<&str>,
    gpui: Option<&str>,
    opacity: Option<f32>,
    under: Option<&str>,
    backdrop: [u8; 4],
) {
    let mut found = Vec::new();
    color(&mut found, what, web, gpui);
    if found.is_empty() {
        return;
    }
    let shown = opacity.zip(web).and_then(|(o, w)| {
        // GPUI paints a layer over the group's fill opaque even where both
        // are translucent, as it has to cover the faded fill under it.
        let over = under.and_then(|u| parse_hex(&group_border(Some(w), Some(u), o)?));
        let shown = match over {
            Some(c) => composited(c, f32::from(c[3]) / 255.0, backdrop),
            None => group_faded(w, o, backdrop),
        };
        Some((o, shown?))
    });
    if let Some((o, shown)) = shown {
        let mut still = Vec::new();
        color(&mut still, what, Some(&shown), gpui);
        if still.is_empty() {
            notes.push(format!(
                "{what}: web {} in a group faded to {o}, gpui {} (GPUI has no group opacity: it paints what the group shows over #{:02X}{:02X}{:02X})",
                web.unwrap_or("none"),
                gpui.unwrap_or("none"),
                backdrop[0],
                backdrop[1],
                backdrop[2]
            ));
            return;
        }
    }
    findings.extend(found);
}

/// A box's right edge moves by its x and width moves together, each within
/// what text rounding allows; the screenshots let its pixels move as far.
fn right_edge_moved(runs: &TextRuns, w: &PaintBox, g: &PaintBox) {
    let [x, y, width, height] = w.rect;
    let moved_x = g.rect[0] - x;
    let moved = g.rect[0] + g.rect[2] - x - width;
    if moved.abs() <= moved_x.abs().max((g.rect[2] - width).abs()) {
        return;
    }
    let [left, right] = runs.moves(x, y, y + height, None);
    let allowance = if moved < 0.0 {
        left + runs.after(x + width, y, y + height)
    } else {
        right + runs.stretch(w.rect)
    };
    if allowance > 0.0 && moved.abs() <= TOLERANCE.geometry + allowance + 1e-3 {
        runs.moved
            .borrow_mut()
            .push(([x + moved.min(0.0), y, width, height], moved.abs()));
    }
}

fn compare_box(
    findings: &mut Vec<String>,
    notes: &mut Vec<String>,
    runs: &TextRuns,
    w: &PaintBox,
    g: &PaintBox,
    lift: Option<f32>,
    under: Option<&str>,
    behind: [u8; 4],
) {
    let what = format!("box {}", w.what);
    let [x, y, width, height] = w.rect;
    let unmatched = findings.len();
    runs.check(
        findings,
        notes,
        &format!("{what} x"),
        x,
        g.rect[0],
        TOLERANCE.geometry,
        runs.moves(x, y, y + height, None),
        Some(w.rect),
    );
    let lift = lift.filter(|lift| {
        let (raw, lifted) = (g.rect[1] - w.rect[1], g.rect[1] + lift - w.rect[1]);
        raw.abs() > TOLERANCE.geometry + 1e-3 && lifted.abs() <= TOLERANCE.geometry + 1e-3
    });
    if let Some(lift) = lift {
        let top = w.rect[1].min(g.rect[1]);
        runs.lifted
            .borrow_mut()
            .push(([x, top, width, height], lift.abs()));
        notes.push(format!(
            "{what} y: web {}, gpui {} moved {lift:+.2}px onto Chrome's baseline with its line's glyphs: it sits on that baseline",
            w.rect[1], g.rect[1]
        ));
    } else {
        num(
            findings,
            &format!("{what} y"),
            w.rect[1],
            g.rect[1],
            TOLERANCE.geometry,
        );
    }
    runs.check(
        findings,
        notes,
        &format!("{what} width"),
        width,
        g.rect[2],
        TOLERANCE.geometry,
        [runs.narrows(w.rect, g.rect[0]), runs.stretch(w.rect)],
        Some(w.rect),
    );
    if findings.len() == unmatched {
        right_edge_moved(runs, w, g);
    }
    num(
        findings,
        &format!("{what} height"),
        w.rect[3],
        g.rect[3],
        TOLERANCE.geometry,
    );
    faded_color(
        findings,
        notes,
        &format!("{what} background"),
        w.background.as_deref(),
        g.background.as_deref(),
        w.opacity,
        under,
        behind,
    );
    let gradients = (
        w.gradient.as_deref().map(Gradient::parse),
        g.gradient.as_deref().map(Gradient::parse),
    );
    if let (Some(Some(wg)), Some(Some(gg))) = gradients {
        num(
            findings,
            &format!("{what} gradient angle"),
            wg.angle,
            gg.angle,
            0.5,
        );
        for (k, ((wc, wp), (gc, gp))) in wg.stops.iter().zip(&gg.stops).enumerate() {
            color(
                findings,
                &format!("{what} gradient stop {k}"),
                Some(wc),
                Some(gc),
            );
            num(
                findings,
                &format!("{what} gradient stop {k} position"),
                *wp,
                *gp,
                0.5,
            );
        }
    } else if w.gradient.is_some() || g.gradient.is_some() {
        findings.push(format!(
            "{what} gradient: web {}, gpui {} (gradients are compared by eye; see the diff image)",
            w.gradient.as_deref().unwrap_or("none"),
            g.gradient.as_deref().unwrap_or("none")
        ));
    }
    for (k, side) in ["top", "right", "bottom", "left"].iter().enumerate() {
        num(
            findings,
            &format!("{what} border-{side} width"),
            w.border[k],
            g.border[k],
            TOLERANCE.border,
        );
    }
    if w.border.iter().chain(&g.border).any(|v| *v > 0.0) {
        let blended = w
            .opacity
            .and_then(|o| group_border(w.border_color.as_deref(), w.background.as_deref(), o));
        let mut found = Vec::new();
        color(
            &mut found,
            &format!("{what} border color"),
            w.border_color.as_deref(),
            g.border_color.as_deref(),
        );
        let mut still = Vec::new();
        if !found.is_empty() && blended.is_some() {
            // Pre-blended, and then painted as the faded group shows it.
            let shown = blended
                .as_deref()
                .zip(w.opacity)
                .and_then(|(b, o)| group_faded(b, o, behind));
            color(
                &mut still,
                "",
                blended.as_deref(),
                g.border_color.as_deref(),
            );
            if !still.is_empty() && shown.is_some() {
                still.clear();
                color(&mut still, "", shown.as_deref(), g.border_color.as_deref());
            }
            if still.is_empty() {
                notes.push(format!(
                    "{what} border color: web {} over its background, gpui {} (GPUI fades each quad on its own, so a faded box paints its border pre-blended)",
                    w.border_color.as_deref().unwrap_or("none"),
                    g.border_color.as_deref().unwrap_or("none"),
                ));
                found.clear();
            }
        }
        findings.extend(found);
    }
    // GPUI caps each corner of a styled box at half its shorter side
    // (`Corners::clamp_radii_for_quad_size`); Chrome draws a larger corner
    // while the radii along each side fit, as a stepper button clipped by its
    // column's rounded corner.
    let [_, _, gpui_width, gpui_height] = g.rect;
    let cap = gpui_width.min(gpui_height) / 2.0;
    for (k, corner) in ["top-left", "top-right", "bottom-right", "bottom-left"]
        .iter()
        .enumerate()
    {
        let (web, gpui) = (w.radii[k], g.radii[k]);
        if (web - gpui).abs() > TOLERANCE.radius + 1e-3
            && web > cap
            && (gpui - cap).abs() <= TOLERANCE.radius + 1e-3
        {
            notes.push(format!(
                "{what} {corner} radius: web {web}, gpui {gpui} (GPUI caps a corner at half its box's shorter side, {cap})"
            ));
            continue;
        }
        num(
            findings,
            &format!("{what} {corner} radius"),
            web,
            gpui,
            TOLERANCE.radius,
        );
    }
}

fn compare_shadow(
    findings: &mut Vec<String>,
    notes: &mut Vec<String>,
    runs: &TextRuns,
    w: &PaintShadow,
    g: &PaintShadow,
    under: Option<&str>,
    behind: [u8; 4],
) {
    let what = format!("shadow {}", w.what);
    // A shadow is cast from its box, so text rounding moves and widens it as
    // it does the box; its blur spreads that over the blur's reach.
    let [x, y, width, height] = w.cast;
    let reach = w.blur * 1.5;
    let area = [
        x - reach,
        y - reach,
        width + 2.0 * reach,
        height + 2.0 * reach,
    ];
    runs.check(
        findings,
        notes,
        &format!("{what} cast shape x"),
        x,
        g.cast[0],
        TOLERANCE.geometry,
        runs.moves(x, y, y + height, None),
        Some(area),
    );
    num(
        findings,
        &format!("{what} cast shape y"),
        y,
        g.cast[1],
        TOLERANCE.geometry,
    );
    runs.check(
        findings,
        notes,
        &format!("{what} cast shape width"),
        width,
        g.cast[2],
        TOLERANCE.geometry,
        [runs.narrows(w.cast, g.cast[0]), runs.across(w.cast)],
        Some(area),
    );
    num(
        findings,
        &format!("{what} cast shape height"),
        height,
        g.cast[3],
        TOLERANCE.geometry,
    );
    num(
        findings,
        &format!("{what} blur"),
        w.blur,
        g.blur,
        TOLERANCE.blur,
    );
    faded_color(
        findings,
        notes,
        &format!("{what} color"),
        Some(&w.color),
        Some(&g.color),
        w.opacity,
        under,
        behind,
    );
    if w.inset != g.inset {
        findings.push(format!("{what} inset: web {}, gpui {}", w.inset, g.inset));
    }
    let close = |a: [f32; 4], b: [f32; 4]| {
        a.iter()
            .zip(b)
            .all(|(x, y)| (x - y).abs() <= TOLERANCE.radius)
    };
    if !close(w.radii, g.radii) {
        match w.element_radii {
            // GPUI draws a spread shadow with the box's radii; CSS grows or
            // shrinks them by the spread. Nothing in a port can change that.
            Some(element) if close(element, g.radii) => notes.push(format!(
                "{what}: GPUI keeps the box radii {:?} where CSS uses {:?} (GPUI does not adjust radii by spread)",
                g.radii, w.radii
            )),
            _ => findings.push(format!("{what} radii: web {:?}, gpui {:?}", w.radii, g.radii)),
        }
    }
}

/// Reading order: text lines top to bottom, each left to right, then icons
/// and images the same way. Glyphs side by side, at most their height
/// apart, form a run first (a word, a label, a line of a paragraph), and
/// runs then form lines. A glyph joins a run when at least half of the
/// shorter of the two overlaps; a run joins a line when two fifths of the
/// shorter does, since a run spans its ascenders and descenders. A mark at
/// most half a line tall (a comma) belongs to a line it overlaps at all:
/// it hangs below the baseline by about as much as it rises above it, so
/// the half rule would split it off on one side only. Lines come from
/// glyphs alone: an icon beside a line would stretch it, and a glyph near
/// the stretched edge (an underscore) could then fall on either side of it
/// on the two sides.
///
/// Comparing two captures, use [`reading_orders`]: runs that only partly
/// overlap (a label beside a description that starts half a line higher,
/// key hints centered beside a label and a description) sit near any
/// threshold, and the two renderers' ink edges put them on either side.
fn reading_order(ink: &[Ink]) -> Vec<&Ink> {
    let (glyphs, shapes): (Vec<&Ink>, Vec<&Ink>) = ink.iter().partition(|i| i.is_glyph());
    let mut order = lines(runs(glyphs));
    order.extend(lines(runs(shapes)));
    order
}

/// The web capture's [`reading_order`], and GPUI's glyphs in the same
/// order: each web run of glyphs pairs with the nearest GPUI run of as many
/// glyphs, and its glyphs with that run's, left to right. Runs form the
/// same way in both renderers; how runs join lines does not always. When a
/// run finds no partner within its own height (a ligature, a missing glyph,
/// words a hair closer together in one renderer), GPUI's ink takes its own
/// reading order.
fn reading_orders<'a>(web: &'a [Ink], gpui: &'a [Ink]) -> (Vec<&'a Ink>, Vec<&'a Ink>) {
    let order = reading_order(web);
    let followed = follow(&order, web, gpui);
    (order, followed.unwrap_or_else(|| reading_order(gpui)))
}

fn follow<'a>(order: &[&Ink], web: &[Ink], gpui: &'a [Ink]) -> Option<Vec<&'a Ink>> {
    let glyphs = |ink: &'a [Ink]| ink.iter().filter(|i| i.is_glyph()).collect::<Vec<_>>();
    let web_runs = runs(web.iter().filter(|i| i.is_glyph()).collect());
    let gpui_glyphs = glyphs(gpui);
    let web_count: usize = web_runs.iter().map(|r| r.1.len()).sum();
    if web_count != gpui_glyphs.len() {
        return None;
    }
    let mut gpui_runs: Vec<Option<([f32; 2], Vec<&Ink>)>> =
        runs(gpui_glyphs).into_iter().map(Some).collect();
    let center = |glyphs: &[&Ink]| {
        let [mut left, mut top, mut right, mut bottom] = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for g in glyphs {
            left = left.min(g.rect[0]);
            top = top.min(g.rect[1]);
            right = right.max(g.rect[0] + g.rect[2]);
            bottom = bottom.max(g.rect[1] + g.rect[3]);
        }
        ([(left + right) / 2.0, (top + bottom) / 2.0], bottom - top)
    };
    // Each web glyph's partner, keyed by where the web glyph lives.
    let mut partner: BTreeMap<*const Ink, &'a Ink> = BTreeMap::new();
    for (_, run) in &web_runs {
        let ([x, y], height) = center(run);
        let nearest = gpui_runs
            .iter()
            .enumerate()
            .filter_map(|(k, r)| r.as_ref().map(|r| (k, r)))
            .filter(|(_, r)| r.1.len() == run.len())
            .map(|(k, r)| {
                let ([gx, gy], _) = center(&r.1);
                (k, (gx - x).hypot(gy - y))
            })
            .filter(|&(_, distance)| distance <= height)
            .min_by(|a, b| a.1.total_cmp(&b.1))?
            .0;
        let (_, matched) = gpui_runs[nearest].take()?;
        for (w, g) in run.iter().zip(matched) {
            partner.insert(std::ptr::from_ref(*w), g);
        }
    }
    let mut followed: Vec<&'a Ink> = order
        .iter()
        .filter(|i| i.is_glyph())
        .map(|i| partner.get(&std::ptr::from_ref(*i)).copied())
        .collect::<Option<_>>()?;
    followed.extend(lines(runs(gpui.iter().filter(|i| !i.is_glyph()).collect())));
    Some(followed)
}

/// Whether ink spanning `[top, bottom]` joins a line or run spanning
/// `[line_top, line_bottom]`: it overlaps by `share` of the shorter's
/// height, or is a mark (at most half as tall) that overlaps at all.
fn joins([top, bottom]: [f32; 2], [line_top, line_bottom]: [f32; 2], share: f32) -> bool {
    let overlap = bottom.min(line_bottom) - top.max(line_top);
    let (height, line_height) = (bottom - top, line_bottom - line_top);
    let mark = height.min(line_height) <= 0.5 * height.max(line_height);
    overlap > 0.0 && (mark || overlap >= share * height.min(line_height))
}

/// Glyphs side by side: on one line, and no further apart than the taller
/// one's height, past a word space (about half an x-height glyph's height).
fn adjacent(a: &Ink, b: &Ink) -> bool {
    let gap = a.rect[0].max(b.rect[0]) - (a.rect[0] + a.rect[2]).min(b.rect[0] + b.rect[2]);
    let span = |i: &Ink| [i.rect[1], i.rect[1] + i.rect[3]];
    gap <= a.rect[3].max(b.rect[3])
        && (joins(span(a), span(b), 0.5) || underscores(a, b) || underscores(b, a))
}

/// Whether `mark` is an underscore on `letter`'s line: a flat stroke just
/// below it. By its font and how the line falls on the device pixels, it
/// overlaps the letter, touches it or clears it by up to a quarter of the
/// letter's height. The next line's letters can come as close below a large
/// glyph, but are not flat.
fn underscores(mark: &Ink, letter: &Ink) -> bool {
    let [_, top, width, height] = mark.rect;
    let below = top - (letter.rect[1] + letter.rect[3]);
    width >= 3.0 * height && (0.0..=0.25 * letter.rect[3]).contains(&below)
}

/// The connected sets of glyphs side by side, top to bottom, each with its
/// vertical span and its glyphs left to right.
fn runs(ink: Vec<&Ink>) -> Vec<([f32; 2], Vec<&Ink>)> {
    let mut run_of: Vec<usize> = (0..ink.len()).collect();
    fn root(run_of: &mut [usize], mut i: usize) -> usize {
        while run_of[i] != i {
            run_of[i] = run_of[run_of[i]];
            i = run_of[i];
        }
        i
    }
    for i in 0..ink.len() {
        for j in i + 1..ink.len() {
            if adjacent(ink[i], ink[j]) {
                let (a, b) = (root(&mut run_of, i), root(&mut run_of, j));
                run_of[a] = b;
            }
        }
    }
    let mut runs: BTreeMap<usize, ([f32; 2], Vec<&Ink>)> = BTreeMap::new();
    for (i, glyph) in ink.iter().enumerate() {
        let (top, bottom) = (glyph.rect[1], glyph.rect[1] + glyph.rect[3]);
        let run = runs
            .entry(root(&mut run_of, i))
            .or_insert(([top, bottom], Vec::new()));
        run.0 = [run.0[0].min(top), run.0[1].max(bottom)];
        run.1.push(glyph);
    }
    let mut by_top: Vec<([f32; 2], Vec<&Ink>)> = runs.into_values().collect();
    for (_, glyphs) in &mut by_top {
        glyphs.sort_by(|a, b| a.rect[0].total_cmp(&b.rect[0]));
    }
    by_top.sort_by(|a, b| a.0[0].total_cmp(&b.0[0]));
    by_top
}

fn lines(runs: Vec<([f32; 2], Vec<&Ink>)>) -> Vec<&Ink> {
    let mut lines: Vec<([f32; 2], Vec<&Ink>)> = Vec::new();
    for (span, glyphs) in runs {
        match lines.last_mut() {
            Some((extent, line)) if joins(span, *extent, 0.4) => {
                extent[1] = extent[1].max(span[1]);
                line.extend(glyphs);
            }
            _ => lines.push((span, glyphs)),
        }
    }
    lines
        .into_iter()
        .flat_map(|(_, mut glyphs)| {
            glyphs.sort_by(|a, b| a.rect[0].total_cmp(&b.rect[0]));
            glyphs
        })
        .collect()
}
/// How far below GPUI's baseline Chrome puts a glyph's baseline.
///
/// Both centre the font's ascent and descent in the line height. Chrome
/// rounds the ascent and descent to whole pixels (on Linux it also moves a
/// pixel from ascent to descent when the descent rounds down) and gives the
/// rounded-down half of the leading to the top; GPUI uses the font's exact
/// metrics (`text_system/line.rs` in gpui). Chrome also truncates the
/// line height to its 1/64px layout unit, so a theme's `1.3333` leading on
/// 27px gives a 35.984px line, not 36px. The web capture measures Chrome's
/// values, so nothing here is guessed.
fn baseline_shift(web: &Ink, faces: &Faces) -> Option<f32> {
    let line = web.text?;
    let height = (line.line_height? * 64.0 + 1e-3).floor() / 64.0;
    let [ascent, descent] = faces.of_line(&line)?.map(|per_em| per_em * line.size);
    let chrome = ((height - line.ascent - line.descent) / 2.0).floor() + line.ascent;
    let gpui = (height - ascent - descent) / 2.0 + ascent;
    Some(chrome - gpui)
}

/// How far GPUI's `b` moves onto Chrome's baseline when it sits on a line of
/// text: `baseline_shift` of the glyph beside it, nearest along the line,
/// whose baseline the web box's bottom sits on. A box without text aligned
/// to a baseline (`align-self: baseline`, a list marker's dot) sits on its
/// line's baseline in each renderer, so it moves as that line's glyphs do.
/// Astryx's native port places such a marker from the platform's own font
/// metrics too (`Item.swift`, `firstLineCenterAboveBaseline`).
fn baseline_anchor(b: &PaintBox, ink: &[Ink], faces: &Faces) -> Option<f32> {
    let [x, y, width, height] = b.rect;
    let gap = |r: [f32; 4]| (r[0] - (x + width)).max(x - (r[0] + r[2]));
    ink.iter()
        .filter(|i| {
            i.text
                .and_then(|t| t.baseline)
                .is_some_and(|base| (base - (y + height)).abs() <= TOLERANCE.geometry)
                && gap(i.rect) > 0.0
        })
        .min_by(|a, c| gap(a.rect).total_cmp(&gap(c.rect)))
        .and_then(|i| baseline_shift(i, faces))
        .filter(|shift| shift.abs() >= 0.01)
}

/// How far GPUI's line heights can move text up or down from Chrome's.
/// GPUI snaps each text line's height to whole device pixels
/// (`elements/text.rs` in gpui); Chrome keeps it to its 1/64px layout
/// unit. A line `15.703px` tall in Chrome is `15.5px` in GPUI, so what
/// follows it, or a centered box holding it, sits a little off. This is
/// the sum of every line's difference in the case, the most any one line
/// box can move.
fn line_snapping(web: &[Ink]) -> f32 {
    let mut lines = BTreeMap::<(u32, i64), f32>::new();
    for ink in web {
        let Some(text) = ink.text else { continue };
        let (Some(baseline), Some(height)) = (text.baseline, text.line_height) else {
            continue;
        };
        #[expect(clippy::cast_possible_truncation, reason = "a key, in 1/64px")]
        lines.insert((text.run, (baseline * 64.0).round() as i64), height);
    }
    lines
        .values()
        .map(|&height| {
            let chrome = (height * 64.0 + 1e-3).floor() / 64.0;
            let gpui = (height * SCALE).round() / SCALE;
            (gpui - chrome).abs()
        })
        .sum()
}

/// Where GPUI's glyph on Chrome's `web` glyph's line can sit, as the moves
/// that put it on Chrome's painted baseline. Each renderer rounds a glyph's
/// baseline to a device pixel: Skia rounds half up, GPUI half toward zero
/// (`paint_glyph` in gpui). Chrome's line box sits where its layout
/// put it; GPUI snaps each box to device pixels, and each line height
/// (`line_snapping`), so its line box sits on a device row near Chrome's:
/// the nearest rows either side, further by the case's line-height
/// snapping. A line Chrome puts on the grid has one place.
fn painted_shifts(web: &Ink, faces: &Faces, snapping: f32) -> Option<Vec<f32>> {
    let line = web.text?;
    let baseline = line.baseline?;
    let height = line.line_height?;
    let chrome_height = (height * 64.0 + 1e-3).floor() / 64.0;
    let chrome = ((chrome_height - line.ascent - line.descent) / 2.0).floor() + line.ascent;
    let [ascent, descent] = faces.of_line(&line)?.map(|per_em| per_em * line.size);
    let gpui_height = (height * SCALE).round() / SCALE;
    let gpui = (gpui_height - ascent - descent) / 2.0 + ascent;
    let skia = |y: f32| (y * SCALE + 0.5).floor() / SCALE;
    let gpui_round = |y: f32| {
        let device = y * SCALE;
        let rounded = if (device.fract() - 0.5).abs() < 1e-4 {
            device.floor()
        } else {
            device.round()
        };
        rounded / SCALE
    };
    let painted = skia(baseline);
    let top = baseline - chrome;
    #[expect(clippy::cast_possible_truncation, reason = "device rows on a page")]
    let rows = (((top - snapping) * SCALE - 1e-3).floor() as i32)
        ..=(((top + snapping) * SCALE + 1e-3).ceil() as i32);
    #[expect(clippy::cast_precision_loss, reason = "device rows on a page")]
    Some(
        rows.map(|row| painted - gpui_round(row as f32 / SCALE + gpui))
            .collect(),
    )
}

/// Chrome's glyphs are measured one character at a time, so a ligature
/// (JetBrains Mono's `--`) is recorded as its characters, where GPUI
/// records the one glyph the font draws for them. Consecutive web glyphs
/// on one text element and baseline become one where a single GPUI glyph
/// spans them and none spans the first alone. Also returns what was joined.
fn join_ligatures(web: &[&Ink], gpui: &[&Ink]) -> (Vec<Ink>, Vec<String>) {
    // Ligatures join at most four characters (`<!--`).
    const LONGEST: usize = 4;
    // Close enough to name the same glyph; the joined glyph's edges are
    // then checked as any glyph's.
    const NEAR: f32 = 1.5;
    let painted: Vec<[f32; 4]> = gpui
        .iter()
        .filter(|g| g.is_glyph())
        .map(|g| g.rect)
        .collect();
    let spanning = |r: [f32; 4]| {
        painted.iter().find(|p| {
            (p[0] - r[0]).abs() <= NEAR
                && (p[0] + p[2] - r[0] - r[2]).abs() <= NEAR
                && p[1] < r[1] + r[3]
                && p[1] + p[3] > r[1]
        })
    };
    let character = |what: &str| {
        what.strip_prefix("glyph '")
            .and_then(|rest| rest.strip_suffix('\''))
            .unwrap_or("?")
            .to_owned()
    };
    let (mut out, mut joined) = (Vec::with_capacity(web.len()), Vec::new());
    let mut i = 0;
    while i < web.len() {
        let first = web[i];
        let mut ligature = None;
        if let Some(line) = first.text.filter(|_| spanning(first.rect).is_none()) {
            let mut rect = first.rect;
            let last = (i + LONGEST).min(web.len());
            for (end, next) in web.iter().enumerate().take(last).skip(i + 1) {
                match next.text {
                    Some(n) if n.run == line.run && n.baseline == line.baseline => {}
                    _ => break,
                }
                rect = union(rect, next.rect);
                if let Some(drawn) = spanning(rect) {
                    // The font can draw a ligature's characters closer
                    // together than apart (`//`): narrower, about the same
                    // center, which a misplaced glyph still misses.
                    let inset = ((rect[2] - drawn[2]) / 2.0).max(0.0);
                    rect[0] += inset;
                    rect[2] -= 2.0 * inset;
                    ligature = Some((end + 1, rect));
                    break;
                }
            }
        }
        match ligature {
            Some((end, rect)) => {
                let characters: String = web[i..end].iter().map(|g| character(&g.what)).collect();
                let what = format!("glyph '{characters}'");
                joined.push(what.clone());
                out.push(Ink {
                    rect,
                    what,
                    ..first.clone()
                });
                i = end;
            }
            None => {
                out.push(first.clone());
                i += 1;
            }
        }
    }
    (out, joined)
}

fn compare_ink(
    findings: &mut Vec<String>,
    notes: &mut Vec<String>,
    runs: &TextRuns,
    web: &[Ink],
    gpui: &[Ink],
    faces: &Faces,
    backdrop: &Backdrop<'_>,
) {
    let (w, g) = reading_orders(web, gpui);
    let ligatures;
    let w = if w.len() > g.len() {
        let joined;
        (ligatures, joined) = join_ligatures(&w, &g);
        if !joined.is_empty() {
            notes.push(format!(
                "web glyphs joined where GPUI draws one ligature: {}",
                joined.join(" ")
            ));
        }
        ligatures.iter().collect()
    } else {
        w
    };
    if w.len() != g.len() {
        findings.push(format!(
            "ink count: web {} ({}), gpui {}",
            w.len(),
            w.iter()
                .map(|i| i.what.as_str())
                .collect::<Vec<_>>()
                .join(" "),
            g.len()
        ));
        return;
    }
    let mut largest_shift = 0f32;
    let snapping = line_snapping(web);
    let mut off_grid = false;
    for (a, b) in w.iter().zip(&g) {
        let what = &a.what;
        let shift = baseline_shift(a, faces).unwrap_or(0.0);
        if shift.abs() > largest_shift.abs() {
            largest_shift = shift;
        }
        let edges = |r: [f32; 4]| [r[0], r[1], r[0] + r[2], r[1] + r[3]];
        let (ea, eb) = (
            edges(a.rect),
            edges([b.rect[0], b.rect[1] + shift, b.rect[2], b.rect[3]]),
        );
        // Top and bottom, at the place GPUI's glyph fits best.
        let vertical = match painted_shifts(a, faces, snapping) {
            Some(shifts) if !shifts.is_empty() => {
                off_grid |= shifts.len() > 1;
                let at = |shift: f32| [b.rect[1] + shift, b.rect[1] + b.rect[3] + shift];
                let miss = |v: [f32; 2]| (v[0] - ea[1]).abs().max((v[1] - ea[3]).abs());
                // Text a component places itself (Markdown's) is already
                // on Chrome's baseline.
                shifts
                    .into_iter()
                    .chain([0.0])
                    .map(at)
                    .min_by(|p, q| miss(*p).total_cmp(&miss(*q)))
                    .unwrap_or([eb[1], eb[3]])
            }
            _ => [eb[1], eb[3]],
        };
        let [x, y, _, height] = a.rect;
        let moves = runs.moves(x, y, y + height, a.text.map(|t| t.run));
        for (k, edge) in ["left", "top", "right", "bottom"].iter().enumerate() {
            let what = format!("{what} ink {edge}");
            if k % 2 == 0 {
                runs.check(
                    findings,
                    notes,
                    &what,
                    ea[k],
                    eb[k],
                    TOLERANCE.glyph,
                    moves,
                    Some(a.rect),
                );
            } else {
                num(findings, &what, ea[k], vertical[k / 2], TOLERANCE.glyph);
            }
        }
        let color_what = format!("{what} color");
        let nested = a
            .opacity
            .and_then(|o| backdrop.in_outer_group(a.rect, usize::MAX, &a.color, o, &b.color));
        if let Some((shown, outer)) = &nested {
            notes.push(nested_fade(&color_what, Some(&a.color), shown, *outer));
        }
        let (web, opacity) = match &nested {
            Some((shown, outer)) => (shown, Some(*outer)),
            None => (&a.color, a.opacity),
        };
        faded_color(
            findings,
            notes,
            &color_what,
            Some(web),
            Some(&b.color),
            opacity,
            backdrop.faded_under(a.rect, usize::MAX),
            backdrop.behind(a.rect, usize::MAX),
        );
    }
    if largest_shift.abs() >= 0.01 {
        notes.push(format!(
            "GPUI glyphs moved up to {largest_shift:+.2}px onto Chrome's baseline: Chrome rounds a font's ascent and descent to whole pixels"
        ));
    }
    if off_grid {
        notes.push(format!(
            "glyphs on lines Chrome lays out between device pixels compared where GPUI, which snaps boxes and line heights ({snapping:.2}px over this case's lines) to device pixels, lays them out"
        ));
    }
}

struct Pairs {
    matched: Vec<(usize, usize)>,
    web_only: Vec<usize>,
    gpui_only: Vec<usize>,
}

/// Pairs items by the closest rectangles, greedily. Items on the same
/// rectangle (a press layer over its box) pair by `unlike`, how different
/// they look, as the two sides may list them in different orders.
fn match_by<T>(
    web: &[T],
    gpui: &[T],
    rect: impl Fn(&T) -> [f32; 4],
    unlike: impl Fn(&T, &T) -> f32,
) -> Pairs {
    let mut costs = Vec::new();
    for (i, a) in web.iter().enumerate() {
        for (j, b) in gpui.iter().enumerate() {
            let (ra, rb) = (rect(a), rect(b));
            let cost: f32 = ra.iter().zip(rb).map(|(x, y)| (x - y).abs()).sum();
            costs.push((cost, unlike(a, b), i, j));
        }
    }
    costs.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let (mut used_w, mut used_g) = (vec![false; web.len()], vec![false; gpui.len()]);
    let mut matched = Vec::new();
    for (_, _, i, j) in costs {
        if !used_w[i] && !used_g[j] {
            used_w[i] = true;
            used_g[j] = true;
            matched.push((i, j));
        }
    }
    matched.sort();
    Pairs {
        matched,
        web_only: (0..web.len()).filter(|i| !used_w[*i]).collect(),
        gpui_only: (0..gpui.len()).filter(|j| !used_g[*j]).collect(),
    }
}

/// GPUI's boxes less those that stand in for a web mask. GPUI has no masks:
/// where Astryx fades an element's edge through `mask-image`, gpui-asterism
/// paints the edge over with what lies behind it, in gradients. A GPUI
/// gradient box inside a masked element's box is that paint; it is left to
/// the screenshots, which compare what the fade shows.
fn unmasked(masks: &[Mask], boxes: &[PaintBox], notes: &mut Vec<String>) -> Vec<PaintBox> {
    let inside = |inner: [f32; 4], outer: [f32; 4]| {
        const SLACK: f32 = 0.01;
        inner[0] >= outer[0] - SLACK
            && inner[1] >= outer[1] - SLACK
            && inner[0] + inner[2] <= outer[0] + outer[2] + SLACK
            && inner[1] + inner[3] <= outer[1] + outer[3] + SLACK
    };
    let mut counts = vec![0; masks.len()];
    let kept = boxes
        .iter()
        .filter(|b| {
            let mask = b
                .gradient
                .as_ref()
                .and_then(|_| masks.iter().position(|m| inside(b.rect, m.rect)));
            if let Some(m) = mask {
                counts[m] += 1;
            }
            mask.is_none()
        })
        .cloned()
        .collect();
    for (mask, count) in masks.iter().zip(counts) {
        if count > 0 {
            notes.push(format!(
                "{} is masked ({}); GPUI paints the fade over it in {count} gradient box(es), compared in the screenshots",
                mask.what, mask.image
            ));
        }
    }
    kept
}

/// How different two boxes on the same rectangle look: their border widths
/// and corner radii apart.
fn box_unlike(a: &PaintBox, b: &PaintBox) -> f32 {
    let apart = |x: &[f32], y: &[f32]| -> f32 { x.iter().zip(y).map(|(p, q)| (p - q).abs()).sum() };
    apart(&a.border, &b.border) + apart(&a.radii, &b.radii)
}
fn describe_box(b: &PaintBox) -> String {
    format!(
        "{} {:?} background {} border {:?} {} radii {:?}",
        b.what,
        b.rect,
        b.background.as_deref().unwrap_or("none"),
        b.border,
        b.border_color.as_deref().unwrap_or("none"),
        b.radii
    )
}

fn describe_shadow(s: &PaintShadow) -> String {
    format!(
        "{} cast {:?} blur {} {} radii {:?}{}",
        s.what,
        s.cast,
        s.blur,
        s.color,
        s.radii,
        if s.inset { " inset" } else { "" }
    )
}

/// Writes a rule drawn as the one side border of an empty box as the filled
/// rectangle it paints, which is how GPUI's scene holds it.
fn fill_side_rule(rule: &mut PaintBox) {
    let [top, right, bottom, left] = rule.border;
    let one_side = [top, right, bottom, left]
        .iter()
        .filter(|&&width| width > 0.0)
        .count()
        == 1;
    let all_border = one_side
        && (rule.rect[2] == left + right || rule.rect[3] == top + bottom)
        && rule.radii == [0.0; 4]
        && rule.gradient.is_none();
    if all_border {
        rule.background = rule.border_color.take();
        rule.border = [0.0; 4];
    }
}

/// Both sides less the glyphs neither shows: those whose visible part lies
/// wholly where the web capture found nothing shows through (`hidden`),
/// under an opaque box or a mask's transparent edge. Which of them a side
/// still records, a sliver at a clip edge, is down to sub-pixel placement.
/// Their areas, grown for antialiasing, are left out of the screenshot
/// comparison like any glyph's.
fn without_hidden(
    w: &CasePaint,
    g: &CasePaint,
    notes: &mut Vec<String>,
) -> (CasePaint, CasePaint, Vec<[f32; 4]>) {
    // The web capture rounds each value to hundredths, an edge's to two.
    const SLACK: f32 = 0.02;
    let inside = |[x, y, width, height]: [f32; 4], [hx, hy, hw, hh]: [f32; 4]| {
        x >= hx - SLACK
            && y >= hy - SLACK
            && x + width <= hx + hw + SLACK
            && y + height <= hy + hh + SLACK
    };
    // A glyph inside an opaque box's area may be painted over it (a button's
    // label on its own fill) rather than under it. Each side marks those
    // under one `covered`, from its own paint order; the web side's is
    // document order, blind to `z-index`, so a glyph counts as under the box
    // when either side says so of it (the other side's glyph of the same
    // color and shape at the same place). In a mask's transparent band
    // nothing shows.
    let masked = |h: [f32; 4]| w.masks.iter().any(|m| inside(h, m.rect));
    let center = |[x, y, width, height]: [f32; 4]| (x + width / 2.0, y + height / 2.0);
    let covered = |ink: &Ink, other: &CasePaint| {
        const NEAR: f32 = 2.0;
        let (cx, cy) = center(ink.rect);
        ink.covered
            || other
                .ink
                .iter()
                .filter(|o| o.is_glyph() && o.color == ink.color)
                .filter(|o| {
                    let (ox, oy) = center(o.rect);
                    (ox - cx).hypot(oy - cy) <= NEAR
                })
                // Text scrolled under other text overlaps it, so the glyph
                // of the same shape is its counterpart, not merely the
                // nearest.
                .map(|o| {
                    let (ox, oy) = center(o.rect);
                    let shape = (o.rect[2] - ink.rect[2]).abs() + (o.rect[3] - ink.rect[3]).abs();
                    (o, (ox - cx).hypot(oy - cy) + shape)
                })
                // A menu over the heading it opens from repeats its text in
                // the same place: a glyph that shows has the copy that does
                // for its counterpart.
                .min_by(|a, b| {
                    a.1.total_cmp(&b.1)
                        .then_with(|| a.0.covered.cmp(&b.0.covered))
                })
                .is_some_and(|(o, _)| o.covered)
    };
    let mut unseen = Vec::new();
    let mut keep = |paint: &CasePaint, other: &CasePaint| {
        let mut kept = paint.clone();
        kept.ink.retain(|ink| {
            let hidden = ink.is_glyph()
                && w.hidden.iter().any(|&h| {
                    inside(ink.shown.unwrap_or(ink.rect), h) && (masked(h) || covered(ink, other))
                });
            if hidden {
                let [x, y, width, height] = ink.rect;
                unseen.push([x - 1.0, y - 1.0, width + 2.0, height + 2.0]);
            }
            !hidden
        });
        let dropped = paint.ink.len() - kept.ink.len();
        (kept, dropped)
    };
    let ((w_kept, w_dropped), (g_kept, g_dropped)) = (keep(w, g), keep(g, w));
    if w_dropped + g_dropped > 0 {
        notes.push(format!(
            "{w_dropped} web and {g_dropped} GPUI glyphs show nothing (under an opaque box or a mask's transparent edge); left to the screenshots"
        ));
    }
    (w_kept, g_kept, unseen)
}

/// A text element's glyphs: where each side draws them, grown by a CSS pixel
/// for their antialiasing (its mask), in CSS pixels.
struct TextMask {
    run: u32,
    /// The characters, to name it in findings.
    text: String,
    /// The web glyphs' bounds.
    bounds: [f32; 4],
    /// Each web glyph and the GPUI ink paired with it.
    areas: Vec<[f32; 4]>,
    /// The same for its glyphs under an opaque box: skipped in the
    /// screenshot comparison, but not measured, as their pixels show the
    /// box.
    covered: Vec<[f32; 4]>,
    /// `baseline_shift` of its first glyph.
    shift: f32,
    /// Where a clip cuts its glyphs, at the top and at the bottom: an edge
    /// there is the clip's, which no baseline moves.
    clip: [Option<f32>; 2],
}

/// Each text element's mask. Two text rasterizers never agree pixel for
/// pixel, so the screenshot comparison skips the masks; glyphs are compared
/// by their recorded ink and color, and each mask by the ink its pixels show
/// (`text_ink`).
fn text_masks(w: &CasePaint, g: &CasePaint, faces: &Faces) -> Vec<TextMask> {
    let (web, gpui) = reading_orders(&w.ink, &g.ink);
    let paired = web.len() == gpui.len();
    let grow = |[x, y, width, height]: [f32; 4]| [x - 1.0, y - 1.0, width + 2.0, height + 2.0];
    let mut masks: Vec<TextMask> = Vec::new();
    for (k, ink) in web.iter().enumerate() {
        let Some(line) = ink.text else { continue };
        let index = match masks.iter().position(|m| m.run == line.run) {
            Some(index) => index,
            None => {
                masks.push(TextMask {
                    run: line.run,
                    text: String::new(),
                    bounds: ink.rect,
                    areas: Vec::new(),
                    covered: Vec::new(),
                    shift: baseline_shift(ink, faces).unwrap_or(0.0),
                    clip: [None, None],
                });
                masks.len() - 1
            }
        };
        let mask = &mut masks[index];
        if let Some([_, top, _, height]) = ink.shown {
            let [_, y, _, h] = ink.rect;
            if top > y + 1e-3 {
                mask.clip[0] = Some(mask.clip[0].map_or(top, |t: f32| t.min(top)));
            }
            if top + height < y + h - 1e-3 {
                let bottom = top + height;
                mask.clip[1] = Some(mask.clip[1].map_or(bottom, |b: f32| b.max(bottom)));
            }
        }
        // A cut glyph's area stops at its clip on each side: past it lies
        // the clipping box's edge and whatever is behind it, not ink.
        let within_clip = |[x, y, width, height]: [f32; 4]| {
            let Some([_, top, _, shown_height]) = ink.shown else {
                return [x, y, width, height];
            };
            let (mut t, mut b) = (y, y + height);
            if top > ink.rect[1] + 1e-3 {
                t = t.max(top);
            }
            if top + shown_height < ink.rect[1] + ink.rect[3] - 1e-3 {
                b = b.min(top + shown_height);
            }
            [x, t, width, (b - t).max(0.0)]
        };
        let areas = [Some(ink.rect), paired.then(|| gpui[k].rect)]
            .into_iter()
            .flatten()
            .map(grow)
            .map(within_clip);
        if ink.covered {
            mask.covered.extend(areas);
            continue;
        }
        let ch = ink
            .what
            .strip_prefix("glyph '")
            .and_then(|s| s.strip_suffix('\''));
        mask.text.push_str(ch.unwrap_or("?"));
        mask.bounds = if mask.areas.is_empty() {
            ink.rect
        } else {
            union(mask.bounds, ink.rect)
        };
        mask.areas.extend(areas);
    }
    masks
}

/// How far text elements widen what they sit in, from each one's rect and
/// rounding: those side by side add up, while those over the same span (a
/// hidden copy that reserves a label's width under it) widen it by the
/// most any of them does.
fn side_by_side(runs: impl Iterator<Item = ([f32; 4], f32)>) -> f32 {
    let mut runs: Vec<_> = runs.collect();
    runs.sort_by(|a, b| a.0[0].total_cmp(&b.0[0]));
    let mut total = 0.0;
    let mut span: Option<(f32, f32)> = None;
    for ([x, _, w, _], extra) in runs {
        match &mut span {
            Some((right, most)) if x < *right => {
                *right = right.max(x + w);
                *most = most.max(extra);
            }
            _ => {
                total += span.map_or(0.0, |(_, most)| most);
                span = Some((x + w, extra));
            }
        }
    }
    total + span.map_or(0.0, |(_, most)| most)
}

fn union(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    let (left, top) = (a[0].min(b[0]), a[1].min(b[1]));
    let (right, bottom) = (
        (a[0] + a[2]).max(b[0] + b[2]),
        (a[1] + a[3]).max(b[1] + b[3]),
    );
    [left, top, right - left, bottom - top]
}

/// The ink a screenshot shows inside `areas` (left, top, right, bottom in
/// screenshot pixels), measured from their most common color, the
/// background the text is drawn on.
struct ShotInk {
    /// The bounds of the pixels at least half as far from the background as
    /// the strongest, so they do not depend on the text's contrast; the same
    /// edges. `None` when nothing is further than half of
    /// `TOLERANCE.pixel`, which is noise.
    bounds: Option<[u32; 4]>,
    /// The largest channel difference from the background: the text's
    /// contrast.
    strongest: u8,
}

/// The columns or rows whose pixel centers lie in `from..to`, of `len`.
fn span(from: f32, to: f32, len: u32) -> std::ops::Range<u32> {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a float cast saturates, and `min` keeps it in the image"
    )]
    let edge = |v: f32| ((v - 0.5).ceil() as u32).min(len);
    edge(from)..edge(to)
}

/// Which pixels of a part of a screenshot have their center inside any of
/// some areas. Reading it costs the areas' own pixels, where testing every
/// pixel against every glyph's area made most of a run.
struct Cover {
    /// Left, top, right, bottom of the part that holds every area.
    bounds: [u32; 4],
    inside: Vec<bool>,
}

impl Cover {
    /// `areas` as left, top, right, bottom in pixels, in a `width` by
    /// `height` screenshot.
    fn new(areas: &[[f32; 4]], width: u32, height: u32) -> Self {
        let spans: Vec<_> = areas
            .iter()
            .map(|&[l, t, r, b]| (span(l, r, width), span(t, b, height)))
            .filter(|(x, y)| !x.is_empty() && !y.is_empty())
            .collect();
        let bounds = spans
            .iter()
            .map(|(x, y)| [x.start, y.start, x.end, y.end])
            .reduce(|a, b| {
                [
                    a[0].min(b[0]),
                    a[1].min(b[1]),
                    a[2].max(b[2]),
                    a[3].max(b[3]),
                ]
            })
            .unwrap_or_default();
        let [left, top, right, bottom] = bounds;
        let stride = (right - left) as usize;
        let mut inside = vec![false; stride * (bottom - top) as usize];
        for (x, y) in spans {
            for row in y {
                let row = (row - top) as usize * stride;
                inside[row + (x.start - left) as usize..row + (x.end - left) as usize].fill(true);
            }
        }
        Self { bounds, inside }
    }

    fn contains(&self, x: u32, y: u32) -> bool {
        let [left, top, right, bottom] = self.bounds;
        (left..right).contains(&x)
            && (top..bottom).contains(&y)
            && self.inside[((y - top) * (right - left) + (x - left)) as usize]
    }

    /// The covered pixels, row by row.
    fn pixels(&self) -> impl Iterator<Item = (u32, u32)> + '_ {
        let [left, top, right, _] = self.bounds;
        self.inside
            .chunks((right - left).max(1) as usize)
            .zip(top..)
            .flat_map(move |(row, y)| {
                row.iter()
                    .zip(left..)
                    .filter_map(move |(&inside, x)| inside.then_some((x, y)))
            })
    }
}

fn ink_bounds(img: &RgbaImage, areas: &[[f32; 4]]) -> ShotInk {
    let cover = Cover::new(areas, img.width(), img.height());
    let mut counts = BTreeMap::<[u8; 4], u32>::new();
    for (x, y) in cover.pixels() {
        *counts.entry(img.get_pixel(x, y).0).or_default() += 1;
    }
    let mut ink = ShotInk {
        bounds: None,
        strongest: 0,
    };
    // Chrome dithers a gradient, so a background painted with one (Astryx's
    // hover and pressed overlays) spreads over colors a channel step apart.
    // Counted one by one, each can lose to the text's own color in a tight
    // glyph area; counted together they are the background.
    let near = |a: &[u8; 4], b: &[u8; 4]| a.iter().zip(b).all(|(p, q)| p.abs_diff(*q) <= 1);
    let Some(&background) = counts.keys().max_by_key(|&color| {
        // The map is in channel order: every near color lies in this range.
        let (from, to) = (color[0].saturating_sub(1), color[0].saturating_add(1));
        counts
            .range([from, 0, 0, 0]..=[to, u8::MAX, u8::MAX, u8::MAX])
            .filter(|(other, _)| near(color, other))
            .map(|(_, n)| n)
            .sum::<u32>()
    }) else {
        return ink;
    };
    let delta = |p: &[u8; 4]| {
        p.iter()
            .zip(background)
            .map(|(p, q)| p.abs_diff(q))
            .max()
            .unwrap_or(0)
    };
    ink.strongest = counts.keys().map(delta).max().unwrap_or(0);
    if ink.strongest <= TOLERANCE.pixel / 2 {
        return ink;
    }
    let half = ink.strongest.div_ceil(2);
    let bounds = &mut ink.bounds;
    for (x, y) in cover.pixels() {
        if delta(&img.get_pixel(x, y).0) >= half {
            let [l, t, r, b] = bounds.get_or_insert([x, y, x + 1, y + 1]);
            (*l, *t, *r, *b) = ((*l).min(x), (*t).min(y), (*r).max(x + 1), (*b).max(y + 1));
        }
    }
    ink
}

/// Compares the ink each text element's pixels show, so a glyph that is
/// recorded but drawn wrong (twice, clipped, faded, under something) still
/// fails: its bounds, with GPUI's moved onto Chrome's baseline as
/// `compare_ink` does, within the glyph tolerance and a device pixel, and
/// its contrast, within `TOLERANCE.pixel` like any screenshot pixel. Text
/// so faint that only one side clears the noise floor is judged by contrast
/// alone. A text element inside the case's `fuzzy` rect may differ in
/// contrast by up to its `maxDelta`.
fn text_ink(
    findings: &mut Vec<String>,
    notes: &mut Vec<String>,
    runs: &TextRuns,
    masks: &[TextMask],
    web: &RgbaImage,
    gpui: &RgbaImage,
    origin: [f32; 2],
    fuzzy: Option<&Fuzzy>,
) {
    let to_shot = |r: [f32; 4]| {
        [
            r[0] - origin[0],
            r[1] - origin[1],
            r[0] + r[2] - origin[0],
            r[1] + r[3] - origin[1],
        ]
        .map(|v| v * SCALE)
    };
    #[expect(clippy::cast_precision_loss, reason = "screenshot sizes")]
    let to_css = |b: [u32; 4]| {
        let css = |v: u32, at: f32| v as f32 / SCALE + at;
        [
            css(b[0], origin[0]),
            css(b[1], origin[1]),
            css(b[2], origin[0]),
            css(b[3], origin[1]),
        ]
    };
    // Chrome places glyphs at fractional positions, GPUI on whole device
    // pixels; bounds read from pixels round each to a device pixel.
    let tolerance = TOLERANCE.glyph + 1.0 / SCALE;
    for mask in masks {
        let areas: Vec<[f32; 4]> = mask.areas.iter().map(|&r| to_shot(r)).collect();
        let what = format!("text {:?} screenshot ink", mask.text);
        let (a, b) = (ink_bounds(web, &areas), ink_bounds(gpui, &areas));
        let (ea, eb) = match (a.bounds, b.bounds) {
            (None, None) => continue,
            (Some(a), Some(b)) => (to_css(a), to_css(b)),
            // Text faint enough that one side falls under the noise floor
            // while the other barely clears it has no edges to compare; its
            // contrast still has to match like any screenshot pixel.
            _ if a.strongest.abs_diff(b.strongest) <= TOLERANCE.pixel => {
                notes.push(format!(
                    "{what}: faint on both sides (strongest {} and {} from the background), contrast within tolerance",
                    a.strongest, b.strongest
                ));
                continue;
            }
            _ => {
                let side = |s: &ShotInk| {
                    let ink = if s.bounds.is_some() { "ink" } else { "none" };
                    format!("{ink} (strongest {} from the background)", s.strongest)
                };
                findings.push(format!("{what}: web {}, gpui {}", side(&a), side(&b)));
                continue;
            }
        };
        let covered = fuzzy.filter(|f| {
            let ([fx, fy, fw, fh], [x, y, w, h]) = (f.rect, mask.bounds);
            x >= fx && y >= fy && x + w <= fx + fw && y + h <= fy + fh
        });
        let contrast = a.strongest.abs_diff(b.strongest);
        if contrast > TOLERANCE.pixel {
            let message = format!(
                "{what} contrast: web {}, gpui {} from the background",
                a.strongest, b.strongest
            );
            match covered {
                Some(f) if contrast <= f.max_delta => {
                    notes.push(format!(
                        "{message}, within the case's declared maxDelta {}: {}",
                        f.max_delta, f.reason
                    ));
                }
                _ => findings.push(message),
            }
        }
        let [x, y, _, height] = mask.bounds;
        let moves = runs.moves(x, y, y + height, Some(mask.run));
        // Inside a declared fuzzy rect the screenshot may differ, so the
        // ink read from it may too; the recorded glyphs are still compared,
        // and the rect's pixel budget still bounds the difference.
        let mut edges = Vec::new();
        let edge_findings = if covered.is_some() {
            &mut edges
        } else {
            &mut *findings
        };
        let at_clip =
            [1, 3].map(|k| mask.clip[k / 2].is_some_and(|edge| (ea[k] - edge).abs() <= tolerance));
        // Moved onto Chrome's baseline, or already there, as `compare_ink`
        // has it: both edges by the same.
        let miss = |shift: f32| {
            [1, 3]
                .into_iter()
                .filter(|k| !at_clip[k / 2])
                .map(|k| (eb[k] + shift - ea[k]).abs())
                .fold(0.0, f32::max)
        };
        let shift = if miss(0.0) < miss(mask.shift) {
            0.0
        } else {
            mask.shift
        };
        for (k, edge) in ["left", "top", "right", "bottom"].iter().enumerate() {
            let what = format!("{what} {edge}");
            if k % 2 == 0 {
                runs.check(
                    edge_findings,
                    notes,
                    &what,
                    ea[k],
                    eb[k],
                    tolerance,
                    moves,
                    Some(mask.bounds),
                );
            } else {
                let shift = if at_clip[k / 2] { 0.0 } else { shift };
                num(edge_findings, &what, ea[k], eb[k] + shift, tolerance);
            }
        }
        if let Some(f) = covered {
            notes.extend(
                edges
                    .into_iter()
                    .map(|e| format!("{e}, inside the case's declared fuzzy rect: {}", f.reason)),
            );
        }
    }
}

/// How two screenshots differ once rasterizer noise is set aside.
pub(crate) struct PixelDiff {
    /// Screenshot pixels with no close match within `SHIFT` pixels in the
    /// other screenshot, in either direction.
    pub pixels: u32,
    /// The largest channel difference among those pixels.
    pub max_delta: u8,
    /// The screenshot pixels they span: left, top, right, bottom (exclusive).
    pub bounds: Option<[u32; 4]>,
    /// Those inside the case's fuzzy rect, and the rest.
    pub inside: Tally,
    pub outside: Tally,
    /// Each of them and its channel difference, for the diff image.
    pub at: Vec<([u32; 2], u8)>,
}

/// Some differing pixels: how many, and the largest channel difference.
#[derive(Clone, Copy, Default)]
pub(crate) struct Tally {
    pub pixels: u32,
    pub max_delta: u8,
}

impl Tally {
    fn add(&mut self, delta: u8) {
        self.pixels += 1;
        self.max_delta = self.max_delta.max(delta);
    }
}

/// How far, in screenshot pixels, a pixel may move and still match outside
/// what text rounding moved: half a CSS pixel at the screenshots' 2x. Two rasterizers place antialiased edges
/// and glyph stems a fraction of a pixel apart; anything missing, extra,
/// recolored or moved further still differs.
const SHIFT: i64 = 1;

/// Outside a smaller screenshot, a color no component paints.
const NOWHERE: Rgba<u8> = Rgba([255, 0, 255, 255]);

/// Finds the pixels that differ, but for those under `glyphs` (left, top,
/// right, bottom in screenshot pixels). Within each `moved` area, a pixel
/// may move across and up or down by the area's shifts. `fuzzy` (the same
/// edges) splits the count.
fn pixel_diff(
    a: &RgbaImage,
    b: &RgbaImage,
    glyphs: &[[f32; 4]],
    moved: &[([f32; 4], [i64; 2])],
    fuzzy: Option<[f32; 4]>,
) -> PixelDiff {
    let (w, h) = (a.width().max(b.width()), a.height().max(b.height()));
    let px = |img: &RgbaImage, x: i64, y: i64| match (u32::try_from(x), u32::try_from(y)) {
        (Ok(x), Ok(y)) => img.get_pixel_checked(x, y).copied().unwrap_or(NOWHERE),
        _ => NOWHERE,
    };
    let delta = |p: Rgba<u8>, q: Rgba<u8>| {
        p.0.iter()
            .zip(q.0)
            .map(|(p, q)| p.abs_diff(q))
            .max()
            .unwrap_or(0)
    };
    // The closest any pixel near (x, y) in `other` comes to `p`; any match
    // within the tolerance is as good as the closest.
    let nearest = |p: Rgba<u8>, other: &RgbaImage, x: i64, y: i64, [shift_x, shift_y]: [i64; 2]| {
        let mut best = u8::MAX;
        for dy in -shift_y..=shift_y {
            for dx in -shift_x..=shift_x {
                best = best.min(delta(p, px(other, x + dx, y + dy)));
                if best <= TOLERANCE.pixel {
                    return best;
                }
            }
        }
        best
    };
    let row = |img: &RgbaImage, y: u32| {
        let stride = img.width() as usize * 4;
        let start = y as usize * stride;
        (y < img.height()).then_some(start..start + stride)
    };
    let skipped = Cover::new(glyphs, w, h);
    let mut diff = PixelDiff {
        pixels: 0,
        max_delta: 0,
        bounds: None,
        inside: Tally::default(),
        outside: Tally::default(),
        at: Vec::new(),
    };
    for sy in 0..h {
        // Most rows hold only background, the same on both sides.
        if let (Some(ra), Some(rb)) = (row(a, sy), row(b, sy))
            && a.as_raw()[ra] == b.as_raw()[rb]
        {
            continue;
        }
        for sx in 0..w {
            let (x, y) = (i64::from(sx), i64::from(sy));
            let (pa, pb) = (px(a, x, y), px(b, x, y));
            if delta(pa, pb) <= TOLERANCE.pixel || skipped.contains(sx, sy) {
                continue;
            }
            #[expect(clippy::cast_precision_loss, reason = "screenshot sizes")]
            let (cx, cy) = (sx as f32 + 0.5, sy as f32 + 0.5);
            let inside = |[l, t, r, b]: &[f32; 4]| cx >= *l && cx < *r && cy >= *t && cy < *b;
            let shift = moved
                .iter()
                .filter(|(area, _)| inside(area))
                .fold([SHIFT; 2], |[sx, sy], (_, [x, y])| [sx.max(*x), sy.max(*y)]);
            let worst = nearest(pa, b, x, y, shift).max(nearest(pb, a, x, y, shift));
            if worst <= TOLERANCE.pixel {
                continue;
            }
            diff.at.push(([sx, sy], worst));
            diff.pixels += 1;
            diff.max_delta = diff.max_delta.max(worst);
            if fuzzy.as_ref().is_some_and(inside) {
                diff.inside.add(worst);
            } else {
                diff.outside.add(worst);
            }
            let [l, t, r, b] = diff.bounds.get_or_insert([sx, sy, sx + 1, sy + 1]);
            (*l, *t, *r, *b) = (
                (*l).min(sx),
                (*t).min(sy),
                (*r).max(sx + 1),
                (*b).max(sy + 1),
            );
        }
    }
    diff
}

/// Web | GPUI | difference side by side; the difference shows the pixels
/// `diff` counts in red, the skipped `glyphs` in gray and the `fuzzy` rect
/// in blue.
fn diff_sheet(
    a: &RgbaImage,
    b: &RgbaImage,
    diff: &PixelDiff,
    glyphs: &[[f32; 4]],
    fuzzy: Option<[f32; 4]>,
) -> RgbaImage {
    let (w, h) = (a.width().max(b.width()), a.height().max(b.height()));
    let mut sheet = RgbaImage::new(w * 3, h);
    let skipped = Cover::new(glyphs, w, h);
    let allowed = Cover::new(fuzzy.as_slice(), w, h);
    for y in 0..h {
        for x in 0..w {
            for (k, img) in [a, b].into_iter().enumerate() {
                let pixel = img.get_pixel_checked(x, y).copied().unwrap_or(NOWHERE);
                sheet.put_pixel(k as u32 * w + x, y, pixel);
            }
            let shown = if skipped.contains(x, y) {
                Rgba([228, 228, 228, 255])
            } else if allowed.contains(x, y) {
                Rgba([224, 236, 255, 255])
            } else {
                Rgba([255, 255, 255, 255])
            };
            sheet.put_pixel(2 * w + x, y, shown);
        }
    }
    for &([x, y], worst) in &diff.at {
        sheet.put_pixel(2 * w + x, y, Rgba([255, 255 - worst, 255 - worst, 255]));
    }
    sheet
}

/// Findings and notes for a case's screenshot difference. Undeclared, it
/// may have `TOLERANCE.differing_pixels`. A `fuzzy` case may also have
/// its declared pixels, each within its `maxDelta`, inside its `rect`; outside
/// the rect the undeclared budget holds.
fn judge_pixels(
    diff: &PixelDiff,
    fuzzy: Option<&Fuzzy>,
    findings: &mut Vec<String>,
    notes: &mut Vec<String>,
) {
    let budget = TOLERANCE.differing_pixels;
    let (inside, outside) = (diff.inside, diff.outside);
    let Some(f) = fuzzy else {
        if outside.pixels > budget {
            findings.push(format!(
                "pixels: {} screenshot pixels differ by up to {} (allowed {budget}); see the diff image",
                outside.pixels, outside.max_delta
            ));
        }
        return;
    };
    let rect = format!("{:?}", f.rect);
    if outside.pixels > budget {
        findings.push(format!(
            "pixels: {} screenshot pixels outside the fuzzy rect {rect} differ by up to {} (allowed {budget}); see the diff image",
            outside.pixels, outside.max_delta
        ));
    }
    if inside.pixels > f.pixels {
        findings.push(format!(
            "pixels: {} screenshot pixels in the fuzzy rect {rect} differ (allowed {}); see the diff image",
            inside.pixels, f.pixels
        ));
    }
    if inside.max_delta > f.max_delta {
        findings.push(format!(
            "pixels: a screenshot pixel in the fuzzy rect {rect} differs by {} (allowed maxDelta {}); see the diff image",
            inside.max_delta, f.max_delta
        ));
    }
    if inside.pixels <= f.pixels && inside.max_delta <= f.max_delta {
        notes.push(format!(
            "{} screenshot pixels in {rect} differ by up to {}, within the case's declared {} by up to {}: {}",
            inside.pixels, inside.max_delta, f.pixels, f.max_delta, f.reason
        ));
    }
}
/// Failing findings grouped by case and kind (the text before the first
/// `: `), most widespread first, each with one example and where it shows.
pub(crate) fn grouped(results: &[CaseResult]) -> Vec<String> {
    let mut groups: Vec<(&str, &str, &str, Vec<String>)> = Vec::new();
    for r in results.iter().filter(|r| !r.pass) {
        for f in &r.findings {
            let (kind, example) = f.split_once(": ").unwrap_or((f, ""));
            let at = format!("{}-{}", r.theme, r.mode);
            match groups
                .iter_mut()
                .find(|(case, k, _, _)| *case == r.case && *k == kind)
            {
                Some((_, _, _, places)) => {
                    if !places.contains(&at) {
                        places.push(at);
                    }
                }
                None => groups.push((&r.case, kind, example, vec![at])),
            }
        }
    }
    groups.sort_by_key(|g| std::cmp::Reverse(g.3.len()));
    groups
        .into_iter()
        .map(|(case, kind, example, places)| {
            let captures = results.iter().filter(|r| r.case == case).count();
            let where_ = if places.len() == captures {
                "in every capture".to_string()
            } else {
                format!("in {} of {captures}: {}", places.len(), places.join(", "))
            };
            format!("{case} · {kind}: {example} ({where_})")
        })
        .collect()
}

/// A markdown report of every result.
pub(crate) fn report(component: &str, results: &[CaseResult]) -> String {
    let passed = results.iter().filter(|r| r.pass).count();
    let mut md = format!(
        "# Parity: {component}\n\n{} of {} case captures match Astryx web.\n\n",
        passed,
        results.len()
    );
    let groups = grouped(results);
    if !groups.is_empty() {
        md.push_str("## Failing findings, grouped\n\n");
        for g in &groups {
            let _ = writeln!(md, "- {g}");
        }
        md.push('\n');
    }
    for r in results {
        let _ = writeln!(
            md,
            "## {} {}-{}: {}\n\n{} differing pixels{}\n",
            r.case,
            r.theme,
            r.mode,
            if r.pass { "PASS" } else { "FAIL" },
            r.differing_pixels,
            r.diff_image
                .as_ref()
                .map(|path| format!(" · `{path}`"))
                .unwrap_or_default()
        );
        for f in &r.findings {
            let _ = writeln!(md, "- {f}");
        }
        for n in &r.notes {
            let _ = writeln!(md, "- accepted: {n}");
        }
        md.push('\n');
    }
    md
}

pub(crate) fn write_summary(
    dir: &Path,
    component: &str,
    results: &[CaseResult],
) -> Result<(), String> {
    #[derive(Serialize)]
    struct Summary<'a> {
        component: &'a str,
        pass: bool,
        results: &'a [CaseResult],
    }
    let summary = Summary {
        component,
        pass: results.iter().all(|r| r.pass),
        results,
    };
    let json = serde_json::to_string_pretty(&summary).map_err(|e| e.to_string())?;
    fs::write(dir.join("summary.json"), json + "\n").map_err(|e| e.to_string())?;
    fs::write(dir.join("report.md"), report(component, results)).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::TextLine;

    fn diff(inside: (u32, u8), outside: (u32, u8)) -> PixelDiff {
        let tally = |(pixels, max_delta)| Tally { pixels, max_delta };
        let (inside, outside) = (tally(inside), tally(outside));
        PixelDiff {
            pixels: inside.pixels + outside.pixels,
            max_delta: inside.max_delta.max(outside.max_delta),
            bounds: None,
            inside,
            outside,
            at: Vec::new(),
        }
    }

    fn judge(diff: &PixelDiff, fuzzy: Option<&Fuzzy>) -> (Vec<String>, Vec<String>) {
        let (mut findings, mut notes) = (Vec::new(), Vec::new());
        judge_pixels(diff, fuzzy, &mut findings, &mut notes);
        (findings, notes)
    }

    const FUZZY: Fuzzy = Fuzzy {
        pixels: 150,
        max_delta: 80,
        rect: [0.0, 0.0, 24.0, 24.0],
        reason: String::new(),
    };

    #[test]
    fn undeclared_cases_have_the_default_budget() {
        let budget = TOLERANCE.differing_pixels;
        assert!(judge(&diff((0, 0), (budget, 255)), None).0.is_empty());
        let (findings, _) = judge(&diff((0, 0), (budget + 1, 40)), None);
        assert_eq!(findings.len(), 1);
        assert!(findings[0].contains("allowed 100"), "{findings:?}");
    }

    #[test]
    fn fuzzy_allows_its_pixels_in_its_rect_only() {
        let (findings, notes) = judge(&diff((150, 80), (100, 200)), Some(&FUZZY));
        assert!(findings.is_empty(), "{findings:?}");
        assert_eq!(notes.len(), 1);

        let outside = judge(&diff((0, 0), (101, 40)), Some(&FUZZY)).0;
        assert!(outside[0].contains("outside the fuzzy rect"), "{outside:?}");

        let many = judge(&diff((151, 40), (0, 0)), Some(&FUZZY)).0;
        assert!(many[0].contains("allowed 150"), "{many:?}");

        let strong = judge(&diff((10, 81), (0, 0)), Some(&FUZZY)).0;
        assert!(strong[0].contains("allowed maxDelta 80"), "{strong:?}");
    }

    /// A 20 by 12 CSS pixel screenshot, white, with a gray block in device
    /// pixels (left, top, right, bottom) standing in for a glyph.
    fn shot(glyph: Option<([u32; 4], u8)>) -> RgbaImage {
        let mut img = RgbaImage::from_pixel(40, 24, Rgba([255; 4]));
        if let Some(([l, t, r, b], gray)) = glyph {
            for y in t..b {
                for x in l..r {
                    img.put_pixel(x, y, Rgba([gray, gray, gray, 255]));
                }
            }
        }
        img
    }

    const GLYPH: [u32; 4] = [10, 6, 18, 14];

    fn down(by: u32) -> [u32; 4] {
        let [l, t, r, b] = GLYPH;
        [l, t + by, r, b + by]
    }

    fn text_check(
        web: &RgbaImage,
        gpui: &RgbaImage,
        fuzzy: Option<&Fuzzy>,
    ) -> (Vec<String>, Vec<String>) {
        text_check_from([0.0, 0.0], web, gpui, fuzzy)
    }

    /// `text_check` with screenshots that start at `origin` from the case's
    /// corner, so the glyph lies that much further right and down in the case.
    fn text_check_from(
        origin: [f32; 2],
        web: &RgbaImage,
        gpui: &RgbaImage,
        fuzzy: Option<&Fuzzy>,
    ) -> (Vec<String>, Vec<String>) {
        let [ox, oy] = origin;
        let mask = TextMask {
            clip: [None, None],
            run: 0,
            text: "x".into(),
            bounds: [5.0 + ox, 3.0 + oy, 4.0, 4.0],
            areas: vec![[3.0 + ox, 1.0 + oy, 8.0, 10.0]],
            covered: Vec::new(),
            shift: 0.0,
        };
        let (mut findings, mut notes) = (Vec::new(), Vec::new());
        let runs = TextRuns::new(&[], &[], &[]);
        text_ink(
            &mut findings,
            &mut notes,
            &runs,
            &[mask],
            web,
            gpui,
            origin,
            fuzzy,
        );
        (findings, notes)
    }

    #[test]
    fn text_ink_matches_the_same_glyph_and_a_device_pixel_off() {
        let web = shot(Some((GLYPH, 0)));
        assert!(text_check(&web, &web, None).0.is_empty());
        let (findings, _) = text_check(&web, &shot(Some((down(2), 0))), None);
        assert!(findings.is_empty(), "{findings:?}");
    }

    #[test]
    fn text_ink_finds_moved_missing_and_faded_glyphs() {
        let web = shot(Some((GLYPH, 0)));

        let moved = text_check(&web, &shot(Some((down(4), 0))), None).0;
        assert!(moved.iter().any(|f| f.contains("ink top")), "{moved:?}");
        assert!(moved.iter().any(|f| f.contains("ink bottom")), "{moved:?}");

        let missing = text_check(&web, &shot(None), None).0;
        assert!(
            missing[0].contains("web ink") && missing[0].contains("gpui none"),
            "{missing:?}"
        );

        let faint = text_check(&shot(Some((GLYPH, 255 - 16))), &shot(None), None);
        assert!(faint.0.is_empty(), "{faint:?}");
        let faint = text_check(
            &shot(Some((GLYPH, 255 - 22))),
            &shot(Some((GLYPH, 255 - 16))),
            None,
        );
        assert!(
            faint.0.is_empty() && faint.1[0].contains("faint"),
            "{faint:?}"
        );
        let gone = text_check(&shot(Some((GLYPH, 255 - 40))), &shot(None), None).0;
        assert!(gone[0].contains("gpui none"), "{gone:?}");

        let faded = shot(Some((GLYPH, 128)));
        let found = text_check(&web, &faded, None).0;
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].contains("contrast: web 255, gpui 127"),
            "{found:?}"
        );

        let mut fuzzy = Fuzzy {
            pixels: 0,
            max_delta: 128,
            rect: [4.0, 2.0, 6.0, 6.0],
            reason: "faded".into(),
        };
        let (findings, notes) = text_check(&web, &faded, Some(&fuzzy));
        assert!(findings.is_empty(), "{findings:?}");
        assert!(
            notes[0].contains("declared maxDelta 128: faded"),
            "{notes:?}"
        );
        fuzzy.max_delta = 127;
        assert_eq!(text_check(&web, &faded, Some(&fuzzy)).0.len(), 1);
        fuzzy.max_delta = 128;
        fuzzy.rect = [6.0, 2.0, 6.0, 6.0];
        assert_eq!(
            text_check(&web, &faded, Some(&fuzzy)).0.len(),
            1,
            "the rect must hold the text"
        );
    }

    #[test]
    fn stacked_text_widens_by_its_largest_rounding() {
        let run = |x: f32, w: f32, extra: f32| ([x, 0.0, w, 20.0], extra);
        let side = [run(0.0, 20.0, 0.3), run(30.0, 20.0, 0.4)];
        assert!((side_by_side(side.into_iter()) - 0.7).abs() < 1e-6);
        // A label and the wider hidden copy centered under it, then another.
        let stacked = [
            run(1.0, 18.0, 0.3),
            run(0.0, 20.0, 0.6),
            run(30.0, 20.0, 0.4),
        ];
        assert!((side_by_side(stacked.into_iter()) - 1.0).abs() < 1e-6);
        assert_eq!(side_by_side(std::iter::empty()), 0.0);
    }

    #[test]
    fn ink_bounds_sees_a_dithered_background_as_one() {
        // Four background colors a channel step apart, 19 pixels each, and a
        // 6×4 block of text, which outnumbers each of them alone.
        let mut img = RgbaImage::new(10, 10);
        for (i, (x, y, p)) in img.enumerate_pixels_mut().enumerate() {
            let step = u8::try_from(i % 4).expect("small");
            *p = if (2..8).contains(&x) && (3..7).contains(&y) {
                Rgba([10, 19, 23, 255])
            } else {
                Rgba([207 + step % 2, 216 + step / 2, 225, 255])
            };
        }
        let ink = ink_bounds(&img, &[[0.0, 0.0, 10.0, 10.0]]);
        assert_eq!(ink.bounds, Some([2, 3, 8, 7]));
    }

    #[test]
    fn text_ink_reads_screenshots_from_their_origin() {
        let web = shot(Some((GLYPH, 0)));
        // An overlay case's screenshot can start above and left of the case
        // by more than the margin, or below and right of it.
        for origin in [[0.0, 0.0], [-12.0, -12.0], [-30.5, -64.0], [4.0, 0.0]] {
            let same = text_check_from(origin, &web, &web, None).0;
            assert!(same.is_empty(), "{origin:?}: {same:?}");
            let moved = text_check_from(origin, &web, &shot(Some((down(4), 0))), None).0;
            let top = format!("ink top: web {}, gpui {}", 3.0 + origin[1], 5.0 + origin[1]);
            assert!(
                moved.iter().any(|f| f.contains(&top)),
                "{origin:?}: {moved:?}"
            );
        }
    }

    #[test]
    fn glyphs_without_fonts_fail() {
        let line = TextLine {
            size: 12.0,
            line_height: None,
            ascent: 11.0,
            descent: 3.0,
            baseline: None,
            run: 0,
        };
        let ink = |text, glyph| Ink {
            rect: [0.0, 0.0, 4.0, 4.0],
            color: "#000000FF".into(),
            what: "glyph 'x'".into(),
            text,
            glyph,
            opacity: None,
            covered: false,
            shown: None,
        };
        let w = CasePaint {
            ink: vec![ink(Some(line), false)],
            fonts: BTreeMap::from([("Liberation Sans".into(), 1)]),
            ..CasePaint::default()
        };
        let g = CasePaint {
            ink: vec![ink(None, true)],
            ..CasePaint::default()
        };
        let runs = TextRuns::new(&w.ink, &w.runs, &w.boxes);
        let (mut findings, mut notes) = (Vec::new(), Vec::new());
        compare_case(
            &w,
            &g,
            &runs,
            [0.0, 0.0],
            [255; 4],
            &mut findings,
            &mut notes,
        );
        assert_eq!(findings, ["fonts: gpui drew 1 glyphs but recorded no font"]);
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    fn line(run: u32) -> TextLine {
        TextLine {
            size: 14.0,
            line_height: Some(20.0004),
            ascent: 13.0,
            descent: 3.0,
            baseline: None,
            run,
        }
    }

    fn web_glyph(rect: [f32; 4], run: u32) -> Ink {
        Ink {
            rect,
            color: "#000000FF".into(),
            what: "glyph 'x'".into(),
            text: Some(line(run)),
            glyph: false,
            opacity: None,
            covered: false,
            shown: None,
        }
    }

    fn gpui_glyph(rect: [f32; 4]) -> Ink {
        Ink {
            rect,
            color: "#000000FF".into(),
            what: "sprite".into(),
            text: None,
            glyph: true,
            opacity: None,
            covered: false,
            shown: None,
        }
    }

    fn no_runs() -> TextRuns {
        TextRuns::new(&[], &[], &[])
    }

    #[test]
    fn hidden_glyphs_are_those_either_side_paints_under_the_box() {
        let label = [2.0, 2.0, 6.0, 8.0];
        let under = [12.0, 2.0, 6.0, 8.0];
        let mut web_under = web_glyph(under, 1);
        web_under.covered = true;
        let w = CasePaint {
            ink: vec![web_glyph(label, 0), web_under],
            hidden: vec![[0.0, 0.0, 20.0, 12.0]],
            ..CasePaint::default()
        };
        // GPUI paints both over the box (as a z-index can on the web), yet
        // the glyph the web side covers is left out of both sides.
        let g = CasePaint {
            ink: vec![gpui_glyph(label), gpui_glyph([12.5, 2.5, 6.0, 8.0])],
            ..CasePaint::default()
        };
        let (w, g, unseen) = without_hidden(&w, &g, &mut Vec::new());
        assert_eq!(w.ink.len(), 1);
        assert_eq!(g.ink.len(), 1);
        assert_eq!(w.ink[0].rect, label, "a label on the box's own fill stays");
        assert_eq!(g.ink[0].rect, label);
        assert_eq!(unseen.len(), 2);
    }

    #[test]
    fn match_by_pairs_closest_rects_then_least_unlike() {
        let rect = |t: &([f32; 4], f32)| t.0;
        let unlike = |a: &([f32; 4], f32), b: &([f32; 4], f32)| (a.1 - b.1).abs();
        let web = [
            ([0.0, 0.0, 10.0, 10.0], 0.0),
            ([20.0, 0.0, 10.0, 10.0], 0.0),
        ];
        let gpui = [
            ([21.0, 0.0, 10.0, 10.0], 0.0),
            ([0.0, 0.0, 10.0, 10.0], 0.0),
            ([100.0, 0.0, 10.0, 10.0], 0.0),
        ];
        let pairs = match_by(&web, &gpui, rect, unlike);
        assert_eq!(pairs.matched, [(0, 1), (1, 0)]);
        assert!(pairs.web_only.is_empty());
        assert_eq!(pairs.gpui_only, [2]);

        // Same rectangle: a press layer over its box, listed in either order.
        let same = [0.0, 0.0, 10.0, 10.0];
        let pairs = match_by(
            &[(same, 1.0), (same, 2.0)],
            &[(same, 2.0), (same, 1.0)],
            rect,
            unlike,
        );
        assert_eq!(pairs.matched, [(0, 1), (1, 0)]);
    }

    #[test]
    fn a_right_edge_moves_by_its_x_and_width_together() {
        let ink = [
            web_glyph([0.0, 0.0, 10.0, 10.0], 0),
            web_glyph([12.0, 0.0, 10.0, 10.0], 1),
        ];
        let widths = [0, 1].map(|run| RunWidth {
            run,
            width: 9.5,
            rect: None,
        });
        let runs = TextRuns::new(&ink, &widths, &[]);
        let at = |rect| PaintBox {
            rect,
            ..paint_box()
        };
        // The second run's box, pushed right by the first and widened by
        // its own: its right edge moves by both.
        right_edge_moved(
            &runs,
            &at([11.0, 0.0, 12.0, 10.0]),
            &at([11.4, 0.0, 12.4, 10.0]),
        );
        let (area, by) = runs.moved.borrow()[0];
        assert!(close(area[0], 11.0) && close(by, 0.8), "{area:?} {by}");
        // No text moves a box on another row.
        right_edge_moved(
            &runs,
            &at([30.0, 20.0, 5.0, 10.0]),
            &at([30.3, 20.0, 5.3, 10.0]),
        );
        assert_eq!(runs.moved.borrow().len(), 1);
    }

    #[test]
    fn a_move_within_tolerance_reaches_the_screenshot_comparison() {
        let ink = [web_glyph([0.0, 0.0, 10.0, 10.0], 0)];
        let widths = [RunWidth {
            run: 0,
            width: 9.36,
            rect: None,
        }];
        let runs = TextRuns::new(&ink, &widths, &[]);
        let (mut findings, mut notes) = (Vec::new(), Vec::new());
        let moves = runs.moves(12.0, 0.0, 10.0, None);
        // An icon after the text, pushed right by its rounding: within the
        // glyph tolerance, but further than the screenshots let a pixel move.
        let area = Some([12.0, 0.0, 10.0, 10.0]);
        runs.check(
            &mut findings,
            &mut notes,
            "icon x",
            12.0,
            12.64,
            1.0,
            moves,
            area,
        );
        assert!(
            findings.is_empty() && notes.is_empty(),
            "{findings:?} {notes:?}"
        );
        let (moved_area, by) = runs.moved.borrow()[0];
        assert!(
            close(moved_area[0], 12.0) && close(by, 0.64),
            "{moved_area:?} {by}"
        );
        // A move the screenshots allow anyway records nothing.
        runs.check(
            &mut findings,
            &mut notes,
            "icon x",
            12.0,
            12.3,
            1.0,
            moves,
            area,
        );
        assert_eq!(runs.moved.borrow().len(), 1);
    }

    #[test]
    fn text_rounding_allowance_is_what_ceil_adds() {
        assert!(close(rounding(None), 1.0));
        assert!(close(rounding(Some(9.5)), 0.5));
        // Just under a whole pixel, GPUI's shaping can round past it.
        assert!(close(rounding(Some(9.99)), 1.01));

        let ink = [
            web_glyph([0.0, 0.0, 10.0, 10.0], 0),
            web_glyph([12.0, 0.0, 10.0, 10.0], 1),
        ];
        let widths = [
            RunWidth {
                run: 0,
                width: 9.5,
                rect: None,
            },
            RunWidth {
                run: 1,
                width: 10.25,
                rect: None,
            },
        ];
        let runs = TextRuns::new(&ink, &widths, &[]);
        assert!(close(runs.before(12.0, 0.0, 10.0, None), 0.5));
        assert!(
            close(runs.before(12.0, 0.0, 10.0, Some(0)), 0.0),
            "not its own"
        );
        assert!(
            close(runs.before(12.0, 20.0, 30.0, None), 0.0),
            "another row"
        );
        assert!(close(runs.across([0.0, 0.0, 30.0, 10.0]), 1.25));

        // A box filling what a row leaves between two text cells narrows by
        // the push its start took, up to the first cell's rounding, plus the
        // second cell's rounding.
        let cells = [
            web_glyph([0.0, 0.0, 10.0, 10.0], 0),
            web_glyph([40.0, 0.0, 10.0, 10.0], 1),
        ];
        let row = TextRuns::new(&cells, &widths, &[]);
        let between = [12.0, 0.0, 26.0, 10.0];
        assert!(close(row.narrows(between, 12.5), 1.25));
        assert!(
            close(row.narrows(between, 13.0), 1.25),
            "at most the rounding"
        );
        assert!(close(row.narrows(between, 12.0), 0.75), "not pushed");

        // A divider filling a menu's width widens with the menu's text rows;
        // a box lined up with only one of its edges does not.
        let menu = PaintBox {
            rect: [-4.0, -4.0, 38.0, 40.0],
            ..paint_box()
        };
        let in_menu = TextRuns::new(&ink, &widths, &[menu]);
        assert!(close(in_menu.stretch([0.0, 20.0, 30.0, 1.0]), 1.25));
        assert!(close(in_menu.stretch([-4.0, 20.0, 30.0, 1.0]), 0.0));

        // Alone in a key's box, the first run moves what follows the box
        // on rows below its ink; a box holding both runs is no key.
        let key = PaintBox {
            rect: [-1.0, -2.0, 12.0, 24.0],
            ..paint_box()
        };
        let boxed = TextRuns::new(&ink, &widths, &[key]);
        assert!(close(boxed.before(12.0, 15.0, 20.0, None), 0.5));
        assert!(close(runs.before(12.0, 15.0, 20.0, None), 0.0));
        let both = PaintBox {
            rect: [-1.0, -2.0, 30.0, 24.0],
            ..paint_box()
        };
        let shared = TextRuns::new(&ink, &widths, &[both]);
        assert!(close(shared.before(12.0, 15.0, 20.0, None), 0.0));
        // What reaches past an edge can push it left: both runs from the
        // first's left edge, the second (its own) from inside it.
        assert!(close(runs.after(0.0, 0.0, 10.0), 1.25));
        assert!(close(runs.after(14.0, 0.0, 10.0), 0.75));
        assert!(close(runs.after(22.0, 0.0, 10.0), 0.0), "nothing after");
        assert!(close(runs.after(0.0, 20.0, 30.0), 0.0), "another row");

        let (mut findings, mut notes) = (Vec::new(), Vec::new());
        runs.check(
            &mut findings,
            &mut notes,
            "x",
            12.0,
            12.9,
            0.5,
            [0.0, 0.5],
            Some([12.0, 0.0, 10.0, 10.0]),
        );
        assert!(findings.is_empty() && notes.len() == 1, "{findings:?}");
        assert_eq!(runs.moved.borrow().len(), 1);
        runs.check(
            &mut findings,
            &mut notes,
            "x",
            12.0,
            13.1,
            0.5,
            [0.0, 0.5],
            None,
        );
        assert_eq!(findings.len(), 1, "beyond the allowance");
        runs.check(
            &mut findings,
            &mut notes,
            "x",
            12.0,
            11.4,
            0.5,
            [0.0, 0.5],
            None,
        );
        assert_eq!(findings.len(), 2, "no leftward allowance");

        // Content anchored at the row's end moves left; the screenshot
        // comparison lets its pixels move from that far left.
        runs.check(
            &mut findings,
            &mut notes,
            "x",
            12.0,
            11.1,
            0.5,
            [0.5, 0.0],
            Some([12.0, 0.0, 10.0, 10.0]),
        );
        assert_eq!(findings.len(), 2, "{findings:?}");
        let (area, by) = runs.moved.borrow()[1];
        assert!(close(area[0], 11.1) && close(by, 0.9), "{area:?} {by}");
        runs.check(
            &mut findings,
            &mut notes,
            "x",
            12.0,
            10.9,
            0.5,
            [0.5, 0.0],
            None,
        );
        assert_eq!(findings.len(), 3, "beyond the leftward allowance");
    }

    #[test]
    fn a_box_on_a_baseline_moves_with_its_glyphs() {
        // GPUI's baseline 2px below Chrome's: chrome 15, gpui 17.
        let metrics = &faces(&[[1.0, 0.0]]);
        let mut glyph = web_glyph([10.0, 4.0, 6.0, 10.0], 0);
        glyph.text = Some(TextLine {
            baseline: Some(16.0),
            ..line(0)
        });
        let dot = PaintBox {
            rect: [0.0, 10.0, 6.0, 6.0],
            ..paint_box()
        };
        let lift = baseline_anchor(&dot, std::slice::from_ref(&glyph), metrics);
        assert!(close(lift.unwrap(), -2.0), "{lift:?}");
        let gpui = PaintBox {
            rect: [0.0, 12.0, 6.0, 6.0],
            ..paint_box()
        };
        let runs = no_runs();
        let (mut findings, mut notes) = (Vec::new(), Vec::new());
        compare_box(
            &mut findings,
            &mut notes,
            &runs,
            &dot,
            &gpui,
            lift,
            None,
            [255; 4],
        );
        assert!(findings.is_empty(), "{findings:?}");
        assert!(notes[0].contains("onto Chrome's baseline"), "{notes:?}");
        assert_eq!(runs.lifted.borrow().len(), 1);

        // Moved further than the glyphs: a difference.
        let further = PaintBox {
            rect: [0.0, 13.0, 6.0, 6.0],
            ..paint_box()
        };
        let mut findings = Vec::new();
        compare_box(
            &mut findings,
            &mut Vec::new(),
            &no_runs(),
            &dot,
            &further,
            lift,
            None,
            [255; 4],
        );
        assert!(findings[0].starts_with("box <div> y"), "{findings:?}");

        // Not on the baseline, or around the glyph rather than beside it.
        let above = PaintBox {
            rect: [0.0, 8.0, 6.0, 6.0],
            ..paint_box()
        };
        assert!(baseline_anchor(&above, std::slice::from_ref(&glyph), metrics).is_none());
        let around = PaintBox {
            rect: [8.0, 0.0, 20.0, 16.0],
            ..paint_box()
        };
        assert!(baseline_anchor(&around, std::slice::from_ref(&glyph), metrics).is_none());
    }

    #[test]
    fn baseline_shift_uses_chromes_rounded_metrics() {
        // Liberation Sans at 14px on a 20px line: Chrome's baseline at 15,
        // GPUI's at 14.851.
        let shift = baseline_shift(&web_glyph([0.0; 4], 0), &faces(&[[0.905, 0.212]]));
        assert!(close(shift.unwrap(), 0.149), "{shift:?}");
        // Chrome truncates a 35.999px line to 35.984 (its 1/64px unit).
        let mut glyph = web_glyph([0.0; 4], 0);
        glyph.text = Some(TextLine {
            size: 27.0,
            line_height: Some(35.9991),
            ascent: 27.0,
            descent: 0.0,
            baseline: None,
            run: 0,
        });
        assert!(close(
            baseline_shift(&glyph, &faces(&[[1.0, 0.0]])).unwrap(),
            -0.4922
        ));
        assert!(baseline_shift(&glyph, &Faces::default()).is_none());
        assert!(baseline_shift(&gpui_glyph([0.0; 4]), &faces(&[[1.0, 0.0]])).is_none());
    }

    #[test]
    fn baseline_shift_finds_the_glyphs_face_by_chromes_rounded_metrics() {
        // Liberation Sans at 14px rounds to 13 and 3; a serif face with
        // other metrics to 12 and 4.
        let (sans, serif) = ([0.905, 0.212], [0.86, 0.3]);
        let glyph = web_glyph([0.0; 4], 0);
        let shift = baseline_shift(&glyph, &faces(&[serif, sans]));
        assert!(close(shift.unwrap(), 0.149), "{shift:?}");
        // Chrome moves a pixel to a descent that rounded down: at 11px,
        // 9.96 and 2.33 are 9 and 3.
        let mut small = web_glyph([0.0; 4], 0);
        small.text = Some(TextLine {
            size: 11.0,
            ascent: 9.0,
            descent: 3.0,
            ..line(0)
        });
        assert!(baseline_shift(&small, &faces(&[serif, sans])).is_some());
        // Two faces that both fit, with other metrics: unknown, unless
        // Chrome said which family drew the run.
        let mut both = faces(&[sans, [0.9, 0.21]]);
        assert!(baseline_shift(&glyph, &both).is_none());
        both.runs.insert(0, "0".into());
        assert!(close(baseline_shift(&glyph, &both).unwrap(), 0.149));
    }

    /// Faces named by their index, for tests.
    fn faces(metrics: &[[f32; 2]]) -> Faces {
        Faces {
            metrics: metrics
                .iter()
                .enumerate()
                .map(|(i, m)| (i.to_string(), *m))
                .collect(),
            runs: BTreeMap::new(),
        }
    }

    #[test]
    fn gpui_glyphs_follow_the_web_reading_order() {
        // A label beside a description: Chrome's runs overlap past the
        // line threshold, GPUI's (its description a few pixels higher) do
        // not, so each side alone would read them in another order.
        let named = |mut ink: Vec<Ink>| {
            for (k, name) in ["S", "p", "E", "m"].iter().enumerate() {
                ink[k].what = (*name).into();
            }
            ink
        };
        let web = named(vec![
            web_glyph([120.0, 49.0, 8.0, 9.0], 1),
            web_glyph([129.0, 51.5, 6.0, 9.5], 1),
            web_glyph([0.0, 53.5, 8.0, 11.0], 0),
            web_glyph([9.0, 56.0, 7.0, 8.5], 0),
        ]);
        let gpui = named(vec![
            gpui_glyph([120.0, 46.0, 8.0, 9.0]),
            gpui_glyph([129.0, 48.5, 6.0, 9.0]),
            gpui_glyph([0.0, 54.0, 8.0, 10.5]),
            gpui_glyph([9.0, 56.0, 7.0, 8.5]),
        ]);
        let names = |order: Vec<&Ink>| order.iter().map(|i| i.what.clone()).collect::<Vec<_>>();
        assert_eq!(names(reading_order(&gpui)), ["S", "p", "E", "m"]);
        let (w, g) = reading_orders(&web, &gpui);
        assert_eq!(names(w), ["E", "m", "S", "p"]);
        assert_eq!(names(g), ["E", "m", "S", "p"]);

        // A run with no partner leaves GPUI to its own order.
        let (_, g) = reading_orders(&web, &gpui[..3]);
        assert_eq!(names(g), ["S", "p", "E"]);
    }

    #[test]
    fn an_underscore_just_below_the_letters_beside_it_is_on_their_line() {
        // By its font and where the line falls, it overlaps, touches or
        // clears them.
        for top in [23.5, 24.0, 24.5, 25.0, 25.5] {
            let mut ink = vec![
                gpui_glyph([44.0, 15.0, 6.0, 9.0]),
                gpui_glyph([51.0, top, 6.0, 1.5]),
                gpui_glyph([58.5, 15.0, 6.0, 9.0]),
            ];
            for (i, name) in ink.iter_mut().zip(["d", "_", "f"]) {
                i.what = name.into();
            }
            let order: Vec<&str> = reading_order(&ink)
                .iter()
                .map(|i| i.what.as_str())
                .collect();
            assert_eq!(order, ["d", "_", "f"], "{top}");
        }
    }

    #[test]
    fn small_letters_just_below_a_large_glyph_are_on_the_next_line() {
        // A price's "$" above the end of a description.
        let ink = [
            gpui_glyph([64.0, 146.0, 9.0, 13.5]),
            gpui_glyph([45.8, 162.5, 6.0, 6.5]),
            gpui_glyph([54.0, 162.5, 6.0, 6.5]),
        ];
        let sizes: Vec<usize> = runs(ink.iter().collect())
            .iter()
            .map(|(_, glyphs)| glyphs.len())
            .collect();
        assert_eq!(sizes, [1, 2]);
    }

    #[test]
    fn reading_order_is_lines_then_icons() {
        let mut icon = gpui_glyph([50.0, 0.0, 10.0, 10.0]);
        icon.glyph = false;
        icon.what = "icon".into();
        let mut ink = vec![
            icon,
            web_glyph([0.0, 20.0, 5.0, 8.0], 0),
            web_glyph([10.0, 1.0, 5.0, 8.0], 0),
            web_glyph([0.0, 0.0, 5.0, 10.0], 0),
        ];
        for (k, i) in ink.iter_mut().enumerate() {
            i.what = format!("{k}");
        }
        let order: Vec<&str> = reading_order(&ink)
            .iter()
            .map(|i| i.what.as_str())
            .collect();
        assert_eq!(order, ["3", "2", "1", "0"]);

        // A hint centered beside a label and a description, overlapping
        // the label's line by a pixel and a half, reads after the label on
        // either side of a whole pixel.
        for label_bottom in [23.5, 22.84] {
            let mut ink = vec![
                web_glyph([10.0, 12.5, 6.0, label_bottom - 12.5], 0),
                web_glyph([0.0, 22.5, 6.0, 9.0], 1),
            ];
            ink[0].what = "label".into();
            ink[1].what = "hint".into();
            let order: Vec<&str> = reading_order(&ink)
                .iter()
                .map(|i| i.what.as_str())
                .collect();
            assert_eq!(order, ["label", "hint"], "label bottom {label_bottom}");
        }

        // A comma after digits reads on their line whether the digits' ink
        // ends at Chrome's whole pixel or half a pixel above it.
        for digits_bottom in [27.5, 27.0] {
            let mut ink = vec![
                web_glyph([17.0, 17.0, 6.5, digits_bottom - 17.0], 0),
                web_glyph([24.5, 25.5, 2.0, 3.5], 0),
                web_glyph([28.0, 17.0, 7.0, digits_bottom - 17.0], 0),
            ];
            for (k, name) in ["1", ",", "5"].iter().enumerate() {
                ink[k].what = (*name).into();
            }
            let order: Vec<&str> = reading_order(&ink)
                .iter()
                .map(|i| i.what.as_str())
                .collect();
            assert_eq!(order, ["1", ",", "5"], "digits bottom {digits_bottom}");
        }

        // A label beside a description that starts half a line higher
        // reads on the description's line, whichever way each glyph's
        // overlap with it rounds: their runs overlap well past half.
        for (label_top, lift) in [(53.5, 0.0), (54.0, 0.0), (53.5, 2.0), (54.0, 1.0)] {
            let mut ink = vec![
                web_glyph([120.0, 49.0 - lift, 8.0, 9.0], 1),
                web_glyph([129.0, 51.5 - lift, 6.0, 9.5], 1),
                web_glyph([0.0, label_top, 8.0, 64.0 - label_top], 0),
                web_glyph([9.0, 56.0, 7.0, 8.5], 0),
            ];
            for (k, name) in ["S", "p", "E", "m"].iter().enumerate() {
                ink[k].what = (*name).into();
            }
            let order: Vec<&str> = reading_order(&ink)
                .iter()
                .map(|i| i.what.as_str())
                .collect();
            assert_eq!(
                order,
                ["E", "m", "S", "p"],
                "label top {label_top}, description lifted {lift}"
            );
        }
    }

    #[test]
    fn colors_compare_premultiplied() {
        let differs = |web: Option<&str>, gpui: Option<&str>| {
            let mut findings = Vec::new();
            color(&mut findings, "c", web, gpui);
            !findings.is_empty()
        };
        assert!(!differs(Some("#FF000001"), Some("#0000FF01")), "faint");
        assert!(!differs(Some("#FF0000FF"), Some("#FE0000FF")));
        assert!(differs(Some("#FF0000FF"), Some("#FC0000FF")));
        assert!(differs(Some("#FF0000FF"), None));
        assert!(!differs(None, None));
    }

    #[test]
    fn group_border_blends_over_the_background_then_fades() {
        let blended = |border| group_border(Some(border), Some("#FFFFFF80"), 0.5);
        assert_eq!(blended("#00000080").as_deref(), Some("#00000080"));
        // 0x40 is 0.251: half of it shows black, the rest white.
        assert_eq!(blended("#00000040").as_deref(), Some("#7F7F7F80"));
        assert_eq!(group_border(None, Some("#FFFFFF80"), 0.5), None);
        assert_eq!(
            group_border(Some("#225BFF80"), None, 0.5).as_deref(),
            Some("#225BFF80")
        );
    }

    fn paint_box() -> PaintBox {
        PaintBox {
            rect: [0.0, 0.0, 40.0, 20.0],
            background: Some("#FFFFFFFF".into()),
            gradient: None,
            border: [1.0; 4],
            border_color: Some("#000000FF".into()),
            radii: [4.0; 4],
            what: "<div>".into(),
            opacity: None,
        }
    }

    type Change<T> = (&'static str, fn(&mut T));

    #[test]
    fn a_box_that_is_all_one_side_border_reads_as_a_fill() {
        let mut rule = PaintBox {
            rect: [8.0, 0.0, 1.0, 20.0],
            background: None,
            border: [0.0, 0.0, 0.0, 1.0],
            radii: [0.0; 4],
            ..paint_box()
        };
        fill_side_rule(&mut rule);
        assert_eq!(rule.background.as_deref(), Some("#000000FF"));
        assert_eq!((rule.border, rule.border_color), ([0.0; 4], None));

        let mut wider = PaintBox {
            rect: [8.0, 0.0, 2.0, 20.0],
            border: [0.0, 0.0, 0.0, 1.0],
            radii: [0.0; 4],
            ..paint_box()
        };
        fill_side_rule(&mut wider);
        assert_eq!(wider.border, [0.0, 0.0, 0.0, 1.0], "its inside shows");
    }

    #[test]
    fn a_corner_gpui_caps_at_half_the_shorter_side_is_noted() {
        let web = PaintBox {
            rect: [0.0, 0.0, 15.0, 14.5],
            radii: [0.0, 8.0, 0.0, 0.0],
            ..paint_box()
        };
        let compare = |radius: f32| {
            let gpui = PaintBox {
                radii: [0.0, radius, 0.0, 0.0],
                ..web.clone()
            };
            let (mut findings, mut notes) = (Vec::new(), Vec::new());
            compare_box(
                &mut findings,
                &mut notes,
                &no_runs(),
                &web,
                &gpui,
                None,
                None,
                [255; 4],
            );
            (findings, notes)
        };
        let (findings, notes) = compare(7.25);
        assert!(findings.is_empty(), "{findings:?}");
        assert!(notes[0].contains("caps a corner"), "{notes:?}");
        // A corner short of the cap is still a difference.
        let (findings, _) = compare(4.0);
        assert_eq!(findings.len(), 1, "{findings:?}");
    }

    #[test]
    fn compare_box_finds_each_difference() {
        let same = paint_box();
        let (mut findings, mut notes) = (Vec::new(), Vec::new());
        let mut near = same.clone();
        near.rect[0] += 0.4;
        compare_box(
            &mut findings,
            &mut notes,
            &no_runs(),
            &same,
            &near,
            None,
            None,
            [255; 4],
        );
        assert!(findings.is_empty(), "{findings:?}");
        let changes: [Change<PaintBox>; 9] = [
            ("box <div> x", |b| b.rect[0] += 1.0),
            ("box <div> y", |b| b.rect[1] += 1.0),
            ("box <div> width", |b| b.rect[2] += 1.0),
            ("box <div> height", |b| b.rect[3] += 1.0),
            ("box <div> background", |b| {
                b.background = Some("#FF0000FF".into())
            }),
            ("box <div> gradient", |b| b.gradient = Some("linear".into())),
            ("box <div> border-top width", |b| b.border[0] = 2.0),
            ("box <div> border color", |b| {
                b.border_color = Some("#FF0000FF".into())
            }),
            ("box <div> top-left radius", |b| b.radii[0] = 6.0),
        ];
        for (what, change) in changes {
            let mut gpui = same.clone();
            change(&mut gpui);
            let mut findings = Vec::new();
            compare_box(
                &mut findings,
                &mut Vec::new(),
                &no_runs(),
                &same,
                &gpui,
                None,
                None,
                [255; 4],
            );
            assert_eq!(findings.len(), 1, "{what}: {findings:?}");
            assert!(findings[0].starts_with(what), "{what}: {findings:?}");
        }
    }

    #[test]
    fn two_stop_gradients_compare_by_angle_stop_and_color() {
        let strip = |text: &str| PaintBox {
            background: None,
            gradient: Some(text.into()),
            ..paint_box()
        };
        let web = strip("linear-gradient(270deg, #0000001A 0%, #00000000 100%)");
        let findings = |gpui: &PaintBox| {
            let mut findings = Vec::new();
            compare_box(
                &mut findings,
                &mut Vec::new(),
                &no_runs(),
                &web,
                gpui,
                None,
                None,
                [255; 4],
            );
            findings
        };
        assert!(findings(&web.clone()).is_empty());
        let near = strip("linear-gradient(270deg, #0000001B 0%, #00000000 100%)");
        assert!(findings(&near).is_empty());
        for (what, text) in [
            (
                "angle",
                "linear-gradient(90deg, #0000001A 0%, #00000000 100%)",
            ),
            (
                "stop 0",
                "linear-gradient(270deg, #00000040 0%, #00000000 100%)",
            ),
            (
                "stop 1 position",
                "linear-gradient(270deg, #0000001A 0%, #00000000 50%)",
            ),
        ] {
            let found = findings(&strip(text));
            assert_eq!(found.len(), 1, "{what}: {found:?}");
            assert!(found[0].contains(what), "{what}: {found:?}");
        }
        let raw = findings(&strip("LinearGradient(oklab)"));
        assert!(raw[0].contains("compared by eye"), "{raw:?}");
    }

    #[test]
    fn a_faded_border_may_come_pre_blended() {
        let web = PaintBox {
            background: Some("#FFFFFF80".into()),
            border_color: Some("#00000040".into()),
            opacity: Some(0.5),
            ..paint_box()
        };
        let gpui = PaintBox {
            border_color: Some("#80808080".into()),
            ..web.clone()
        };
        let (mut findings, mut notes) = (Vec::new(), Vec::new());
        compare_box(
            &mut findings,
            &mut notes,
            &no_runs(),
            &web,
            &gpui,
            None,
            None,
            [255; 4],
        );
        assert!(findings.is_empty(), "{findings:?}");
        assert!(notes[0].contains("pre-blended"), "{notes:?}");
    }

    fn shadow() -> PaintShadow {
        PaintShadow {
            cast: [0.0, 0.0, 40.0, 20.0],
            radii: [4.0; 4],
            element_radii: None,
            blur: 8.0,
            color: "#00000040".into(),
            inset: false,
            what: "<div>".into(),
            opacity: None,
        }
    }

    /// The findings and notes on two shadows, over `#D4D4D4` and, in a faded
    /// group, a `#1B1B1B` box.
    fn shadow_findings(web: &PaintShadow, gpui: &PaintShadow) -> (Vec<String>, Vec<String>) {
        let (mut findings, mut notes) = (Vec::new(), Vec::new());
        let under = web.opacity.map(|_| "#1B1B1B4D");
        let behind = [0xD4, 0xD4, 0xD4, 255];
        compare_shadow(
            &mut findings,
            &mut notes,
            &no_runs(),
            web,
            gpui,
            under,
            behind,
        );
        (findings, notes)
    }

    #[test]
    fn a_faded_inset_shadow_shows_over_its_boxs_fill() {
        let web = PaintShadow {
            color: "#0000004D".into(),
            inset: true,
            opacity: Some(0.3),
            ..shadow()
        };
        let gpui = |color: &str| PaintShadow {
            color: color.into(),
            opacity: None,
            ..web.clone()
        };
        let (findings, notes) = shadow_findings(&web, &gpui("#949494FF"));
        assert!(findings.is_empty() && notes.len() == 1, "{findings:?}");
        // The shadow faded once more over the fill, which already is.
        assert_eq!(shadow_findings(&web, &gpui("#6E6E6EFF")).0.len(), 1);
        let unfaded = PaintShadow {
            opacity: None,
            ..web.clone()
        };
        assert_eq!(shadow_findings(&unfaded, &gpui("#949494FF")).0.len(), 1);
    }

    #[test]
    fn compare_shadow_finds_each_difference() {
        let same = shadow();
        let (findings, _) = shadow_findings(&same, &same.clone());
        assert!(findings.is_empty(), "{findings:?}");
        let changes: [Change<PaintShadow>; 8] = [
            ("shadow <div> cast shape x", |s| s.cast[0] += 1.0),
            ("shadow <div> cast shape y", |s| s.cast[1] += 1.0),
            ("shadow <div> cast shape width", |s| s.cast[2] += 1.0),
            ("shadow <div> cast shape height", |s| s.cast[3] += 1.0),
            ("shadow <div> blur", |s| s.blur += 1.0),
            ("shadow <div> color", |s| s.color = "#FF000040".into()),
            ("shadow <div> inset", |s| s.inset = true),
            ("shadow <div> radii", |s| s.radii = [6.0; 4]),
        ];
        for (what, change) in changes {
            let mut gpui = same.clone();
            change(&mut gpui);
            let (findings, _) = shadow_findings(&same, &gpui);
            assert_eq!(findings.len(), 1, "{what}: {findings:?}");
            assert!(findings[0].starts_with(what), "{what}: {findings:?}");
        }
        // GPUI keeps the box's radii where CSS grows them by the spread.
        let web = PaintShadow {
            radii: [6.0; 4],
            element_radii: Some([4.0; 4]),
            ..shadow()
        };
        let (findings, notes) = shadow_findings(&web, &shadow());
        assert!(findings.is_empty() && notes.len() == 1, "{findings:?}");
    }

    #[test]
    fn a_ligature_gpui_draws_as_one_glyph_matches_its_characters() {
        let web = [
            web_glyph([8.0, 11.0, 5.5, 1.5], 0),
            web_glyph([17.6, 11.0, 5.5, 1.5], 0),
            web_glyph([25.7, 5.5, 8.0, 11.5], 0),
        ];
        let check = |gpui: &[Ink]| {
            let (mut findings, mut notes) = (Vec::new(), Vec::new());
            compare_ink(
                &mut findings,
                &mut notes,
                &no_runs(),
                &web,
                gpui,
                &Faces::default(),
                &Backdrop {
                    page: [255; 4],
                    boxes: &[],
                },
            );
            (findings, notes)
        };
        let (findings, notes) = check(&[
            gpui_glyph([8.0, 11.0, 15.0, 1.5]),
            gpui_glyph([25.5, 5.5, 8.0, 11.5]),
        ]);
        assert!(findings.is_empty(), "{findings:?}");
        assert!(notes.iter().any(|n| n.contains("'xx'")), "{notes:?}");
        // A ligature drawn tighter about the same center matches; one drawn
        // off that center does not.
        let tighter = |left: f32| {
            check(&[
                gpui_glyph([left, 11.0, 12.5, 1.5]),
                gpui_glyph([25.5, 5.5, 8.0, 11.5]),
            ])
            .0
        };
        assert!(tighter(9.3).is_empty(), "{:?}", tighter(9.3));
        assert!(!tighter(10.4).is_empty());
        // Without a glyph spanning both, the count still differs.
        let (findings, _) = check(&[
            gpui_glyph([8.0, 11.0, 5.5, 1.5]),
            gpui_glyph([25.5, 5.5, 8.0, 11.5]),
        ]);
        assert!(findings[0].starts_with("ink count"), "{findings:?}");
    }

    #[test]
    fn compare_ink_finds_each_difference() {
        let web = [
            web_glyph([0.0, 0.0, 6.0, 8.0], 0),
            web_glyph([7.0, 0.0, 6.0, 8.0], 0),
        ];
        let gpui = [
            gpui_glyph([0.0, 0.0, 6.0, 8.0]),
            gpui_glyph([7.0, 0.0, 6.0, 8.0]),
        ];
        let check = |gpui: &[Ink]| {
            let mut findings = Vec::new();
            compare_ink(
                &mut findings,
                &mut Vec::new(),
                &no_runs(),
                &web,
                gpui,
                &Faces::default(),
                &Backdrop {
                    page: [255; 4],
                    boxes: &[],
                },
            );
            findings
        };
        assert!(check(&gpui).is_empty());
        let changes: [Change<Vec<Ink>>; 6] = [
            ("glyph 'x' ink left", |g| {
                g[1].rect[0] -= 1.0;
                g[1].rect[2] += 1.0;
            }),
            ("glyph 'x' ink top", |g| {
                g[1].rect[1] += 1.0;
                g[1].rect[3] -= 1.0;
            }),
            ("glyph 'x' ink right", |g| g[1].rect[2] += 1.0),
            ("glyph 'x' ink bottom", |g| g[1].rect[3] += 1.0),
            ("glyph 'x' color", |g| g[1].color = "#FF0000FF".into()),
            ("ink count", |g| g.push(gpui_glyph([20.0, 0.0, 6.0, 8.0]))),
        ];
        for (what, change) in changes {
            let mut changed = gpui.to_vec();
            change(&mut changed);
            let findings = check(&changed);
            assert_eq!(findings.len(), 1, "{what}: {findings:?}");
            assert!(findings[0].starts_with(what), "{what}: {findings:?}");
        }
    }

    /// A white 20 by 20 screenshot with a black square from `left`.
    fn square(left: u32) -> RgbaImage {
        let mut img = RgbaImage::from_pixel(20, 20, Rgba([255; 4]));
        for y in 5..15 {
            for x in left..left + 10 {
                img.put_pixel(x, y, Rgba([0, 0, 0, 255]));
            }
        }
        img
    }

    fn pixels(
        gpui: &RgbaImage,
        glyphs: &[[f32; 4]],
        moved: &[([f32; 4], [i64; 2])],
        fuzzy: Option<[f32; 4]>,
    ) -> PixelDiff {
        pixel_diff(&square(5), gpui, glyphs, moved, fuzzy)
    }

    #[test]
    fn decoration_bands_cut_glyph_masks() {
        let decoration = |rect, what: &str| Decoration {
            rect,
            color: "#000000FF".into(),
            what: what.into(),
        };
        let web = [decoration([0.0, 0.0, 100.0, 20.0], "<span> underline")];
        let gpui = [
            decoration([0.0, 17.0, 3.0, 1.0], "underline #0"),
            decoration([96.0, 17.0, 3.0, 1.0], "underline #1"),
            decoration([0.0, 40.0, 3.0, 1.0], "underline #2"),
        ];
        assert_eq!(decoration_strokes(&web[0], &gpui), vec![0, 1]);
        let bands = decoration_bands(&web, &gpui);
        assert_eq!(bands, vec![[0.0, 16.5, 99.0, 2.0]]);
        assert_eq!(
            without_bands(&[[10.0, 4.0, 8.0, 16.0], [120.0, 4.0, 8.0, 16.0]], &bands),
            vec![
                [10.0, 4.0, 8.0, 12.5],
                [10.0, 18.5, 8.0, 1.5],
                [120.0, 4.0, 8.0, 16.0]
            ]
        );
    }

    #[test]
    fn faded_groups_match_what_they_show_over_their_backdrop() {
        // White faded to half over the page: what the browser composites.
        assert_eq!(
            group_faded("#FFFFFF80", 0.5, [0, 0, 0, 255]).as_deref(),
            Some("#808080FF")
        );
        // A color translucent before the fade is not one GPUI paints opaque.
        assert_eq!(group_faded("#FFFFFF40", 0.5, [0, 0, 0, 255]), None);
        let card = PaintBox {
            rect: [0.0, 0.0, 100.0, 100.0],
            background: Some("#202020FF".into()),
            gradient: None,
            border: [0.0; 4],
            border_color: None,
            radii: [0.0; 4],
            what: "<div>".into(),
            opacity: None,
        };
        let faded = PaintBox {
            rect: [10.0, 10.0, 20.0, 20.0],
            background: Some("#0000FF80".into()),
            opacity: Some(0.5),
            ..card.clone()
        };
        let boxes = [card, faded];
        let backdrop = Backdrop {
            page: [255; 4],
            boxes: &boxes,
        };
        assert_eq!(
            backdrop.behind([12.0, 12.0, 4.0, 4.0], 2),
            [0x20, 0x20, 0x20, 255]
        );
        // The faded box is no backdrop, and nothing holds what lies outside.
        assert_eq!(backdrop.behind([150.0, 0.0, 4.0, 4.0], 2), [255; 4]);
        // It is what a layer in its group shows over, but not under itself.
        let layer = [12.0, 12.0, 4.0, 4.0];
        assert_eq!(backdrop.faded_under(layer, 2), Some("#0000FF80"));
        assert_eq!(backdrop.faded_under(layer, 1), None);
        // A translucent box that is not faded tints what is behind.
        let band = PaintBox {
            background: Some("#FF000080".into()),
            ..boxes[0].clone()
        };
        let banded = [boxes[0].clone(), band];
        let backdrop = Backdrop {
            page: [255; 4],
            boxes: &banded,
        };
        assert_eq!(backdrop.behind(layer, 2), [0x90, 0x10, 0x10, 255]);
        assert_eq!(backdrop.behind(layer, 1), [0x20, 0x20, 0x20, 255]);

        let (mut findings, mut notes) = (Vec::new(), Vec::new());
        let what = "glyph 'S' color";
        faded_color(
            &mut findings,
            &mut notes,
            what,
            Some("#FFFFFF80"),
            Some("#909090FF"),
            Some(0.5),
            None,
            [0x20, 0x20, 0x20, 255],
        );
        assert!(findings.is_empty(), "{findings:?}");
        assert_eq!(notes.len(), 1);
        faded_color(
            &mut findings,
            &mut notes,
            what,
            Some("#FFFFFF80"),
            Some("#909090FF"),
            None,
            None,
            [0x20, 0x20, 0x20, 255],
        );
        assert_eq!(findings.len(), 1, "without a group fade it differs");

        // A translucent ink (a spinner's track) shows over the faded box's
        // own background before the group fades.
        let (mut findings, mut notes) = (Vec::new(), Vec::new());
        faded_color(
            &mut findings,
            &mut notes,
            "<svg> icon color",
            Some("#FFFFFF26"),
            Some("#9FC3F0FF"),
            Some(0.5),
            Some("#0064E080"),
            [0xF1, 0xF4, 0xF7, 255],
        );
        assert!(findings.is_empty(), "{findings:?}");
        assert_eq!(notes.len(), 1);

        // A translucent badge on a translucent fill, both of the group; one
        // painted without its fill is still a finding.
        for (gpui, differs) in [("#DAE1E8FF", 0), ("#E5EBF0FF", 1)] {
            let (mut findings, mut notes) = (Vec::new(), Vec::new());
            faded_color(
                &mut findings,
                &mut notes,
                "box <span> background",
                Some("#0536590D"),
                Some(gpui),
                Some(0.5),
                Some("#0536590D"),
                [0xF1, 0xF4, 0xF7, 255],
            );
            assert_eq!(findings.len(), differs, "{gpui}: {findings:?}");
        }
    }

    #[test]
    fn a_group_faded_inside_another_shows_over_the_outer_ones_box() {
        // A button at half in a white composer at 0.6.
        let boxes = [PaintBox {
            rect: [0.0, 0.0, 100.0, 40.0],
            background: Some("#FFFFFF99".into()),
            gradient: None,
            border: [0.0; 4],
            border_color: None,
            radii: [0.0; 4],
            what: "<div>".into(),
            opacity: Some(0.6),
        }];
        let backdrop = Backdrop {
            page: [0, 0, 0, 255],
            boxes: &boxes,
        };
        let shown = |rect, web, opacity, gpui| {
            backdrop
                .in_outer_group(rect, usize::MAX, web, opacity, gpui)
                .map(|(shown, _)| shown)
        };
        let inside = [10.0, 10.0, 20.0, 20.0];
        assert_eq!(
            shown(inside, "#1B1B1B4D", 0.3, "#00000099").as_deref(),
            Some("#8D8D8D99")
        );
        assert_eq!(shown(inside, "#1B1B1B4D", 0.3, "#8D8D8DFF"), None);
        assert_eq!(shown(inside, "#1B1B1B99", 0.6, "#1B1B1B99"), None);
        assert_eq!(shown(inside, "#1B1B1B26", 0.3, "#8D8D8D99"), None);
        let outside = [90.0, 10.0, 20.0, 20.0];
        assert_eq!(shown(outside, "#1B1B1B4D", 0.3, "#8D8D8D99"), None);
    }

    #[test]
    fn reframe_redraws_a_screenshot_over_another_area() {
        // GPUI's starts a device pixel right of the web's: its square, 5
        // pixels in, is 6 in from the web's corner.
        let moved = reframe(&square(5), [1, 0], (20, 20));
        assert_eq!(*moved.get_pixel(0, 0), Rgba([255; 4]), "the edge repeats");
        assert_eq!(*moved.get_pixel(5, 10), Rgba([255; 4]));
        assert_eq!(*moved.get_pixel(6, 10), Rgba([0, 0, 0, 255]));
        assert_eq!(
            pixels(&reframe(&square(4), [1, 0], (20, 20)), &[], &[], None).pixels,
            0
        );
        // A narrower one is widened with its edge.
        let narrow = image::imageops::crop_imm(&square(5), 0, 0, 18, 20).to_image();
        assert_eq!(
            pixels(&reframe(&narrow, [0, 0], (20, 20)), &[], &[], None).pixels,
            0
        );
        let left = reframe(&square(6), [-1, -1], (20, 20));
        assert_eq!(*left.get_pixel(5, 4), Rgba([0, 0, 0, 255]));
    }

    #[test]
    fn pixel_diff_counts_what_moves_beyond_a_device_pixel() {
        assert_eq!(pixels(&square(5), &[], &[], None).pixels, 0);
        assert_eq!(pixels(&square(6), &[], &[], None).pixels, 0, "antialiasing");
        let moved = pixels(&square(7), &[], &[], None);
        // Each edge's column and the one beside it, but for the corners a
        // device pixel up or down matches.
        assert_eq!((moved.pixels, moved.max_delta), (36, 255));
        assert_eq!(moved.bounds, Some([5, 5, 17, 15]));

        let whole = [0.0, 0.0, 20.0, 20.0];
        assert_eq!(pixels(&square(7), &[whole], &[], None).pixels, 0, "glyphs");
        assert_eq!(
            pixels(&square(7), &[], &[(whole, [2, SHIFT])], None).pixels,
            0,
            "text rounding"
        );
        let mut lower = RgbaImage::from_pixel(20, 20, Rgba([255; 4]));
        for y in 7..17 {
            for x in 5..15 {
                lower.put_pixel(x, y, Rgba([0, 0, 0, 255]));
            }
        }
        assert!(pixels(&lower, &[], &[], None).pixels > 0);
        assert_eq!(
            pixels(&lower, &[], &[(whole, [SHIFT, 2])], None).pixels,
            0,
            "a box moved onto Chrome's baseline"
        );
        let fuzzy = pixels(&square(7), &[], &[], Some([0.0, 0.0, 10.0, 20.0]));
        assert_eq!((fuzzy.inside.pixels, fuzzy.outside.pixels), (18, 18));

        let mut blank = square(5);
        for p in blank.pixels_mut() {
            *p = Rgba([255; 4]);
        }
        assert_eq!(pixels(&blank, &[], &[], None).pixels, 100);
    }
}
