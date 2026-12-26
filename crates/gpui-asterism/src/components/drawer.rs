//! Astryx's `Drawer`: a full-height panel that slides in over the page from
//! an inline edge.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use asterism_tokens::Component;
use gpui::{
    AnyElement, App, ElementId, FocusHandle, InteractiveElement as _, IntoElement, KeyBinding,
    ParentElement, Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, Subscription, Window, anchored,
    base::{
        AlertDialog as BaseAlertDialog, LayoutDirection,
        actions::Cancel,
        active_focus_trap, layer_priority,
        motion::{self, Transition},
    },
    deferred, point,
    prelude::FluentBuilder as _,
    px,
};

use crate::mirror::{div, layered};

use super::{
    DialogHeader, DialogPurpose, EdgeCompensation, SpacingStep, astryx_values,
    dialog::dialog_layer,
    drop_shadows, padding_box,
    scroll_chain::{ContainScroll as _, scroll_handle},
};
use crate::{
    AsterismStyled as _,
    components::AstryxValue as _,
    container::{self, Container, LayoutVars},
    fade,
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _, shadows},
};

/// The key context of a drawer or bottom sheet without a scrim, which takes
/// Escape while focus is inside it.
pub(super) const CONTEXT: &str = "AsterismDrawer";

/// Astryx's default `width`, in pixels (`Drawer.tsx`).
const DEFAULT_WIDTH: f32 = 400.0;
/// At or below this window width the drawer leaves a strip of the page
/// showing (`MOBILE_BREAKPOINT` in `Drawer.tsx`).
const MOBILE_BREAKPOINT: f32 = 640.0;
/// The strip of page a drawer leaves showing on a narrow window
/// (`MOBILE_PAGE_REVEAL` in `Drawer.tsx`).
const MOBILE_PAGE_REVEAL: f32 = 56.0;

/// Paints over the page, under its popovers.
const DRAWER_PRIORITY: usize = 10;

pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", Cancel, Some(CONTEXT))]);
}

/// The edge a [`Drawer`] slides in from. `Start` and `End` are the inline
/// edges, mirrored in a right-to-left layout.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DrawerSide {
    Start,
    /// The inspector convention: right in a left-to-right layout.
    #[default]
    End,
}

astryx_values!(DrawerSide { Start => "start", End => "end" });

type OpenChange = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// An overlay panel for inspectors and detail views, as Astryx's `Drawer`:
/// full height, flush with an inline edge of the window, sliding in over the
/// page without moving it.
///
/// The drawer is controlled: it shows while [`open`](Self::open) says so,
/// and [`on_open_change`](Self::on_open_change) reports `false` when the user
/// asks to close it (Escape, a click on the scrim, as its
/// [`purpose`](Self::purpose) allows, or a [`DrawerHeader`]'s close button).
/// With a scrim (the default) it is modal: focus moves in and stays inside
/// until it closes. Without one the page beside it stays usable, focus stays
/// where it was, and Escape still closes it. Closing gives focus back to
/// what had it when focus was inside the drawer.
///
/// ```no_run
/// # use gpui_asterism::*;
/// Drawer::new("details", "Details: web-01")
///     .open(true)
///     .on_open_change(|open, _, _| println!("open: {open}"))
///     .child(
///         Layout::new()
///             .header(DrawerHeader::new("details-header", "web-01").on_open_change(|_, _, _| {}))
///             .content(LayoutContent::new().child(Text::new("Healthy"))),
///     );
/// ```
#[derive(IntoElement)]
pub struct Drawer {
    id: ElementId,
    label: SharedString,
    open: bool,
    on_open_change: Option<OpenChange>,
    side: DrawerSide,
    width: Option<Pixels>,
    full_width_on_mobile: bool,
    has_scrim: bool,
    purpose: DialogPurpose,
    padding: Option<SpacingStep>,
    children: Vec<AnyElement>,
}

impl Drawer {
    /// `label` names the drawer for assistive technology: it has no heading
    /// of its own to take a name from.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            open: false,
            on_open_change: None,
            side: DrawerSide::default(),
            width: None,
            full_width_on_mobile: false,
            has_scrim: true,
            purpose: DialogPurpose::default(),
            padding: None,
            children: Vec::new(),
        }
    }

    /// Shows the drawer while `open`.
    #[must_use]
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// Called with `false` when the user asks to close the drawer, by
    /// reference so `cx.listener` fits.
    #[must_use]
    pub fn on_open_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }

    /// The edge it slides in from, the end edge by default.
    #[must_use]
    pub fn side(mut self, side: DrawerSide) -> Self {
        self.side = side;
        self
    }

    /// The width, 400 pixels by default, never wider than the window. On a
    /// window 640 pixels wide or less it leaves 56 pixels of the page
    /// showing.
    #[must_use]
    pub fn width(mut self, width: impl Into<Pixels>) -> Self {
        self.width = Some(width.into());
        self
    }

    /// Fills the whole width of a window 640 pixels wide or less instead of
    /// leaving a strip of the page showing, as Astryx's experimental
    /// `isFullWidthOnMobile`.
    #[must_use]
    pub fn full_width_on_mobile(mut self, full_width: bool) -> Self {
        self.full_width_on_mobile = full_width;
        self
    }

    /// Dims the page behind a modal drawer, the default. Without a scrim
    /// the drawer is not modal: the page stays usable beside it.
    #[must_use]
    pub fn has_scrim(mut self, has_scrim: bool) -> Self {
        self.has_scrim = has_scrim;
        self
    }

    /// What may dismiss it, as a [`Dialog`](super::Dialog)'s purpose.
    #[must_use]
    pub fn purpose(mut self, purpose: DialogPurpose) -> Self {
        self.purpose = purpose;
        self
    }

    /// Padding inside the drawer. Defaults to the spacing
    /// scale's step 4.
    #[must_use]
    pub fn padding(mut self, padding: SpacingStep) -> Self {
        self.padding = Some(padding);
        self
    }
}

impl ParentElement for Drawer {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

/// What a drawer remembers between frames.
struct DrawerState {
    was_open: Cell<bool>,
    was_modal: Cell<bool>,
    /// What had focus when the drawer opened, focused again as it closes.
    opener: RefCell<Option<FocusHandle>>,
    /// The side the open drawer rests on, which it slides back out to even
    /// when the caller's `side` changes as it closes.
    side: Cell<DrawerSide>,
    escape: WindowEscape,
}

impl RenderOnce for Drawer {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let open = self.open;
        let focus = window
            .use_keyed_state((self.id.clone(), "focus"), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let state = window
            .use_keyed_state((self.id.clone(), "state"), cx, |_, _| {
                Rc::new(DrawerState {
                    was_open: Cell::new(false),
                    was_modal: Cell::new(false),
                    opener: RefCell::new(None),
                    side: Cell::new(DrawerSide::default()),
                    escape: WindowEscape::default(),
                })
            })
            .read(cx)
            .clone();
        let modal = self.has_scrim;
        let was_open = state.was_open.replace(open);
        if open && !was_open {
            let opener = window.focused(cx);
            *state.opener.borrow_mut() = opener;
        } else if !open && was_open {
            let opener = state.opener.borrow_mut().take();
            let inside = window.focused(cx).is_none() || focus.contains_focused(window, cx);
            if let Some(opener) = opener.filter(|_| inside) {
                window.defer(cx, move |window, cx| window.focus(&opener, cx));
            }
        }
        // A drawer without a scrim leaves focus where it is, as a popover
        // shown from script does. One given its scrim later takes it then.
        let was_modal = state.was_modal.replace(open && modal);
        if open && modal && !was_modal && !focus.contains_focused(window, cx) {
            let focus = focus.clone();
            window.defer(cx, move |window, cx| window.focus(&focus, cx));
        }
        if open {
            state.side.set(self.side);
        }
        let allow_escape = self.purpose != DialogPurpose::Required;
        state
            .escape
            .update(self.on_open_change.clone(), allow_escape);
        if open && !modal {
            state.escape.take(&focus, window, cx);
        } else {
            state.escape.release();
        }

        // The panel slides on `--duration-medium` both ways, the scrim
        // fading with it; under reduced motion both settle at once.
        let progress = {
            let t = cx.tokens();
            let (duration, ease) = (t.motion.duration.medium, t.motion.ease.standard);
            motion::transition(
                ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "slide".into()),
                f32::from(u8::from(open)),
                Transition::new(duration).ease(move |p| ease.ease(p)),
                window,
                cx,
            )
        };
        if !open && progress <= 0.0 {
            // Out of the flow, as when open: no gap among its neighbors.
            return div().absolute().into_any_element();
        }

        let side = state.side.get();
        let base = cx.tokens();
        let scoped = scoped_tokens(
            &base,
            Component::Drawer,
            &[("side", side.astryx_name())],
            cx,
        );
        let t = scoped.clone().unwrap_or(base);
        let scroll = scroll_handle(&self.id, window, cx);
        let theme = cx.theme();
        let viewport = window.viewport_size();
        let requested = self.width.unwrap_or(px(DEFAULT_WIDTH));
        let width = if viewport.width <= px(MOBILE_BREAKPOINT) {
            if self.full_width_on_mobile {
                viewport.width
            } else {
                requested.min(viewport.width - px(MOBILE_PAGE_REVEAL))
            }
        } else {
            requested
        }
        .min(viewport.width)
        .max(px(0.0));
        let padding = self.padding.unwrap_or(SpacingStep::S4).px(&t);
        let layout = LayoutVars {
            outer: Some([padding; 2]),
            inner: Some([padding; 2]),
            kind: Some("drawer"),
            ..LayoutVars::default()
        };
        let surface_color = t.color.background_surface;
        let last = self.children.len().saturating_sub(1);
        let children = self.children.into_iter().enumerate().map(|(i, child)| {
            let child = fade::publish_backdrop(surface_color, child, cx);
            let child = container::publish_scoped(container::AlignsEdges(false), child);
            container::publish(
                Container {
                    padding: [padding; 4],
                    corners: [0.0; 4],
                    border_width: 0.0,
                    first: i == 0,
                    last: i == last,
                    layout,
                },
                child,
            )
        });

        let rtl = LayoutDirection::global(cx).is_rtl();
        let at_end = side == DrawerSide::End;
        let on_right = at_end != rtl;
        let border = super::snap_border_width(t.size.border_width, window.scale_factor());
        // Off the window by its own width when closed, as Astryx's
        // `translateX(100%)`.
        let offset = -(width * (1.0 - progress));
        // Astryx's scrolling content area paints the surface over the
        // panel's whole inner box, hiding any inset ring of the shadow; the
        // ring is still drawn under it, as there.
        let (inset, outset): (Vec<_>, Vec<_>) = shadows(t.shadow.high)
            .into_iter()
            .partition(|shadow| shadow.inset);
        let panel = div()
            .id(ElementId::NamedChild(
                std::sync::Arc::new(self.id.clone()),
                "panel".into(),
            ))
            .absolute()
            .top_0()
            .h(viewport.height)
            .w(width)
            // The window's sides, but its own start and end.
            .map(|this| {
                if on_right {
                    this.right(offset)
                } else {
                    this.left(offset)
                }
            })
            .map(|this| {
                if at_end {
                    this.border_l(px(border))
                } else {
                    this.border_r(px(border))
                }
            })
            .border_color(t.color.border.hsla())
            .flex()
            .flex_col()
            .bg(surface_color.hsla())
            .text_color(t.color.text_primary.hsla())
            .font_stack(theme.body_font())
            .type_style(&t.text.body)
            .occlude()
            // Cast from the border box, whose one border is on the inner edge.
            .when(!outset.is_empty(), |this| {
                this.child(
                    div()
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .left(px(if at_end { -border } else { 0.0 }))
                        .right(px(if at_end { 0.0 } else { -border }))
                        .child(drop_shadows(outset, [0.0; 4], 0.0)),
                )
            })
            .when(!inset.is_empty(), |this| {
                this.child(padding_box(0.0, [0.0; 4]).shadow(inset))
            })
            .child(
                div()
                    .id(ElementId::NamedChild(
                        std::sync::Arc::new(self.id.clone()),
                        "content".into(),
                    ))
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_y_scroll()
                    .track_scroll(&scroll)
                    .contain_scroll(&scroll)
                    .bg(surface_color.hsla())
                    .p(px(padding))
                    .children(children)
                    .show_scrollbar(&scroll),
            );
        let scrim = div()
            .absolute()
            .inset_0()
            .bg(t.color.overlay.hsla())
            .when(progress < 1.0, |this| this.opacity(progress));

        let handler = self.on_open_change;
        let report = move |open: bool, window: &mut Window, cx: &mut App| {
            if let Some(handler) = &handler {
                handler(&open, window, cx);
            }
        };
        if open && modal {
            let panel = layered(scope(scoped, panel));
            macro_rules! modal {
                ($host:expr) => {
                    $host
                        .layer(dialog_layer(), true)
                        .focus_handle(focus)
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
                purpose => modal!(
                    gpui::base::Dialog::new(cx)
                        .close_on_backdrop_press(purpose == DialogPurpose::Info)
                        .accessibility_label(self.label)
                ),
            };
        }

        // A drawer without a scrim, or one sliding out: drawn over the page
        // without holding it.
        let panel = panel.when(open, |this| {
            this.role(Role::Dialog)
                .aria_label(self.label)
                .track_focus(&focus)
                .key_context(CONTEXT)
                .on_action(move |_: &Cancel, window, cx| {
                    if allow_escape {
                        report(false, window, cx);
                    }
                })
        });
        let panel = layered(scope(scoped, panel));
        deferred(
            anchored().position(point(px(0.0), px(0.0))).child(
                // The panel is already on its side of the window.
                gpui::div()
                    .relative()
                    .w(viewport.width)
                    .h(viewport.height)
                    .when(modal, |this| this.child(scrim))
                    .child(panel),
            ),
        )
        .with_priority(layer_priority(DRAWER_PRIORITY))
        .into_any_element()
    }
}

/// The window-wide Escape of an edge panel without a scrim.
#[derive(Default)]
pub(super) struct WindowEscape {
    /// The latest close handler and whether Escape may close.
    latest: Rc<RefCell<Option<(OpenChange, bool)>>>,
    /// Held while such a panel is open.
    intercept: RefCell<Option<Subscription>>,
}

impl WindowEscape {
    pub(super) fn update(&self, handler: Option<OpenChange>, allowed: bool) {
        *self.latest.borrow_mut() = handler.map(|handler| (handler, allowed));
    }

    /// Takes Escape, in this window, while focus is outside the panel and
    /// no modal layer holds it: Astryx's panel is then the top-most layer
    /// the press closes. Focus inside the panel leaves Escape to its own
    /// key context, so a layer opened inside it closes first.
    pub(super) fn take(&self, focus: &FocusHandle, window: &Window, cx: &mut App) {
        if self.intercept.borrow().is_some() {
            return;
        }
        let latest = self.latest.clone();
        let focus = focus.clone();
        let window_id = window.window_handle().window_id();
        let subscription = cx.intercept_keystrokes(move |event, window, cx| {
            if window.window_handle().window_id() != window_id
                || event.keystroke.key != "escape"
                || event.keystroke.modifiers.modified()
                || focus.contains_focused(window, cx)
                || active_focus_trap(window, cx).is_some()
            {
                return;
            }
            let Some((handler, allowed)) = latest.borrow().clone() else {
                return;
            };
            cx.stop_propagation();
            if allowed {
                handler(&false, window, cx);
            }
        });
        *self.intercept.borrow_mut() = Some(subscription);
    }

    pub(super) fn release(&self) {
        self.intercept.borrow_mut().take();
    }
}

/// The header of a [`Drawer`], as Astryx's `DrawerHeader`: a
/// [`DialogHeader`]'s title, subtitle, start and end content and close
/// button. Compose it in a [`Layout`](crate::Layout)'s header. It does not
/// name the drawer, whose label does.
#[derive(IntoElement)]
pub struct DrawerHeader(pub(super) DialogHeader);

impl DrawerHeader {
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self(DialogHeader::new(id, title))
    }

    /// Smaller, secondary text below the title.
    #[must_use]
    pub fn subtitle(self, subtitle: impl Into<SharedString>) -> Self {
        Self(self.0.subtitle(subtitle))
    }

    /// Shows a close button, which calls `handler` with `false`: pass the
    /// drawer's own handler.
    #[must_use]
    pub fn on_open_change(self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        Self(self.0.on_open_change(handler))
    }

    /// Content before the title, such as a back button.
    #[must_use]
    pub fn start_content(self, content: impl IntoElement) -> Self {
        Self(self.0.start_content(content))
    }

    /// Content after the title, before the close button.
    #[must_use]
    pub fn end_content(self, content: impl IntoElement) -> Self {
        Self(self.0.end_content(content))
    }

    /// Which edges of the end slot reach into the padding. Defaults to
    /// both with a close button, else neither.
    #[must_use]
    pub fn end_content_edge_compensation(self, edges: EdgeCompensation) -> Self {
        Self(self.0.end_content_edge_compensation(edges))
    }

    /// A border along the header's bottom edge, as a
    /// [`DialogHeader`]'s.
    #[must_use]
    pub fn has_divider(self, has_divider: bool) -> Self {
        Self(self.0.has_divider(has_divider))
    }
}

impl RenderOnce for DrawerHeader {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drawer_builder() {
        let drawer = Drawer::new("d", "Details")
            .open(true)
            .on_open_change(|_, _, _| {})
            .side(DrawerSide::Start)
            .width(px(320.0))
            .full_width_on_mobile(true)
            .has_scrim(false)
            .purpose(DialogPurpose::Form)
            .padding(SpacingStep::S2)
            .child("Body");
        assert!(drawer.open && drawer.on_open_change.is_some());
        assert_eq!(drawer.label.as_ref(), "Details");
        assert_eq!(drawer.side, DrawerSide::Start);
        assert_eq!(drawer.width, Some(px(320.0)));
        assert!(drawer.full_width_on_mobile && !drawer.has_scrim);
        assert_eq!(drawer.purpose, DialogPurpose::Form);
        assert_eq!(drawer.padding, Some(SpacingStep::S2));
        assert_eq!(drawer.children.len(), 1);
        let drawer = Drawer::new("d", "Details");
        assert!(drawer.has_scrim && drawer.side == DrawerSide::End);
        assert_eq!(drawer.purpose, DialogPurpose::Info);
    }

    #[test]
    fn drawer_header_builder() {
        let header = DrawerHeader::new("h", "Title")
            .subtitle("Sub")
            .on_open_change(|_, _, _| {})
            .end_content("Act")
            .has_divider(true);
        assert_eq!(header.0.has_divider, Some(true));
    }
}
