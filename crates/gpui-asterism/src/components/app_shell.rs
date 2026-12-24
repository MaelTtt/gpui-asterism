//! Astryx's `AppShell`: the frame of an application, with navigation above
//! and beside its content.

use std::{cell::Cell, rc::Rc};

use asterism_tokens::{Component, TypeStyle};
use gpui::{
    AnyElement, App, ElementId, Empty, FocusHandle, InteractiveElement as _, IntoElement,
    KeyDownEvent, ParentElement, Pixels, Refineable as _, RenderOnce, Role, ScrollHandle,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window,
    base::{self, LayoutDirection},
    div, point,
    prelude::FluentBuilder as _,
    px,
};

use super::{
    AstryxValue as _, Layout, LayoutContent, LayoutHeader, LayoutPanel, MobileNavToggle,
    ScrollAxis, astryx_values,
    focus::ControlFocus,
    mobile_nav::ShellNav,
    scrollable_area::key_scroll,
    side_nav::{NavBackground, SideNavMode},
    tabs::advance,
    top_nav::{SideNavItems, TopNavMode},
};
use crate::{
    AsterismStyled as _,
    container::{self, Container, current_scoped, publish_scoped},
    i18n::translate,
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _},
};

/// How the navigation of an [`AppShell`] stands out from its content.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AppShellVariant {
    /// Everything on the page's background.
    Wash,
    /// Everything on the surface color.
    Surface,
    /// On the surface color, with lines between navigation and content.
    Section,
    /// Navigation on the page's background, around content on a surface
    /// whose corner between the two navigations is rounded.
    #[default]
    Elevated,
}

astryx_values!(AppShellVariant {
    Wash => "wash",
    Surface => "surface",
    Section => "section",
    Elevated => "elevated",
});

/// The window width under which an [`AppShell`] moves its side navigation
/// into a drawer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AppShellBreakpoint {
    /// 640 pixels.
    Sm,
    /// 768 pixels.
    #[default]
    Md,
    /// 1024 pixels.
    Lg,
    /// 1280 pixels.
    Xl,
    /// 1536 pixels.
    Xl2,
    /// Never.
    None,
}

astryx_values!(AppShellBreakpoint {
    Sm => "sm",
    Md => "md",
    Lg => "lg",
    Xl => "xl",
    Xl2 => "2xl",
    None => "none",
});

impl AppShellBreakpoint {
    /// Astryx's `DEFAULT_WIDTH_BREAKPOINTS`.
    fn width(self) -> Option<Pixels> {
        match self {
            Self::Sm => Some(px(640.0)),
            Self::Md => Some(px(768.0)),
            Self::Lg => Some(px(1024.0)),
            Self::Xl => Some(px(1280.0)),
            Self::Xl2 => Some(px(1536.0)),
            Self::None => None,
        }
    }
}

pub(super) type Builder = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;
type OpenChange = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

fn builder<E: IntoElement>(build: impl Fn(&mut Window, &mut App) -> E + 'static) -> Builder {
    Rc::new(move |window, cx| build(window, cx).into_any_element())
}

/// The frame of an application, as Astryx's `AppShell`: a banner and top
/// navigation across the top, side navigation beside the content, and the
/// content, which scrolls.
///
/// It fills its parent, typically the window. On a narrow window the
/// navigation becomes a bar across the top, whose button slides the rest in
/// over the content: the items of the top navigation, then those of the
/// side one.
///
/// ```no_run
/// # use gpui_asterism::*;
/// AppShell::new("app")
///     .top_nav(|_, _| TopNav::new("top").title("Harbor"))
///     .side_nav(|_, _| {
///         SideNav::new("nav").child(SideNavItem::new("home", "Home").selected(true))
///     })
///     .content_padding(16.0)
///     .child(Text::new("Welcome back."));
/// ```
#[derive(IntoElement)]
pub struct AppShell {
    id: ElementId,
    variant: AppShellVariant,
    banner: Option<AnyElement>,
    top_nav: Option<Builder>,
    side_nav: Option<Builder>,
    content_padding: f32,
    breakpoint: AppShellBreakpoint,
    has_mobile_nav: bool,
    has_mobile_nav_toggle: bool,
    mobile_nav: Option<AnyElement>,
    mobile_nav_open: Option<bool>,
    on_mobile_nav_open_change: Option<OpenChange>,
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl AppShell {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            variant: AppShellVariant::default(),
            banner: None,
            top_nav: None,
            side_nav: None,
            content_padding: 0.0,
            breakpoint: AppShellBreakpoint::default(),
            has_mobile_nav: true,
            has_mobile_nav_toggle: true,
            mobile_nav: None,
            mobile_nav_open: None,
            on_mobile_nav_open_change: None,
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    #[must_use]
    pub fn variant(mut self, variant: AppShellVariant) -> Self {
        self.variant = variant;
        self
    }

    /// An announcement for the whole application, above the top navigation.
    #[must_use]
    pub fn banner(mut self, banner: impl IntoElement) -> Self {
        self.banner = Some(banner.into_any_element());
        self
    }

    /// Builds the navigation across the top, typically a
    /// [`TopNav`](super::TopNav). It is a function because a narrow window
    /// shows its heading in a bar and its items in a drawer.
    #[must_use]
    pub fn top_nav<E: IntoElement>(
        mut self,
        top_nav: impl Fn(&mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.top_nav = Some(builder(top_nav));
        self
    }

    /// Builds the navigation beside the content, typically a
    /// [`SideNav`](super::SideNav). It is a function because a narrow window
    /// shows its header in a bar and its items in a drawer.
    #[must_use]
    pub fn side_nav<E: IntoElement>(
        mut self,
        side_nav: impl Fn(&mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.side_nav = Some(builder(side_nav));
        self
    }

    /// Padding around the content, in pixels; none by default.
    #[must_use]
    pub fn content_padding(mut self, padding: f32) -> Self {
        self.content_padding = padding;
        self
    }

    /// The window width under which navigation moves into a drawer, 768
    /// pixels by default.
    #[must_use]
    pub fn breakpoint(mut self, breakpoint: AppShellBreakpoint) -> Self {
        self.breakpoint = breakpoint;
        self
    }

    /// Whether a narrow window has the bar and the drawer, as by default.
    /// Without them it shows no side navigation.
    #[must_use]
    pub fn has_mobile_nav(mut self, has_mobile_nav: bool) -> Self {
        self.has_mobile_nav = has_mobile_nav;
        self
    }

    /// Whether the shell shows the bar with the button that opens the
    /// drawer, as by default. Without it, place a [`MobileNavToggle`].
    #[must_use]
    pub fn has_mobile_nav_toggle(mut self, has_toggle: bool) -> Self {
        self.has_mobile_nav_toggle = has_toggle;
        self
    }

    /// A [`MobileNav`](super::MobileNav) of your own in place of the side
    /// navigation's drawer. Leave out its `open`: the shell opens it.
    #[must_use]
    pub fn mobile_nav(mut self, mobile_nav: impl IntoElement) -> Self {
        self.mobile_nav = Some(mobile_nav.into_any_element());
        self
    }

    /// Controls whether the drawer is open; the shell keeps track by itself
    /// otherwise.
    #[must_use]
    pub fn mobile_nav_open(mut self, open: bool) -> Self {
        self.mobile_nav_open = Some(open);
        self
    }

    /// Called when the drawer opens or closes, or asks to while
    /// [`mobile_nav_open`](Self::mobile_nav_open) controls it.
    #[must_use]
    pub fn on_mobile_nav_open_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_mobile_nav_open_change = Some(Rc::new(handler));
        self
    }

    /// The drawer's state, for what is drawn in the shell.
    fn shell_nav(&self, narrow: bool, window: &mut Window, cx: &mut App) -> ShellNav {
        let state = window.use_keyed_state((self.id.clone(), "mobile-nav"), cx, |_, _| {
            (false, Rc::new(Cell::new(None)))
        });
        let (own_open, opened_from) = state.read(cx).clone();
        let controlled = self.mobile_nav_open;
        let on_change = self.on_mobile_nav_open_change.clone();
        ShellNav {
            is_mobile: narrow
                && self.has_mobile_nav
                && (self.top_nav.is_some() || self.side_nav.is_some()),
            has_toggle: self.has_mobile_nav_toggle,
            top_nav_drawer: Rc::default(),
            open: controlled.unwrap_or(own_open),
            set_open: Rc::new(move |open, window, cx| {
                if controlled.is_none() {
                    state.update(cx, |state, cx| {
                        state.0 = open;
                        cx.notify();
                    });
                }
                if let Some(on_change) = &on_change {
                    on_change(&open, window, cx);
                }
            }),
            opened_from,
        }
    }
}

/// The drawer of a narrow shell: its top navigation's, holding the side
/// one's items too, or the side navigation's own under a top bar that is no
/// [`TopNav`](super::TopNav).
#[derive(IntoElement)]
struct ShellDrawer {
    top_nav: Option<Builder>,
    side_nav: Option<Builder>,
}

impl RenderOnce for ShellDrawer {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let in_top_nav =
            current_scoped::<ShellNav>(cx).is_some_and(|shell| shell.top_nav_drawer.get());
        match (self.top_nav.filter(|_| in_top_nav), self.side_nav) {
            (Some(top_nav), side_nav) => {
                let top_nav = publish_scoped(TopNavMode::Drawer, top_nav(window, cx));
                publish_scoped(SideNavItems(side_nav), top_nav)
            }
            (None, Some(side_nav)) => publish_scoped(SideNavMode::Drawer, side_nav(window, cx)),
            (None, None) => Empty.into_any_element(),
        }
    }
}

/// The content's focus and scroll position, across frames.
struct MainState {
    handle: FocusHandle,
    scroll: ScrollHandle,
    focus: Rc<MainFocus>,
}

/// How focus came to the content, which shows it only when Tab moved it
/// there, as Astryx's `isTabFocus`.
#[derive(Default)]
struct MainFocus {
    focused: Cell<bool>,
    ring: Cell<bool>,
    /// The skip link is moving focus there.
    skipping: Cell<bool>,
}

impl MainFocus {
    /// Whether the outline shows, given whether the content has focus now.
    fn shows_ring(&self, focused: bool, by_keyboard: bool) -> bool {
        let skipping = self.skipping.take();
        if self.focused.replace(focused) != focused {
            self.ring.set(focused && by_keyboard && !skipping);
        }
        self.ring.get()
    }
}

/// The link that moves focus past the navigation to the content, first in
/// the tab order and drawn only while it has focus.
fn skip_link(
    id: ElementId,
    main: Rc<MainState>,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement + use<> {
    let focus = ControlFocus::new(&id, false, window, cx);
    let shown = focus.handle.is_focused(window);
    let label = translate(cx, "@astryx.appShell.skipToContent", &[]);
    let rtl = LayoutDirection::global(cx).is_rtl();
    let theme = cx.theme();
    let t = cx.tokens();
    let inset = px(if shown { t.space.s2 } else { 0.0 });
    let type_style = TypeStyle {
        weight: t.font.weight.semibold,
        ..t.text.body
    };
    base::Button::new(id)
        .role(Role::Link)
        .track_focus(&focus.handle)
        // Painted over the shell, so after it, but ahead of it for Tab.
        .tab_index(-1)
        .accessibility_label(label.clone())
        .on_click(move |_, window, cx| {
            main.focus.skipping.set(true);
            window.focus(&main.handle, cx);
        })
        .absolute()
        .top(inset)
        .map(|this| {
            if rtl {
                this.right(inset)
            } else {
                this.left(inset)
            }
        })
        .map(|this| {
            if !shown {
                return this.size(px(1.0)).overflow_hidden();
            }
            let font = theme.body_font();
            let text = advance(&label, font, type_style, type_style.weight, window);
            this.w(px(text + 2.0 * t.space.s4))
                .whitespace_nowrap()
                .py(px(t.space.s2))
                .px(px(t.space.s4))
                .bg(t.color.background_surface.hsla())
                .text_color(t.color.text_accent.hsla())
                .font_stack(font)
                .type_style(&type_style)
                .cursor_pointer()
                .child(label)
                .children(focus.ring(&t, t.focus.outline_color, 0.0, 0.0))
        })
}

/// Scrolls the content by an arrow, Page, Home, End or Space key, and
/// returns whether `event` is one.
fn scroll_by_key(scroll: &ScrollHandle, event: &KeyDownEvent) -> bool {
    let modifiers = event.keystroke.modifiers;
    if modifiers.control || modifiers.alt || modifiers.platform {
        return false;
    }
    let page = scroll.bounds().size;
    let next = key_scroll(
        &event.keystroke.key,
        modifiers.shift,
        scroll.offset(),
        scroll.max_offset(),
        point(page.width, page.height),
        ScrollAxis::Block,
    );
    if let Some(offset) = next {
        scroll.set_offset(offset);
    }
    next.is_some()
}

impl ParentElement for AppShell {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for AppShell {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for AppShell {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let variant = self.variant;
        let props = [("variant", variant.astryx_name())];
        let base = cx.tokens();
        let shell = scoped_tokens(&base, Component::AppShell, &props, cx);
        let t = shell.clone().unwrap_or(base);
        let header_scope = scoped_tokens(&t, Component::AppShellHeader, &props, cx);
        let panel_scope = scoped_tokens(&t, Component::AppShellSidenav, &props, cx);
        let body = t.color.background_body.hsla();
        let surface = t.color.background_surface.hsla();
        let (background, nav, main) = match variant {
            AppShellVariant::Wash => (body, Some(body), Some(body)),
            AppShellVariant::Surface => (surface, Some(surface), Some(surface)),
            // The regions show the shell's own background.
            AppShellVariant::Section => (surface, None, None),
            AppShellVariant::Elevated => (body, Some(body), Some(surface)),
        };
        let dividers = variant == AppShellVariant::Section;

        let narrow = self
            .breakpoint
            .width()
            .is_some_and(|width| window.viewport_size().width < width);
        let shell_nav = self.shell_nav(narrow, window, cx);
        let main_state = window.use_keyed_state((self.id.clone(), "main-state"), cx, |_, cx| {
            Rc::new(MainState {
                handle: cx.focus_handle(),
                scroll: ScrollHandle::new(),
                focus: Rc::default(),
            })
        });
        let main_state = main_state.read(cx).clone();
        let scroll = main_state.scroll.clone();
        let main_focus = ControlFocus {
            visible: main_state.focus.shows_ring(
                main_state.handle.is_focused(window),
                window.last_input_was_keyboard(),
            ),
            handle: main_state.handle.clone(),
        };
        let skip_link = skip_link(
            (self.id.clone(), "skip-link").into(),
            main_state,
            window,
            cx,
        );
        let has_top_nav = self.top_nav.is_some();
        let raised = variant == AppShellVariant::Elevated
            && has_top_nav
            && self.side_nav.is_some()
            && !narrow;

        let has_header = self.banner.is_some() || has_top_nav;
        // The app's own drawer leaves the top navigation whole.
        let top_nav_mode =
            (shell_nav.is_mobile && self.mobile_nav.is_none()).then(|| TopNavMode::Bar {
                side_nav: self.side_nav.is_some() && self.has_mobile_nav_toggle,
            });
        let top_nav = self.top_nav.as_ref().map(|top_nav| {
            let top_nav = top_nav(window, cx);
            match top_nav_mode {
                Some(mode) => publish_scoped(mode, top_nav),
                None => top_nav,
            }
        });
        let header = has_header.then(|| {
            let banner = self
                .banner
                .map(|banner| div().flex_none().when_some(nav, Styled::bg).child(banner));
            let header = div()
                .id((self.id.clone(), "header"))
                .role(Role::Banner)
                .flex_none()
                .when_some(nav, Styled::bg)
                .child(
                    LayoutHeader::new()
                        .padding(0.0)
                        .has_divider(dividers && has_top_nav)
                        .children(banner)
                        .children(top_nav),
                );
            scope(header_scope.clone(), header)
        });
        let in_bar = shell_nav.is_mobile && self.has_mobile_nav_toggle && !has_top_nav;
        let top_bar = self.side_nav.as_ref().filter(|_| in_bar).map(|side_nav| {
            let side_nav = publish_scoped(SideNavMode::TopBar, side_nav(window, cx));
            let bar = div()
                .id((self.id.clone(), "mobile-navigation"))
                .role(Role::Navigation)
                .aria_label(translate(cx, "@astryx.appShell.mobileNavigation", &[]))
                .flex()
                .items_center()
                .h(px(t.space.s12))
                .px(px(t.space.s2))
                .child(side_nav)
                .child(MobileNavToggle::new((self.id.clone(), "mobile-toggle")));
            let bar = div()
                .id((self.id.clone(), "mobile-bar"))
                // Under a banner the header is the landmark already.
                .when(!has_header, |this| this.role(Role::Banner))
                .flex_none()
                .when_some(nav, Styled::bg)
                .child(
                    LayoutHeader::new()
                        .padding(0.0)
                        .has_divider(dividers)
                        .child(bar),
                );
            scope(header_scope, bar)
        });
        let drawer = shell_nav.is_mobile.then(|| {
            self.mobile_nav.unwrap_or_else(|| {
                ShellDrawer {
                    top_nav: self.top_nav,
                    side_nav: self.side_nav.clone(),
                }
                .into_any_element()
            })
        });
        let panel = self.side_nav.filter(|_| !narrow).map(|side_nav| {
            let side_nav = side_nav(window, cx);
            let panel = div()
                .flex()
                .flex_none()
                .min_h_0()
                .when_some(nav, Styled::bg)
                .child(
                    LayoutPanel::new()
                        .id((self.id.clone(), "side-nav"))
                        .padding(0.0)
                        .has_divider(dividers)
                        .child(match nav {
                            Some(nav) => publish_scoped(NavBackground(nav), side_nav),
                            None => side_nav,
                        }),
                );
            scope(panel_scope, panel)
        });
        let content = div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .map(|this| {
                if raised {
                    this.child(
                        div()
                            .absolute()
                            .inset_0()
                            .bg(surface)
                            .rounded_tl(px(t.radius.page)),
                    )
                } else {
                    this.when_some(main, Styled::bg)
                }
            })
            .on_key_down({
                let (handle, scroll) = (main_focus.handle.clone(), scroll.clone());
                move |event: &KeyDownEvent, window, cx| {
                    // The keys of a control inside are its own.
                    if handle.is_focused(window) && scroll_by_key(&scroll, event) {
                        cx.stop_propagation();
                        window.refresh();
                    }
                }
            })
            .child(
                LayoutContent::new()
                    .id((self.id.clone(), "main"))
                    .role(Role::Main)
                    .track_scroll(&scroll)
                    .focus_handle(main_focus.handle.clone())
                    .padding(self.content_padding)
                    .children(self.children),
            )
            .children(
                main_focus
                    .inset_ring(&t, t.focus.outline_color, 0.0)
                    .map(|ring| ring.when(raised, |ring| ring.rounded_tl(px(t.radius.page)))),
            );
        let has_top = header.is_some() || top_bar.is_some();
        let layout = Layout::new()
            .padding(0.0)
            .when(has_top, |layout| {
                layout.header(
                    div()
                        .flex()
                        .flex_col()
                        .flex_none()
                        .children(header)
                        .children(top_bar),
                )
            })
            .when_some(panel, Layout::start)
            .content(content);
        let style = self.style;
        let root = div()
            .id(self.id)
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .overflow_hidden()
            .bg(background)
            // Keeps the skip link's place in the tab order within the shell.
            .tab_group()
            // Nothing a container around the shell publishes reaches into it.
            .child(container::publish(Container::default(), layout))
            .child(skip_link)
            // After the bar, which says whose drawer it is.
            .children(drawer)
            .map(|mut this| {
                this.style().refine(&style);
                this
            });
        scope(shell, publish_scoped(shell_nav, root))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder_sets_each_option() {
        let shell = AppShell::new("app");
        assert_eq!(shell.variant, AppShellVariant::Elevated);
        assert_eq!(shell.breakpoint.width(), Some(px(768.0)));
        assert!(shell.banner.is_none() && shell.top_nav.is_none() && shell.side_nav.is_none());
        assert!(shell.has_mobile_nav && shell.has_mobile_nav_toggle);
        let shell = shell
            .variant(AppShellVariant::Section)
            .banner("Maintenance tonight")
            .top_nav(|_, _| "Top")
            .side_nav(|_, _| "Side")
            .content_padding(16.0)
            .breakpoint(AppShellBreakpoint::None)
            .has_mobile_nav(false)
            .has_mobile_nav_toggle(false)
            .mobile_nav("Drawer")
            .mobile_nav_open(true)
            .on_mobile_nav_open_change(|_, _, _| {})
            .child("Content");
        assert_eq!(shell.variant, AppShellVariant::Section);
        assert!(shell.banner.is_some() && shell.top_nav.is_some() && shell.side_nav.is_some());
        assert!((shell.content_padding - 16.0).abs() < f32::EPSILON);
        assert_eq!(shell.breakpoint.width(), None);
        assert!(!shell.has_mobile_nav && !shell.has_mobile_nav_toggle);
        assert!(shell.mobile_nav.is_some() && shell.on_mobile_nav_open_change.is_some());
        assert_eq!(shell.mobile_nav_open, Some(true));
        assert_eq!(shell.children.len(), 1);
    }
}
