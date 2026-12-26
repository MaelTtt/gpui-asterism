//! Astryx's `BottomSheet`: a panel that rises over the page from the bottom
//! of the window, and that a pull resizes or closes.

use std::{
    cell::{Cell, RefCell},
    rc::{Rc, Weak},
    sync::Arc,
};

use asterism_tokens::Component;
use gpui::{
    AnyElement, App, CursorStyle, DispatchPhase, ElementId, FocusHandle, InteractiveElement as _,
    IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ParentElement, Pixels, RenderOnce, Role, ScrollHandle, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, WindowId, anchored,
    base::{
        AlertDialog as BaseAlertDialog, TestSupportExt as _,
        actions::Cancel,
        layer_priority,
        motion::{self, Transition},
    },
    canvas, deferred, fill, linear_color_stop, linear_gradient, point,
    prelude::FluentBuilder as _,
    px,
};

use crate::mirror::{div, layered};

use super::{
    DialogPurpose, SpacingStep,
    app_shell::scroll_by_key,
    astryx_values,
    dialog::dialog_layer,
    drawer, drop_shadows,
    focus::ControlFocus,
    modal::{Backdrop, WindowEscape, track_focus},
    padding_box,
    scroll_chain::{ContainScroll as _, scroll_handle},
    scrollable_area::is_for_a_control,
    sheet_drag::{Detents, OVERSCROLL_MAX, Release, Velocity},
};
use crate::{
    AsterismStyled as _,
    container::{self, Container, LayoutVars},
    fade,
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _, shadows},
};

/// The widest a sheet gets (`maxWidth` in `BottomSheetPanel.tsx`).
const MAX_WIDTH: f32 = 640.0;
/// How far the surface goes on below the window, which a pull above fully
/// open uncovers (`MIN_RESERVE` in `BottomSheetPanel.tsx`).
const RESERVE: f32 = OVERSCROLL_MAX;
/// The share of the handle's band the surface fills before it fades
/// (`handleBar` in `BottomSheetPanel.tsx`).
const HANDLE_SOLID: f32 = 0.6;
/// How far a pull on the content goes before it moves the sheet
/// (`DRAG_PROMOTION_SLOP` in `useSheetGestures.ts`).
const PULL_SLOP: f32 = 8.0;
/// How much narrower a sheet gets for each sheet over it, two at most.
const RECEDE_SHARE: f32 = 0.04;
const RECEDE_DEPTH: usize = 2;

/// Paints over the page, under its popovers.
const SHEET_PRIORITY: usize = 10;

/// How tall a [`BottomSheet`] is when fully open.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BottomSheetHeight {
    /// As tall as its content, up to 92% of the window.
    Hug,
    /// 62% of the window.
    #[default]
    Capped,
    /// 92% of the window.
    Tall,
}

astryx_values!(BottomSheetHeight { Hug => "hug", Capped => "capped", Tall => "tall" });

impl BottomSheetHeight {
    /// The share of the window it may take (`HEIGHT_BUDGETS`).
    fn budget(self) -> f32 {
        match self {
            Self::Hug | Self::Tall => 0.92,
            Self::Capped => 0.62,
        }
    }
}

/// A height a [`BottomSheet`] may rest at below fully open.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BottomSheetSnapPoint {
    /// A share of the window's height, from 0 to 1.
    Fraction(f32),
    Height(Pixels),
}

impl From<f32> for BottomSheetSnapPoint {
    fn from(fraction: f32) -> Self {
        Self::Fraction(fraction)
    }
}

impl From<Pixels> for BottomSheetSnapPoint {
    fn from(height: Pixels) -> Self {
        Self::Height(height)
    }
}

impl BottomSheetSnapPoint {
    /// In pixels, or `None` for a share that is not one.
    fn resolve(self, window: f32) -> Option<f32> {
        match self {
            Self::Fraction(share) => (share > 0.0 && share <= 1.0).then_some(share * window),
            Self::Height(height) => Some(f32::from(height)),
        }
    }
}

type OpenChange = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// A panel over the bottom of the window for a short task or a choice, as
/// Astryx's `BottomSheet`: up to 640 pixels wide, sliding up over the page
/// without moving it.
///
/// The sheet is controlled: it shows while [`open`](Self::open) says so, and
/// [`on_open_change`](Self::on_open_change) reports `false` when the user
/// asks to close it (Escape, a click on the scrim or a pull down, as its
/// [`purpose`](Self::purpose) allows). With a scrim (the default) it is
/// modal: focus moves in and stays inside until it closes. Without one the
/// page above it stays usable and focus stays where it was. Closing gives
/// focus back to what had it.
///
/// The bar at its top, or its content while scrolled to the top, pulls it.
/// Let go, it rests at the nearest of its
/// [`snap_points`](Self::snap_points), or fully open.
///
/// A modal sheet that opens over another sets it back until it closes. One
/// that opens as another closes takes its place: the scrim stays, and focus
/// goes back in the end to what had it before the first.
///
/// ```no_run
/// # use gpui_asterism::*;
/// BottomSheet::new("share", "Share the file")
///     .open(true)
///     .on_open_change(|open, _, _| println!("open: {open}"))
///     .height(BottomSheetHeight::Tall)
///     .snap_points([0.5])
///     .child(Text::new("Anyone with the link can view it."));
/// ```
#[derive(IntoElement)]
pub struct BottomSheet {
    id: ElementId,
    label: SharedString,
    open: bool,
    on_open_change: Option<OpenChange>,
    purpose: DialogPurpose,
    padding: Option<SpacingStep>,
    height: BottomSheetHeight,
    fixed_height: Option<Pixels>,
    snap_points: Vec<BottomSheetSnapPoint>,
    has_scrim: bool,
    final_focus: Option<FocusHandle>,
    children: Vec<AnyElement>,
}

impl BottomSheet {
    /// `label` names the sheet for assistive technology: it has no heading
    /// of its own to take a name from.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            open: false,
            on_open_change: None,
            purpose: DialogPurpose::default(),
            padding: None,
            height: BottomSheetHeight::default(),
            fixed_height: None,
            snap_points: Vec::new(),
            has_scrim: true,
            final_focus: None,
            children: Vec::new(),
        }
    }

    /// Shows the sheet while `open`.
    #[must_use]
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Called with `false` when the user asks to close the sheet, by
    /// reference so `cx.listener` fits.
    #[must_use]
    pub fn on_open_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }

    /// What may dismiss it: Escape, a click on the scrim and a pull down
    /// for `Info`, Escape alone for `Form`, nothing for `Required`.
    #[must_use]
    pub fn purpose(mut self, purpose: DialogPurpose) -> Self {
        self.purpose = purpose;
        self
    }

    /// Padding inside the sheet. Defaults to the spacing scale's
    /// step 4. The top keeps at least the room of the bar that pulls it.
    #[must_use]
    pub fn padding(mut self, padding: SpacingStep) -> Self {
        self.padding = Some(padding);
        self
    }

    /// The height fully open, `Capped` by default.
    #[must_use]
    pub fn height(mut self, height: BottomSheetHeight) -> Self {
        self.height = height;
        self
    }

    /// A height of its own instead, as Astryx's `height` in pixels.
    #[must_use]
    pub fn fixed_height(mut self, height: impl Into<Pixels>) -> Self {
        self.fixed_height = Some(height.into());
        self
    }

    /// The heights a pull may leave the sheet at, besides fully open: a
    /// share of the window (`0.5`) or `px(320.0)`. Taller ones than the
    /// sheet are left out. The sheet opens fully open.
    #[must_use]
    pub fn snap_points(
        mut self,
        points: impl IntoIterator<Item = impl Into<BottomSheetSnapPoint>>,
    ) -> Self {
        self.snap_points = points.into_iter().map(Into::into).collect();
        self
    }

    /// Dims the page behind a modal sheet, the default. Without a scrim
    /// the sheet is not modal: the page stays usable above it.
    #[must_use]
    pub fn has_scrim(mut self, has_scrim: bool) -> Self {
        self.has_scrim = has_scrim;
        self
    }

    /// What takes focus as the sheet closes, instead of what had it.
    #[must_use]
    pub fn final_focus(mut self, focus: &FocusHandle) -> Self {
        self.final_focus = Some(focus.clone());
        self
    }
}

impl ParentElement for BottomSheet {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

/// A pull under way.
struct Pull {
    /// Where the pointer went down, in the window.
    start: f32,
    /// Where the sheet was then, and how much shorter it was laid out.
    base: f32,
    base_shortened: f32,
    /// Where the pull puts the sheet.
    at: f32,
    velocity: Velocity,
}

/// A press on the content that may become a pull.
struct Press {
    start: f32,
    velocity: Velocity,
}

/// What a sheet remembers between frames.
struct SheetState {
    focus: FocusHandle,
    open: Cell<bool>,
    /// What had focus when the sheet opened, focused again as it closes.
    opener: RefCell<Option<FocusHandle>>,
    escape: WindowEscape,
    pull: RefCell<Option<Pull>>,
    press: RefCell<Option<Press>>,
    /// The stop the sheet rests at.
    stop: Cell<usize>,
    /// How far down the sheet was last drawn, and how much shorter it was
    /// laid out.
    offset: Cell<f32>,
    shortened: Cell<f32>,
    /// Set from a release until the sheet reaches its stop.
    settling: Cell<bool>,
    /// Where a pull that asked to close left the sheet, which leaves from
    /// there if it does close.
    left_at: Cell<Option<f32>>,
    /// The height of the content with the padding, once laid out.
    content: Cell<Option<f32>>,
    /// The share of the scrim this sheet calls for, and the share that was
    /// already there when it opened.
    scrim: Cell<f32>,
    scrim_from: Cell<f32>,
}

impl SheetState {
    fn new(cx: &mut App) -> Self {
        Self {
            focus: cx.focus_handle(),
            open: Cell::new(false),
            opener: RefCell::default(),
            escape: WindowEscape::default(),
            pull: RefCell::default(),
            press: RefCell::default(),
            stop: Cell::new(0),
            offset: Cell::new(0.0),
            shortened: Cell::new(0.0),
            settling: Cell::new(false),
            left_at: Cell::new(None),
            content: Cell::new(None),
            scrim: Cell::new(0.0),
            scrim_from: Cell::new(0.0),
        }
    }

    fn begin_pull(&self, start: f32, velocity: Velocity) {
        let (base, base_shortened) = (self.offset.get(), self.shortened.get());
        *self.pull.borrow_mut() = Some(Pull {
            start,
            base,
            base_shortened,
            at: base,
            velocity,
        });
    }

    /// Forgets a pull, the sheet going back to its stop.
    fn cancel_pull(&self) {
        self.press.borrow_mut().take();
        if self.pull.borrow_mut().take().is_some() {
            self.settling.set(true);
        }
    }
}

thread_local! {
    /// The modal sheets drawn, in the order they opened, those sliding out
    /// included. Not a GPUI global: updating one notifies its observers,
    /// which a render must not do.
    static SHEETS: RefCell<Vec<(WindowId, Weak<SheetState>)>> = const { RefCell::new(Vec::new()) };
}

/// The modal sheets drawn in this window, the first opened first.
fn sheets(window: &Window) -> Vec<Rc<SheetState>> {
    let id = window.window_handle().window_id();
    SHEETS.with(|sheets| {
        let mut sheets = sheets.borrow_mut();
        sheets.retain(|(_, sheet)| sheet.strong_count() > 0);
        sheets
            .iter()
            .filter(|(window, _)| *window == id)
            .filter_map(|(_, sheet)| sheet.upgrade())
            .collect()
    })
}

fn leave(state: &Rc<SheetState>) {
    SHEETS.with(|sheets| {
        sheets
            .borrow_mut()
            .retain(|(_, sheet)| !std::ptr::eq(sheet.as_ptr(), Rc::as_ptr(state)));
    });
}

fn enter(state: &Rc<SheetState>, window: &Window) {
    leave(state);
    let id = window.window_handle().window_id();
    SHEETS.with(|sheets| sheets.borrow_mut().push((id, Rc::downgrade(state))));
}

/// Moves focus into a sheet that opens and back out of one that closes with
/// focus `inside`.
fn move_focus(
    state: &Rc<SheetState>,
    open: bool,
    modal: bool,
    inside: bool,
    final_focus: Option<FocusHandle>,
    window: &mut Window,
    cx: &mut App,
) {
    let others = sheets(window);
    let others = others.iter().filter(|other| !Rc::ptr_eq(other, state));
    if open {
        // What had focus is on its way out inside a sheet this one takes
        // the place of: that sheet's own opener is where focus goes back.
        let focused = window.focused(cx);
        let opener = others
            .filter(|other| !other.open.get())
            .find(|other| {
                focused
                    .as_ref()
                    .is_none_or(|focused| other.focus.contains(focused, window))
            })
            .map_or(focused.clone(), |other| other.opener.borrow().clone());
        *state.opener.borrow_mut() = opener;
        // A sheet without a scrim leaves focus where it is.
        if modal {
            let focus = state.focus.clone();
            window.defer(cx, move |window, cx| window.focus(&focus, cx));
        }
        return;
    }
    let opener = final_focus.or_else(|| state.opener.borrow().clone());
    let mut replaced = false;
    for other in others.filter(|other| other.open.get()) {
        let mut from = other.opener.borrow_mut();
        if from
            .as_ref()
            .is_some_and(|from| state.focus.contains(from, window))
        {
            from.clone_from(&opener);
            replaced = true;
        }
    }
    if let Some(opener) = opener.filter(|_| inside && !replaced) {
        window.defer(cx, move |window, cx| window.focus(&opener, cx));
    }
}

impl RenderOnce for BottomSheet {
    #[allow(clippy::too_many_lines)]
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let open = self.open;
        let modal = self.has_scrim;
        let named =
            |name: &'static str| ElementId::NamedChild(Arc::new(self.id.clone()), name.into());
        let state = window
            .use_keyed_state((self.id.clone(), "state"), cx, |_, cx| {
                Rc::new(SheetState::new(cx))
            })
            .read(cx)
            .clone();

        let was_open = state.open.replace(open);
        let opener = state.opener.borrow().clone().filter(|_| open && was_open);
        let inside = track_focus(&self.id, &state.focus, opener, window, cx);
        if open != was_open {
            if open {
                let shown = sheets(window)
                    .iter()
                    .map(|s| s.scrim.get())
                    .fold(0.0, f32::max);
                state.scrim_from.set(shown);
                state.stop.set(0);
                state.settling.set(state.left_at.take().is_some());
            }
            move_focus(&state, open, modal, inside, self.final_focus, window, cx);
            if open && modal {
                enter(&state, window);
                // A sheet under this one is already drawn for this frame.
                window.request_animation_frame();
            }
            if !open {
                state.press.borrow_mut().take();
                if let Some(pull) = state.pull.borrow_mut().take() {
                    state.left_at.set(Some(pull.at));
                }
            }
        } else if open && state.left_at.take().is_some() {
            // Asked to close, and still open: back to its stop.
            state.settling.set(true);
        }
        if open && !window.is_window_active() {
            state.cancel_pull();
        }
        let allow_escape = self.purpose != DialogPurpose::Required;
        state
            .escape
            .update(self.on_open_change.clone(), allow_escape);
        if open {
            state.escape.take(&state.focus, window, cx);
        } else {
            state.escape.release();
        }

        // The sheet slides on `--duration-medium` both ways, on
        // `--ease-exit` out; the scrim fades with it, evenly out. Under
        // reduced motion both settle at once.
        let duration = cx.tokens().motion.duration.medium;
        let (enter_ease, exit_ease) = {
            let t = cx.tokens();
            (t.motion.ease.standard, t.motion.ease.exit)
        };
        let shown = f32::from(u8::from(open));
        let progress = motion::transition(
            named("slide"),
            shown,
            Transition::new(duration).ease(move |p| {
                if open {
                    enter_ease.ease(p)
                } else {
                    exit_ease.ease(p)
                }
            }),
            window,
            cx,
        );
        let faded = motion::transition(
            named("scrim"),
            shown,
            Transition::new(duration).ease(move |p| if open { enter_ease.ease(p) } else { p }),
            window,
            cx,
        );
        if !open && progress <= 0.0 {
            leave(&state);
            state.scrim.set(0.0);
            state.left_at.set(None);
            // Out of the flow, as when open: no gap among its neighbors.
            return div().absolute().into_any_element();
        }

        let over: Vec<_> = sheets(window)
            .into_iter()
            .filter(|sheet| sheet.open.get())
            .collect();
        let index = over.iter().position(|sheet| Rc::ptr_eq(sheet, &state));
        let covered = index.map_or(0, |index| over.len() - 1 - index);
        #[allow(clippy::cast_precision_loss)]
        let receded = motion::transition(
            named("recede"),
            covered.min(RECEDE_DEPTH) as f32,
            Transition::new(duration).ease(move |p| enter_ease.ease(p)),
            window,
            cx,
        );

        let base = cx.tokens();
        let scoped = scoped_tokens(&base, Component::BottomSheet, &[], cx);
        let t = scoped.clone().unwrap_or(base);
        let scroll = scroll_handle(&self.id, window, cx);
        let border = super::snap_border_width(t.size.border_width, window.scale_factor());
        let viewport = window.viewport_size();
        let window_height = f32::from(viewport.height);
        let budget = self.height.budget() * window_height;
        let hug = self.height == BottomSheetHeight::Hug && self.fixed_height.is_none();
        let height = match self.fixed_height {
            Some(height) => Some(f32::from(height)),
            None if hug => state
                .content
                .get()
                .map(|content| (content + border).min(budget)),
            None => Some(budget),
        };

        let detents = Rc::new(Detents::new(
            height.unwrap_or(budget),
            self.snap_points
                .iter()
                .filter_map(|snap| snap.resolve(window_height)),
        ));
        let rest = detents.offset(state.stop.get());
        let pulled = state.pull.borrow().as_ref().map(|pull| pull.at);
        let target = pulled.or(state.left_at.get()).unwrap_or(rest);
        let offset = motion::transition(
            named("offset"),
            target,
            if state.settling.get() && pulled.is_none() {
                Transition::new(duration).ease(move |p| enter_ease.ease(p))
            } else {
                Transition::new(std::time::Duration::ZERO)
            },
            window,
            cx,
        );
        // The sheet only slides while it moves, and takes the height its
        // stop shows once there.
        let shortened = if let Some(pull) = state.pull.borrow().as_ref() {
            if pull.at < pull.base {
                0.0
            } else {
                pull.base_shortened
            }
        } else if state.left_at.get().is_some() {
            state.shortened.get()
        } else if state.settling.get() && (offset - rest).abs() > 0.01 {
            state.shortened.get().min(offset.max(0.0))
        } else {
            state.settling.set(false);
            detents.shortened(rest)
        };
        state.offset.set(offset);
        state.shortened.set(shortened);
        let from = if open { state.scrim_from.get() } else { 0.0 };
        state
            .scrim
            .set((from + (1.0 - from) * faded) * detents.scrim(offset));

        // Laid out by its content until measured, and at rest, so that it
        // follows it.
        let natural = hug && shortened <= 0.0 && pulled.is_none() && !state.settling.get();
        let laid_out = height.unwrap_or(window_height) - shortened + RESERVE;
        let slid = offset - shortened;
        let down = slid + (1.0 - progress) * (laid_out - slid);

        let full_width = f32::from(viewport.width).min(MAX_WIDTH);
        let width = full_width * (1.0 - RECEDE_SHARE * receded);
        let lift = receded * t.space.s2;
        let corner = t.radius.container;
        let inner_corner = (corner - border).max(0.0);
        let surface = t.color.background_surface;
        let bar = t.space.s6;
        let padding = self.padding.unwrap_or(SpacingStep::S4).px(&t);
        let top = padding.max(bar);
        let layout = LayoutVars {
            outer: Some([padding; 2]),
            inner: Some([padding; 2]),
            kind: Some("bottom-sheet"),
            ..LayoutVars::default()
        };
        let max = scroll.max_offset();
        let scrollable = max.x > px(0.0) || max.y > px(0.0);
        let body_focus = ControlFocus::new(&named("body-focus"), !scrollable, window, cx);
        let last = self.children.len().saturating_sub(1);
        let children = self.children.into_iter().enumerate().map(|(i, child)| {
            let child = fade::publish_backdrop(surface, child, cx);
            let child = container::publish_scoped(container::AlignsEdges(false), child);
            container::publish(
                Container {
                    // Content reaches into the padding, but not under the
                    // bar that pulls the sheet.
                    padding: [top - bar, padding, padding, padding],
                    corners: [0.0; 4],
                    border_width: 0.0,
                    first: i == 0,
                    last: i == last,
                    layout,
                },
                child,
            )
        });

        let measured = scroll.clone();
        let watching = state.clone();
        let pressed = (state.clone(), scroll.clone());
        let (keys, own) = (scroll.clone(), body_focus.handle.clone());
        let body = div()
            .on_children_prepainted(move |_, window, _| {
                let max = measured.max_offset();
                let content = f32::from(measured.bounds().size.height + max.y);
                let known = watching.content.replace(Some(content));
                let overflows = max.x > px(0.0) || max.y > px(0.0);
                if known.is_none_or(|known| (known - content).abs() > 0.01)
                    || overflows != scrollable
                {
                    // `refresh` is ignored while the window draws.
                    window.request_animation_frame();
                }
            })
            .id(named("body"))
            .test_support()
            .role(Role::Group)
            .aria_label(self.label.clone())
            .track_focus(&body_focus.handle.clone().tab_stop(scrollable))
            .flex()
            .flex_col()
            .flex_auto()
            .min_h_0()
            .w(px(full_width - 2.0 * border))
            .ml(px((width - full_width) / 2.0))
            .overflow_scroll()
            .track_scroll(&scroll)
            .contain_scroll(&scroll)
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                if !is_for_a_control(event, &own, window) && scroll_by_key(&keys, event) {
                    cx.stop_propagation();
                    window.refresh();
                }
            })
            .when(open, |this| {
                this.on_mouse_down(MouseButton::Left, move |event: &MouseDownEvent, _, cx| {
                    let (state, scroll) = &pressed;
                    if scroll.offset().y >= px(0.0) {
                        let start = f32::from(event.position.y);
                        let mut velocity = Velocity::default();
                        velocity.add(start, cx.background_executor().now());
                        *state.press.borrow_mut() = Some(Press { start, velocity });
                    }
                })
            })
            // Set back, it is wider than the panel, whose own surface shows
            // the round corners.
            .when(receded <= 0.0, |this| this.bg(surface.hsla()))
            .rounded_t(px(inner_corner))
            .pt(px(top))
            .px(px(padding))
            .pb(px(padding))
            .children(children)
            .show_scrollbar(&scroll);

        let grabbed = state.clone();
        let handle = div()
            .id(named("handle"))
            .test_support()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .h(px(bar))
            .flex()
            .items_center()
            .justify_center()
            .rounded_t(px(inner_corner))
            .bg(linear_gradient(
                180.0,
                linear_color_stop(surface.hsla(), HANDLE_SOLID),
                linear_color_stop(surface.hsla().opacity(0.0), 1.0),
            ))
            .when(open, |this| {
                this.cursor(CursorStyle::OpenHand).on_mouse_down(
                    MouseButton::Left,
                    move |event: &MouseDownEvent, window, cx| {
                        // The bar takes no focus from a field in the sheet.
                        window.prevent_default();
                        cx.stop_propagation();
                        let start = f32::from(event.position.y);
                        let mut velocity = Velocity::default();
                        velocity.add(start, cx.background_executor().now());
                        grabbed.begin_pull(start, velocity);
                    },
                )
            })
            .child(
                div()
                    .w(px(t.size.element_lg))
                    .h(px(t.space.s1))
                    .rounded(px(t.radius.full))
                    .bg(t.color.border.hsla()),
            );

        let handler = self.on_open_change;
        let dismissible = self.purpose == DialogPurpose::Info && handler.is_some();
        let report = Rc::new(move |open: bool, window: &mut Window, cx: &mut App| {
            if let Some(handler) = &handler {
                handler(&open, window, cx);
            }
        });
        let follow = open.then(|| {
            let dismiss = report.clone();
            follow_pointer(
                state.clone(),
                scroll,
                detents,
                move |window: &mut Window, cx: &mut App| {
                    if dismissible {
                        dismiss(false, window, cx);
                    }
                },
                dismissible,
            )
        });

        // The scrolling body paints the surface over the panel's inner box,
        // hiding any inset ring of the shadow, drawn under it all the same.
        let (inset, outset): (Vec<_>, Vec<_>) = shadows(t.shadow.high)
            .into_iter()
            .partition(|shadow| shadow.inset);
        let corners = [corner, corner, 0.0, 0.0];
        let panel = div()
            .id(named("panel"))
            .test_support()
            .absolute()
            .bottom(px(-RESERVE - down + lift))
            .left(px((f32::from(viewport.width) - width) / 2.0))
            .w(px(width))
            .map(|this| {
                if natural {
                    this.max_h(px(budget + RESERVE))
                } else {
                    this.h(px(laid_out))
                }
            })
            .pb(px(RESERVE))
            .border_t(px(border))
            .border_l(px(border))
            .border_r(px(border))
            .border_color(t.color.border.hsla())
            .rounded_t(px(corner))
            .flex()
            .flex_col()
            .bg(surface.hsla())
            .text_color(t.color.text_primary.hsla())
            .font_stack(cx.theme().body_font())
            .type_style(&t.text.body)
            .occlude()
            .when(!outset.is_empty(), |this| {
                this.child(
                    div()
                        .absolute()
                        .top(px(-border))
                        .left(px(-border))
                        .right(px(-border))
                        .bottom_0()
                        .child(drop_shadows(outset, corners, 0.0)),
                )
            })
            .when(!inset.is_empty(), |this| {
                this.child(padding_box(border, corners).shadow(inset))
            })
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .flex_auto()
                    .min_h_0()
                    .overflow_hidden()
                    .child(body)
                    .child(handle)
                    .children(
                        body_focus
                            .inset_ring(&t, t.focus.outline_color, 0.0)
                            .map(|ring| ring.rounded_t(px(inner_corner))),
                    ),
            )
            .children(follow);
        let scrim = scrim(state.clone(), t.color.overlay.hsla());

        if open && modal {
            let panel = layered(scope(scoped, panel));
            let top_most = covered == 0;
            let scrim = if self.purpose == DialogPurpose::Info && top_most {
                let dismiss = report.clone();
                Backdrop::new(scrim, move |window, cx| dismiss(false, window, cx))
                    .into_any_element()
            } else {
                scrim.into_any_element()
            };
            macro_rules! modal {
                ($host:expr) => {
                    $host
                        // Above the sheets opened before it.
                        .layer(dialog_layer() + index.unwrap_or(0), top_most)
                        .focus_handle(state.focus.clone())
                        .open(true)
                        // Enter goes on to the focused control.
                        .on_ok(|_, _, cx| {
                            cx.propagate();
                            false
                        })
                        .on_cancel(move |_, _, _| allow_escape)
                        .on_open_change(move |open, _, window, cx| report(open, window, cx))
                        .backdrop(scrim)
                        .popup(panel)
                        .into_any_element()
                };
            }
            return match self.purpose {
                DialogPurpose::Required => {
                    modal!(BaseAlertDialog::new(cx).accessibility_label(self.label))
                }
                _ => modal!(
                    gpui::base::Dialog::new(cx)
                        .close_on_backdrop_press(false)
                        .accessibility_label(self.label)
                ),
            };
        }

        // A sheet without a scrim, or one sliding out: drawn over the page
        // without holding it.
        let focus = state.focus.clone();
        let panel = panel.when(open, |this| {
            this.role(Role::Dialog)
                .aria_label(self.label)
                .track_focus(&focus)
                .key_context(drawer::CONTEXT)
                .on_action(move |_: &Cancel, window, cx| {
                    if allow_escape {
                        report(false, window, cx);
                    }
                })
        });
        let panel = layered(scope(scoped, panel));
        deferred(
            anchored().position(point(px(0.0), px(0.0))).child(
                gpui::div()
                    .relative()
                    .w(viewport.width)
                    .h(viewport.height)
                    .when(modal, |this| this.child(scrim))
                    .child(panel),
            ),
        )
        .with_priority(layer_priority(SHEET_PRIORITY))
        .into_any_element()
    }
}

/// The one scrim under all of a window's sheets, drawn by the first of
/// them. It is settled as it paints, once every sheet has said what it
/// calls for.
fn scrim(state: Rc<SheetState>, color: gpui::Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let sheets = sheets(window);
            if sheets
                .first()
                .is_some_and(|first| Rc::ptr_eq(first, &state))
            {
                let share = sheets.iter().map(|s| s.scrim.get()).fold(0.0, f32::max);
                window.paint_quad(fill(bounds, color.opacity(share)));
            }
        },
    )
    .absolute()
    .inset_0()
}

/// Follows the pointer wherever it goes during a pull, and turns a press on
/// the content that moves down into one.
fn follow_pointer(
    state: Rc<SheetState>,
    scroll: ScrollHandle,
    detents: Rc<Detents>,
    dismiss: impl Fn(&mut Window, &mut App) + 'static,
    dismissible: bool,
) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |_, (), window, _| {
            let moved = (state.clone(), detents.clone());
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture {
                    return;
                }
                let (state, detents) = &moved;
                if event.pressed_button != Some(MouseButton::Left) {
                    // Let go outside the window.
                    if state.pull.borrow().is_some() {
                        state.cancel_pull();
                        window.refresh();
                    }
                    state.press.borrow_mut().take();
                    return;
                }
                let at = f32::from(event.position.y);
                let now = cx.background_executor().now();
                let press = state.press.borrow_mut().take();
                if let Some(mut press) = press {
                    press.velocity.add(at, now);
                    let travel = at - press.start;
                    if travel > PULL_SLOP && scroll.offset().y >= px(0.0) {
                        state.begin_pull(press.start, press.velocity);
                    } else if travel >= 0.0 {
                        *state.press.borrow_mut() = Some(press);
                    }
                }
                if let Some(pull) = state.pull.borrow_mut().as_mut() {
                    pull.velocity.add(at, now);
                    pull.at = detents.dragged(pull.base + at - pull.start);
                    // Nothing under the pointer reacts to it.
                    cx.stop_propagation();
                    window.refresh();
                }
            });
            window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture || event.button != MouseButton::Left {
                    return;
                }
                state.press.borrow_mut().take();
                let Some(mut pull) = state.pull.borrow_mut().take() else {
                    return;
                };
                let at = f32::from(event.position.y);
                let now = cx.background_executor().now();
                pull.velocity.add(at, now);
                // The release ends the pull: it clicks nothing under it.
                cx.stop_propagation();
                window.refresh();
                match detents.release(
                    pull.base,
                    at - pull.start,
                    pull.velocity.released(now),
                    dismissible,
                ) {
                    Release::Dismiss => {
                        state.left_at.set(Some(pull.at));
                        dismiss(window, cx);
                    }
                    Release::Settle(stop) => {
                        state.stop.set(stop);
                        state.settling.set(true);
                    }
                }
            });
        },
    )
    .absolute()
    .size_0()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder() {
        let sheet = BottomSheet::new("s", "Share")
            .open(true)
            .on_open_change(|_, _, _| {})
            .purpose(DialogPurpose::Form)
            .padding(SpacingStep::S2)
            .height(BottomSheetHeight::Tall)
            .fixed_height(px(300.0))
            .snap_points([BottomSheetSnapPoint::from(0.5), px(200.0).into()])
            .has_scrim(false)
            .child("Body");
        assert!(sheet.open && sheet.on_open_change.is_some());
        assert_eq!(sheet.label.as_ref(), "Share");
        assert_eq!(sheet.purpose, DialogPurpose::Form);
        assert_eq!(sheet.padding, Some(SpacingStep::S2));
        assert_eq!(sheet.height, BottomSheetHeight::Tall);
        assert_eq!(sheet.fixed_height, Some(px(300.0)));
        assert_eq!(sheet.snap_points.len(), 2);
        assert!(!sheet.has_scrim);
        assert_eq!(sheet.children.len(), 1);
        let sheet = BottomSheet::new("s", "Share");
        assert!(sheet.has_scrim && !sheet.open);
        assert_eq!(sheet.height, BottomSheetHeight::Capped);
        assert_eq!(sheet.purpose, DialogPurpose::Info);
    }

    #[test]
    fn snap_points_are_shares_or_pixels() {
        assert_eq!(BottomSheetSnapPoint::from(0.5).resolve(800.0), Some(400.0));
        assert_eq!(BottomSheetSnapPoint::from(320.0).resolve(800.0), None);
        assert_eq!(
            BottomSheetSnapPoint::from(px(320.0)).resolve(800.0),
            Some(320.0)
        );
    }
}
