//! Astryx's `Lightbox`: photos over the whole window, one at a time.

use std::{rc::Rc, time::Duration};

use asterism_tokens::Component;
use gpui::{
    AnyElement, App, AvailableSpace, Bounds, ClickEvent, Context, CursorStyle, Element, ElementId,
    Entity, FocusHandle, GlobalElementId, ImageSource, ImgResourceLoader, InspectorElementId,
    InteractiveElement as _, IntoElement, KeyDownEvent, LayoutId, MouseButton, ParentElement as _,
    Pixels, Point, RenderOnce, Role, SharedString, Size, StatefulInteractiveElement as _,
    Styled as _, TouchPhase, Window,
    base::{
        TestSupportExt as _,
        motion::{self, Spring},
    },
    img, point,
    prelude::FluentBuilder as _,
    px, size,
};

use super::{
    Button, ButtonVariant, Link, MediaTheme, MediaThemeMode, Text, TextColor, TextRole,
    copied::announcement,
    focus::ControlFocus,
    icon::{Glyph, current_color_icon, icon},
    modal::{ModalLayer, WindowEscape, track_focus},
    scroll_chain::{ContainScroll as _, scroll_handle},
    wrapped_text::{clamped_lines, wrapped_text, wrapping},
    zoom_stage::{Geometry, Transform},
};
use crate::{
    aria::read_as,
    fade::publish_picture,
    i18n::{MessageArg, translate},
    mirror::{self, div, layered},
    scope::{scope, scoped_tokens},
    styled::LayerText as _,
    theme::{ActiveTheme as _, ColorExt as _},
};

/// The widest a caption gets (`styles.caption` in `Lightbox.tsx`).
const CAPTION_MAX_WIDTH: f32 = 600.0;
/// Lines of a caption shown under a photo until it is opened.
const CAPTION_LINES: usize = 2;
/// The part of the window an open caption covers before it scrolls.
const CAPTION_MAX_HEIGHT: f32 = 0.6;
/// How opaque the backings of the caption and, with zoom, of the controls
/// are (`CAPTION_BACKING`, `controlBacking`).
const CAPTION_BACKING: f32 = 0.9;
const CONTROL_BACKING: f32 = 0.75;
/// How far an arrow key pans a zoomed photo (`KEYBOARD_PAN_STEP`).
const PAN_STEP: f32 = 50.0;
/// Pointer travel that zooms by a factor of e with Ctrl held
/// (`GestureHost.ts`).
const WHEEL_ZOOM_TRAVEL: f32 = 100.0;
/// What a line of a wheel's notch scrolls.
const WHEEL_LINE: f32 = 20.0;
/// A press that moves less is still a click.
const DRAG_SLOP: f32 = 3.0;
/// Astryx's `springs.settle`, critically damped.
const SETTLE: Duration = Duration::from_millis(500);

type Handler<T> = Rc<dyn Fn(&T, &mut Window, &mut App)>;
type Content = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

/// One item of a [`Lightbox`]: a photo, or content of your own.
#[derive(Clone)]
pub struct LightboxMedia {
    source: Source,
    alt: SharedString,
    caption: Option<SharedString>,
}

#[derive(Clone)]
enum Source {
    Photo(ImageSource),
    Content(Content),
}

/// Whether two frames show the same photo. A loading function built again
/// each frame cannot be compared, so it counts as the same.
fn same_photo(before: Option<&ImageSource>, now: Option<&ImageSource>) -> bool {
    match (before, now) {
        (Some(ImageSource::Resource(before)), Some(ImageSource::Resource(now))) => before == now,
        (Some(ImageSource::Image(before)), Some(ImageSource::Image(now))) => before.id == now.id,
        (Some(ImageSource::Render(before)), Some(ImageSource::Render(now))) => before.id == now.id,
        (Some(ImageSource::Custom(_)), Some(ImageSource::Custom(_))) | (None, None) => true,
        _ => false,
    }
}

impl LightboxMedia {
    fn photo(&self) -> Option<&ImageSource> {
        match &self.source {
            Source::Photo(photo) => Some(photo),
            Source::Content(_) => None,
        }
    }

    /// A photo: a URL, an asset path, a file's path or an image in memory.
    /// `alt` says what it shows to assistive technology, and names the
    /// viewer.
    pub fn new(src: impl Into<ImageSource>, alt: impl Into<SharedString>) -> Self {
        Self {
            source: Source::Photo(src.into()),
            alt: alt.into(),
            caption: None,
        }
    }

    /// What `render` draws in place of a photo, centered, such as a video
    /// player: GPUI plays none itself. It does not zoom.
    pub fn content(
        alt: impl Into<SharedString>,
        render: impl Fn(&mut Window, &mut App) -> AnyElement + 'static,
    ) -> Self {
        Self {
            source: Source::Content(Rc::new(render)),
            alt: alt.into(),
            caption: None,
        }
    }

    /// Text under the photo. It shows two lines; a longer one ends with a
    /// "more" link that opens it over the photo.
    #[must_use]
    pub fn caption(mut self, caption: impl Into<SharedString>) -> Self {
        self.caption = Some(caption.into()).filter(|caption| !caption.trim().is_empty());
        self
    }
}

/// Photos over the whole window, as Astryx's `Lightbox`: one at a time, with
/// a close button, and for several, previous and next buttons and a counter.
///
/// It is controlled: it shows while [`open`](Self::open) says so, and
/// [`on_open_change`](Self::on_open_change) reports `false` on Escape, the
/// close button and a click beside the photo. The arrow keys move between
/// photos. The one shown is the lightbox's own to keep, or yours with
/// [`index`](Self::index).
///
/// With [`has_zoom`](Self::has_zoom), a double click zooms in at that point
/// and back, as do Enter, Space, `+` and `-` on the middle; `0` goes back.
/// A trackpad's pinch and the wheel with Ctrl held zoom under the pointer.
/// Dragging, a trackpad's scroll and the arrow keys move a zoomed photo.
///
/// ```no_run
/// # use gpui_asterism::*;
/// Lightbox::new("photos")
///     .open(true)
///     .on_open_change(|open, _, _| println!("open: {open}"))
///     .media([
///         LightboxMedia::new("https://example.com/dunes.jpg", "Dunes at dusk")
///             .caption("Taken an hour before the storm"),
///         LightboxMedia::new("https://example.com/lake.jpg", "A still lake"),
///     ])
///     .has_zoom(true);
/// ```
#[derive(IntoElement)]
pub struct Lightbox {
    id: ElementId,
    open: bool,
    on_open_change: Option<Handler<bool>>,
    media: Vec<LightboxMedia>,
    index: Option<usize>,
    default_index: usize,
    on_index_change: Option<Handler<usize>>,
    has_zoom: bool,
}

impl Lightbox {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            open: false,
            on_open_change: None,
            media: Vec::new(),
            index: None,
            default_index: 0,
            on_index_change: None,
            has_zoom: false,
        }
    }

    /// Shows the viewer while `open`.
    #[must_use]
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Called with `false` when the user asks to close the viewer.
    #[must_use]
    pub fn on_open_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }

    /// The items to show, in order. With none, the viewer stays closed.
    #[must_use]
    pub fn media(mut self, media: impl IntoIterator<Item = LightboxMedia>) -> Self {
        self.media = media.into_iter().collect();
        self
    }

    /// The item shown, for a caller that keeps it itself: update it from
    /// [`on_index_change`](Self::on_index_change).
    #[must_use]
    pub fn index(mut self, index: usize) -> Self {
        self.index = Some(index);
        self
    }

    /// The item shown first, when the lightbox keeps it.
    #[must_use]
    pub fn default_index(mut self, index: usize) -> Self {
        self.default_index = index;
        self
    }

    /// Called with the next item's index when the user asks for it.
    #[must_use]
    pub fn on_index_change(
        mut self,
        handler: impl Fn(&usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_index_change = Some(Rc::new(handler));
        self
    }

    /// Lets the user zoom into photos.
    #[must_use]
    pub fn has_zoom(mut self, has_zoom: bool) -> Self {
        self.has_zoom = has_zoom;
        self
    }
}

/// A press on the stage.
#[derive(Clone, Copy)]
struct Press {
    at: Point<Pixels>,
    from: Transform,
    dragged: bool,
}

/// What a lightbox remembers between frames.
struct Viewer {
    was_open: bool,
    /// What had focus when the viewer opened, focused again as it closes.
    opener: Option<FocusHandle>,
    index: usize,
    /// The item the rest is about, and its photo.
    viewed: usize,
    photo: Option<ImageSource>,
    caption_open: bool,
    /// Where the photo is, or goes to while it `settles`.
    transform: Transform,
    settles: bool,
    /// Where the last frame showed it.
    shown: Transform,
    geometry: Option<Geometry>,
    /// A pinch's own scale, which its photo gives way to past the limits.
    pinch: f32,
    press: Option<Press>,
    /// What to tell assistive technology.
    message: Option<SharedString>,
}

impl Viewer {
    fn new(index: usize) -> Self {
        Self {
            was_open: false,
            opener: None,
            index,
            viewed: index,
            photo: None,
            caption_open: false,
            transform: Transform::FITTED,
            settles: false,
            shown: Transform::FITTED,
            geometry: None,
            pinch: 1.0,
            press: None,
            message: None,
        }
    }

    fn view(&mut self, index: usize) {
        *self = Self {
            was_open: self.was_open,
            opener: self.opener.take(),
            index: self.index,
            ..Self::new(index)
        };
    }

    /// The same item shows another photo, which starts unzoomed.
    fn replace_photo(&mut self) {
        let caption_open = self.caption_open;
        self.view(self.viewed);
        self.caption_open = caption_open;
    }

    fn move_to(&mut self, transform: Transform, settles: bool, cx: &mut Context<'_, Self>) {
        let was_zoomed = self.transform.is_zoomed();
        self.transform = transform;
        self.settles = settles;
        if was_zoomed != transform.is_zoomed() {
            let key = if was_zoomed {
                "@astryx.lightbox.zoomedOut"
            } else {
                "@astryx.lightbox.zoomedIn"
            };
            self.message = Some(translate(cx, key, &[]));
        }
        cx.notify();
    }

    fn toggle_zoom(&mut self, at: Option<Point<Pixels>>, cx: &mut Context<'_, Self>) {
        if let Some(geometry) = self.geometry {
            let at = at.unwrap_or_else(|| geometry.center());
            self.move_to(geometry.toggled(self.transform, at), true, cx);
        }
    }

    fn zoom_out(&mut self, cx: &mut Context<'_, Self>) {
        if self.transform.is_zoomed() {
            self.move_to(Transform::FITTED, true, cx);
        }
    }

    fn pan(&mut self, by: Point<Pixels>, settles: bool, cx: &mut Context<'_, Self>) {
        if let Some(geometry) = self.geometry {
            let to = Transform {
                x: self.transform.x + f32::from(by.x),
                y: self.transform.y + f32::from(by.y),
                ..self.transform
            };
            self.move_to(geometry.resting(to), settles, cx);
        }
    }

    fn zoom_by(&mut self, factor: f32, at: Point<Pixels>, cx: &mut Context<'_, Self>) {
        if let Some(geometry) = self.geometry {
            let scale = geometry.clamp_scale(self.shown.scale * factor);
            let to = geometry.scaled_about(self.shown, at, scale);
            self.move_to(geometry.resting(to), false, cx);
        }
    }

    fn pinch(
        &mut self,
        phase: TouchPhase,
        delta: f32,
        at: Point<Pixels>,
        cx: &mut Context<'_, Self>,
    ) {
        let Some(geometry) = self.geometry else {
            return;
        };
        if phase == TouchPhase::Started {
            self.pinch = self.shown.scale;
        }
        self.pinch = (self.pinch * (1.0 + delta)).max(0.01);
        if phase == TouchPhase::Ended {
            let scale = geometry.clamp_scale(self.shown.scale);
            let to = geometry.scaled_about(self.shown, at, scale);
            self.move_to(geometry.resting(to), true, cx);
        } else {
            let scale = geometry.overshot(self.pinch);
            let to = geometry.scaled_about(self.shown, at, scale);
            self.move_to(geometry.dragged(to), false, cx);
        }
    }

    fn dragging(&self) -> bool {
        self.press.is_some_and(|press| press.dragged)
    }

    fn drag_to(&mut self, at: Point<Pixels>, cx: &mut Context<'_, Self>) {
        let (Some(mut press), Some(geometry)) = (self.press, self.geometry) else {
            return;
        };
        let by = at - press.at;
        if !press.dragged {
            let travel = f32::from(by.x).hypot(f32::from(by.y));
            if travel < DRAG_SLOP || !self.transform.is_zoomed() {
                return;
            }
            press.dragged = true;
            self.press = Some(press);
        }
        let to = Transform {
            x: press.from.x + f32::from(by.x),
            y: press.from.y + f32::from(by.y),
            ..press.from
        };
        self.move_to(geometry.dragged(to), false, cx);
    }

    /// Ends a press, and returns where it began unless it dragged the photo.
    fn release(&mut self, cx: &mut Context<'_, Self>) -> Option<Point<Pixels>> {
        let press = self.press.take()?;
        if !press.dragged {
            return Some(press.at);
        }
        if let Some(geometry) = self.geometry {
            self.move_to(geometry.resting(self.transform), true, cx);
        }
        None
    }

    /// Whether a point is beside the photo, fitted or as shown.
    fn is_beside(&self, at: Point<Pixels>) -> bool {
        self.geometry.is_none_or(|geometry| {
            [Transform::FITTED, self.shown].into_iter().all(|shown| {
                let (origin, size) = geometry.shown(shown);
                !Bounds { origin, size }.contains(&at)
            })
        })
    }
}

/// An element built while it is laid out, when the text style it inherits is
/// known and images can be measured.
struct Built<F>(Option<F>);

fn built<F: FnOnce(&mut Window, &mut App) -> AnyElement + 'static>(build: F) -> Built<F> {
    Built(Some(build))
}

impl<F: FnOnce(&mut Window, &mut App) -> AnyElement + 'static> Element for Built<F> {
    type RequestLayoutState = AnyElement;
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
    ) -> (LayoutId, AnyElement) {
        let mut element = match self.0.take() {
            Some(build) => build(window, cx),
            None => gpui::Empty.into_any_element(),
        };
        (element.request_layout(window, cx), element)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        element: &mut AnyElement,
        window: &mut Window,
        cx: &mut App,
    ) {
        element.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        element: &mut AnyElement,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        element.paint(window, cx);
    }
}

/// The size an image shows at on its own, once it is loaded.
fn natural_size(src: &ImageSource, window: &mut Window, cx: &mut App) -> Option<Size<Pixels>> {
    let room = size(AvailableSpace::MaxContent, AvailableSpace::MaxContent);
    let natural = img(src.clone())
        .into_any_element()
        .layout_as_root(room, window, cx);
    (natural.width > px(0.0) && natural.height > px(0.0)).then_some(natural)
}

/// Where the photo shows now, on its way to where it goes.
fn settling(to: Transform, settles: bool, window: &mut Window, cx: &mut App) -> Transform {
    let mut spring = |id: &'static str, to: f32, epsilon: f32| {
        let policy = Spring::new(SETTLE)
            .with_damping(1.0)
            .with_epsilon(epsilon)
            .with_travel(settles);
        motion::spring(id, to, policy, window, cx)
    };
    Transform {
        x: spring("photo-x", to.x, 0.05),
        y: spring("photo-y", to.y, 0.05),
        scale: spring("photo-scale", to.scale, 0.0005),
    }
}

/// What the viewer draws, and what its controls do.
struct Scene {
    media: Vec<LightboxMedia>,
    index: usize,
    has_zoom: bool,
    state: Entity<Viewer>,
    close_focus: FocusHandle,
    close: Rc<dyn Fn(&mut Window, &mut App)>,
    turn: Rc<dyn Fn(usize, &mut Window, &mut App)>,
}

impl Scene {
    fn build(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let t = cx.tokens();
        let viewport = window.viewport_size();
        let current = &self.media[self.index];
        let body = &t.text.body;
        // Under every photo once one has a caption, so that all sit in the
        // same place.
        let band = if self.media.iter().any(|item| item.caption.is_some()) {
            t.space.s2 + CAPTION_LINES as f32 * body.size * body.leading + t.space.s3
        } else {
            0.0
        };
        let room = size(viewport.width, (viewport.height - px(band)).max(px(0.0)));

        for near in [self.index.wrapping_sub(1), self.index + 1] {
            // Loaded ahead, so the next photo is there when asked for.
            if let Some(Source::Photo(ImageSource::Resource(resource))) =
                self.media.get(near).map(|item| &item.source)
            {
                _ = window.use_asset::<ImgResourceLoader>(resource, cx);
            }
        }

        let stage = self.stage(current, room, window, cx);
        let dragging = self.state.read(cx).dragging();
        let backing = t.color.on_light.with_alpha_factor(CAPTION_BACKING).hsla();
        let caption = current.caption.clone().map(|text| {
            let open = self.state.read(cx).caption_open;
            let state = self.state.clone();
            div()
                .absolute()
                .bottom_0()
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .items_start()
                .bg(backing)
                .map(|this| {
                    if open {
                        this.pb(px(t.space.s3))
                    } else {
                        this.h(px(band))
                    }
                })
                .when(!dragging, |this| this.occlude())
                .child(Text::new("").styled_box(cx).child(built(move |window, cx| {
                    caption(&text, open, state, window, cx)
                })))
        });
        let gallery = self.media.len() > 1;
        let inset = px(t.space.s3);
        let middle = (viewport.height - px(t.size.element_md)) / 2.0;
        let last = self.media.len() - 1;
        let counter = gallery.then(|| {
            let text = Text::new(format!("{} / {}", self.index + 1, self.media.len()));
            div()
                .absolute()
                .top(inset)
                .left(inset)
                .when(!dragging, |this| this.occlude())
                .map(|this| {
                    if self.has_zoom {
                        this.px(px(t.space.s2))
                            .rounded(px(t.radius.full))
                            .bg(t.color.on_light.with_alpha_factor(CONTROL_BACKING).hsla())
                            .text_color(t.color.on_dark.hsla())
                            .child(text.color(TextColor::Inherit))
                    } else {
                        this.child(text)
                    }
                })
        });
        let close = self.close.clone();
        let close_button = self
            .control(
                "close",
                "@astryx.lightbox.close",
                Glyph::Close,
                false,
                window,
                cx,
                |button| {
                    button
                        .focus_handle(self.close_focus.clone())
                        .on_click(move |_, window, cx| close(window, cx))
                },
            )
            .top(inset)
            .right(inset);
        let step = |id, key, glyph, to: Option<usize>, window: &mut Window, cx: &mut App| {
            let turn = self.turn.clone();
            self.control(id, key, glyph, to.is_none(), window, cx, |button| {
                button.when_some(to, |button, to| {
                    button.on_click(move |_, window, cx| turn(to, window, cx))
                })
            })
            .top(middle)
        };
        let previous = gallery.then(|| {
            let to = self.index.checked_sub(1);
            let glyph = Glyph::ChevronLeft.directional();
            step(
                "previous",
                "@astryx.lightbox.previous",
                glyph,
                to,
                window,
                cx,
            )
            .left(inset)
        });
        let next = gallery.then(|| {
            let to = Some(self.index + 1).filter(|to| *to <= last);
            let glyph = Glyph::ChevronRight.directional();
            step("next", "@astryx.lightbox.next", glyph, to, window, cx)
                .right(inset)
                .tab_index(3)
                .tab_stop(false)
                .tab_group()
        });
        let message = self.state.read(cx).message.clone();

        div()
            .relative()
            .size_full()
            // First, as the controls are drawn over it. Tab goes to the
            // close and previous buttons before it, and to the next one last.
            .child(
                gpui::div()
                    .absolute()
                    .inset_0()
                    .tab_index(1)
                    .tab_stop(false)
                    .tab_group()
                    .child(stage),
            )
            .children(caption.map(|caption| caption.tab_index(2).tab_stop(false).tab_group()))
            .child(close_button)
            .children(previous)
            .children(next)
            .children(counter)
            .children(message.map(|message| announcement("message".into(), message)))
            .into_any_element()
    }

    /// A button over the photo, in a box to place. With zoom, a photo can lie
    /// under it, so it sits on a backing of its own.
    fn control(
        &self,
        id: &'static str,
        label: &'static str,
        glyph: Glyph,
        disabled: bool,
        window: &Window,
        cx: &App,
        with: impl FnOnce(Button) -> Button,
    ) -> mirror::Div {
        let t = cx.tokens();
        let glyph = glyph.of(cx.theme().astryx().icons);
        let side = f32::from(window.rem_size());
        let button = Button::new(id, translate(cx, label, &[]))
            .variant(ButtonVariant::Ghost)
            .icon_only(true)
            .disabled(disabled)
            .map(|button| {
                if self.has_zoom {
                    // The button fades only what takes its label's color.
                    let opacity = if disabled { 0.5 } else { 1.0 };
                    let color = t.color.on_dark.with_alpha_factor(opacity);
                    button.icon(icon(glyph, side, color.hsla()))
                } else {
                    button.icon(current_color_icon(glyph, side, 0.0))
                }
            });
        div()
            .absolute()
            .when(!self.state.read(cx).dragging(), |this| this.occlude())
            .when(self.has_zoom, |this| {
                this.rounded(px(t.radius.full)).bg(t
                    .color
                    .on_light
                    .with_alpha_factor(CONTROL_BACKING)
                    .hsla())
            })
            .child(with(button))
    }

    /// The photo, and what the pointer does to it and beside it. It covers
    /// the window; the photo sits in `room` at its top.
    fn stage(
        &self,
        current: &LightboxMedia,
        room: Size<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let geometry = match &current.source {
            Source::Photo(src) => natural_size(src, window, cx)
                .map(|natural| Geometry::new(room, natural, window.scale_factor())),
            Source::Content(_) => None,
        };
        let shown = self.place_photo(geometry, window, cx);
        let content = match &current.source {
            Source::Photo(src) => {
                let at = geometry.map(|geometry| geometry.shown(shown));
                self.photo(src, &current.alt, at, cx)
            }
            Source::Content(render) => gpui::div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    gpui::div()
                        .id(("content", self.index))
                        .role(Role::Group)
                        .aria_label(current.alt.clone())
                        .max_w_full()
                        .max_h_full()
                        .occlude()
                        .child(render(window, cx)),
                )
                .into_any_element(),
        };
        let zooms = self.has_zoom && geometry.is_some();
        let viewer = self.state.read(cx);
        let cursor = if viewer.dragging() {
            CursorStyle::ClosedHand
        } else if viewer.transform.is_zoomed() {
            CursorStyle::OpenHand
        } else {
            CursorStyle::Arrow
        };
        let (press, drag, release, out) = (
            self.state.clone(),
            self.state.clone(),
            self.state.clone(),
            self.state.clone(),
        );
        let close = self.close.clone();
        gpui::div()
            .id("stage")
            .absolute()
            .inset_0()
            .cursor(cursor)
            .on_mouse_down(MouseButton::Left, move |event, _, cx| {
                press.update(cx, |viewer, _| {
                    viewer.press = Some(Press {
                        at: event.position,
                        from: viewer.shown,
                        dragged: false,
                    });
                });
            })
            .on_mouse_move(move |event, _, cx| {
                drag.update(cx, |viewer, cx| {
                    if event.pressed_button == Some(MouseButton::Left) {
                        viewer.drag_to(event.position, cx);
                    } else if viewer.press.is_some() {
                        // Released outside the window.
                        viewer.release(cx);
                    }
                });
            })
            .on_mouse_up(MouseButton::Left, move |event, window, cx| {
                let closes = release.update(cx, |viewer, cx| {
                    let Some(pressed) = viewer.release(cx) else {
                        return false;
                    };
                    if viewer.is_beside(pressed) || viewer.is_beside(event.position) {
                        return true;
                    }
                    if zooms && event.click_count == 2 {
                        viewer.toggle_zoom(Some(event.position), cx);
                    }
                    false
                });
                if closes {
                    close(window, cx);
                }
            })
            .on_mouse_up_out(MouseButton::Left, move |_, _, cx| {
                out.update(cx, |viewer, cx| {
                    viewer.release(cx);
                });
            })
            .when(zooms, |this| {
                let (wheel, pinch) = (self.state.clone(), self.state.clone());
                this.on_scroll(move |event, _, cx| {
                    cx.stop_propagation();
                    let by = event.delta.pixel_delta(px(WHEEL_LINE));
                    wheel.update(cx, |viewer, cx| {
                        if event.modifiers.control {
                            let factor = (f32::from(by.y) / WHEEL_ZOOM_TRAVEL).exp();
                            viewer.zoom_by(factor, event.position, cx);
                        } else if event.delta.precise() && viewer.transform.is_zoomed() {
                            viewer.pan(by, false, cx);
                        }
                    });
                })
                // `on_pinch` hears none after a key until the pointer moves.
                .capture_pinch(move |event, _, cx| {
                    cx.stop_propagation();
                    pinch.update(cx, |viewer, cx| {
                        viewer.pinch(event.phase, event.delta, event.position, cx);
                    });
                })
            })
            .child(
                gpui::div()
                    .relative()
                    .w(room.width)
                    .h(room.height)
                    .overflow_hidden()
                    .child(content),
            )
            .into_any_element()
    }

    /// Where the photo shows this frame. A change of the window's size or of
    /// the photo's keeps what is in the middle there.
    fn place_photo(
        &self,
        geometry: Option<Geometry>,
        window: &mut Window,
        cx: &mut App,
    ) -> Transform {
        let (to, settles) = self.state.update(cx, |viewer, _| {
            if let (Some(before), Some(now)) = (viewer.geometry, geometry)
                && before != now
            {
                viewer.transform = now.after_resize(&before, viewer.transform);
                viewer.settles = false;
            }
            viewer.geometry = geometry;
            (viewer.transform, viewer.settles)
        });
        let shown = settling(to, settles, window, cx);
        self.state.update(cx, |viewer, _| viewer.shown = shown);
        shown
    }

    /// The photo, a button that zooms it with the keyboard if it can.
    fn photo(
        &self,
        src: &ImageSource,
        alt: &SharedString,
        at: Option<(Point<Pixels>, Size<Pixels>)>,
        cx: &mut App,
    ) -> AnyElement {
        let fallback = alt.clone();
        let picture = gpui::StyledImage::with_fallback(img(src.clone()), move || {
            gpui::div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .child(Text::new(fallback.clone()).silent())
                .into_any_element()
        });
        // GPUI reads no role from an image itself.
        let photo = gpui::div()
            .id(("photo", self.index))
            .test_support()
            .role(Role::Image)
            .aria_label(alt.clone())
            .map(|this| match at {
                Some((at, size)) => this
                    .absolute()
                    .left(at.x)
                    .top(at.y)
                    .w(size.width)
                    .h(size.height),
                // Loading, or an image that failed to: its text shows.
                None => this.size_full(),
            })
            .child(picture.id("picture").size_full());
        if !self.has_zoom || at.is_none() {
            return photo.into_any_element();
        }
        let state = self.state.clone();
        let zoomed = self.state.read(cx).transform.is_zoomed();
        let label = translate(cx, "@astryx.lightbox.zoom", &[]);
        built(move |window, cx| {
            let t = cx.tokens();
            let focus = ControlFocus::new(&"zoom-focus".into(), false, window, cx);
            mirror::Button::new("zoom")
                .track_focus(&focus.handle)
                .accessibility_label(label)
                .aria_toggled(zoomed.into())
                .size_full()
                .on_click(move |event, _, cx| {
                    // The stage hears the pointer's clicks.
                    if matches!(event, ClickEvent::Keyboard(_)) {
                        state.update(cx, |viewer, cx| viewer.toggle_zoom(None, cx));
                    }
                })
                // Under the photo, as on the web.
                .children(focus.inset_ring(&t, t.focus.outline_color, 0.0))
                .child(photo)
                .into_any_element()
        })
        .into_any()
    }
}

/// A caption in the body style: two lines and a "more" link, or whole and
/// `open`, scrolling where it is long.
fn caption(
    text: &SharedString,
    open: bool,
    state: Entity<Viewer>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let t = cx.tokens();
    let viewport = window.viewport_size();
    let pad = px(t.space.s3);
    let room = (viewport.width.min(px(CAPTION_MAX_WIDTH)) - pad * 2.0).max(px(0.0));
    let width = wrapping(text, None, window, cx).widest.min(room);
    let whole = wrapping(text, Some(width), window, cx);
    let long = whole.lines > CAPTION_LINES;
    let label = if open {
        "@astryx.lightbox.captionLess"
    } else {
        "@astryx.lightbox.captionMore"
    };
    let label = translate(cx, label, &[]);
    // The link's room at the end of the last line shown.
    let aside = if long {
        let link = wrapping(&label, None, window, cx).widest;
        px(f32::from(link).round() + t.space.s1)
    } else {
        px(0.0)
    };
    let top = px(t.space.s2);
    let line = whole.line_height;
    let scroll = scroll_handle(&"caption-scroll".into(), window, cx);
    let shown = div().pt(top).px(pad);
    let shown = if open && long {
        let most = viewport.height * CAPTION_MAX_HEIGHT - pad;
        let scrolls = top + line * whole.lines as f32 > most;
        // A link that does not fit after the last word takes a line.
        let own_line = !scrolls && whole.last + aside > width;
        let words = if scrolls { width - aside } else { width };
        let shown = shown
            .when(scrolls, |this| this.pr(pad + aside))
            .when(own_line, |this| this.pb(line))
            .child(div().w(words).child(wrapped_text(text.clone())));
        let shown = read_as(shown, text, None, window, cx);
        div()
            .id("caption-scroll")
            .max_h(most)
            .overflow_y_scroll()
            .track_scroll(&scroll)
            .contain_scroll(&scroll)
            .child(shown)
            .into_any_element()
    } else {
        let shown = shown.child(
            // A box of a set width is snapped to device pixels, which can
            // leave a short text too little.
            div()
                .max_w(room)
                .when(long, |this| this.w(room))
                .child(clamped_lines(text.clone(), CAPTION_LINES).aside(aside)),
        );
        read_as(shown, text, None, window, cx)
    };
    div()
        .relative()
        .child(shown)
        .when(long, |this| {
            this.child(
                div().absolute().bottom_0().right(pad).child(
                    Link::new("caption-toggle", label)
                        .role(TextRole::Body)
                        .color(TextColor::Inherit)
                        .underline(true)
                        .on_click(move |_, _, cx| {
                            state.update(cx, |viewer, cx| {
                                viewer.caption_open = !viewer.caption_open;
                                cx.notify();
                            });
                        }),
                ),
            )
        })
        .into_any_element()
}

impl RenderOnce for Lightbox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus_handle = |name: &'static str, window: &mut Window, cx: &mut App| {
            window
                .use_keyed_state((self.id.clone(), name), cx, |_, cx| cx.focus_handle())
                .read(cx)
                .clone()
        };
        let focus = focus_handle("focus", window, cx);
        let viewer_focus = focus_handle("viewer-focus", window, cx);
        let close_focus = focus_handle("close-focus", window, cx);
        let state = window.use_keyed_state((self.id.clone(), "state"), cx, |_, _| {
            Viewer::new(self.default_index)
        });

        let open = self.open && !self.media.is_empty();
        let index = self
            .index
            .unwrap_or_else(|| state.read(cx).index)
            .min(self.media.len().saturating_sub(1));
        let focused = window.focused(cx);
        let (was_open, turned) = state.update(cx, |viewer, _| {
            let was_open = std::mem::replace(&mut viewer.was_open, open);
            let turned = viewer.viewed != index;
            let photo = self.media.get(index).and_then(LightboxMedia::photo);
            if turned || (open && !was_open) {
                viewer.view(index);
            } else if !same_photo(viewer.photo.as_ref(), photo) {
                viewer.replace_photo();
            }
            viewer.photo = photo.cloned();
            (was_open, turned)
        });
        if open && !was_open {
            state.update(cx, |viewer, _| viewer.opener = focused);
            let close_focus = close_focus.clone();
            window.defer(cx, move |window, cx| window.focus(&close_focus, cx));
        }
        let opener = state.read(cx).opener.clone().filter(|_| open);
        let inside = track_focus(&self.id, &focus, opener, window, cx);
        if !open && was_open {
            let opener = state.update(cx, |viewer, _| viewer.opener.take());
            if let Some(opener) = opener.filter(|_| inside) {
                window.defer(cx, move |window, cx| window.focus(&opener, cx));
            }
        }
        let escape = window
            .use_keyed_state((self.id.clone(), "escape"), cx, |_, _| {
                Rc::new(WindowEscape::default())
            })
            .read(cx)
            .clone();
        escape.update(self.on_open_change.clone(), true);
        if !open {
            escape.release();
            return div().into_any_element();
        }
        escape.take(&focus, window, cx);
        let layer = ModalLayer::of(&self.id, window, cx);

        let current = &self.media[index];
        let count = self.media.len();
        if turned && was_open {
            // The control that had focus may be gone with the last item, or
            // disabled, and the keys with it.
            let (focus, viewer_focus) = (focus.clone(), viewer_focus.clone());
            window.on_next_frame(move |window, cx| {
                if !focus.contains_focused(window, cx) {
                    window.focus(&viewer_focus, cx);
                }
            });
            let position = [
                ("index", MessageArg::from(index + 1)),
                ("total", MessageArg::from(count)),
            ];
            let message = if current.alt.is_empty() {
                translate(cx, "@astryx.lightbox.imagePosition", &position)
            } else {
                let [index, total] = position;
                let alt = ("alt", MessageArg::from(current.alt.to_string()));
                translate(cx, "@astryx.lightbox.mediaPosition", &[alt, index, total])
            };
            state.update(cx, |viewer, _| viewer.message = Some(message));
        }
        let label = if current.alt.is_empty() {
            translate(cx, "@astryx.lightbox.mediaViewer", &[])
        } else {
            current.alt.clone()
        };
        let description = current.caption.clone();
        let zooms = self.has_zoom && matches!(current.source, Source::Photo(_));

        let on_open_change = self.on_open_change;
        let close: Rc<dyn Fn(&mut Window, &mut App)> = Rc::new(move |window, cx| {
            if let Some(handler) = &on_open_change {
                handler(&false, window, cx);
            }
        });
        let on_index_change = self.on_index_change;
        let kept = state.clone();
        let turn: Rc<dyn Fn(usize, &mut Window, &mut App)> = Rc::new(move |to, window, cx| {
            kept.update(cx, |viewer, cx| {
                viewer.index = to;
                cx.notify();
            });
            if let Some(handler) = &on_index_change {
                handler(&to, window, cx);
            }
        });

        let base = cx.tokens();
        let scoped = scoped_tokens(&base, Component::Lightbox, &[], cx);
        let t = scoped.clone().unwrap_or(base);
        let viewport = window.viewport_size();
        let keys = {
            let (state, turn) = (state.clone(), turn.clone());
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                if on_key(event, zooms, &state, cx) {
                    cx.stop_propagation();
                } else if let Some(forward) = turns_forward(event) {
                    cx.stop_propagation();
                    let to = if forward {
                        Some(index + 1).filter(|to| *to < count)
                    } else {
                        index.checked_sub(1)
                    };
                    if let Some(to) = to {
                        turn(to, window, cx);
                    }
                }
            }
        };
        let scene = Scene {
            media: self.media,
            index,
            has_zoom: zooms,
            state,
            close_focus,
            close: close.clone(),
            turn,
        };
        let popup = gpui::base::DialogPopup::new()
            .relative()
            .w(viewport.width)
            .h(viewport.height)
            .layer_text(&t, window, cx)
            .child(
                div()
                    .id("viewer")
                    .track_focus(&viewer_focus)
                    .size_full()
                    .on_key_down(keys)
                    .child(MediaTheme::new(
                        MediaThemeMode::Dark,
                        publish_picture(built(move |window, cx| scene.build(window, cx))),
                    )),
            );
        gpui::base::Dialog::new(cx)
            .stacked_layer(layer.id, layer.level, true)
            .focus_handle(focus)
            .open(true)
            .close_on_backdrop_press(false)
            .accessibility_label(label)
            .when_some(description, gpui::base::Dialog::accessibility_description)
            // Enter goes on to the focused control.
            .on_ok(|_, _, cx| {
                cx.propagate();
                false
            })
            .on_open_change(move |open, _, window, cx| {
                if !open {
                    close(window, cx);
                }
            })
            .backdrop(div().size_full().bg(t.color.overlay.hsla()))
            .popup(layered(scope(scoped, popup)))
            .into_any_element()
    }
}

/// Zooms and pans with the keys that do; the others are left.
fn on_key(event: &KeyDownEvent, zooms: bool, state: &Entity<Viewer>, cx: &mut App) -> bool {
    let key = &event.keystroke;
    let held = key.modifiers.control || key.modifiers.platform || key.modifiers.alt;
    if !zooms || held {
        return false;
    }
    let typed = key.key_char.as_deref().unwrap_or(&key.key);
    let zoomed = state.read(cx).transform.is_zoomed();
    let pan = match key.key.as_str() {
        "left" => Some((PAN_STEP, 0.0)),
        "right" => Some((-PAN_STEP, 0.0)),
        "up" => Some((0.0, PAN_STEP)),
        "down" => Some((0.0, -PAN_STEP)),
        _ => None,
    };
    state.update(cx, |viewer, cx| {
        match (typed, pan) {
            ("+" | "=", _) if zoomed => {}
            ("+" | "=", _) => viewer.toggle_zoom(None, cx),
            ("-" | "0", _) => viewer.zoom_out(cx),
            (_, Some((x, y))) if zoomed => viewer.pan(point(px(x), px(y)), true, cx),
            _ => return false,
        }
        true
    })
}

/// Whether an arrow key asks for the next item or the previous one, along
/// the reading direction.
fn turns_forward(event: &KeyDownEvent) -> Option<bool> {
    if event.keystroke.modifiers.modified() {
        return None;
    }
    match event.keystroke.key.as_str() {
        "right" => Some(!mirror::is_rtl()),
        "left" => Some(mirror::is_rtl()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder_sets_each_option() {
        let lightbox = Lightbox::new("photos")
            .open(true)
            .on_open_change(|_, _, _| {})
            .media([
                LightboxMedia::new("dunes.svg", "Dunes").caption("At dusk"),
                LightboxMedia::content("A film", |_, _| gpui::Empty.into_any_element())
                    .caption(" "),
            ])
            .index(1)
            .default_index(2)
            .on_index_change(|_, _, _| {})
            .has_zoom(true);
        assert!(lightbox.open && lightbox.has_zoom);
        assert!(lightbox.on_open_change.is_some() && lightbox.on_index_change.is_some());
        assert_eq!((lightbox.index, lightbox.default_index), (Some(1), 2));
        let [photo, film] = lightbox.media.as_slice() else {
            panic!("two items");
        };
        assert!(matches!(photo.source, Source::Photo(_)));
        assert_eq!(photo.caption.as_deref(), Some("At dusk"));
        assert!(matches!(film.source, Source::Content(_)));
        assert_eq!(film.alt.as_ref(), "A film");
        assert_eq!(film.caption, None);
    }
}
