//! Astryx's `MobileNav`: navigation that slides in over a narrow window.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
};

use asterism_tokens::Component;
use gpui::{
    AnyElement, App, ElementId, FocusHandle, InteractiveElement as _, IntoElement, ParentElement,
    Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
    anchored,
    base::{
        LayoutDirection, layer_priority,
        motion::{self, Transition},
    },
    deferred, point,
    prelude::FluentBuilder as _,
    px,
};

use crate::mirror::{div, layered};

use super::{
    AstryxValue as _, Button, ButtonVariant, Heading, astryx_values,
    dialog::dialog_layer,
    icon::{Glyph, current_color_icon},
    modal::{Backdrop, WindowEscape, track_focus},
    scroll_chain::{ContainScroll as _, scroll_handle},
};
use crate::{
    AsterismStyled as _,
    container::{self, Container, current_scoped},
    fade,
    i18n::translate,
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _},
};

/// Astryx's default `width`, in pixels (`MobileNav.tsx`).
const DEFAULT_WIDTH: f32 = 320.0;
/// The share of the window it covers at most, which leaves a strip of the
/// page to press to close it (`dynamicStyles.width` in `MobileNav.tsx`).
const MAX_WINDOW_SHARE: f32 = 0.85;

/// Paints over the page, under its popovers.
const PRIORITY: usize = 10;

/// The edge a [`MobileNav`] slides in from. `Start` and `End` are the inline
/// edges, mirrored in a right-to-left layout.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MobileNavSide {
    Start,
    End,
    /// The edge nearer to the press that opened it; the end edge when it was
    /// opened from the keyboard.
    #[default]
    Auto,
}

astryx_values!(MobileNavSide { Start => "start", End => "end", Auto => "auto" });

type OpenChange = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

enum Header {
    Title(SharedString),
    Element(AnyElement),
}

/// Navigation for a narrow window, as Astryx's `MobileNav`: a full-height
/// drawer over the page, with a header, a close button and what a
/// [`SideNav`](super::SideNav) would hold.
///
/// It is controlled: it shows while [`open`](Self::open) says so, and
/// [`on_open_change`](Self::on_open_change) reports `false` when the user
/// closes it with its button, Escape or a press on the page. Focus stays
/// inside until then, and goes back to what had it.
///
/// ```no_run
/// # use gpui_asterism::*;
/// MobileNav::new("menu")
///     .open(true)
///     .on_open_change(|open, _, _| println!("open: {open}"))
///     .title("Workspace")
///     .child(SideNavItem::new("home", "Home").selected(true));
/// ```
#[derive(IntoElement)]
pub struct MobileNav {
    id: ElementId,
    open: Option<bool>,
    on_open_change: Option<OpenChange>,
    header: Option<Header>,
    width: Pixels,
    side: MobileNavSide,
    label: Option<SharedString>,
    children: Vec<AnyElement>,
}

impl MobileNav {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            open: None,
            on_open_change: None,
            header: None,
            width: px(DEFAULT_WIDTH),
            side: MobileNavSide::default(),
            label: None,
            children: Vec::new(),
        }
    }

    /// Shows the navigation while `open`. Left out inside an
    /// [`AppShell`](super::AppShell), the shell opens and closes it.
    #[must_use]
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    /// Called with `false` when the user asks to close it, by reference so
    /// `cx.listener` fits.
    #[must_use]
    pub fn on_open_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }

    /// A heading beside the close button, which also names the navigation.
    #[must_use]
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.header = Some(Header::Title(title.into()));
        self
    }

    /// Content beside the close button, in place of a
    /// [`title`](Self::title): a [`SideNavHeading`](super::SideNavHeading),
    /// a logo or a search field.
    #[must_use]
    pub fn header(mut self, header: impl IntoElement) -> Self {
        self.header = Some(Header::Element(header.into_any_element()));
        self
    }

    /// The width, 320 pixels by default and at most 85% of the window's.
    #[must_use]
    pub fn width(mut self, width: impl Into<Pixels>) -> Self {
        self.width = width.into();
        self
    }

    /// The edge it slides in from.
    #[must_use]
    pub fn side(mut self, side: MobileNavSide) -> Self {
        self.side = side;
        self
    }

    /// Its name for assistive technology, over the title's.
    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
}

impl ParentElement for MobileNav {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

/// The mobile navigation of the [`AppShell`](super::AppShell) around a
/// component, as Astryx's `AppShellMobileContext`.
#[derive(Clone)]
pub(super) struct ShellNav {
    /// Whether the window is narrow enough for it.
    pub is_mobile: bool,
    /// Whether the shell shows its own toggle for it.
    pub has_toggle: bool,
    /// Set by a [`TopNav`](super::TopNav) in the shell's bar, which then
    /// draws the drawer too.
    pub top_nav_drawer: Rc<Cell<bool>>,
    pub open: bool,
    pub set_open: Rc<dyn Fn(bool, &mut Window, &mut App)>,
    /// Where across the window the toggle that opened it was pressed.
    pub opened_from: Rc<Cell<Option<Pixels>>>,
}

/// The button that opens an [`AppShell`](super::AppShell)'s mobile
/// navigation, as Astryx's `MobileNavToggle`. The shell shows one by itself;
/// place your own anywhere inside it. It draws nothing outside a shell, or
/// while the window is wide enough for the shell's own navigation.
///
/// ```no_run
/// # use gpui_asterism::*;
/// HStack::new()
///     .child(MobileNavToggle::new("menu"))
///     .child(Heading::new(1, "Reports"));
/// ```
#[derive(IntoElement)]
pub struct MobileNavToggle {
    id: ElementId,
    label: Option<SharedString>,
    icon: Option<AnyElement>,
}

impl MobileNavToggle {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: None,
            icon: None,
        }
    }

    /// Its accessible name, over the translated "Open navigation".
    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// An icon in place of the three lines.
    #[must_use]
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }
}

impl RenderOnce for MobileNavToggle {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Some(shell) = current_scoped::<ShellNav>(cx).filter(|shell| shell.is_mobile) else {
            return div().into_any_element();
        };
        let label = self
            .label
            .unwrap_or_else(|| translate(cx, "@astryx.mobileNav.toggle.open", &[]));
        let icon = self.icon.unwrap_or_else(|| {
            current_color_icon(
                Glyph::Menu.of(cx.theme().astryx().icons),
                f32::from(window.rem_size()),
                0.0,
            )
            .into_any_element()
        });
        Button::new(self.id, label)
            .variant(ButtonVariant::Ghost)
            .icon_only(true)
            .icon(icon)
            .on_click(move |event, window, cx| {
                shell.opened_from.set(Some(event.position().x));
                (shell.set_open)(!shell.open, window, cx);
            })
            .into_any_element()
    }
}

/// What the navigation remembers between frames.
#[derive(Default)]
struct NavState {
    was_open: Cell<bool>,
    /// What had focus when it opened, focused again as it closes.
    opener: RefCell<Option<FocusHandle>>,
    /// Whether it rests on the start edge, which it also slides back out to.
    at_start: Cell<bool>,
    escape: WindowEscape,
}

/// Whether `side` is the start edge, for navigation that a control at
/// `from`, if one is known, opens now.
fn opens_at_start(side: MobileNavSide, from: Option<Pixels>, rtl: bool, window: &Window) -> bool {
    match side {
        MobileNavSide::Start => true,
        MobileNavSide::End => false,
        MobileNavSide::Auto => {
            let half = window.viewport_size().width / 2.0;
            from.is_some_and(|x| if rtl { x > half } else { x < half })
        }
    }
}

impl RenderOnce for MobileNav {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let shell = current_scoped::<ShellNav>(cx);
        let open = self
            .open
            .unwrap_or_else(|| shell.as_ref().is_some_and(|shell| shell.open));
        let part = |name: &'static str| {
            ElementId::NamedChild(Arc::new(self.id.clone()), SharedString::from(name))
        };
        let focus = window
            .use_keyed_state(part("focus"), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        let state = window
            .use_keyed_state(part("state"), cx, |_, _| Rc::new(NavState::default()))
            .read(cx)
            .clone();
        let rtl = LayoutDirection::global(cx).is_rtl();
        let was_open = state.was_open.replace(open);
        if open && (!was_open || self.side != MobileNavSide::Auto) {
            // A press on a control focuses it; opened with nothing focused,
            // the pointer says nothing of where from.
            let from = shell
                .as_ref()
                .and_then(|shell| shell.opened_from.take())
                .or_else(|| {
                    window.focused(cx)?;
                    (!window.last_input_was_keyboard()).then(|| window.mouse_position().x)
                });
            state
                .at_start
                .set(opens_at_start(self.side, from, rtl, window));
        }
        if open && !was_open {
            *state.opener.borrow_mut() = window.focused(cx);
            let focus = focus.clone();
            window.defer(cx, move |window, cx| window.focus(&focus, cx));
        }
        let opener = state.opener.borrow().clone().filter(|_| open);
        let inside = track_focus(&self.id, &focus, opener, window, cx);
        if !open && was_open {
            state.escape.release();
            let opener = state.opener.borrow_mut().take();
            if let Some(opener) = opener.filter(|_| inside) {
                window.defer(cx, move |window, cx| window.focus(&opener, cx));
            }
        }

        let progress = {
            let t = cx.tokens();
            let (duration, ease) = (t.motion.duration.medium, t.motion.ease.standard);
            motion::transition(
                part("slide"),
                f32::from(u8::from(open)),
                Transition::new(duration).ease(move |p| ease.ease(p)),
                window,
                cx,
            )
        };
        if !open && progress <= 0.0 {
            return div().into_any_element();
        }

        let at_start = state.at_start.get();
        let side = if at_start {
            MobileNavSide::Start
        } else {
            MobileNavSide::End
        };
        let props = [("side", side.astryx_name())];
        let base = cx.tokens();
        let overlay_scope = scoped_tokens(&base, Component::MobileNav, &props, cx);
        let overlay = overlay_scope.clone().unwrap_or(base);
        let drawer_scope = scoped_tokens(&overlay, Component::MobileNavDrawer, &props, cx);
        let t = drawer_scope.clone().unwrap_or_else(|| overlay.clone());

        let label = self.label.unwrap_or_else(|| match &self.header {
            Some(Header::Title(title)) => title.clone(),
            _ => translate(cx, "@astryx.mobileNav.navigation", &[]),
        });
        let handler = self.on_open_change;
        let report = move |open: bool, window: &mut Window, cx: &mut App| {
            if let Some(handler) = &handler {
                handler(&open, window, cx);
            } else if let Some(shell) = &shell {
                (shell.set_open)(open, window, cx);
            }
        };
        let close = Button::new(
            part("close"),
            translate(cx, "@astryx.mobileNav.closeNavigation", &[]),
        )
        .variant(ButtonVariant::Ghost)
        .icon_only(true)
        // Astryx's `sm` icon in a medium button (`iconSizeByButtonSize`).
        .icon(current_color_icon(
            Glyph::Close.of(cx.theme().astryx().icons),
            f32::from(window.rem_size()),
            0.0,
        ))
        .on_click({
            let report = report.clone();
            move |_, window, cx| report(false, window, cx)
        });

        let viewport = window.viewport_size();
        let width = self.width.min(viewport.width * MAX_WINDOW_SHARE);
        let border = super::snap_border_width(t.size.border_width, window.scale_factor());
        let border_color = t.color.border.hsla();
        let surface = t.color.background_surface;
        let header = div()
            .flex()
            .flex_none()
            .items_center()
            .map(|this| match &self.header {
                Some(_) => this.justify_between(),
                None => this.justify_end(),
            })
            .min_h(px(t.space.s12))
            .px(px(t.space.s2))
            .border_b(px(border))
            .border_color(border_color)
            .when_some(self.header, |this, header| match header {
                Header::Title(title) => this.child(
                    div()
                        .min_w_0()
                        .ml(px(t.space.s1))
                        .child(Heading::new(2, title)),
                ),
                Header::Element(element) => this.child(element),
            })
            .child(close);
        let content_id = part("content");
        let scroll = scroll_handle(&content_id, window, cx);
        let content = div()
            .id(content_id)
            .role(Role::Navigation)
            .aria_label(label.clone())
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&scroll)
            .contain_scroll(&scroll)
            .p(px(t.space.s2))
            .children(self.children)
            .show_scrollbar(&scroll);
        // Nothing a container around the navigation publishes reaches it.
        let inner = container::publish(
            Container::default(),
            div()
                .flex()
                .flex_col()
                .size_full()
                .child(header)
                .child(content),
        );
        let on_right = at_start == rtl;
        // Off the window by its own width when closed, as Astryx's
        // `translateX(100%)`.
        let offset = -(width * (1.0 - progress));
        let panel = div()
            .id(part("panel"))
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
                if at_start {
                    this.border_r(px(border))
                } else {
                    this.border_l(px(border))
                }
            })
            .border_color(border_color)
            .overflow_hidden()
            .bg(surface.hsla())
            .text_color(t.color.text_primary.hsla())
            .font_stack(cx.theme().body_font())
            .type_style(&t.text.body)
            .occlude()
            .child(fade::publish_backdrop(surface, inner, cx));
        let panel = layered(scope(overlay_scope, scope(drawer_scope, panel)));
        let scrim = div()
            .absolute()
            .inset_0()
            .bg(overlay.color.overlay.hsla())
            .when(progress < 1.0, |this| this.opacity(progress));

        if open {
            let closes = report.clone();
            state.escape.update(
                Some(Rc::new(move |open: &bool, window, cx| {
                    closes(*open, window, cx);
                })),
                true,
            );
            state.escape.take(&focus, window, cx);
            let dismiss = report.clone();
            let scrim = Backdrop::new(scrim, move |window, cx| dismiss(false, window, cx));
            return gpui::base::Dialog::new(cx)
                .close_on_backdrop_press(false)
                .accessibility_label(label)
                .layer(dialog_layer(), true)
                .focus_handle(focus)
                .open(true)
                // Enter goes on to the focused control.
                .on_ok(|_, _, cx| {
                    cx.propagate();
                    false
                })
                .on_open_change(move |open, _, window, cx| report(open, window, cx))
                .backdrop(scrim)
                .popup(panel)
                .into_any_element();
        }

        // Sliding out: drawn over the page without holding it.
        deferred(
            anchored().position(point(px(0.0), px(0.0))).child(
                // The panel is already on its side of the window.
                gpui::div()
                    .relative()
                    .w(viewport.width)
                    .h(viewport.height)
                    .child(scrim)
                    .child(panel),
            ),
        )
        .with_priority(layer_priority(PRIORITY))
        .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder_sets_each_option() {
        let nav = MobileNav::new("menu");
        assert!(nav.open.is_none() && nav.header.is_none() && nav.label.is_none());
        assert_eq!(nav.width, px(320.0));
        assert_eq!(nav.side, MobileNavSide::Auto);
        let nav = nav
            .open(true)
            .on_open_change(|_, _, _| {})
            .title("Workspace")
            .width(px(280.0))
            .side(MobileNavSide::Start)
            .label("Main")
            .child("Home");
        assert!(nav.open == Some(true) && nav.on_open_change.is_some());
        assert!(matches!(&nav.header, Some(Header::Title(title)) if title == "Workspace"));
        assert_eq!(nav.width, px(280.0));
        assert_eq!(nav.side, MobileNavSide::Start);
        assert_eq!(nav.label.as_deref(), Some("Main"));
        assert_eq!(nav.children.len(), 1);
        let nav = nav.header("Logo");
        assert!(matches!(nav.header, Some(Header::Element(_))));
    }
}
