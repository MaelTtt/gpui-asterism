//! Draws the cases with gpui-asterism in a headless window and reads back
//! exactly what GPUI painted: the scene's quads, shadows and sprites, plus a
//! screenshot from GPUI's offscreen renderer.

use std::{
    borrow::Cow,
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
    fs,
    io::BufWriter,
    path::{Path, PathBuf},
    rc::Rc,
    sync::Arc,
};

use gpui::{
    AtlasKey, AtlasTextureId, AtlasTile, DevicePixels, MonochromeSprite, PathCurve, PlatformAtlas,
    PlatformHeadlessRenderer, Scene, Size, SpriteAnimationId,
};
use gpui_asterism::{
    ActiveTheme as _, AnyWindowHandle, AppContext as _, AsterismStyled as _, Bounds, ContentMask,
    Context, Corners, Edges, ExternalPaths, FileDropEvent, HeadlessAppContext, InputEvent as _,
    IntoElement, Keystroke, MouseButton, ParentElement as _, Pixels, Point, Quad, Render, Rgba,
    ScaledPixels, Styled as _, Theme, Window, WindowBounds, WindowOptions,
    base::LayoutDirection,
    div, point,
    prelude::FluentBuilder as _,
    px, size,
    test::{TestEventExt as _, TestQueryExt as _, TestWindowExt as _},
    tokens::Mode,
};
use image::{
    RgbaImage,
    codecs::png::{CompressionType, FilterType, PngEncoder},
    imageops,
};

use crate::{
    cases,
    fonts::RecordingTextSystem,
    format::{
        Capture, Case, CaseFile, CasePaint, Decoration, Gradient, Ink, PaintBox, PaintShadow,
        State, VIEWPORT, hex, normalize_radii, overlay_shot, round2,
    },
};

/// Room around a case in its screenshot, as in `tools/parity-web/run.mjs`.
pub(crate) const MARGIN: f32 = 12.0;
/// Device pixels per CSS pixel in screenshots, as `SCALE` in run.mjs.
pub(crate) const SCALE: f32 = 2.0;

struct Page {
    component: String,
    cases: Vec<Case>,
    bounds: Rc<RefCell<Vec<Bounds<Pixels>>>>,
    /// Each case's slot height, rounded up to a whole pixel after a first
    /// layout, as the web harness rounds it.
    slots: Rc<RefCell<Vec<f32>>>,
    show: Rc<Cell<Show>>,
}

/// Which cases the page draws.
#[derive(Clone, Copy, PartialEq)]
enum Show {
    All,
    Nothing,
    /// One case alone, by its position on the page.
    One(usize),
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let slots = self.slots.borrow();
        let show = self.show.get();
        let alone = match show {
            Show::One(one) => self.cases.get(one),
            Show::All | Show::Nothing => None,
        };
        let [x, y] = alone.and_then(|case| case.at).unwrap_or([24.0, 24.0]);
        // Right to left, an overlay case starts as far from the page's right
        // edge as it otherwise does from the left.
        let mirrored = alone.is_some_and(|case| case.rtl);
        div()
            .size_full()
            .asterism_page(cx)
            .p(px(24.0))
            .pt(px(y))
            .flex()
            .flex_col()
            .map(|page| {
                if mirrored {
                    page.items_end().pr(px(x))
                } else {
                    page.items_start().pl(px(x))
                }
            })
            .gap(px(24.0))
            .children(
                self.cases
                    .iter()
                    .enumerate()
                    .filter(move |(i, _)| match show {
                        Show::All => true,
                        Show::Nothing => false,
                        Show::One(one) => one == *i,
                    })
                    .map(|(i, case)| {
                        let element = cases::build(
                            &self.component,
                            case,
                            ("parity", i).into(),
                            Some(&cx.tokens()),
                        )
                        .expect("cases are validated before the window opens");
                        let store = self.bounds.clone();
                        let rtl = case.rtl;
                        div()
                            .flex_none()
                            .when_some(slots.get(i).copied(), |this, h| this.h(px(h)))
                            .on_children_prepainted(move |bounds, _, _| {
                                let mut store = store.borrow_mut();
                                if store.len() <= i {
                                    store.resize(i + 1, Bounds::default());
                                }
                                store[i] = measured_from(bounds[0], rtl);
                            })
                            .child(
                                div()
                                    .flex()
                                    .flex_none()
                                    .items_start()
                                    // A row starts at the right.
                                    .when(case.rtl, |this| this.flex_row_reverse())
                                    .when_some(case.width, |this, w| this.w(px(w)))
                                    .child(element),
                            )
                    }),
            )
    }
}

/// The offscreen renderer every window a thread opens draws with: making one
/// compiles its shaders, which took longer than drawing most components.
#[derive(Clone)]
struct SharedRenderer(Rc<RefCell<Offscreen>>);

struct Offscreen {
    renderer: Box<dyn PlatformHeadlessRenderer>,
    /// How far right and down the next screenshot needs to reach, in device
    /// pixels: reading a page back costs more than drawing it.
    reach: Option<[i32; 2]>,
    svg_ink: SvgInk,
}

impl PlatformHeadlessRenderer for SharedRenderer {
    fn render_scene_to_image(
        &mut self,
        scene: &Scene,
        mut size: Size<DevicePixels>,
    ) -> gpui_asterism::Result<RgbaImage> {
        let mut offscreen = self.0.borrow_mut();
        if let Some([right, bottom]) = offscreen.reach.take() {
            size.width = DevicePixels(size.width.0.min(right.max(1)));
            size.height = DevicePixels(size.height.0.min(bottom.max(1)));
        }
        offscreen.renderer.render_scene_to_image(scene, size)
    }

    /// Nobody sees a frame that is not read back.
    fn render_scene(&mut self, _: &Scene, _: Size<DevicePixels>) -> gpui_asterism::Result<()> {
        Ok(())
    }

    #[expect(clippy::arc_with_non_send_sync, reason = "GPUI asks for an Arc")]
    fn sprite_atlas(&self) -> Arc<dyn PlatformAtlas> {
        let offscreen = self.0.borrow();
        Arc::new(RecordingAtlas {
            atlas: offscreen.renderer.sprite_atlas(),
            svg_ink: offscreen.svg_ink.clone(),
        })
    }
}

/// Where the ink of each SVG in the atlas starts and ends across its tile
/// and down it, by the tile's texture and number: left, top, right and
/// bottom, as fractions of the tile.
type SvgInk = Rc<RefCell<HashMap<(u32, u32), [f32; 4]>>>;

/// The renderer's atlas, noting what each SVG it holds inks: a sprite's
/// bounds are the SVG's whole box.
struct RecordingAtlas {
    atlas: Arc<dyn PlatformAtlas>,
    svg_ink: SvgInk,
}

impl PlatformAtlas for RecordingAtlas {
    fn get_or_insert_with<'a>(
        &self,
        key: AtlasKey,
        build: &mut dyn FnMut()
            -> gpui_asterism::Result<Option<(Size<DevicePixels>, Cow<'a, [u8]>)>>,
    ) -> gpui_asterism::Result<Option<AtlasTile>> {
        let svg = matches!(key, AtlasKey::Svg(_));
        let mut ink = None;
        let tile = self.atlas.get_or_insert_with(key, &mut || {
            let built = build()?;
            if svg && let Some((size, mask)) = &built {
                ink = mask_ink(size.width.0 as usize, mask);
            }
            Ok(built)
        })?;
        if let (Some(ink), Some(tile)) = (ink, &tile) {
            self.svg_ink
                .borrow_mut()
                .insert((tile.texture_id.index, tile.tile_id.0), ink);
        }
        Ok(tile)
    }

    fn remove(&self, key: &AtlasKey) {
        self.atlas.remove(key);
    }

    fn remove_where(&self, predicate: &mut dyn FnMut(&AtlasKey) -> bool) {
        self.atlas.remove_where(predicate);
    }

    fn texture_bytes(&self, texture_id: AtlasTextureId) -> usize {
        self.atlas.texture_bytes(texture_id)
    }

    fn take_glyphs_invalidated(&self) -> bool {
        self.atlas.take_glyphs_invalidated()
    }

    fn contains(&self, key: &AtlasKey) -> bool {
        self.atlas.contains(key)
    }
}

/// The edges of what an alpha mask `width` pixels wide inks, as fractions of
/// its size. The ink covers an outermost pixel as far as its alpha says.
fn mask_ink(width: usize, mask: &[u8]) -> Option<[f32; 4]> {
    let height = mask.len().checked_div(width)?;
    let column = |x: usize| (0..height).map(|y| mask[y * width + x]).max().unwrap_or(0);
    let row = |y: usize| {
        mask[y * width..][..width]
            .iter()
            .copied()
            .max()
            .unwrap_or(0)
    };
    let start = |line: &dyn Fn(usize) -> u8, count: usize| {
        let first = (0..count).find(|&n| line(n) > 0)?;
        Some((first as f32 + 1.0 - f32::from(line(first)) / 255.0) / count as f32)
    };
    let end = |line: &dyn Fn(usize) -> u8, count: usize| {
        let last = (0..count).rfind(|&n| line(n) > 0)?;
        Some((last as f32 + f32::from(line(last)) / 255.0) / count as f32)
    };
    Some([
        start(&column, width)?,
        start(&row, height)?,
        end(&column, width)?,
        end(&row, height)?,
    ])
}

/// What a thread keeps from one capture to the next: the fonts it loaded and
/// its offscreen renderer.
pub(crate) struct Renderer {
    text_system: Arc<RecordingTextSystem>,
    offscreen: SharedRenderer,
}

impl Renderer {
    pub(crate) fn new() -> Result<Self, String> {
        let unavailable = |e: String| format!("GPUI's offscreen renderer is unavailable: {e}");
        let renderer = gpui_asterism::platform::current_headless_renderer()
            .map_err(|e| unavailable(e.to_string()))?
            .ok_or_else(|| unavailable("this platform has none".into()))?;
        Ok(Self {
            text_system: Arc::new(RecordingTextSystem::new(
                gpui_asterism::platform::current_platform(true).text_system(),
            )),
            offscreen: SharedRenderer(Rc::new(RefCell::new(Offscreen {
                renderer,
                reach: None,
                svg_ink: SvgInk::default(),
            }))),
        })
    }

    fn context(&self) -> HeadlessAppContext {
        let offscreen = self.offscreen.clone();
        let mut cx =
            HeadlessAppContext::with_platform(self.text_system.clone(), Arc::new(()), move || {
                Ok(Some(Box::new(offscreen.clone())))
            });
        cx.update(|cx| {
            gpui_asterism::init(cx);
            // The web side hides its caret (`caret-color: transparent`), and a
            // blinking one would make captures depend on timing.
            gpui_asterism::base::Theme::global_mut(cx).cursor_blink =
                gpui_asterism::base::input::CursorBlink::steady();
            gpui_asterism::components::hide_carets(cx);
            // Chrome runs with `--hide-scrollbars`.
            gpui_asterism::components::hide_scrollbars(cx);
            // Headless Chrome allows motion; the system's setting must not leak in.
            set_motion(false, cx);
            // The web harness pins the clock Timer and Timestamp cases read.
            gpui_asterism::clock::set_now(
                cx,
                Some(crate::cases::epoch_millis(crate::cases::PARITY_NOW)),
            );
        });
        cx
    }

    /// The window's last frame, as far right and down as `reach`, in CSS
    /// pixels.
    fn screenshot(
        &self,
        cx: &mut HeadlessAppContext,
        window: AnyWindowHandle,
        reach: [f32; 2],
    ) -> Result<Screenshot, String> {
        let scale = cx
            .update_window(window, |_, window, _| window.scale_factor())
            .map_err(|e| e.to_string())?;
        #[expect(clippy::cast_possible_truncation, reason = "a page's size")]
        // `crop` rounds a corner and a size, which can add up to a pixel more.
        let reach = reach.map(|end| (end * scale).ceil() as i32 + 1);
        self.offscreen.0.borrow_mut().reach = Some(reach);
        let image = cx
            .capture_screenshot(window)
            .map_err(|e| format!("GPUI's offscreen renderer failed: {e}"))?;
        Ok(Screenshot { image, scale })
    }
}

struct Screenshot {
    image: RgbaImage,
    scale: f32,
}

/// One headless window of cases: the page it draws and what it reports back.
struct Win {
    handle: AnyWindowHandle,
    bounds: Rc<RefCell<Vec<Bounds<Pixels>>>>,
    slots: Rc<RefCell<Vec<f32>>>,
    show: Rc<Cell<Show>>,
}

impl Win {
    fn open(
        cx: &mut HeadlessAppContext,
        component: &str,
        cases: Vec<Case>,
        height: f32,
    ) -> Result<Self, String> {
        let bounds = Rc::new(RefCell::new(Vec::new()));
        let slots = Rc::new(RefCell::new(Vec::new()));
        let show = Rc::new(Cell::new(Show::All));
        let page = Page {
            component: component.to_owned(),
            cases,
            bounds: bounds.clone(),
            slots: slots.clone(),
            show: show.clone(),
        };
        let opening = cx.update(|cx| {
            gpui_asterism::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(Bounds {
                        origin: Point::default(),
                        size: size(px(VIEWPORT[0]), px(height)),
                    })),
                    focus: true,
                    show: false,
                    ..Default::default()
                },
                cx,
                |_, cx| cx.new(|_| page),
            )
        });
        let (handle, _) = cx
            .foreground_executor()
            .block_test(opening)
            .map_err(|e| format!("could not open a headless window: {e}"))?;
        Ok(Self {
            handle,
            bounds,
            slots,
            show,
        })
    }

    /// Draws every case at its natural height and returns those heights,
    /// rounded up to whole pixels.
    fn lay_out(&self, cx: &mut HeadlessAppContext) -> Result<Vec<f32>, String> {
        self.show.set(Show::All);
        self.slots.borrow_mut().clear();
        self.frame(cx)?;
        Ok(self
            .bounds
            .borrow()
            .iter()
            .map(|b| f32::from(b.size.height).ceil())
            .collect())
    }

    /// Draws until the cases stay where the frame before had them: some
    /// components place something by what they measured a frame earlier. The
    /// tasks a frame starts (loading an image) finish before the next.
    fn settle(&self, cx: &mut HeadlessAppContext) -> Result<(), String> {
        self.frame(cx)?;
        for _ in 0..MAX_SETTLING_FRAMES {
            cx.run_until_parked();
            let before = self.bounds.borrow().clone();
            self.frame(cx)?;
            if *self.bounds.borrow() == before {
                return Ok(());
            }
        }
        Err(format!(
            "the page still moves after {MAX_SETTLING_FRAMES} frames"
        ))
    }

    fn frame(&self, cx: &mut HeadlessAppContext) -> Result<(), String> {
        cx.update_window(self.handle, |_, window, cx| window.render_frame(cx))
            .map_err(|e| e.to_string())
    }

    /// Draws the page's `k`th case alone, after frames without it, so that
    /// every line it draws is shaped anew, and returns the fonts it used.
    /// `frames` frames: a popup shows its content from its second. One
    /// blank frame is not enough: a case whose every line matches the case
    /// recorded before it would reuse those lines and record no font.
    fn record_fonts(
        &self,
        cx: &mut HeadlessAppContext,
        text_system: &RecordingTextSystem,
        k: usize,
        frames: usize,
    ) -> Result<Fonts, String> {
        self.show.set(Show::Nothing);
        self.frame(cx)?;
        self.frame(cx)?;
        text_system.start_recording();
        self.show.set(Show::One(k));
        for _ in 0..frames {
            self.frame(cx)?;
        }
        Ok(text_system.recorded_fonts())
    }
}

type Fonts = (
    std::collections::BTreeMap<String, u32>,
    std::collections::BTreeMap<String, [f32; 2]>,
);

/// The most flat cases one window draws, and the tallest window.
const PAGE_CASES: usize = 16;
const MAX_PAGE_HEIGHT: f32 = 8000.0;
/// Far more frames than any component takes to settle.
const MAX_SETTLING_FRAMES: usize = 12;

/// Checks that every case names props gpui-asterism has.
pub(crate) fn validate(file: &CaseFile, selected: &[usize]) -> Result<(), String> {
    for &i in selected {
        let case = &file.cases[i];
        cases::build(&file.component, case, ("parity", i).into(), None)
            .map_err(|e| format!("case `{}`: {e}", case.name))?;
        if case.at.is_some() && !case.overlay {
            return Err(format!(
                "case `{}`: only an overlay case is drawn `at` a place",
                case.name
            ));
        }
    }
    Ok(())
}

/// Renders the cases at the `selected` indices of `file` in one theme and
/// mode, writes `gpui.json` and the screenshots to `dir`, and hands each
/// case's index, capture and screenshot to `emit`. Overlay cases are drawn
/// alone, each in turn, in a window of the web side's viewport; the others
/// together in one window, as the web side draws them.
pub(crate) fn render(
    renderer: &Renderer,
    file: &CaseFile,
    selected: &[usize],
    dir: &Path,
    theme: &'static gpui_asterism::tokens::Theme,
    mode: Mode,
    mut emit: impl FnMut(usize, &CasePaint, RgbaImage) -> Result<(), String>,
) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let text_system = renderer.text_system.as_ref();
    let cx = &mut renderer.context();
    cx.update(|cx| {
        Theme::set_theme(theme, cx);
        Theme::set_mode(mode, cx);
    });
    let (overlays, flat): (Vec<usize>, Vec<usize>) = selected
        .iter()
        .copied()
        .partition(|&i| file.cases[i].overlay);
    let page_cases = |list: &[usize]| list.iter().map(|&i| file.cases[i].clone()).collect();
    let mut paints: Vec<Option<CasePaint>> = file.cases.iter().map(|_| None).collect();
    let mut done = |i: usize, (paint, shot): (CasePaint, RgbaImage)| -> Result<(), String> {
        save_png(&shot, &dir.join(&paint.shot))?;
        emit(i, &paint, shot)?;
        paints[i] = Some(paint);
        Ok(())
    };

    // A window holds at most `MAX_PAGE_HEIGHT` of cases, so the flat cases
    // are spread over pages of `PAGE_CASES`. The direction is the app's, so
    // the cases laid out right to left have pages of their own.
    let (rtl, ltr): (Vec<usize>, Vec<usize>) = flat.into_iter().partition(|&i| file.cases[i].rtl);
    for chunk in ltr.chunks(PAGE_CASES).chain(rtl.chunks(PAGE_CASES)) {
        cx.update(|cx| set_rtl(file.cases[chunk[0]].rtl, cx));
        let height = (chunk.len() as f32 * 160.0 + 100.0).min(MAX_PAGE_HEIGHT);
        let mut page = Win::open(cx, &file.component, page_cases(chunk), height)?;
        let mut fonts = Vec::new();
        for (k, &i) in chunk.iter().enumerate() {
            // From its first frame, so that a streamed text is all there
            // when its fonts are recorded and its place is measured.
            let reduced_motion = file.cases[i].reduced_motion;
            if reduced_motion {
                cx.update(|cx| set_motion(true, cx));
            }
            fonts.push(page.record_fonts(cx, text_system, k, 1)?);
            if reduced_motion {
                cx.update(|cx| set_motion(false, cx));
            }
        }
        let mut slots = page.lay_out(cx)?;
        // The first guess at the page's height can fall short in a theme
        // with large type, and a case below the window's bottom draws
        // nothing: such a theme gets a taller window.
        let needed = slots.iter().map(|h| h + 24.0).sum::<f32>() + 48.0;
        if needed > MAX_PAGE_HEIGHT {
            return Err(format!(
                "{} cases need a {needed}px page, more than a window's {MAX_PAGE_HEIGHT}px; lower PAGE_CASES",
                chunk.len()
            ));
        }
        if needed > height {
            page = Win::open(cx, &file.component, page_cases(chunk), needed)?;
            slots = page.lay_out(cx)?;
        }
        *page.slots.borrow_mut() = slots;
        page.settle(cx)?;

        // The cases at rest are all on the page as it is: one screenshot
        // and one reading of its scene serve them all.
        let at_rest =
            |case: &Case| case.state.is_none() && case.keys.is_empty() && !case.reduced_motion;
        let resting: Vec<(usize, usize, Bounds<Pixels>)> = chunk
            .iter()
            .enumerate()
            .filter(|&(_, &i)| at_rest(&file.cases[i]))
            .map(|(k, &i)| Ok((k, i, laid_out(&page.bounds, k)?)))
            .collect::<Result<_, String>>()?;
        if let Some(reach) = resting
            .iter()
            .map(|(_, _, bounds)| shot_end(*bounds, flat_shot(*bounds)))
            .reduce(|a, b| [a[0].max(b[0]), a[1].max(b[1])])
        {
            let captured: Vec<_> = cx
                .update_window(page.handle, |_, window, _| {
                    let painted = Painted::read(window, renderer);
                    resting
                        .iter()
                        .map(|&(k, i, bounds)| (k, i, bounds, painted.extract(bounds, false)))
                        .collect()
                })
                .map_err(|e| e.to_string())?;
            let screenshot = renderer.screenshot(cx, page.handle, reach)?;
            for (k, i, bounds, paint) in captured {
                let fonts = std::mem::take(&mut fonts[k]);
                done(
                    i,
                    finish(&file.cases[i], i, paint, fonts, bounds, &screenshot),
                )?;
            }
        }
        for (k, &i) in chunk.iter().enumerate() {
            if !at_rest(&file.cases[i]) {
                let fonts = std::mem::take(&mut fonts[k]);
                let case = &file.cases[i];
                done(
                    i,
                    capture(renderer, cx, &page, text_system, k, i, case, fonts, false)?,
                )?;
            }
        }
    }

    if !overlays.is_empty() {
        let page = Win::open(cx, &file.component, page_cases(&overlays), VIEWPORT[1])?;
        for (k, &i) in overlays.iter().enumerate() {
            cx.update(|cx| set_rtl(file.cases[i].rtl, cx));
            // Left drawn alone, open, for the capture.
            let fonts = page.record_fonts(cx, text_system, k, 2)?;
            let case = &file.cases[i];
            // A case with a state opens its overlay through it, in
            // `capture`, which then settles it.
            let opened = case.state.is_some();
            if !opened {
                past_entrance(cx);
                page.frame(cx)?;
            }
            done(
                i,
                capture(renderer, cx, &page, text_system, k, i, case, fonts, opened)?,
            )?;
        }
    }

    let capture = Capture {
        component: file.component.clone(),
        theme: theme.name.to_string(),
        mode: mode.name().into(),
        margin: MARGIN,
        cases: selected.iter().filter_map(|&i| paints[i].take()).collect(),
    };
    let json = serde_json::to_string(&capture).map_err(|e| e.to_string())?;
    fs::write(dir.join("gpui.json"), json + "\n").map_err(|e| e.to_string())
}

/// Writes a screenshot with the row filter that packs them best: trying every
/// filter on each row, the default, takes longer and saves nothing.
pub(crate) fn save_png(image: &RgbaImage, path: &Path) -> Result<(), String> {
    let error = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let file = fs::File::create(path).map_err(|e| error(&e))?;
    image
        .write_with_encoder(PngEncoder::new_with_quality(
            BufWriter::new(file),
            CompressionType::Fast,
            FilterType::Paeth,
        ))
        .map_err(|e| error(&e))
}

/// A case's bounds, moved to the corner it is measured from: right to left,
/// where it is held by its right edge, the whole pixels it takes from there.
/// `caseOrigin` in tools/parity-web/extract.js is the same.
fn measured_from(mut case: Bounds<Pixels>, rtl: bool) -> Bounds<Pixels> {
    if rtl {
        case.origin.x = case.right() - case.size.width.ceil();
    }
    case
}

/// A flat case's screenshot: `[x, y, width, height]`, in CSS pixels from the
/// case's top-left corner.
fn flat_shot(case: Bounds<Pixels>) -> [f32; 4] {
    let [w, h] = [case.size.width, case.size.height].map(|v| f32::from(v).ceil());
    [-MARGIN, -MARGIN, w + 2.0 * MARGIN, h + 2.0 * MARGIN]
}

/// How far right and down its page the case's screenshot `shot` reaches, in
/// CSS pixels.
fn shot_end(case: Bounds<Pixels>, [x, y, w, h]: [f32; 4]) -> [f32; 2] {
    [
        f32::from(case.origin.x) + x + w,
        f32::from(case.origin.y) + y + h,
    ]
}

fn set_rtl(rtl: bool, cx: &mut gpui_asterism::App) {
    if rtl {
        LayoutDirection::Rtl.set_global(cx);
    } else {
        LayoutDirection::Ltr.set_global(cx);
    }
}

/// The web side turns animations off; here a layer's entrance runs on the
/// app's clock, so a capture moves it past the entrance's end: a popover's
/// or a dialog's, the longer.
fn past_entrance(cx: &mut HeadlessAppContext) {
    let entrance = cx.update(|cx| {
        let duration = &gpui_asterism::ActiveTheme::tokens(cx).motion.duration;
        duration.fast_max.max(duration.medium_max)
    });
    cx.advance_clock(entrance);
}

/// Captures the page's `k`th case, the case file's `i`th, in its state.
/// `fonts`: those it drew before its state and keys; the text these shape is
/// recorded beside them (`CasePaint::laid_out`). `opened`: the case is an
/// overlay its state and keys open, whose text recorded until it has settled
/// counts as its own, but for what an `Escape` dismissed on the way.
#[expect(clippy::too_many_arguments, reason = "one call, taken apart")]
fn capture(
    renderer: &Renderer,
    cx: &mut HeadlessAppContext,
    page: &Win,
    text_system: &RecordingTextSystem,
    k: usize,
    i: usize,
    case: &Case,
    mut fonts: Fonts,
    opened: bool,
) -> Result<(CasePaint, RgbaImage), String> {
    let handle = page.handle;
    let mut reached_with = std::collections::BTreeMap::new();
    if !opened {
        text_system.start_recording();
    }
    if case.reduced_motion {
        cx.update(|cx| set_motion(true, cx));
    }
    // Alone: a frame costs what it draws, and the case's control is the
    // first tab stop.
    page.show.set(Show::One(k));
    page.settle(cx)?;
    for click in &case.clicks {
        let target = place_in(laid_out(&page.bounds, k)?, *click, case.rtl);
        cx.update_window(handle, |_, window, cx| {
            window.pointer_move(target, None, cx);
            window.pointer_down(target, MouseButton::Left, cx);
            window.pointer_up(target, MouseButton::Left, cx);
            window.render_frame(cx);
        })
        .map_err(|e| e.to_string())?;
        if case.overlay {
            // What comes next goes to the layer this one opened, as a key
            // after another does.
            for _ in 0..3 {
                page.frame(cx)?;
            }
        }
    }
    if case.state == Some(State::Focus) {
        tab_once(cx, handle, &page.bounds, k, case.overlay)?;
    } else {
        let case_bounds = laid_out(&page.bounds, k)?;
        cx.update_window(handle, |_, window, cx| {
            let target = match case.pointer {
                Some(pointer) => place_in(case_bounds, pointer, case.rtl),
                None => center(case_bounds),
            };
            apply_state(window, case.state, target, cx)
        })
        .map_err(|e| e.to_string())?;
    }
    for key in &case.keys {
        if key.chars().count() == 1 {
            // Without a frame in the same update: the editor's change event
            // is delivered after it, and drawing sooner would put a
            // controlled field's old value back.
            let typed = Keystroke {
                key: key.clone(),
                key_char: Some(key.clone()),
                ..Default::default()
            };
            cx.update_window(handle, |_, window, cx| window.dispatch_keystroke(typed, cx))
                .map_err(|e| e.to_string())?;
            page.frame(cx)?;
        } else {
            let key = gpui_key(key)?;
            cx.update_window(handle, |_, window, cx| {
                window.key_down(key, false, cx);
                window.key_up(key, cx);
                window.render_frame(cx);
            })
            .map_err(|e| e.to_string())?;
        }
        if case.overlay {
            // The next key goes to the layer this one opened, which takes
            // focus once it has rendered.
            for _ in 0..3 {
                page.frame(cx)?;
            }
        }
        if opened && key == "Escape" {
            // It dismissed what showed until now: the trigger's hint.
            let (counts, metrics) = text_system.recorded_fonts();
            reached_with.extend(counts);
            fonts.1.extend(metrics);
            text_system.start_recording();
        }
    }
    if opened {
        // A popup shows its content from the frame after it measures its
        // trigger, and moves focus into it a frame later.
        for _ in 0..3 {
            page.frame(cx)?;
        }
        past_entrance(cx);
        page.frame(cx)?;
        let (counts, metrics) = text_system.recorded_fonts();
        fonts.0.extend(counts);
        fonts.1.extend(metrics);
    } else {
        if !case.keys.is_empty() {
            // A message these keys brought up slides in.
            past_entrance(cx);
            page.frame(cx)?;
        }
        let (counts, metrics) = text_system.recorded_fonts();
        reached_with = counts;
        fonts.1.extend(metrics);
    }
    if case.overlay {
        // Chrome's spinners rest at 0°, which moving past an entrance
        // turned; and a layer placed beside one that just moved follows it
        // a frame later: a sub-menu's flyout, and the flyout beside that.
        cx.update(gpui_asterism::Spinner::reset_clock);
        for _ in 0..3 {
            page.frame(cx)?;
        }
    }
    let case_bounds = laid_out(&page.bounds, k)?;
    let paint = cx
        .update_window(handle, |_, window, _| {
            Painted::read(window, renderer).extract(case_bounds, case.overlay)
        })
        .map_err(|e| e.to_string())?;
    let reach = shot_end(case_bounds, shot_of(case, &paint, case_bounds));
    let screenshot = renderer.screenshot(cx, handle, reach)?;
    let mut captured = finish(case, i, paint, fonts, case_bounds, &screenshot);
    captured.0.laid_out = reached_with;
    cx.update_window(handle, |_, window, cx| reset_state(window, case, cx))
        .map_err(|e| e.to_string())?;
    if case.reduced_motion {
        cx.update(|cx| set_motion(false, cx));
    }
    Ok(captured)
}

/// The case's screenshot: `[x, y, width, height]`, in CSS pixels from the
/// case's top-left corner. An overlay's holds all it paints.
fn shot_of(case: &Case, paint: &CasePaint, bounds: Bounds<Pixels>) -> [f32; 4] {
    if case.overlay {
        let origin = bounds.origin;
        overlay_shot(paint, MARGIN, [f32::from(origin.x), f32::from(origin.y)])
    } else {
        flat_shot(bounds)
    }
}

/// Completes the case file's `i`th case's capture, and cuts its screenshot
/// out of its page's.
fn finish(
    case: &Case,
    i: usize,
    mut paint: CasePaint,
    fonts: Fonts,
    bounds: Bounds<Pixels>,
    screenshot: &Screenshot,
) -> (CasePaint, RgbaImage) {
    paint.name = case.name.clone();
    (paint.fonts, paint.font_metrics) = fonts;
    paint.shot = format!("gpui-{i}.png");
    let shot = shot_of(case, &paint, bounds);
    if case.overlay {
        paint.shot_origin = Some([shot[0], shot[1]]);
    }
    let image = crop(&screenshot.image, bounds.origin, shot, screenshot.scale);
    (paint, image)
}

fn center(b: Bounds<Pixels>) -> Point<Pixels> {
    b.center()
}

/// The place `[x, y]` in a case, from the corner it starts at: the right one,
/// right to left.
fn place_in(case: Bounds<Pixels>, [x, y]: [f32; 2], rtl: bool) -> Point<Pixels> {
    let x = if rtl {
        case.right() - px(x)
    } else {
        case.left() + px(x)
    };
    point(x, case.top() + px(y))
}

fn apply_state(
    window: &mut Window,
    state: Option<State>,
    target: Point<Pixels>,
    cx: &mut gpui_asterism::App,
) {
    match state {
        None | Some(State::Focus) => {}
        Some(State::Hover) => window.pointer_move(target, None, cx),
        Some(State::Pressed) => {
            window.pointer_move(target, None, cx);
            window.pointer_down(target, MouseButton::Left, cx);
        }
        Some(State::ContextMenu) => {
            window.pointer_move(target, None, cx);
            window.pointer_down(target, MouseButton::Right, cx);
            window.pointer_up(target, MouseButton::Right, cx);
        }
        Some(State::Drag) => {
            let paths = ExternalPaths([PathBuf::from("dragged.txt")].into_iter().collect());
            let entered = FileDropEvent::Entered {
                position: target,
                paths,
            };
            window.dispatch_event(entered.to_platform_input(), cx);
        }
    }
    window.render_frame(cx);
}

/// GPUI's name for a key a case presses, given by its web name.
fn gpui_key(web: &str) -> Result<&'static str, String> {
    match web {
        "Escape" => Ok("escape"),
        "ArrowLeft" => Ok("left"),
        "ArrowRight" => Ok("right"),
        "ArrowUp" => Ok("up"),
        "ArrowDown" => Ok("down"),
        "Alt+ArrowDown" => Ok("alt-down"),
        "Home" => Ok("home"),
        "End" => Ok("end"),
        "PageUp" => Ok("pageup"),
        "PageDown" => Ok("pagedown"),
        "Enter" => Ok("enter"),
        "Tab" => Ok("tab"),
        "Shift+Tab" => Ok("shift-tab"),
        _ => Err(format!(
            "keys: no GPUI name for `{web}` in crates/parity/src/render.rs"
        )),
    }
}

fn set_motion(reduce: bool, cx: &mut gpui_asterism::App) {
    use gpui_asterism::base::{ReduceMotionPreference, set_reduce_motion_preference};
    let preference = if reduce {
        ReduceMotionPreference::Reduce
    } else {
        ReduceMotionPreference::Allow
    };
    set_reduce_motion_preference(preference, cx);
}

/// Where the page last laid out its `k`th case.
fn laid_out(bounds: &RefCell<Vec<Bounds<Pixels>>>, k: usize) -> Result<Bounds<Pixels>, String> {
    bounds
        .borrow()
        .get(k)
        .copied()
        .ok_or_else(|| "the page did not lay out every case".into())
}

/// Keyboard focus, as a user tabbing in: focus rings show only then. The
/// case is alone on the page, so one Tab must land in it.
fn tab_once(
    cx: &mut HeadlessAppContext,
    handle: AnyWindowHandle,
    bounds: &RefCell<Vec<Bounds<Pixels>>>,
    k: usize,
    overlay: bool,
) -> Result<(), String> {
    // GPUI reports focus moves (`on_focus_in`, what opens a tooltip on
    // keyboard focus, or takes it on to a field's text) only in the active
    // window, which the test platform activates from a task.
    cx.update_window(handle, |_, window, _| window.activate_window())
        .map_err(|e| e.to_string())?;
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        if overlay {
            // The web side focuses the first stop, also where the overlay is
            // open already and holds focus.
            window.blur(cx);
        }
        window.render_frame(cx);
        window.key_down("tab", false, cx);
        window.key_up("tab", cx);
    })
    .map_err(|e| e.to_string())?;
    cx.update_window(handle, |_, window, cx| window.render_frame(cx))
        .map_err(|e| e.to_string())?;
    let case = laid_out(bounds, k)?;
    let reached = cx
        .update_window(handle, |_, window, _| {
            window
                .elements()
                .iter()
                // An overlay case may open out of its box.
                .any(|e| {
                    e.focused() == Some(true) && (overlay || case.contains(&e.bounds().center()))
                })
        })
        .map_err(|e| e.to_string())?;
    if !reached {
        return Err("focus state: one Tab from the window did not focus the case".into());
    }
    // A frame after focus lands, for styles that read it a frame late.
    cx.update_window(handle, |_, window, cx| window.render_frame(cx))
        .map_err(|e| e.to_string())
}

fn reset_state(window: &mut Window, case: &Case, cx: &mut gpui_asterism::App) {
    let away = point(px(2.0), px(2.0));
    match case.state {
        None if case.keys.is_empty() => return,
        // The web side clicks before it opens each overlay. After a key, the
        // next one here would ring the focus it takes as it opens.
        None => window.pointer_move(away, None, cx),
        Some(State::Hover | State::ContextMenu) => window.pointer_move(away, None, cx),
        Some(State::Pressed) => {
            window.pointer_move(away, Some(MouseButton::Left), cx);
            window.pointer_up(away, MouseButton::Left, cx);
        }
        Some(State::Focus) => {
            window.blur(cx);
            window.pointer_move(away, None, cx);
        }
        Some(State::Drag) => {
            window.dispatch_event(FileDropEvent::Exited.to_platform_input(), cx);
            window.pointer_move(away, None, cx);
        }
    }
    window.render_frame(cx);
}

/// The screenshot `[x, y, width, height]`, in CSS pixels from the case's
/// top-left corner at `origin`.
fn crop(image: &RgbaImage, origin: Point<Pixels>, shot: [f32; 4], scale: f32) -> RgbaImage {
    let x = (f32::from(origin.x) + shot[0]) * scale;
    let y = (f32::from(origin.y) + shot[1]) * scale;
    let (w, h) = (shot[2] * scale, shot[3] * scale);
    let cropped = imageops::crop_imm(
        image,
        x.max(0.0).round() as u32,
        y.max(0.0).round() as u32,
        w.round() as u32,
        h.round() as u32,
    )
    .to_image();
    if scale == SCALE {
        cropped
    } else {
        imageops::resize(
            &cropped,
            (w / scale * SCALE).round() as u32,
            (h / scale * SCALE).round() as u32,
            imageops::FilterType::Triangle,
        )
    }
}

/// `quads`, with the pieces of one left or right border drawn through clips
/// that meet end to end joined into the first: they paint what it would
/// through a single clip. (A pinned Table cell draws its column divider so,
/// around the layer that redraws its row's.) Also which quads joined another.
fn joined_strips(quads: &[Quad]) -> (Vec<Quad>, Vec<bool>) {
    let near = |a: ScaledPixels, b: ScaledPixels| (a.0 - b.0).abs() < 0.01;
    let plain =
        |q: &Quad| q.corner_radii == Corners::default() && q.border_widths == Edges::default();
    // Where a quad shows, if that is a strip along its left or right edge.
    let upright = |q: &Quad| {
        let shown = q.bounds.intersect(&q.content_mask.bounds);
        let flush = near(shown.left(), q.bounds.left()) != near(shown.right(), q.bounds.right());
        (plain(q) && !shown.is_empty() && flush).then_some(shown)
    };
    let mut out = quads.to_vec();
    let mut joined = vec![false; quads.len()];
    for n in 0..out.len() {
        let next = out[n];
        let Some(below) = upright(&next) else {
            continue;
        };
        let first = (0..n).rev().find_map(|m| {
            let quad = &out[m];
            if joined[m] || quad.bounds != next.bounds || quad.background != next.background {
                return None;
            }
            let above = upright(quad)?;
            let meets = near(above.left(), below.left())
                && near(above.right(), below.right())
                && (near(above.bottom(), below.top()) || near(below.bottom(), above.top()));
            meets.then_some((m, above))
        });
        if let Some((m, above)) = first {
            out[m].content_mask.bounds = above.union(&below);
            joined[n] = true;
        }
    }
    (out, joined)
}

/// GPUI splits a rounded or bordered quad into an interior and four edge
/// strips, each clipped by its content mask (`Window::insert_quad`). The
/// scene orders primitives by what they overlap, so one quad's pieces need
/// not be adjacent. This puts the pieces back together into the quads the
/// elements painted, at the index of their first piece. `sprites` are
/// where the scene's sprites show (bounds within their content masks).
fn logical_quads(quads: &[Quad], sprites: &[Bounds<ScaledPixels>]) -> Vec<(usize, Quad)> {
    let (quads, joined) = joined_strips(quads);
    let contains = |outer: &Bounds<ScaledPixels>, inner: &Bounds<ScaledPixels>| {
        inner.origin.x >= outer.origin.x
            && inner.origin.y >= outer.origin.y
            && inner.bottom_right().x <= outer.bottom_right().x
            && inner.bottom_right().y <= outer.bottom_right().y
    };
    let fragment = |q: &Quad| !contains(&q.content_mask.bounds, &q.bounds);
    let plain =
        |q: &Quad| q.corner_radii == Corners::default() && q.border_widths == Edges::default();
    // GPUI draws a square box's border as plain rectangles of the border
    // color, one per side that has one. A box with a border on a single side
    // leaves one such strip, which looks like any plain quad clipped by an
    // overflow. It is the box's border when the strip lies flush along one
    // edge for that edge's whole length, and either the box's own background
    // quad, painted before it, has the same bounds, or the box's content
    // shows outside the strip: an overflow clip would hide that content too.
    let shown_areas = || {
        quads
            .iter()
            .map(|q| q.bounds.intersect(&q.content_mask.bounds))
            .chain(sprites.iter().copied())
            .filter(|a| !a.is_empty())
    };
    let lone_border = |n: usize| -> Option<Quad> {
        let strip = &quads[n];
        let color = strip.background.as_solid()?;
        let outer = strip.bounds;
        let shown = strip.content_mask.bounds.intersect(&outer);
        let (full_width, full_height) = (
            shown.size.width >= outer.size.width,
            shown.size.height >= outer.size.height,
        );
        let mut widths = Edges::default();
        // An overflow clip may also cut the strip along its length (a Table
        // cell scrolled partly out of view): the box shows only across the
        // strip's extent.
        let (along_x, along_y) = if full_width || full_height {
            (full_width, full_height)
        } else {
            let wide = shown.size.width > shown.size.height;
            (wide, !wide)
        };
        let mut mask = outer;
        if along_x && !full_width {
            mask = Bounds::from_corners(
                point(shown.origin.x, outer.origin.y),
                point(shown.bottom_right().x, outer.bottom_right().y),
            );
        } else if along_y && !full_height {
            mask = Bounds::from_corners(
                point(outer.origin.x, shown.origin.y),
                point(outer.bottom_right().x, shown.bottom_right().y),
            );
        }
        match (along_x, along_y) {
            (true, false) if shown.origin.y <= outer.origin.y => {
                widths.top = shown.size.height;
            }
            (true, false) if shown.bottom_right().y >= outer.bottom_right().y => {
                widths.bottom = shown.size.height;
            }
            (false, true) if shown.origin.x <= outer.origin.x => {
                widths.left = shown.size.width;
            }
            (false, true) if shown.bottom_right().x >= outer.bottom_right().x => {
                widths.right = shown.size.width;
            }
            _ => return None,
        }
        let has_owner = |idx: usize, b: &Bounds<ScaledPixels>, s: &Bounds<ScaledPixels>| {
            // What lies on a later box that reaches past this one is that
            // box's content: a button's label beside a clipped token.
            let beside = |a: &Bounds<ScaledPixels>| {
                quads[idx + 1..].iter().any(|q| {
                    contains(&q.bounds.intersect(&q.content_mask.bounds), a)
                        && !contains(b, &q.bounds)
                        && !contains(&q.bounds, b)
                })
            };
            quads[..idx]
                .iter()
                .any(|q| q.bounds == *b && plain(q) && !fragment(q))
                || shown_areas().any(|a| contains(b, &a) && !contains(s, &a) && !beside(&a))
        };
        // An empty bordered cell (e.g. a Table plugin header gutter) has no
        // painted background or children of its own, only sibling cells sharing
        // the same row/column band and matching edge strip.
        let sibling_band = |idx: usize| -> bool {
            quads.iter().enumerate().any(|(m, other)| {
                if m == idx
                    || !plain(other)
                    || !fragment(other)
                    || other.background != strip.background
                {
                    return false;
                }
                let ob = other.bounds;
                let os = other.content_mask.bounds.intersect(&ob);
                let aligned = if full_width {
                    ob.origin.y == outer.origin.y
                        && ob.size.height == outer.size.height
                        && os.origin.y == shown.origin.y
                        && os.size.height == shown.size.height
                } else {
                    ob.origin.x == outer.origin.x
                        && ob.size.width == outer.size.width
                        && os.origin.x == shown.origin.x
                        && os.size.width == shown.size.width
                };
                aligned && has_owner(m, &ob, &os)
            })
        };
        let owner = has_owner(n, &outer, &shown) || sibling_band(n);
        (plain(strip) && owner).then(|| Quad {
            background: gpui_asterism::Hsla { a: 0.0, ..color }.into(),
            border_color: color,
            border_widths: widths,
            content_mask: ContentMask { bounds: mask },
            ..*strip
        })
    };

    let mut out = Vec::new();
    let mut groups: Vec<(Bounds<ScaledPixels>, Vec<usize>)> = Vec::new();
    for (n, q) in quads.iter().enumerate() {
        if joined[n] {
            continue;
        }
        if !fragment(q) {
            out.push((n, *q));
        } else if let Some((_, pieces)) = groups.iter_mut().find(|(b, _)| *b == q.bounds) {
            pieces.push(n);
        } else {
            groups.push((q.bounds, vec![n]));
        }
    }

    for (outer, pieces) in groups {
        if pieces.len() == 1 {
            let n = pieces[0];
            out.push((n, lone_border(n).unwrap_or(quads[n])));
            continue;
        }
        let touches_edge = |m: &Bounds<ScaledPixels>| {
            m.origin.x <= outer.origin.x
                || m.origin.y <= outer.origin.y
                || m.bottom_right().x >= outer.bottom_right().x
                || m.bottom_right().y >= outer.bottom_right().y
        };
        let mut interiors = Vec::new();
        let mut plain_strips = Vec::new();
        // A rounded or translucent border's strips are each the whole quad.
        let mut whole: Vec<(usize, Quad)> = Vec::new();
        // The masks of each whole quad's pieces: two boxes on one rectangle
        // with the same paint (a card's background and the hover tint over
        // it) split into the same pieces, so a piece repeating a mask already
        // met starts another box.
        let mut masks: Vec<Vec<Bounds<ScaledPixels>>> = Vec::new();
        for &n in &pieces {
            let q = &quads[n];
            // A border strip's mask lies inside the box; a background cut by
            // an overflow clip wider than the box has the clip's, past it.
            // With a border on one side only, the interior reaches the other
            // three edges too, but unlike a strip it holds the box's center.
            if !touches_edge(&q.content_mask.bounds)
                || (plain(q) && !contains(&outer, &q.content_mask.bounds))
                || (plain(q) && q.content_mask.bounds.contains(&outer.center()))
            {
                interiors.push(n);
            } else if plain(q) {
                plain_strips.push(n);
            } else if let Some(at) = whole.iter().zip(&masks).position(|((_, w), seen)| {
                w.corner_radii == q.corner_radii
                    && w.border_widths == q.border_widths
                    && w.border_color == q.border_color
                    && w.background == q.background
                    && !seen.contains(&q.content_mask.bounds)
            }) {
                let w = &mut whole[at].1;
                w.content_mask.bounds = w.content_mask.bounds.union(&q.content_mask.bounds);
                masks[at].push(q.content_mask.bounds);
            } else {
                whole.push((n, *q));
                masks.push(vec![q.content_mask.bounds]);
            }
        }
        // Two boxes on the same rectangle each draw their own border (a
        // pinned Table cell and the layer over it that redraws its
        // divider): a strip that repeats one already met starts another box.
        let mut boxes: Vec<Vec<usize>> = Vec::new();
        for &n in &plain_strips {
            let mask = quads[n].content_mask.bounds;
            match boxes
                .iter_mut()
                .find(|b| b.iter().all(|&m| quads[m].content_mask.bounds != mask))
            {
                Some(b) => b.push(n),
                None => boxes.push(vec![n]),
            }
        }
        // An interior with a whole quad's background is that quad's.
        let owned: Vec<usize> = interiors
            .iter()
            .copied()
            .filter(|&n| {
                whole
                    .iter()
                    .any(|(_, w)| w.background == quads[n].background)
            })
            .collect();
        for strips in boxes {
            let first = strips[0];
            let strip = quads[first];
            // A lone strip with no interior to take is a border on one side
            // only, as when it is alone at its bounds.
            let takes_interior = interiors.iter().any(|&n| {
                plain(&quads[n]) && quads[n].background != strip.background && !owned.contains(&n)
            });
            if let [n] = strips[..]
                && !takes_interior
                && let Some(quad) = lone_border(n)
            {
                whole.push((n, quad));
                continue;
            }
            // An overflow clip cuts every piece: the strips line the part of
            // the box that shows, and a side it cuts away has no strip and
            // no border, as the web capture reports it.
            let shown = pieces
                .iter()
                .map(|&n| quads[n].content_mask.bounds)
                .reduce(|a, b| a.union(&b))
                .map_or(outer, |m| outer.intersect(&m));
            let mut widths = Edges::default();
            let mut mask = strip.content_mask.bounds;
            for &n in &strips {
                let m = quads[n].content_mask.bounds;
                mask = mask.union(&m);
                let full_width = m.size.width >= shown.size.width;
                if full_width && m.origin.y <= shown.origin.y {
                    widths.top = m.size.height;
                } else if full_width && m.bottom_right().y >= shown.bottom_right().y {
                    widths.bottom = m.size.height;
                // A side strip runs the full height when the box has no top
                // or bottom border, and between them when it has.
                } else if !full_width && m.origin.x <= shown.origin.x {
                    widths.left = m.size.width;
                } else if !full_width && m.bottom_right().x >= shown.bottom_right().x {
                    widths.right = m.size.width;
                }
            }
            // The interior painted with the strips carries the background.
            let interior = interiors.iter().copied().find(|&n| {
                plain(&quads[n]) && quads[n].background != strip.background && !owned.contains(&n)
            });
            if let Some(n) = interior {
                mask = mask.union(&quads[n].content_mask.bounds);
                interiors.retain(|&i| i != n);
            }
            whole.push((
                strips
                    .iter()
                    .chain(&interior)
                    .copied()
                    .min()
                    .unwrap_or(first),
                Quad {
                    background: interior.map(|n| quads[n].background).unwrap_or_default(),
                    border_color: strip.background.as_solid().unwrap_or_default(),
                    border_widths: widths,
                    content_mask: ContentMask { bounds: mask },
                    ..strip
                },
            ));
        }
        // A rounded quad's interior repeats its background; drop it there.
        for n in interiors {
            let q = &quads[n];
            match whole.iter_mut().find(|(_, w)| w.background == q.background) {
                Some((first, w)) => {
                    *first = (*first).min(n);
                    w.content_mask.bounds = w.content_mask.bounds.union(&q.content_mask.bounds);
                }
                None => whole.push((n, *q)),
            }
        }
        out.extend(whole);
    }
    out.sort_by_key(|(n, _)| *n);
    merge_borders(out)
}
/// A linear gradient background in the form the web capture writes. GPUI
/// keeps a `Background`'s fields private; its `Debug` text is the only
/// reading of them. Anything else is that text.
fn gradient_text(background: &gpui_asterism::Background) -> String {
    let debug = format!("{background:?}");
    let read = || -> Option<String> {
        let rest = debug.strip_prefix("LinearGradient(")?;
        let (angle, mut rest) = rest.split_once(", ")?;
        let mut field = |name: &str| -> Option<f32> {
            let at = rest.find(name)? + name.len();
            let end = rest[at..].find([',', ' ', '}'])? + at;
            let value = rest[at..end].parse().ok()?;
            rest = &rest[end..];
            Some(value)
        };
        let mut stop = || -> Option<(String, f32)> {
            let [h, s, l, a] = [field("h: ")?, field("s: ")?, field("l: ")?, field("a: ")?];
            let color = Rgba::from(gpui_asterism::Hsla { h, s, l, a });
            let color = if color.a > 0.0 {
                hex(color)
            } else {
                "#00000000".into()
            };
            Some((color, field("percentage: ")? * 100.0))
        };
        let stops = [stop()?, stop()?];
        Some(
            Gradient {
                angle: angle.parse().ok()?,
                stops,
            }
            .text(),
        )
    };
    read().unwrap_or(debug)
}

/// GPUI paints an element's background, then its children, then its border
/// as a second quad with a transparent background (`Style::paint`). Fold
/// each such border into the background quad of the same box.
///
/// A component may instead paint its background on a child that fills the
/// box inside the border, with the CSS inner radii, so that the border does
/// not sit over it (see the disabled checkbox). That is one CSS box too.
fn merge_borders(quads: Vec<(usize, Quad)>) -> Vec<(usize, Quad)> {
    let has_border = |q: &Quad| q.border_widths != Edges::default() && q.border_color.a > 0.0;
    let near = |a: f32, b: f32| (a - b).abs() < 0.01;
    let inside_border = |inner: &Quad, outer: &Quad| {
        let b = outer.bounds.extend(outer.border_widths.map(|w| -*w));
        let r = |outer: ScaledPixels, a: ScaledPixels, b: ScaledPixels| {
            (outer.0 - a.0.max(b.0)).max(0.0)
        };
        let (o, w, i) = (outer.corner_radii, outer.border_widths, inner.corner_radii);
        // Side by side: the background may reach under some of the borders
        // and stop inside the others (a pinned Table cell's, under its row's
        // divider but not under its column's).
        let at = |edge: fn(&Bounds<ScaledPixels>) -> ScaledPixels| {
            let shown = edge(&inner.bounds).0;
            near(shown, edge(&b).0) || near(shown, edge(&outer.bounds).0)
        };
        at(Bounds::left)
            && at(Bounds::top)
            && at(Bounds::right)
            && at(Bounds::bottom)
            && near(i.top_left.0, r(o.top_left, w.top, w.left))
            && near(i.top_right.0, r(o.top_right, w.top, w.right))
            && near(i.bottom_right.0, r(o.bottom_right, w.bottom, w.right))
            && near(i.bottom_left.0, r(o.bottom_left, w.bottom, w.left))
    };
    let mut out: Vec<(usize, Quad)> = Vec::with_capacity(quads.len());
    for (n, mut quad) in quads {
        // A side an overflow clip cuts into shows only what is left of its
        // border, as the web capture reports it.
        let (b, shown) = (
            quad.bounds,
            quad.bounds.intersect(&quad.content_mask.bounds),
        );
        let keep = |w: ScaledPixels, cut: f32| ScaledPixels((w.0 - cut.max(0.0)).max(0.0));
        let w = quad.border_widths;
        quad.border_widths = Edges {
            top: keep(w.top, shown.top().0 - b.top().0),
            right: keep(w.right, b.right().0 - shown.right().0),
            bottom: keep(w.bottom, b.bottom().0 - shown.bottom().0),
            left: keep(w.left, shown.left().0 - b.left().0),
        };
        if quad.border_widths == Edges::default()
            && w != Edges::default()
            && quad.background.as_solid().is_some_and(|c| c.a == 0.0)
        {
            continue;
        }
        let border_only =
            has_border(&quad) && quad.background.as_solid().is_some_and(|c| c.a == 0.0);
        // The box's own background first: a child may fill inside a border
        // that also has a background behind it (a ring).
        let same_box = |q: &Quad| q.bounds == quad.bounds && q.corner_radii == quad.corner_radii;
        let owner = border_only
            .then(|| {
                let at = out
                    .iter()
                    .rposition(|(_, q)| !has_border(q) && same_box(q))
                    .or_else(|| {
                        out.iter()
                            .rposition(|(_, q)| !has_border(q) && inside_border(q, &quad))
                    })?;
                Some(&mut out[at])
            })
            .flatten();
        match owner {
            Some((_, q)) => {
                q.bounds = quad.bounds;
                q.corner_radii = quad.corner_radii;
                q.border_widths = quad.border_widths;
                q.border_color = quad.border_color;
                // An inner fill is clipped to the inside of the border; the
                // merged box is the outer one. A border clipped short of the
                // box (a pinned Table cell's, under its layer's) leaves the
                // background's.
                q.content_mask.bounds = q.content_mask.bounds.union(&quad.content_mask.bounds);
            }
            None => out.push((n, quad)),
        }
    }
    out
}

/// How thick a border the path of `curves` strokes round `owner`, when that
/// is what it is: it reaches the box's four edges, and all of it lies within
/// one thickness of them. GPUI's own dashes are not Chrome's, so a dashed
/// border is such a path; the screenshots compare its dashes.
fn stroked_border(path: &Bounds<ScaledPixels>, curves: &[PathCurve], owner: &Quad) -> Option<f32> {
    let near = |a: ScaledPixels, b: ScaledPixels| (a.0 - b.0).abs() < 0.1;
    let b = &owner.bounds;
    let radius = owner.corner_radii.top_left.0;
    if owner.border_widths != Edges::default()
        || owner.corner_radii != Corners::all(ScaledPixels(radius))
        || !near(path.left(), b.left())
        || !near(path.top(), b.top())
        || !near(path.right(), b.right())
        || !near(path.bottom(), b.bottom())
    {
        return None;
    }
    // How far inside the box's outline a point lies.
    let depth = |p: Point<f32>| {
        let center = b.center();
        let from_corner =
            |at: f32, center: f32, side: f32| (at - center).abs() - (side / 2.0 - radius);
        let x = from_corner(p.x, center.x.0, b.size.width.0);
        let y = from_corner(p.y, center.y.0, b.size.height.0);
        radius - x.max(y).min(0.0) - x.max(0.0).hypot(y.max(0.0))
    };
    let depths = || curves.iter().flat_map(|c| [depth(c.p0), depth(c.p1)]);
    // A dash's straight sides give its thickness exactly; a corner's are
    // lines along the curve.
    let thickness = curves
        .iter()
        .flat_map(|c| [c.p0, c.p1])
        .filter(|p| p.x > b.left().0 + radius && p.x < b.right().0 - radius)
        .map(depth)
        .fold(0.0, f32::max);
    let side = b.size.width.0.min(b.size.height.0);
    (thickness > 0.0 && thickness < side / 4.0 && depths().all(|d| d > -0.1 && d < thickness + 0.1))
        .then_some(thickness)
}

/// Gives the boxes that a path strokes a border round ([`stroked_border`])
/// that border. Returns the paths' places in the scene.
fn stroked_borders(scene: &Scene, quads: &mut [(usize, Quad)]) -> HashSet<usize> {
    let mut found = HashSet::new();
    for (n, path) in scene.paths.iter().enumerate() {
        let (mut paints, mut curves, mut tiles) = (Vec::new(), Vec::new(), Vec::new());
        path.append_to(&mut paints, &mut curves, &mut tiles);
        let Some(paint) = paints.first() else {
            continue;
        };
        let Some(color) = paint.color.as_solid() else {
            continue;
        };
        let border = quads.iter_mut().rev().find_map(|(_, quad)| {
            let thickness = stroked_border(&paint.bounds, &curves, quad)?;
            Some((quad, thickness))
        });
        if let Some((quad, thickness)) = border {
            quad.border_widths = Edges::all(ScaledPixels(thickness));
            quad.border_color = color;
            found.insert(n);
        }
    }
    found
}

/// What an SVG's sprite inks within its bounds, before the window turns it.
fn svg_bounds(sprite: &MonochromeSprite, svg_ink: &SvgInk) -> Bounds<ScaledPixels> {
    let tile = (sprite.tile.texture_id.index, sprite.tile.tile_id.0);
    let Bounds { origin, size } = sprite.bounds;
    svg_ink
        .borrow()
        .get(&tile)
        .map_or(sprite.bounds, |&[left, top, right, bottom]| {
            Bounds::from_corners(
                point(origin.x + size.width * left, origin.y + size.height * top),
                point(
                    origin.x + size.width * right,
                    origin.y + size.height * bottom,
                ),
            )
        })
}

/// A frame's scene, read once for all the cases on its page.
struct Painted<'a> {
    scene: &'a Scene,
    scale: f32,
    page: Bounds<ScaledPixels>,
    quads: Vec<(usize, Quad)>,
    /// The paths that are borders of `quads`.
    borders: HashSet<usize>,
    /// Opaque boxes and their draw order: a glyph one paints over is
    /// `covered`, as the web capture marks a glyph under an opaque box.
    opaque: Vec<(Bounds<ScaledPixels>, u32)>,
    svg_ink: SvgInk,
}

impl<'a> Painted<'a> {
    fn read(window: &'a Window, renderer: &Renderer) -> Self {
        let scale = window.scale_factor();
        let scene = window.rendered_scene();
        let viewport = window.viewport_size();
        let sprites: Vec<_> = scene
            .monochrome_sprites
            .iter()
            .map(|s| (s.bounds, s.content_mask.bounds))
            .chain(
                scene
                    .subpixel_sprites
                    .iter()
                    .map(|s| (s.bounds, s.content_mask.bounds)),
            )
            .chain(
                scene
                    .polychrome_sprites
                    .iter()
                    .map(|s| (s.bounds, s.content_mask.bounds)),
            )
            .map(|(b, mask)| b.intersect(&mask))
            .chain(scene.paths.iter().filter_map(|path| {
                let (mut paints, mut curves, mut tiles) = (Vec::new(), Vec::new(), Vec::new());
                path.append_to(&mut paints, &mut curves, &mut tiles);
                paints.first().map(|p| p.bounds)
            }))
            .collect();
        let opaque: Vec<(Bounds<ScaledPixels>, u32)> = scene
            .quads
            .iter()
            .filter(|q| q.background.as_solid().is_some_and(|c| c.a >= 1.0))
            .map(|q| (q.bounds.intersect(&q.content_mask.bounds), q.order))
            .filter(|(b, _)| !b.is_empty())
            .collect();
        let mut quads = logical_quads(&scene.quads, &sprites);
        let borders = stroked_borders(scene, &mut quads);
        Self {
            scene,
            scale,
            page: Bounds {
                origin: Point::default(),
                size: size(viewport.width.scale(scale), viewport.height.scale(scale)),
            },
            quads,
            borders,
            opaque,
            svg_ink: renderer.offscreen.0.borrow().svg_ink.clone(),
        }
    }

    /// What the scene paints for the case at `case`. An overlay case is alone
    /// on its page, so all the page paints but its background is the case's.
    fn extract(&self, case: Bounds<Pixels>, overlay: bool) -> CasePaint {
        let Self {
            scene,
            scale,
            page,
            quads,
            borders,
            opaque,
            svg_ink,
        } = self;
        let (scale, page) = (*scale, *page);
        let (ox, oy) = (f32::from(case.origin.x), f32::from(case.origin.y));
        let (cw, ch) = (f32::from(case.size.width), f32::from(case.size.height));
        let rect = |b: &Bounds<ScaledPixels>| {
            [
                round2(b.origin.x.0 / scale - ox),
                round2(b.origin.y.0 / scale - oy),
                round2(b.size.width.0 / scale),
                round2(b.size.height.0 / scale),
            ]
        };
        // A primitive belongs to the case when it lies within the case and its
        // screenshot margin. Alone on its page, an overlay case owns all the page
        // paints but the page itself: its background, the first quad filling the
        // window, and a translucent scrim filling it (a modal's backdrop, which
        // the web capture does not report either). A fullscreen surface counts,
        // and so does a border, such as the focus ring of a control as large.
        let page_background = scene.quads.iter().position(|q| q.bounds == page);
        let page_fill = |n: usize, quad: &gpui_asterism::Quad| {
            quad.bounds == page
                && (Some(n) == page_background
                    || (quad.border_widths == gpui_asterism::Edges::default()
                        && quad.background.as_solid().is_some_and(|c| c.a < 1.0)))
        };
        // The cases are in one column, so what reaches past a case's right side
        // is still its own. The web capture reports such a box whole, but no
        // ink its screenshot does not hold.
        let beside = |b: &Bounds<ScaledPixels>| {
            let [x, y, _, h] = rect(b);
            overlay
                || (x >= -MARGIN - 0.01
                    && x <= cw + MARGIN + 0.01
                    && y >= -MARGIN - 0.01
                    && y + h <= ch + MARGIN + 0.01)
        };
        let within = |b: &Bounds<ScaledPixels>| {
            let [x, _, w, _] = rect(b);
            overlay || (beside(b) && x + w <= cw + MARGIN + 0.01)
        };
        let shown =
            |b: &Bounds<ScaledPixels>, mask: &ContentMask<ScaledPixels>| b.intersects(&mask.bounds);
        // A color whose alpha rounds to zero in 8 bits paints nothing (a hidden
        // caret is such a quad: the editor reads an exact zero as "unset").
        let color = |c: gpui_asterism::Hsla| {
            let rgba = Rgba::from(c);
            ((rgba.a * 255.0).round() > 0.0).then(|| hex(rgba))
        };
        let corners = |c: &Corners<ScaledPixels>| {
            [
                c.top_left.0,
                c.top_right.0,
                c.bottom_right.0,
                c.bottom_left.0,
            ]
            .map(|v| v / scale)
        };

        let mut paint = CasePaint {
            size: [round2(cw), round2(ch)],
            ..CasePaint::default()
        };

        for (n, quad) in quads {
            // What shows of it: an overflow clip may cut a box reaching past the
            // case down to the part inside, as the web capture reports it.
            if !beside(&quad.bounds.intersect(&quad.content_mask.bounds))
                || !shown(&quad.bounds, &quad.content_mask)
            {
                continue;
            }
            // `logical_quads` gives a fill the border of its bounds.
            let fills_page = overlay && page_fill(*n, &scene.quads[*n]);
            if fills_page && quad.border_widths == gpui_asterism::Edges::default() {
                continue;
            }
            let (background, gradient) = match quad.background.as_solid() {
                Some(_) if fills_page => (None, None),
                Some(solid) => (color(solid), None),
                None => (None, Some(gradient_text(&quad.background))),
            };
            let w = &quad.border_widths;
            let border_color = color(quad.border_color);
            let border = if border_color.is_some() {
                [w.top.0, w.right.0, w.bottom.0, w.left.0].map(|v| round2(v / scale))
            } else {
                [0.0; 4]
            };
            if background.is_none() && gradient.is_none() && border.iter().all(|w| *w == 0.0) {
                continue;
            }
            // What the content mask (an overflow clip) lets show, as the web
            // capture reports a clipped box.
            let r = rect(&quad.bounds.intersect(&quad.content_mask.bounds));
            paint.boxes.push(PaintBox {
                rect: r,
                background,
                gradient,
                border,
                border_color: border_color.filter(|_| border.iter().any(|w| *w > 0.0)),
                radii: normalize_radii(corners(&quad.corner_radii), r[2], r[3]),
                what: format!("quad #{n}"),
                opacity: None,
            });
        }

        // A shadow painted in pieces, each clipped to its own content mask (a
        // drop shadow kept outside its box), is one shadow.
        let mut seen: Vec<&gpui_asterism::Shadow> = Vec::new();
        for (n, shadow) in scene.shadows.iter().enumerate() {
            if !beside(&shadow.shape_bounds) || !shown(&shadow.bounds, &shadow.content_mask) {
                continue;
            }
            let same = |s: &&gpui_asterism::Shadow| {
                s.shape_bounds == shadow.shape_bounds
                    && s.shape_corner_radii == shadow.shape_corner_radii
                    && s.blur_radius == shadow.blur_radius
                    && s.color == shadow.color
                    && s.inset == shadow.inset
            };
            if seen.iter().any(same) {
                continue;
            }
            seen.push(shadow);
            let Some(c) = color(shadow.color) else {
                continue;
            };
            let cast = rect(&shadow.shape_bounds);
            paint.shadows.push(PaintShadow {
                cast,
                radii: normalize_radii(corners(&shadow.shape_corner_radii), cast[2], cast[3]),
                element_radii: None,
                // GPUI's blur radius is the Gaussian's standard deviation; CSS's
                // blur radius is twice that.
                blur: round2(shadow.blur_radius.0 / scale * 2.0),
                color: c,
                inset: shadow.inset.as_bool(),
                what: format!("shadow #{n}"),
                opacity: None,
            });
        }

        let covered = |bounds: &Bounds<ScaledPixels>, order: u32| {
            opaque
                .iter()
                .any(|(b, o)| *o > order && b.intersects(bounds))
        };
        let mut ink = |bounds: &Bounds<ScaledPixels>,
                       mask: &ContentMask<ScaledPixels>,
                       c: Option<String>,
                       what: String,
                       glyph: bool,
                       order: Option<u32>| {
            // A glyph counts when more than a device pixel of its ink shows
            // inside its clip, as in the web capture; one clipped to a sliver at
            // the edge does not. A sprite's bounds are its ink rounded out to
            // device pixels, so that is two of them.
            let showing = bounds.intersect(&mask.bounds);
            if within(bounds)
                && showing.size.width.0 >= 2.0
                && showing.size.height.0 >= 2.0
                && let Some(color) = c
            {
                paint.ink.push(Ink {
                    rect: rect(bounds),
                    color,
                    what,
                    text: None,
                    word: false,
                    ligatures: Vec::new(),
                    glyph,
                    opacity: None,
                    covered: order.is_some_and(|order| covered(bounds, order)),
                    shown: (showing != *bounds).then(|| rect(&showing)),
                });
            }
        };
        // A spinner's arc, which the window turns as a sprite over its track.
        let turns = |s: &MonochromeSprite| s.animation != SpriteAnimationId::NONE;
        for (n, s) in scene.monochrome_sprites.iter().enumerate() {
            if !turns(s) {
                ink(
                    &s.bounds,
                    &s.content_mask,
                    color(s.color),
                    format!("sprite #{n}"),
                    true,
                    Some(s.order),
                );
            }
        }
        for (n, s) in scene.subpixel_sprites.iter().enumerate() {
            ink(
                &s.bounds,
                &s.content_mask,
                color(s.color),
                format!("subpixel sprite #{n}"),
                true,
                Some(s.order),
            );
        }
        for (n, s) in scene.polychrome_sprites.iter().enumerate() {
            ink(
                // What an overflow clip lets show, as the web capture has it.
                &s.bounds.intersect(&s.content_mask.bounds),
                &s.content_mask,
                Some("#FFFFFFFF".into()),
                format!("image #{n}"),
                false,
                None,
            );
        }
        for (n, path) in scene.paths.iter().enumerate() {
            if borders.contains(&n) {
                continue;
            }
            let (mut paints, mut curves, mut tiles) = (Vec::new(), Vec::new(), Vec::new());
            path.append_to(&mut paints, &mut curves, &mut tiles);
            // A text area's resize grip is browser chrome on the web side,
            // painted outside the DOM; the screenshots still compare it.
            let grip = paints
                .first()
                .and_then(|p| p.color.as_solid())
                .is_some_and(gpui_asterism::components::is_grip_ink);
            if let Some(p) = paints.first().filter(|_| !grip) {
                ink(
                    &p.bounds,
                    &p.content_mask,
                    p.color.as_solid().and_then(color),
                    format!("path #{n}"),
                    false,
                    None,
                );
            }
        }
        for (n, s) in scene.monochrome_sprites.iter().enumerate() {
            if turns(s) {
                ink(
                    &svg_bounds(s, svg_ink),
                    &s.content_mask,
                    color(s.color),
                    format!("turning sprite #{n}"),
                    false,
                    None,
                );
            }
        }
        for (n, u) in scene.underlines.iter().enumerate() {
            if !within(&u.bounds) || !shown(&u.bounds, &u.content_mask) {
                continue;
            }
            if u.wavy.as_bool() {
                paint.warnings.push(format!(
                    "underline #{n} is wavy; wavy underlines are not compared yet"
                ));
            }
            // gpui_renderer_wgpu's shader applies a straight underline's alpha twice
            // (`fs_underline`): that is what shows.
            let shown_color = if u.wavy.as_bool() {
                u.color
            } else {
                gpui_asterism::Hsla {
                    a: u.color.a * u.color.a,
                    ..u.color
                }
            };
            if let Some(c) = color(shown_color) {
                let piece = u.bounds.intersect(&u.content_mask.bounds);
                paint.decorations.push(Decoration {
                    rect: rect(&u.bounds),
                    color: c,
                    what: format!("underline #{n}"),
                    shown: (piece.size.width < u.bounds.size.width).then(|| rect(&piece)),
                });
            }
        }
        paint
    }
}

#[cfg(test)]
mod tests {
    use gpui_asterism::{Hsla, black, transparent_black, white};

    use super::*;

    #[test]
    fn a_masks_ink_covers_its_edge_pixels_as_far_as_their_alpha() {
        #[rustfmt::skip]
        let mask = [
            0,   0,   0, 0,
            0,  51, 255, 0,
            0,  51, 255, 0,
            0,   0, 102, 0,
        ];
        let [left, top, right, bottom] = mask_ink(4, &mask).expect("it inks");
        let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
        assert!(near(left * 4.0, 1.8) && near(right * 4.0, 3.0));
        assert!(near(top * 4.0, 1.0) && near(bottom * 4.0, 3.4));
        assert_eq!(mask_ink(4, &[0; 16]), None);
    }

    fn bounds(x: f32, y: f32, w: f32, h: f32) -> Bounds<ScaledPixels> {
        Bounds {
            origin: point(ScaledPixels(x), ScaledPixels(y)),
            size: size(ScaledPixels(w), ScaledPixels(h)),
        }
    }

    fn quad(b: Bounds<ScaledPixels>, background: Hsla) -> Quad {
        Quad {
            bounds: b,
            content_mask: ContentMask { bounds: b },
            background: background.into(),
            ..Quad::default()
        }
    }

    fn border(b: Bounds<ScaledPixels>, width: f32, radius: f32) -> Quad {
        Quad {
            border_color: black(),
            border_widths: Edges::all(ScaledPixels(width)),
            corner_radii: Corners::all(ScaledPixels(radius)),
            ..quad(b, transparent_black())
        }
    }

    /// The straight pieces of paths through each of `lines`.
    fn curves(lines: &[&[(f32, f32)]]) -> Vec<PathCurve> {
        let at = |(x, y): (f32, f32)| point(x, y);
        lines
            .iter()
            .flat_map(|line| line.windows(2))
            .map(|ends| PathCurve {
                p0: at(ends[0]),
                p1: at(ends[1]),
                a: Point::default(),
                b: Point::default(),
                sign: 1.0,
                pad: 0,
            })
            .collect()
    }

    #[test]
    fn a_path_stroked_round_a_box_is_its_border() {
        let outer = bounds(10.0, 10.0, 100.0, 60.0);
        let owner = quad(outer, white());
        // One dash 2px thick on each side.
        let dashes: [&[(f32, f32)]; 4] = [
            &[(20.0, 10.0), (26.0, 10.0), (26.0, 12.0), (20.0, 12.0)],
            &[(110.0, 20.0), (110.0, 26.0), (108.0, 26.0), (108.0, 20.0)],
            &[(20.0, 70.0), (26.0, 70.0), (26.0, 68.0), (20.0, 68.0)],
            &[(10.0, 20.0), (10.0, 26.0), (12.0, 26.0), (12.0, 20.0)],
        ];
        let round = curves(&dashes);
        assert_eq!(stroked_border(&outer, &round, &owner), Some(2.0));

        // A box beside it, or one with a border of its own, does not own it.
        let beside = quad(bounds(10.0, 10.0, 100.0, 61.0), white());
        assert_eq!(stroked_border(&outer, &round, &beside), None);
        let bordered = border(outer, 1.0, 0.0);
        assert_eq!(stroked_border(&outer, &round, &bordered), None);
        // Square dashes stick out of round corners.
        let mut rounded = owner;
        rounded.corner_radii = Corners::all(ScaledPixels(20.0));
        assert_eq!(stroked_border(&outer, &round, &rounded), None);

        // A drawing as large as the box, or one crossing it, is ink.
        let cross = curves(&[&[(10.0, 10.0), (110.0, 70.0), (60.0, 40.0)]]);
        assert_eq!(stroked_border(&outer, &cross, &owner), None);
        let mut crossed = dashes.to_vec();
        crossed.push(&[(60.0, 12.0), (60.0, 40.0)]);
        assert_eq!(stroked_border(&outer, &curves(&crossed), &owner), None);
    }

    #[test]
    fn a_border_folds_into_its_background() {
        let b = bounds(0.0, 0.0, 20.0, 20.0);
        let fill = Quad {
            corner_radii: Corners::all(ScaledPixels(6.0)),
            ..quad(b, white())
        };
        let merged = merge_borders(vec![(0, fill), (1, border(b, 2.0, 6.0))]);
        assert_eq!(merged.len(), 1);
        let (n, q) = merged[0];
        assert_eq!(n, 0);
        assert_eq!(q.border_widths, Edges::all(ScaledPixels(2.0)));
        assert_eq!(q.background.as_solid(), Some(white()));
    }

    #[test]
    fn a_border_prefers_its_own_background_over_a_fill_inside_it() {
        // A ring: the box fills behind its border, and a child fills inside.
        let outer = bounds(0.0, 0.0, 20.0, 20.0);
        let own = Quad {
            corner_radii: Corners::all(ScaledPixels(10.0)),
            ..quad(outer, white())
        };
        let inner = Quad {
            corner_radii: Corners::all(ScaledPixels(8.0)),
            ..quad(bounds(2.0, 2.0, 16.0, 16.0), black())
        };
        let merged = merge_borders(vec![(0, own), (1, inner), (2, border(outer, 2.0, 10.0))]);
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].1.border_widths, Edges::all(ScaledPixels(2.0)));
        assert_eq!(merged[0].1.background.as_solid(), Some(white()));
        assert_eq!(merged[1].1.border_widths, Edges::default());
        assert_eq!(merged[1].1.bounds, bounds(2.0, 2.0, 16.0, 16.0));
    }

    #[test]
    fn a_fill_inside_the_border_with_inner_radii_is_one_box() {
        let outer = bounds(0.0, 0.0, 20.0, 20.0);
        let fill = |radius| Quad {
            corner_radii: Corners::all(ScaledPixels(radius)),
            ..quad(bounds(2.0, 2.0, 16.0, 16.0), white())
        };
        let merged = merge_borders(vec![(0, fill(4.0)), (1, border(outer, 2.0, 6.0))]);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].1.bounds, outer);
        // Other radii are another shape: two boxes.
        assert_eq!(
            merge_borders(vec![(0, fill(5.0)), (1, border(outer, 2.0, 6.0))]).len(),
            2
        );
        // Under the bottom border and inside the others, it is still one box.
        let square = |b| quad(b, white());
        let under_bottom = square(bounds(2.0, 2.0, 16.0, 18.0));
        let merged = merge_borders(vec![(0, under_bottom), (1, border(outer, 2.0, 0.0))]);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].1.bounds, outer);
        // A fill that ends elsewhere is a box of its own.
        for apart in [
            bounds(2.0, 2.0, 15.0, 18.0),
            bounds(2.0, 3.0, 16.0, 17.0),
            bounds(2.0, 2.0, 16.0, 17.0),
        ] {
            let quads = vec![(0, square(apart)), (1, border(outer, 2.0, 0.0))];
            assert_eq!(merge_borders(quads).len(), 2, "{apart:?}");
        }
        // A border alone stays.
        let alone = merge_borders(vec![(0, border(outer, 2.0, 6.0))]);
        assert_eq!(alone.len(), 1);
        assert_eq!(alone[0].1.background.as_solid().map(|c| c.a), Some(0.0));
    }

    #[test]
    fn a_bordered_box_cut_by_an_overflow_clip_keeps_its_background() {
        // A square bordered box whose bottom a scroll area cuts: the clip is
        // wider than the box, so the background piece's mask reaches past
        // it, while each border strip's mask stays inside it.
        let outer = bounds(10.0, 10.0, 40.0, 100.0);
        let piece = |mask, background| Quad {
            content_mask: ContentMask { bounds: mask },
            ..quad(outer, background)
        };
        let quads = [
            piece(bounds(0.0, 0.0, 60.0, 50.0), white()),
            piece(bounds(10.0, 10.0, 40.0, 1.0), black()),
            piece(bounds(10.0, 11.0, 1.0, 39.0), black()),
            piece(bounds(49.0, 11.0, 1.0, 39.0), black()),
        ];
        let whole = logical_quads(&quads, &[]);
        assert_eq!(whole.len(), 1);
        let q = whole[0].1;
        assert_eq!(q.background.as_solid(), Some(white()));
        assert_eq!(q.border_color, black());
        // The bottom border lies past the clip.
        assert_eq!(
            q.border_widths,
            Edges {
                bottom: ScaledPixels(0.0),
                ..Edges::all(ScaledPixels(1.0))
            }
        );
    }

    #[test]
    fn a_quad_painted_as_strips_is_put_back_together() {
        let outer = bounds(0.0, 0.0, 20.0, 20.0);
        let piece = |mask, background| Quad {
            content_mask: ContentMask { bounds: mask },
            ..quad(outer, background)
        };
        let quads = [
            piece(bounds(0.0, 0.0, 20.0, 2.0), black()),
            piece(bounds(0.0, 18.0, 20.0, 2.0), black()),
            piece(bounds(0.0, 2.0, 2.0, 16.0), black()),
            piece(bounds(18.0, 2.0, 2.0, 16.0), black()),
            piece(bounds(2.0, 2.0, 16.0, 16.0), white()),
        ];
        let whole = logical_quads(&quads, &[]);
        assert_eq!(whole.len(), 1);
        let (n, q) = whole[0];
        assert_eq!(n, 0);
        assert_eq!(q.background.as_solid(), Some(white()));
        assert_eq!(q.border_color, black());
        assert_eq!(q.border_widths, Edges::all(ScaledPixels(2.0)));
        assert_eq!(q.content_mask.bounds, outer);
    }

    #[test]
    fn a_strip_quad_clipped_at_its_sides_keeps_the_borders_that_show() {
        // A 2px outline 5px around a 30px-wide box, in a list that clips
        // its sides at the box's edges: only the top and bottom strips show.
        let outer = bounds(-5.0, -5.0, 40.0, 30.0);
        let piece = |mask| Quad {
            content_mask: ContentMask { bounds: mask },
            ..quad(outer, black())
        };
        let quads = [
            piece(bounds(0.0, -5.0, 30.0, 2.0)),
            piece(bounds(0.0, 23.0, 30.0, 2.0)),
        ];
        let whole = logical_quads(&quads, &[]);
        assert_eq!(whole.len(), 1);
        let q = whole[0].1;
        assert_eq!(q.border_color, black());
        assert_eq!(
            q.border_widths,
            Edges {
                top: ScaledPixels(2.0),
                bottom: ScaledPixels(2.0),
                ..Edges::default()
            }
        );
        assert_eq!(q.background.as_solid().map(|c| c.a), Some(0.0));
        assert_eq!(q.content_mask.bounds, bounds(0.0, -5.0, 30.0, 30.0));
    }

    #[test]
    fn a_border_on_one_side_of_a_square_box_is_its_border() {
        let outer = bounds(0.0, 0.0, 20.0, 20.0);
        let fill = quad(outer, white());
        let strip = Quad {
            content_mask: ContentMask {
                bounds: bounds(0.0, 18.0, 20.0, 2.0),
            },
            ..quad(outer, black())
        };
        let merged = merge_borders(logical_quads(&[fill, strip], &[]));
        assert_eq!(merged.len(), 1);
        let (n, q) = merged[0];
        assert_eq!(n, 0);
        assert_eq!(q.background.as_solid(), Some(white()));
        assert_eq!(q.border_color, black());
        assert_eq!(
            q.border_widths,
            Edges {
                bottom: ScaledPixels(2.0),
                ..Edges::default()
            }
        );
        assert_eq!(q.bounds, outer);

        // A box clipped by an overflow, with no quad of its own under it, is
        // not a border.
        let clipped = logical_quads(&[strip], &[]);
        assert_eq!(clipped.len(), 1);
        assert_eq!(clipped[0].1.border_widths, Edges::default());
        assert_eq!(clipped[0].1.background.as_solid(), Some(black()));
        // Nor is it when what the box holds is clipped with it.
        let inside = logical_quads(&[strip], &[bounds(2.0, 18.0, 6.0, 2.0)]);
        assert_eq!(inside[0].1.border_widths, Edges::default());

        // Nor when what shows past the strip is on a box beside it, over
        // the part that is clipped away.
        let neighbor = quad(bounds(1.0, 0.0, 30.0, 17.0), white());
        let label = bounds(4.0, 4.0, 6.0, 10.0);
        let beside = logical_quads(&[strip, neighbor], &[label]);
        assert_eq!(beside[0].1.border_widths, Edges::default());

        // A box without a background whose content shows above the strip
        // has a bottom border.
        let text = bounds(2.0, 4.0, 6.0, 10.0);
        let bordered = logical_quads(&[strip], &[text]);
        assert_eq!(bordered.len(), 1);
        assert_eq!(bordered[0].1.bounds, outer);
        assert_eq!(bordered[0].1.border_color, black());
        assert_eq!(
            bordered[0].1.border_widths,
            Edges {
                bottom: ScaledPixels(2.0),
                ..Edges::default()
            }
        );
    }

    #[test]
    fn a_side_border_drawn_in_two_clips_is_one_border() {
        let outer = bounds(0.0, 0.0, 40.0, 20.0);
        let piece = |mask, color| Quad {
            content_mask: ContentMask { bounds: mask },
            ..quad(outer, color)
        };
        let divider = piece(bounds(39.0, 0.0, 1.0, 19.0), black());
        let joined = |other: Quad| {
            let (quads, joined) = joined_strips(&[divider, other]);
            joined[1].then_some(quads[0].content_mask.bounds)
        };
        let end = bounds(39.0, 19.0, 1.0, 1.0);
        assert_eq!(
            joined(piece(end, black())),
            Some(bounds(39.0, 0.0, 1.0, 20.0))
        );
        // Not in another color, nor past a gap, at another width, along the
        // other edge or in another box.
        assert_eq!(joined(piece(end, white())), None);
        assert_eq!(joined(piece(bounds(39.0, 19.5, 1.0, 0.5), black())), None);
        assert_eq!(joined(piece(bounds(38.0, 19.0, 2.0, 1.0), black())), None);
        assert_eq!(joined(piece(bounds(0.0, 19.0, 1.0, 1.0), black())), None);
        let elsewhere = Quad {
            bounds: bounds(0.0, 0.0, 40.0, 21.0),
            ..piece(end, black())
        };
        assert_eq!(joined(elsewhere), None);
        // A box filled in its border's color keeps its interior apart.
        let interior = piece(bounds(0.0, 0.0, 39.0, 20.0), black());
        assert_eq!(joined(interior), None);
    }

    #[test]
    fn a_border_an_overflow_clip_cuts_away_leaves_the_background_whole() {
        // A pinned Table cell paints its bottom divider under a clip that
        // ends above it: the clipped side has no border, and the background
        // it merges into keeps its full height.
        let outer = bounds(0.0, 0.0, 20.0, 20.0);
        let fill = quad(outer, white());
        let edge = Quad {
            border_color: black(),
            border_widths: Edges {
                right: ScaledPixels(1.0),
                bottom: ScaledPixels(1.0),
                ..Edges::default()
            },
            content_mask: ContentMask {
                bounds: bounds(0.0, 0.0, 20.0, 19.0),
            },
            ..quad(outer, transparent_black())
        };
        let merged = merge_borders(vec![(0, fill), (1, edge)]);
        assert_eq!(merged.len(), 1);
        let q = merged[0].1;
        assert_eq!(
            q.border_widths,
            Edges {
                right: ScaledPixels(1.0),
                ..Edges::default()
            }
        );
        assert_eq!(q.content_mask.bounds, outer);

        // A border wholly cut away paints nothing.
        let bottom = Quad {
            border_widths: Edges {
                bottom: ScaledPixels(1.0),
                ..Edges::default()
            },
            ..edge
        };
        assert!(merge_borders(vec![(1, bottom)]).is_empty());
    }

    #[test]
    fn the_interior_of_a_box_bordered_on_one_side_holds_its_center() {
        // An opaque fill with an opaque bottom border: GPUI paints the
        // interior and one strip, and the interior reaches three edges.
        let outer = bounds(0.0, 0.0, 40.0, 20.0);
        let piece = |mask, background| Quad {
            content_mask: ContentMask { bounds: mask },
            ..quad(outer, background)
        };
        let quads = [
            piece(bounds(0.0, 0.0, 40.0, 19.0), white()),
            piece(bounds(0.0, 19.0, 40.0, 1.0), black()),
        ];
        let whole = logical_quads(&quads, &[]);
        assert_eq!(whole.len(), 1);
        let q = whole[0].1;
        assert_eq!(q.background.as_solid(), Some(white()));
        assert_eq!(q.border_color, black());
        assert_eq!(
            q.border_widths,
            Edges {
                bottom: ScaledPixels(1.0),
                ..Edges::default()
            }
        );
    }
}
