//! Astryx's `TopNav` family: [`TopNav`], [`TopNavHeading`] and
//! [`TopNavItem`].

use std::{
    any::Any,
    cell::{Cell, RefCell},
    rc::Rc,
};

use asterism_tokens::{Component, Property, Tokens, TypeStyle};
use gpui::{
    Anchor, AnyElement, App, AvailableSpace, Bounds, ClickEvent, CursorStyle, Element, ElementId,
    Entity, FlexWrap, FocusHandle, GlobalElementId, InspectorElementId, InteractiveElement,
    IntoElement, LayoutId, ParentElement, Pixels, Point, Refineable as _, RenderOnce, Role,
    SharedString, Size, StatefulInteractiveElement, Style, StyleRefinement, Styled, Window,
    base::{A11yDisabledExt as _, LayoutDirection, Popover, TestSupportExt as _, actions::Confirm},
    canvas,
    prelude::FluentBuilder as _,
    px, relative, size,
};

use crate::{
    aria::Aria as _,
    mirror::{self, Div, div, on_layer},
};
use gpui::accesskit::AriaCurrent;

use super::{
    Divider, ElementSize, Link, MobileNavToggle, NavIcon, PopoverAlignment, PopoverPlacement, Text,
    TextColor, TextSize, TextWeight, ThemedBox,
    app_shell::Builder,
    drop_shadows,
    focus::{ControlFocus, INERT, stands_alone},
    href::{MiddleClick as _, is_safe_url, open_href},
    icon::{Glyph, current_color_icon},
    menu_hover::MenuHover,
    mobile_nav::{MobileNav, ShellNav},
    nav_heading_menu::CloseHeadingMenu,
    padding_box,
    popover::{FOCUS_IN_FRAMES, Layer, Placed, focus_first_tab_stop, place, resolve},
    side_nav::{SideNavMode, close_drawer_after},
    tooltip::entrance,
    truncate::truncated_line,
    wrapped_text::wrapped_text,
};
use crate::{
    AsterismStyled as _,
    aria::read_id,
    container::{AlignsEdges, current_scoped, publish_scoped},
    fade,
    i18n::translate,
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _, shadows},
};

/// How far a heading's menu reaches past the heading on each side, which it
/// covers (`styles.popoverOverlap` in `TopNavHeading.tsx`).
const MENU_OVERLAP: f32 = 8.0;
/// Astryx's default `Icon` size (`md`), in rem.
const ICON_SIZE: f32 = 1.25;
/// The share of the free width a bar's center takes before its sides
/// (`styles.centerContent` in `TopNav.tsx`).
const CENTER_GROW: f32 = 1000.0;

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// How a [`TopNav`] draws in an [`AppShell`](super::AppShell) on a narrow
/// window, as Astryx's `TopNavRenderContext`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TopNavMode {
    /// Its heading and end content, with the button that opens the rest.
    Bar {
        /// Whether the drawer also holds a side navigation's items.
        side_nav: bool,
    },
    /// Its items, in a [`MobileNav`] under its heading.
    Drawer,
}

/// The side navigation whose items a [`TopNav`]'s drawer shows after its
/// own, as Astryx's `TopNavMobileContentContext`.
#[derive(Clone)]
pub(super) struct SideNavItems(pub Option<Builder>);

/// Where in a [`TopNav`]'s bar its content sits, as Astryx's
/// `TopNavSlotContext`, for the menus that open from it.
#[derive(Clone)]
pub(super) struct NavSlot {
    /// The side of the bar, which a menu lines up with.
    pub(super) alignment: PopoverAlignment,
    /// Where the bar was last drawn.
    pub(super) bar: Rc<Cell<Option<Bounds<Pixels>>>>,
}

impl NavSlot {
    fn publish(
        bar: &Rc<Cell<Option<Bounds<Pixels>>>>,
        alignment: PopoverAlignment,
        content: Vec<AnyElement>,
    ) -> impl Iterator<Item = AnyElement> {
        let slot = Self {
            alignment,
            bar: bar.clone(),
        };
        content
            .into_iter()
            .map(move |content| publish_scoped(slot.clone(), content))
    }
}

enum Heading {
    Title(SharedString),
    Element(AnyElement),
}

impl Heading {
    fn draw(self, window: &mut Window, cx: &mut App) -> AnyElement {
        match self {
            Self::Title(title) => wrapped_text(title).read(window, cx).into_any_element(),
            Self::Element(element) => element,
        }
    }
}

// =============================================================================
// TopNav
// =============================================================================

/// A bar of navigation across the top of an application, as Astryx's
/// `TopNav`: a heading and navigation items at the start, optional content
/// at the bar's middle, and controls at the end. What does not fit on one
/// line wraps to the next.
///
/// In a narrow [`AppShell`](super::AppShell) it keeps its heading and end
/// content, and a button slides its items in over the page.
///
/// ```no_run
/// # use gpui_asterism::*;
/// TopNav::new("nav")
///     .heading(TopNavHeading::new("app").heading("Harbor"))
///     .child(TopNavItem::new("home", "Home").selected(true))
///     .child(TopNavItem::new("ships", "Ships"))
///     .end_content(Button::new("sign-in", "Sign in"));
/// ```
#[derive(IntoElement)]
pub struct TopNav {
    id: ElementId,
    heading: Option<Heading>,
    start_content: Vec<AnyElement>,
    center_content: Vec<AnyElement>,
    end_content: Vec<AnyElement>,
    label: Option<SharedString>,
    style: StyleRefinement,
}

impl TopNav {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            heading: None,
            start_content: Vec::new(),
            center_content: Vec::new(),
            end_content: Vec::new(),
            label: None,
            style: StyleRefinement::default(),
        }
    }

    /// What starts the bar, typically a [`TopNavHeading`].
    #[must_use]
    pub fn heading(mut self, heading: impl IntoElement) -> Self {
        self.heading = Some(Heading::Element(heading.into_any_element()));
        self
    }

    /// Plain text in place of a [`heading`](Self::heading), cut to one line
    /// in a narrow shell's bar.
    #[must_use]
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.heading = Some(Heading::Title(title.into()));
        self
    }

    /// Adds content at the bar's middle: tabs, a search field or the main
    /// navigation. It leaves the middle where its sides leave it no room.
    #[must_use]
    pub fn center_content(mut self, content: impl IntoElement) -> Self {
        self.center_content.push(content.into_any_element());
        self
    }

    /// Adds content at the bar's end: a search button or the user's account.
    #[must_use]
    pub fn end_content(mut self, content: impl IntoElement) -> Self {
        self.end_content.push(content.into_any_element());
        self
    }

    /// Its name for assistive technology, over the translated "Top
    /// navigation".
    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
}

/// The navigation items, after the heading: Astryx's `startContent`, or its
/// `children`.
impl ParentElement for TopNav {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.start_content.extend(elements);
    }
}

impl Styled for TopNav {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl TopNav {
    /// A narrow shell's bar.
    fn mobile_bar(
        self,
        side_nav: bool,
        landmark: SharedString,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let base = cx.tokens();
        let scoped = scoped_tokens(&base, Component::TopNav, &[("mode", "mobile-bar")], cx);
        let t = scoped.clone().unwrap_or(base);
        let shell = current_scoped::<ShellNav>(cx);
        if let Some(shell) = &shell {
            shell.top_nav_drawer.set(true);
        }
        let in_drawer =
            side_nav || !self.start_content.is_empty() || !self.center_content.is_empty();
        let toggle = (in_drawer && shell.is_some_and(|shell| shell.has_toggle))
            .then(|| MobileNavToggle::new((self.id.clone(), "mobile-toggle")));
        let heading = self.heading.map(|heading| {
            div().flex().items_center().min_w_0().child(match heading {
                Heading::Title(title) => div()
                    .min_w_0()
                    .overflow_hidden()
                    .child(truncated_line(title).own_direction().read(window, cx))
                    .into_any_element(),
                Heading::Element(element) => element,
            })
        });
        let end = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(t.space.s1))
            .ml_auto()
            .max_w_full()
            .children(self.end_content)
            .children(toggle);
        let mut bar = div()
            .id(self.id)
            .test_support()
            .role(Role::Navigation)
            .aria_label(landmark)
            .flex()
            .items_center()
            .w_full()
            .p(px(t.space.s2))
            .children(heading)
            .child(end);
        bar.style().refine(&self.style);
        scope(scoped, bar)
    }

    /// What a narrow shell's bar leaves out, over the page.
    fn drawer(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let has_items = !self.start_content.is_empty() || !self.center_content.is_empty();
        let side_nav = current_scoped::<SideNavItems>(cx)
            .and_then(|items| items.0)
            .map(|side_nav| publish_scoped(SideNavMode::DrawerContent, side_nav(window, cx)));
        if !has_items && side_nav.is_none() {
            return div().into_any_element();
        }
        let t = cx.tokens();
        let items = has_items.then(|| {
            div()
                .flex()
                .flex_col()
                .gap(px(t.space.s0_5))
                .children(self.start_content)
                .children(self.center_content)
        });
        let divider =
            (has_items && side_nav.is_some()).then(|| Divider::horizontal().my(px(t.space.s2)));
        MobileNav::new(self.id)
            .map(|nav| match self.heading {
                Some(Heading::Title(title)) => nav.title(title),
                Some(Heading::Element(heading)) => nav.header(heading),
                None => nav,
            })
            .children(items)
            .children(divider)
            .children(side_nav)
            .into_any_element()
    }
}

impl RenderOnce for TopNav {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let landmark = self
            .label
            .clone()
            .unwrap_or_else(|| translate(cx, "@astryx.topNav.landmarkLabel", &[]));
        match current_scoped::<TopNavMode>(cx) {
            Some(TopNavMode::Bar { side_nav }) => {
                return self.mobile_bar(side_nav, landmark, window, cx);
            }
            Some(TopNavMode::Drawer) => return self.drawer(window, cx),
            None => {}
        }
        let base = cx.tokens();
        let scoped = scoped_tokens(&base, Component::TopNav, &[], cx);
        let t = scoped.clone().unwrap_or(base);
        let gap = px(t.space.s1);
        let bar = window
            .use_keyed_state((self.id.clone(), "bar"), cx, |_, _| {
                Rc::new(Cell::new(None))
            })
            .read(cx)
            .clone();
        let region = || div().flex().flex_wrap().items_center();
        let start = region()
            .gap(px(t.space.s4))
            .children(
                self.heading
                    .map(|heading| heading.draw(window, cx))
                    .map(|heading| div().flex().items_center().min_w_0().child(heading)),
            )
            .when(!self.start_content.is_empty(), |this| {
                this.child(region().gap(gap).children(NavSlot::publish(
                    &bar,
                    PopoverAlignment::Start,
                    self.start_content,
                )))
            });
        let has_end = !self.end_content.is_empty();
        let end = region().justify_end().gap(gap).children(NavSlot::publish(
            &bar,
            PopoverAlignment::End,
            self.end_content,
        ));
        let drawn = bar.clone();
        let measure = canvas(
            move |bounds, window, _| {
                if drawn
                    .replace(Some(bounds))
                    .is_some_and(|last| last != bounds)
                {
                    // For a menu placed under the bar.
                    window.request_animation_frame();
                }
            },
            |_, (), _, _| {},
        )
        .absolute()
        .inset_0();
        let nav = div()
            .id(self.id.clone())
            .test_support()
            .role(Role::Navigation)
            .aria_label(landmark)
            .relative()
            .w_full()
            .p(px(t.space.s2))
            .child(measure);
        let mut nav = if self.center_content.is_empty() {
            // Growing from its content's width is what Astryx's `fit-content`
            // minimum gives a region that grows alone.
            nav.flex()
                .flex_wrap()
                .items_center()
                .child(start.flex_grow(1.0).min_w_0().max_w_full())
                .when(has_end, |this| {
                    this.child(end.flex_none().ml_auto().max_w_full())
                })
        } else {
            let center = div()
                .flex()
                .items_center()
                .justify_center()
                .gap(gap)
                .children(NavSlot::publish(
                    &bar,
                    PopoverAlignment::Center,
                    self.center_content,
                ));
            let width = window
                .use_keyed_state((self.id, "width"), cx, |_, _| Rc::new(Cell::new(None)))
                .read(cx)
                .clone();
            nav.child(CenteredBar {
                regions: [start, center, end]
                    .map(|region| region.flex_grow(1.0).min_w_0().into_any_element())
                    .map(mirror::child),
                width,
            })
        };
        nav.style().refine(&self.style);
        scope(scoped, nav)
    }
}

/// The three regions of a bar with content at its middle. The outer two
/// share the free width equally, each at least as wide as its content on one
/// line, so the middle one is centered until they leave it no room; the bar
/// wraps when the three do not fit (`styles.leftSection`, `centerContent`
/// and `rightSection` in `TopNav.tsx`).
///
/// GPUI has no `fit-content` or `min-content` sizes, so it measures each
/// region before asking for the bar's own layout.
struct CenteredBar {
    regions: [AnyElement; 3],
    /// The bar's width in the last frame, which a region is never wider
    /// than.
    width: Rc<Cell<Option<Pixels>>>,
}

impl CenteredBar {
    /// The width `region` takes on its own in `space`. It is measured in a
    /// box of its own, as GPUI keeps the position a node was first read at.
    fn measure(
        region: LayoutId,
        space: AvailableSpace,
        window: &mut Window,
        cx: &mut App,
    ) -> Pixels {
        let style = Style {
            display: gpui::Display::Flex,
            ..Style::default()
        };
        let probe = window.request_layout(style, [region], cx);
        window.compute_layout(probe, size(space, AvailableSpace::MaxContent), cx);
        window.layout_bounds(probe).size.width
    }
}

impl Element for CenteredBar {
    /// The widest region's own width.
    type RequestLayoutState = Pixels;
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
    ) -> (LayoutId, Pixels) {
        let [start, center, end] = self
            .regions
            .each_mut()
            .map(|region| region.request_layout(window, cx));
        let [start_width, center_width, end_width] = [start, center, end]
            .map(|region| Self::measure(region, AvailableSpace::MaxContent, window, cx));
        let center_min = Self::measure(center, AvailableSpace::MinContent, window, cx);
        let room = self
            .width
            .get()
            .unwrap_or_else(|| window.viewport_size().width);
        let item = |grow: f32, basis: Pixels, min: Pixels, max: Option<Pixels>| Style {
            display: gpui::Display::Flex,
            flex_grow: grow,
            flex_shrink: 1.0,
            flex_basis: basis.into(),
            min_size: Size {
                width: min.into(),
                ..Style::default().min_size
            },
            max_size: Size {
                width: max.map_or(gpui::Length::Auto, Into::into),
                ..Style::default().max_size
            },
            ..Style::default()
        };
        let items = [
            (start, item(1.0, px(0.0), start_width.min(room), None)),
            (
                center,
                item(CENTER_GROW, center_min, px(0.0), Some(center_width)),
            ),
            (end, item(1.0, px(0.0), end_width.min(room), None)),
        ]
        .map(|(region, style)| window.request_layout(style, [region], cx));
        let bar = Style {
            display: gpui::Display::Flex,
            flex_wrap: FlexWrap::Wrap,
            align_items: Some(gpui::AlignItems::Center),
            size: Size {
                width: relative(1.0).into(),
                ..Style::default().size
            },
            ..Style::default()
        };
        let widest = start_width.max(end_width);
        (window.request_layout(bar, items, cx), widest)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        widest: &mut Pixels,
        window: &mut Window,
        cx: &mut App,
    ) {
        let width = bounds.size.width;
        let last = self
            .width
            .replace(Some(width))
            .unwrap_or_else(|| window.viewport_size().width);
        if last != width && *widest > last.min(width) {
            window.request_animation_frame();
        }
        mirror::inside(bounds, || {
            for region in &mut self.regions {
                region.prepaint(window, cx);
            }
        });
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut Pixels,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        for region in &mut self.regions {
            region.paint(window, cx);
        }
    }
}

// =============================================================================
// TopNavItem
// =============================================================================

/// A destination or action in a [`TopNav`], as Astryx's `TopNavItem`.
///
/// With an [`href`](Self::href) it is a link that opens the URL; without one
/// it is a button for its [`on_click`](Self::on_click) action.
///
/// ```no_run
/// # use gpui_asterism::*;
/// TopNavItem::new("home", "Home")
///     .selected(true)
///     .on_click(|_, _, _| println!("home"));
/// ```
#[derive(IntoElement)]
pub struct TopNavItem {
    id: ElementId,
    label: SharedString,
    icon: Option<AnyElement>,
    icon_glyph: Option<Glyph>,
    icon_only: bool,
    selected: bool,
    disabled: bool,
    href: Option<SharedString>,
    on_click: Option<ClickHandler>,
    children: Vec<AnyElement>,
    size: ElementSize,
    style: StyleRefinement,
}

impl TopNavItem {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            icon_glyph: None,
            icon_only: false,
            selected: false,
            disabled: false,
            href: None,
            on_click: None,
            children: Vec::new(),
            size: ElementSize::Md,
            style: StyleRefinement::default(),
        }
    }

    /// An icon before the label.
    #[must_use]
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self.icon_glyph = None;
        self
    }

    #[doc(hidden)]
    #[must_use]
    pub fn icon_named(mut self, name: &str) -> Self {
        self.icon_glyph = Glyph::by_name(name);
        self.icon = None;
        self
    }

    /// Shows only the [`icon`](Self::icon); the label still names it for
    /// assistive technology.
    #[must_use]
    pub fn icon_only(mut self, icon_only: bool) -> Self {
        self.icon_only = icon_only;
        self
    }

    /// Marks it as the current page.
    #[must_use]
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Fades it and ignores presses. It keeps its place in the tab order, so
    /// keyboard and screen reader users still find it.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// The URL it opens when clicked.
    #[must_use]
    pub fn href(mut self, href: impl Into<SharedString>) -> Self {
        self.href = Some(href.into());
        self
    }

    /// Runs on click, before an [`href`](Self::href) opens.
    #[must_use]
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// Its height and padding in a narrow shell's drawer; in the bar every
    /// item has the same.
    #[must_use]
    pub fn size(mut self, size: ElementSize) -> Self {
        self.size = size;
        self
    }
}

/// Content shown in place of the label.
impl ParentElement for TopNavItem {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for TopNavItem {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for TopNavItem {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let in_drawer = current_scoped::<TopNavMode>(cx) == Some(TopNavMode::Drawer);
        let (selected, disabled) = (self.selected, self.disabled);
        let mut props = Vec::with_capacity(2);
        if in_drawer {
            props.push(("mode", "drawer"));
        }
        if selected {
            props.push(("selected", "selected"));
        }
        let base = cx.tokens();
        let scoped = scoped_tokens(&base, Component::TopNavItem, &props, cx);
        let t = scoped.clone().unwrap_or_else(|| base.clone());
        let themed = base.component(Component::TopNavItem, &props);
        let ink = if disabled {
            t.color.text_disabled
        } else if selected || in_drawer {
            t.color.text_primary
        } else {
            t.color.text_secondary
        };
        let ink = themed.color(Property::Color, ink).unwrap_or(ink);
        let fill = themed
            .color(Property::BackgroundColor, ink)
            .or(selected.then_some(t.color.neutral));
        // A selected item keeps its fill under the pointer, unless a theme
        // gives it another.
        let hover = themed
            .state(":hover")
            .color(Property::BackgroundColor, ink)
            .or(selected.then_some(t.color.neutral))
            .unwrap_or(t.color.overlay_hover);
        let pressed = themed
            .state(":hover")
            .state(":active")
            .color(Property::BackgroundColor, ink)
            .or(selected.then_some(t.color.neutral))
            .unwrap_or(t.color.overlay_pressed);
        let frame = ThemedBox::new(&themed, t.radius.element, ink, window);
        let weight = match (in_drawer, selected) {
            (false, true) => t.font.weight.semibold,
            (true, false) => t.font.weight.normal,
            _ => t.font.weight.medium,
        };
        let label_style = TypeStyle {
            weight,
            ..t.text.label
        };
        // A disabled item keeps its tab stop and its outline.
        let focus = ControlFocus::new(
            &ElementId::Name(format!("{}-focus", self.id).into()),
            false,
            window,
            cx,
        );
        let ring = focus.ring_edges(
            &t,
            t.focus.outline_color,
            frame.corners,
            [frame.border.0; 4],
        );
        let icon = self.icon.or_else(|| {
            let icon = self.icon_glyph?.of(cx.theme().astryx().icons);
            let side = ICON_SIZE * f32::from(window.rem_size());
            Some(current_color_icon(icon, side, 0.0).into_any_element())
        });
        let content: Vec<AnyElement> = if self.icon_only {
            Vec::new()
        } else if self.children.is_empty() {
            vec![wrapped_text(self.label.clone()).into_any_element()]
        } else {
            self.children
        };
        let dress = Dress {
            in_drawer,
            icon_only: self.icon_only,
            size: self.size,
            label_style,
            ink: ink.hsla(),
            fill: fill.map(|fill| fill.hsla()),
            frame,
            style: self.style,
            t: &t,
        };
        let is_link = self.href.is_some();
        let children = icon.into_iter().chain(content);
        let item = if disabled {
            // Not `mirror::Button::disabled`, which leaves the tab order.
            let role = if !is_link && self.on_click.is_some() {
                Role::Button
            } else {
                Role::Link
            };
            dress
                .put_on(div().id(self.id).test_support())
                .role(role)
                .aria_label(self.label)
                .track_focus(&focus.handle.tab_index(0).tab_stop(true))
                .key_context(INERT)
                .children(children)
                .children(ring)
                .when(selected, |this| this.aria_current(AriaCurrent::Page))
                .a11y_disabled(true)
                .into_any_element()
        } else {
            let acts = is_link || self.on_click.is_some();
            let on_click = close_drawer_after(self.on_click, is_link, cx);
            let href = self.href.filter(|href| is_safe_url(href));
            dress
                .put_on(mirror::Button::new(self.id))
                .when(is_link || !acts, |this| this.role(Role::Link))
                .accessibility_label(self.label)
                .when(selected, |this| this.aria_current(AriaCurrent::Page))
                .track_focus(&focus.handle)
                .tab_stop(acts)
                .cursor(CursorStyle::PointingHand)
                .hover(move |s| s.bg(hover.hsla()))
                .active(move |s| s.bg(pressed.hsla()))
                .when(on_click.is_some() || href.is_some(), |this| {
                    this.middle_click_opens(href.clone())
                        .on_click(move |event, window, cx| {
                            if let Some(on_click) = &on_click {
                                on_click(event, window, cx);
                            }
                            if let Some(href) = &href {
                                open_href(href, cx);
                            }
                        })
                })
                .children(children)
                .children(ring)
                .into_any_element()
        };
        scope(scoped, item)
    }
}

/// What a [`TopNavItem`] looks like at rest, on either of its elements.
pub(super) struct Dress<'a> {
    pub(super) in_drawer: bool,
    pub(super) icon_only: bool,
    pub(super) size: ElementSize,
    pub(super) label_style: TypeStyle,
    pub(super) ink: gpui::Hsla,
    pub(super) fill: Option<gpui::Hsla>,
    pub(super) frame: ThemedBox,
    pub(super) style: StyleRefinement,
    pub(super) t: &'a Tokens,
}

impl Dress<'_> {
    pub(super) fn put_on<E: Styled>(&self, element: E) -> E {
        let t = self.t;
        let mut element = self
            .frame
            .apply(element)
            .relative()
            .flex()
            .items_center()
            .justify_start()
            .gap(px(t.space.s2))
            .type_style(&self.label_style)
            .text_color(self.ink);
        element = if self.in_drawer {
            let inset = match self.size {
                ElementSize::Sm => t.space.s1,
                ElementSize::Md | ElementSize::Lg => t.space.s2,
            };
            element
                .w_full()
                .min_h(px(self.size.element(t)))
                .px(px(inset))
        } else {
            let inset = if self.icon_only {
                t.space.s2
            } else {
                t.space.s3
            };
            element.py(px(t.space.s1_5)).px(px(inset))
        };
        if let Some(fill) = self.fill {
            element = element.bg(fill);
        }
        element.style().refine(&self.style);
        element
    }
}

// =============================================================================
// TopNavHeading
// =============================================================================

/// The product, suite or account a [`TopNav`] belongs to, as Astryx's
/// `TopNavHeading`: a logo beside a heading, with a line above it and one
/// below.
///
/// With only a [`heading_href`](Self::heading_href) the whole heading is one
/// link; with more links, each line is its own. A [`menu`](Self::menu) opens
/// from the heading, or from what its links leave of it.
///
/// ```no_run
/// # use gpui_asterism::*;
/// TopNavHeading::new("app")
///     .logo(NavIcon::new("✦"))
///     .heading("Harbor")
///     .subheading("Port team")
///     .heading_href("https://example.com");
/// ```
#[derive(IntoElement)]
pub struct TopNavHeading {
    id: ElementId,
    logo: Option<AnyElement>,
    /// The logo is a [`NavIcon`], which sits flush with the heading's start.
    flush_logo: bool,
    logo_label: Option<SharedString>,
    lines: Lines,
    header_end_content: Option<AnyElement>,
    menu: Option<AnyElement>,
    style: StyleRefinement,
}

impl TopNavHeading {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            logo: None,
            flush_logo: false,
            logo_label: None,
            lines: Lines::default(),
            header_end_content: None,
            menu: None,
            style: StyleRefinement::default(),
        }
    }

    /// An image or a [`NavIcon`] before the text.
    #[must_use]
    pub fn logo<E: IntoElement + 'static>(mut self, logo: E) -> Self {
        self.flush_logo = (&logo as &dyn Any).is::<NavIcon>();
        self.logo = Some(logo.into_any_element());
        self
    }

    /// Names the logo for assistive technology when it is a link of its own;
    /// the heading's text by default.
    #[must_use]
    pub fn logo_label(mut self, label: impl Into<SharedString>) -> Self {
        self.logo_label = Some(label.into());
        self
    }

    /// The product's name.
    #[must_use]
    pub fn heading(mut self, heading: impl Into<SharedString>) -> Self {
        self.lines.heading = Some(heading.into());
        self
    }

    /// The URL the heading opens.
    #[must_use]
    pub fn heading_href(mut self, href: impl Into<SharedString>) -> Self {
        self.lines.heading_href = Some(href.into());
        self
    }

    /// A line above the heading, such as the suite's name.
    #[must_use]
    pub fn superheading(mut self, superheading: impl Into<SharedString>) -> Self {
        self.lines.superheading = Some(superheading.into());
        self
    }

    /// The URL the line above opens.
    #[must_use]
    pub fn superheading_href(mut self, href: impl Into<SharedString>) -> Self {
        self.lines.superheading_href = Some(href.into());
        self
    }

    /// A line below the heading, such as the account.
    #[must_use]
    pub fn subheading(mut self, subheading: impl Into<SharedString>) -> Self {
        self.lines.subheading = Some(subheading.into());
        self
    }

    /// The URL the line below opens.
    #[must_use]
    pub fn subheading_href(mut self, href: impl Into<SharedString>) -> Self {
        self.lines.subheading_href = Some(href.into());
        self
    }

    /// Content after the text, such as a badge.
    #[must_use]
    pub fn header_end_content(mut self, content: impl IntoElement) -> Self {
        self.header_end_content = Some(content.into_any_element());
        self
    }

    /// What opens over the page from the heading: a list of products or
    /// accounts to switch to.
    #[must_use]
    pub fn menu(mut self, menu: impl IntoElement) -> Self {
        self.menu = Some(menu.into_any_element());
        self
    }
}

impl Styled for TopNavHeading {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// A heading's text and where it links to.
#[derive(Clone, Default)]
pub(super) struct Lines {
    pub(super) heading: Option<SharedString>,
    pub(super) heading_href: Option<SharedString>,
    /// Hears of a press on the heading's link, before it opens.
    pub(super) on_heading_click: Option<ClickHandler>,
    pub(super) superheading: Option<SharedString>,
    pub(super) superheading_href: Option<SharedString>,
    pub(super) subheading: Option<SharedString>,
    pub(super) subheading_href: Option<SharedString>,
    /// The menu whose trigger the pointer is off while over a link.
    pub(super) beside: Option<Entity<MenuHover>>,
}

/// Which lines of a heading are links of their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LineLinks {
    None,
    /// Those with a URL, beside the button that opens the menu.
    BesideMenu,
    /// Those with a URL.
    Alone,
}

impl Lines {
    fn has_href(&self) -> bool {
        self.heading_href.is_some()
            || self.superheading_href.is_some()
            || self.subheading_href.is_some()
    }

    /// The three lines as one name.
    fn name(&self) -> SharedString {
        [&self.superheading, &self.heading, &self.subheading]
            .into_iter()
            .flatten()
            .map(SharedString::as_ref)
            .collect::<Vec<&str>>()
            .join(" ")
            .into()
    }

    /// The lines, with `chevron` after the heading. Their controls' ids start
    /// with `id`.
    fn column(
        &self,
        id: &ElementId,
        links: LineLinks,
        chevron: Option<AnyElement>,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let t = cx.tokens();
        // Without links the lines are in a control, which they name.
        let alone = links != LineLinks::None;
        let mut secondary =
            |name: &'static str, text: &Option<SharedString>, href: &Option<SharedString>| {
                let text = text.clone()?;
                if href.is_some() && !alone {
                    // It takes the room of the link it repeats.
                    let line = Text::new(text)
                        .size(TextSize::Xsm)
                        .color(TextColor::Secondary)
                        .silent();
                    return Some(line.into_any_element());
                }
                let href = href.clone();
                Some(match href {
                    Some(href) => own_press(
                        &self.beside,
                        name,
                        line_link(id, name, text, href)
                            .color(TextColor::Secondary)
                            .size(TextSize::Xsm),
                    ),
                    None => {
                        let read = alone.then(|| read_id(&text, None, window, cx)).flatten();
                        let ink = t.color.text_secondary.hsla();
                        plain_line(text, read, &t.text.supporting, ink)
                    }
                })
            };
        let superheading = secondary("super", &self.superheading, &self.superheading_href);
        let subheading = secondary("sub", &self.subheading, &self.subheading_href);
        let heading_style = TypeStyle {
            weight: t.font.weight.semibold,
            ..t.text.large
        };
        let ink = t.color.text_primary.hsla();
        let href = self
            .heading_href
            .clone()
            .filter(|_| links != LineLinks::None);
        let heading = self.heading.clone().map(|text| match (href, links) {
            (None, _) => {
                let read = alone.then(|| read_id(&text, None, window, cx)).flatten();
                plain_line(text, read, &heading_style, ink)
            }
            (Some(href), LineLinks::Alone) => own_press(
                &self.beside,
                "beside-heading",
                line_link(id, "heading", text, href)
                    .color(TextColor::Primary)
                    .weight(TextWeight::Semibold),
            ),
            (Some(href), _) => {
                let id = ElementId::Name(format!("{id}-heading").into());
                let focus = ControlFocus::new(&(id.clone(), "focus").into(), false, window, cx);
                let on_click = self.on_heading_click.clone();
                own_press(
                    &self.beside,
                    "beside-heading",
                    link_button(id, href, on_click, &focus)
                        .accessibility_label(text.clone())
                        .max_w_full()
                        .child(plain_line(text, None, &heading_style, ink))
                        .children(focus.ring(&t, t.focus.outline_color, 0.0, 0.0)),
                )
            }
        });
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .children(superheading)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(t.space.s1))
                    .children(heading)
                    .children(chevron),
            )
            .children(subheading)
            .into_any_element()
    }
}

fn plain_line(
    text: SharedString,
    read: Option<ElementId>,
    style: &TypeStyle,
    ink: gpui::Hsla,
) -> AnyElement {
    div()
        .min_w_0()
        .overflow_hidden()
        .type_style(style)
        .text_color(ink)
        .child(truncated_line(text).read_with(read))
        .into_any_element()
}

fn line_link(id: &ElementId, name: &str, text: SharedString, href: SharedString) -> Link {
    let link = Link::new(ElementId::Name(format!("{id}-{name}").into()), text);
    if is_safe_url(&href) {
        link.href(href)
    } else {
        link
    }
}

/// An unstyled link to `href`.
fn link_button(
    id: ElementId,
    href: SharedString,
    on_click: Option<ClickHandler>,
    focus: &ControlFocus,
) -> mirror::Button {
    mirror::Button::new(id)
        .role(Role::Link)
        .track_focus(&focus.handle)
        .relative()
        .justify_start()
        .cursor(CursorStyle::PointingHand)
        .middle_click_opens(href.clone())
        .on_click(move |event, window, cx| {
            if let Some(on_click) = &on_click {
                on_click(event, window, cx);
            }
            open_href(&href, cx);
        })
}

/// Keeps the presses and keys of a control inside a menu's trigger from the
/// trigger, as Astryx's `stopPropagation`, and with `beside`, its hovers from
/// that menu.
fn own_press(
    beside: &Option<Entity<MenuHover>>,
    id: &'static str,
    control: impl IntoElement,
) -> AnyElement {
    let control = stands_alone(control).min_w_0();
    let Some(hover) = beside.clone() else {
        return control.into_any_element();
    };
    control
        .id(id)
        .on_hover(move |&over, window, cx| {
            hover.update(cx, |hover, cx| hover.nested_hovered(id, over, window, cx));
        })
        .into_any_element()
}

fn logo_box(logo: impl IntoElement) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .child(logo)
}

/// The down arrow in its box, 1em of the body text.
fn chevron(t: &Tokens, degrees: f32, cx: &App) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .min_w(px(t.space.s7))
        .min_h(px(t.space.s7))
        .text_color(t.color.icon_secondary.hsla())
        .child(current_color_icon(
            Glyph::ChevronDown.of(cx.theme().astryx().icons),
            t.text.body.size,
            degrees,
        ))
}

impl RenderOnce for TopNavHeading {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let in_drawer = current_scoped::<TopNavMode>(cx) == Some(TopNavMode::Drawer);
        let props: &[(&str, &str)] = if in_drawer {
            &[("mode", "drawer")]
        } else {
            &[]
        };
        let base = cx.tokens();
        let scoped = scoped_tokens(&base, Component::TopNavHeading, props, cx);
        let t = scoped.clone().unwrap_or_else(|| base.clone());
        let ink = t.color.text_primary;
        let ink = base
            .component(Component::TopNavHeading, props)
            .color(Property::Color, ink)
            .unwrap_or(ink);
        // The text reads the tokens a theme sets on the heading.
        scope(
            scoped,
            HeadingBody {
                heading: self,
                ink: ink.hsla(),
                around: base,
            },
        )
    }
}

/// A [`TopNavHeading`] inside the tokens its theme rules scope to it.
#[derive(IntoElement)]
struct HeadingBody {
    heading: TopNavHeading,
    ink: gpui::Hsla,
    /// The tokens around the heading, which its menu draws with: Astryx's
    /// opens beside the heading in the page, out of its rules' reach.
    around: Rc<Tokens>,
}

/// Where a heading's logo is drawn: a menu opens over the heading with a
/// copy of it, and GPUI draws an element once.
#[derive(Default)]
struct LogoSpot {
    size: Cell<Size<Pixels>>,
    in_menu: Cell<bool>,
}

impl RenderOnce for HeadingBody {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let TopNavHeading {
            id,
            logo,
            flush_logo,
            logo_label,
            lines,
            header_end_content,
            menu,
            style,
        } = self.heading;
        let t = cx.tokens();
        let radius = t.radius.element;
        let ink = self.ink;
        let start = if flush_logo { 0.0 } else { t.space.s2 };
        let root = {
            let (gap, end, height) = (t.space.s2, t.space.s2, t.space.s8);
            move |this: Div| {
                let mut this = this
                    .relative()
                    .flex()
                    .items_center()
                    .min_w_0()
                    .gap(px(gap))
                    .min_h(px(height))
                    .pl(px(start))
                    .pr(px(end))
                    .text_color(ink);
                this.style().refine(&style);
                this
            }
        };
        let end_content = header_end_content.map(|content| {
            div()
                .flex()
                .flex_none()
                .items_center()
                .ml_auto()
                .child(content)
        });

        if let Some(menu) = menu {
            let has_heading = if lines.heading.is_some() {
                "true"
            } else {
                "false"
            };
            let button_label = translate(
                cx,
                "@astryx.topNav.heading.openMenu",
                &[
                    ("heading", lines.heading.clone().unwrap_or_default().into()),
                    ("hasHeading", has_heading.into()),
                ],
            );
            let menu_label = lines
                .heading
                .clone()
                .unwrap_or_else(|| translate(cx, "@astryx.topNav.heading.dialogLabel", &[]));
            return HeadingMenu {
                id,
                logo,
                start,
                logo_label: logo_label.or_else(|| lines.heading.clone()),
                lines,
                end_content,
                menu,
                around: self.around,
                button_label,
                menu_label,
                in_side_nav: false,
                trigger: HeadingTrigger::Heading(Box::new(root)),
            }
            .into_any_element();
        }

        let has_text = lines.heading.is_some();
        let one_link =
            !has_text || (lines.superheading_href.is_none() && lines.subheading_href.is_none());
        if let Some(href) = lines.heading_href.clone().filter(|_| one_link) {
            let focus = ControlFocus::new(&(id.clone(), "focus").into(), false, window, cx);
            let name = if has_text {
                lines.name()
            } else {
                logo_label.unwrap_or_default()
            };
            let text = has_text.then(|| lines.column(&id, LineLinks::None, None, window, cx));
            let ring = focus.ring(&t, t.focus.outline_color, radius, 0.0);
            // The heading's box holds the link's, so both keep one size.
            return root(div())
                .p_0()
                .child(
                    link_button(id, href, lines.on_heading_click, &focus)
                        .accessibility_label(name)
                        .flex_1()
                        .min_w_0()
                        .min_h(px(t.space.s8))
                        .gap(px(t.space.s2))
                        .pl(px(start))
                        .pr(px(t.space.s2))
                        .rounded(px(radius))
                        .children(logo.map(logo_box))
                        .children(text)
                        .children(end_content)
                        .children(ring),
                )
                .into_any_element();
        }

        let links = LineLinks::Alone;
        let logo = logo.map(|logo| {
            let label = logo_label.or_else(|| lines.heading.clone());
            logo_link(&id, logo_box(logo), label, &lines, window, cx)
        });
        root(div())
            .children(logo)
            .when(has_text, |this| {
                this.child(lines.column(&id, links, None, window, cx))
            })
            .children(end_content)
            .into_any_element()
    }
}

/// The logo of a heading, a link of its own to the heading's URL when its
/// lines are links too.
fn logo_link(
    id: &ElementId,
    logo: Div,
    label: Option<SharedString>,
    lines: &Lines,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let Some(href) = lines.heading_href.clone() else {
        return logo.into_any_element();
    };
    let id = ElementId::Name(format!("{id}-logo").into());
    let focus = ControlFocus::new(&(id.clone(), "focus").into(), false, window, cx);
    let t = cx.tokens();
    let link = link_button(id, href, lines.on_heading_click.clone(), &focus)
        .accessibility_label(label.unwrap_or_default())
        .child(logo)
        .children(focus.ring(&t, t.focus.outline_color, 0.0, 0.0));
    div()
        .flex_none()
        .child(own_press(&lines.beside, "beside-logo", link))
        .into_any_element()
}

/// What opens a heading's menu.
pub(super) enum HeadingTrigger {
    /// The heading, in the box this makes. The menu covers it.
    Heading(Box<dyn FnOnce(Div) -> Div>),
    /// Its logo alone, a button in a collapsed [`SideNav`](super::SideNav).
    /// The menu opens under it, showing `copy` beside its lines: both are on
    /// screen at once, and GPUI draws an element once.
    Logo {
        style: Box<StyleRefinement>,
        copy: Option<AnyElement>,
    },
}

/// A heading that opens a menu, of a [`TopNav`] or a
/// [`SideNav`](super::SideNav).
#[derive(IntoElement)]
pub(super) struct HeadingMenu {
    pub(super) id: ElementId,
    pub(super) logo: Option<AnyElement>,
    /// The padding before the logo.
    pub(super) start: f32,
    pub(super) logo_label: Option<SharedString>,
    pub(super) lines: Lines,
    pub(super) end_content: Option<Div>,
    pub(super) menu: AnyElement,
    /// The tokens the menu draws with.
    pub(super) around: Rc<Tokens>,
    pub(super) button_label: SharedString,
    pub(super) menu_label: SharedString,
    /// Whether it is a side navigation's: the pointer waits before the menu
    /// opens and is off the trigger over a link or the end content, and the
    /// menu repeats the lines as text.
    pub(super) in_side_nav: bool,
    pub(super) trigger: HeadingTrigger,
}

impl RenderOnce for HeadingMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            id,
            logo,
            start,
            logo_label,
            mut lines,
            end_content,
            menu,
            around,
            button_label,
            menu_label,
            in_side_nav,
            trigger,
        } = self;
        let t = cx.tokens();
        let has_href = lines.has_href();
        let hover = MenuHover::of(&id, window, cx);
        if in_side_nav {
            hover.update(cx, |hover, _| hover.waits());
            lines.beside = Some(hover.clone());
        }
        let is_open = hover.read(cx).is_open();
        let keeps_focus = hover.read(cx).keeps_focus(window, cx);

        let focus = ControlFocus::with_handle(hover.read(cx).trigger_focus(), false, window);
        let button = mirror::Button::new((id.clone(), "menu"))
            .accessibility_label(button_label)
            .aria_expanded(is_open)
            .aria_clickable()
            .track_focus(&focus.handle)
            .relative()
            .rounded(px(t.radius.element))
            .cursor(CursorStyle::PointingHand)
            .children(focus.ring(&t, t.focus.outline_color, t.radius.element, 0.0));

        let spot = window
            .use_keyed_state((id.clone(), "logo-spot"), cx, |_, _| {
                Rc::new(LogoSpot::default())
            })
            .read(cx)
            .clone();
        if !is_open {
            spot.in_menu.set(false);
        }
        let covers = matches!(trigger, HeadingTrigger::Heading(_));
        let (trigger, logo) = match trigger {
            HeadingTrigger::Heading(root) => {
                let overlay = t.color.overlay_hover.hsla();
                let button = button
                    .flex_none()
                    .hover(move |s| s.bg(overlay))
                    .child(chevron(&t, 0.0, cx));
                let column = lines.column(
                    &id,
                    LineLinks::BesideMenu,
                    Some(button.into_any_element()),
                    window,
                    cx,
                );
                let logo = logo.map(|logo| Rc::new(RefCell::new(Some(logo))));
                let trigger_logo = logo.as_ref().map(|logo| {
                    let own = if spot.in_menu.get() {
                        None
                    } else {
                        logo.borrow_mut().take()
                    };
                    let drawn = match own {
                        Some(logo) => {
                            let spot = spot.clone();
                            logo_box(logo).relative().child(
                                canvas(
                                    move |bounds, _, _| spot.size.set(bounds.size),
                                    |_, (), _, _| {},
                                )
                                .absolute()
                                .inset_0(),
                            )
                        }
                        None => logo_room(&spot),
                    };
                    logo_link(&id, drawn, logo_label, &lines, window, cx)
                });
                let end_content = end_content.map(|end| {
                    if in_side_nav {
                        div()
                            .flex_none()
                            .ml_auto()
                            .child(own_press(&lines.beside, "beside-end", end))
                            .into_any_element()
                    } else {
                        end.into_any_element()
                    }
                });
                let trigger = root(div())
                    .rounded(px(t.radius.element))
                    .when(!has_href, |this| this.cursor(CursorStyle::PointingHand))
                    .children(trigger_logo)
                    .child(column)
                    .children(end_content);
                (trigger, logo)
            }
            HeadingTrigger::Logo { style, copy } => {
                let mut button = button
                    .flex()
                    .items_center()
                    .justify_center()
                    .w_full()
                    .min_h(px(t.size.element_md))
                    .children(logo.map(logo_box));
                button.style().refine(&style);
                let trigger = div().relative().flex().flex_col().w_full().child(button);
                (trigger, copy.map(|copy| Rc::new(RefCell::new(Some(copy)))))
            }
        };

        let gap = if covers { 0.0 } else { t.space.s1 };
        let overlap = match (covers, in_side_nav) {
            (false, _) => 0.0,
            // The menu's padding and its heading's margin.
            (true, true) => 2.0 * t.space.s1,
            (true, false) => MENU_OVERLAP,
        };
        let placed = place(
            &id,
            PopoverPlacement::Below,
            PopoverAlignment::Start,
            gap,
            window,
            cx,
        );
        let rtl = LayoutDirection::global(cx).is_rtl();
        let geometry = *placed.geometry.read(cx);
        let boundary = geometry.trigger.zip(geometry.size).map(|(trigger, size)| {
            let (mut bounds, side) = resolve(
                Layer {
                    trigger,
                    size,
                    viewport: window.viewport_size(),
                    gap: if covers {
                        -(trigger.size.height + px(overlap))
                    } else {
                        px(gap)
                    },
                    gutter: px(t.space.s4),
                    rtl,
                },
                PopoverPlacement::Below,
                PopoverAlignment::Start,
            );
            if !covers {
                return bounds;
            }
            if side == PopoverPlacement::Below {
                // Not through the heading's height, whose rounding error
                // GPUI would snap to a device pixel.
                bounds.origin.y = trigger.top() - px(overlap);
            }
            bounds.origin.x += px(if rtl { overlap } else { -overlap });
            bounds
        });
        let min_width = placed.trigger_width(cx) + px(2.0 * overlap);
        if !is_open {
            entrance(id.clone(), false, t.space.s1, window, cx);
        }
        hover.update(cx, |hover, _| hover.drawn_at(boundary));
        let surface = MenuSurface {
            id: id.clone(),
            logo,
            spot,
            start,
            lines,
            links: if in_side_nav || !has_href {
                LineLinks::None
            } else {
                LineLinks::BesideMenu
            },
            menu_label,
            covers,
            min_width,
            origin: boundary.map(|bounds| bounds.origin),
            menu,
            hover: hover.clone(),
            placed: placed.clone(),
        };
        Popover::new(id.clone())
            .anchor(Anchor::TopLeft)
            .when(!covers, |this| this.flex().flex_col().w_full())
            .when_some(boundary, Popover::boundary)
            .open(is_open)
            .when_some(keeps_focus, |this, handle| this.track_focus(&handle))
            .on_open_change({
                let hover = hover.clone();
                move |open, window, cx| {
                    hover.update(cx, |hover, cx| hover.changed(*open, window, cx));
                }
            })
            .trigger_with(move |open, _, _| {
                let keys = hover.clone();
                trigger
                    .id((id, "trigger"))
                    .on_hover(move |&over, window, cx| {
                        hover.update(cx, |hover, cx| hover.area_hovered(over, window, cx));
                    })
                    // Before the popover's own, which would close an open menu.
                    .on_action(move |_: &Confirm, window, cx| {
                        keys.update(cx, |hover, cx| hover.key_pressed(window, cx));
                    })
                    .child(placed.measure_trigger(open))
                    .into_any_element()
            })
            .content(move |_, _, _| scope(Some(around), surface))
            .into_any_element()
    }
}

/// The room the logo leaves where it is not drawn.
fn logo_room(spot: &LogoSpot) -> Div {
    let size = spot.size.get();
    div().flex_none().w(size.width).h(size.height)
}

/// The surface a heading's menu opens on.
#[derive(IntoElement)]
struct MenuSurface {
    id: ElementId,
    logo: Option<Rc<RefCell<Option<AnyElement>>>>,
    spot: Rc<LogoSpot>,
    start: f32,
    lines: Lines,
    links: LineLinks,
    menu_label: SharedString,
    /// Whether it covers what opens it, so a press meant for that lands on
    /// its heading.
    covers: bool,
    min_width: Pixels,
    /// Where it goes in the window, once it has been measured.
    origin: Option<Point<Pixels>>,
    menu: AnyElement,
    hover: Entity<MenuHover>,
    placed: Placed,
}

/// Moves focus to the first control of the menu's region as it opens, or to
/// the region itself, never to the button that `close` wraps.
pub(super) fn focus_menu(
    region: &FocusHandle,
    close: Option<FocusHandle>,
    hover: &Entity<MenuHover>,
    window: &mut Window,
    cx: &mut App,
) {
    let tries = hover.read(cx).focus_in();
    if tries.get() >= FOCUS_IN_FRAMES {
        return;
    }
    tries.set(tries.get() + 1);
    let region = region.clone();
    window.defer(cx, move |window, cx| {
        if !region.contains_focused(window, cx) {
            window.focus(&region, cx);
        }
        focus_first_tab_stop(region, close, tries, window, cx);
    });
}

impl RenderOnce for MenuSurface {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let entering = entrance(self.id.clone(), true, cx.tokens().space.s1, window, cx);
        let part = |name: &str| ElementId::Name(format!("{}-{name}", self.id).into());
        let menu_focus = self.hover.read(cx).menu_focus();
        focus_menu(&menu_focus, None, &self.hover, window, cx);
        let focus = ControlFocus::new(&part("close-focus"), false, window, cx);
        let t = cx.tokens();
        let logo = self.logo.as_ref().map(|logo| {
            if !self.spot.in_menu.replace(true) {
                // The heading drew it this frame.
                window.request_animation_frame();
            }
            match logo.borrow_mut().take() {
                Some(logo) => logo_box(logo),
                None => logo_room(&self.spot),
            }
        });
        let arrow = chevron(&t, 180.0, cx).into_any_element();
        let lines = self
            .lines
            .column(&part("menu"), self.links, Some(arrow), window, cx);
        let (hover, press, pick) = (self.hover.clone(), self.hover.clone(), self.hover);
        let covers = self.covers;
        // Closes the menu, as pressing the heading again does.
        let heading = mirror::Button::new(part("close"))
            .accessibility_label(self.lines.name())
            .track_focus(&focus.handle)
            .relative()
            .justify_start()
            .gap(px(t.space.s2))
            .w_full()
            .min_h(px(t.space.s8))
            .pl(px(self.start))
            .pr(px(t.space.s2))
            .mt(px(t.space.s1))
            .mb(px(t.space.s2))
            .mx(px(t.space.s1))
            .cursor(CursorStyle::PointingHand)
            .on_click(move |_, window, cx| {
                press.update(cx, |hover, cx| {
                    if covers {
                        hover.pressed(window, cx);
                    } else {
                        hover.close_to_trigger(window, cx);
                    }
                });
            })
            .children(logo)
            .child(lines)
            .children(focus.ring(&t, t.focus.outline_color, 0.0, 0.0));
        let region = div()
            .id("menu")
            .role(Role::Menu)
            .aria_label(self.menu_label)
            .track_focus(&menu_focus)
            .child(publish_scoped(
                CloseHeadingMenu(Rc::new(move |window, cx| {
                    pick.update(cx, |hover, cx| hover.close_to_trigger(window, cx));
                })),
                self.menu,
            ));
        let viewport = window.viewport_size();
        let gutters = px(2.0 * t.space.s4);
        let radius = t.radius.container;
        let content = div()
            .p(px(t.space.s1))
            .overflow_hidden()
            .child(heading)
            .child(region);
        let content = publish_scoped(
            AlignsEdges(false),
            fade::publish_backdrop(t.color.background_popover, content, cx),
        );
        let (inset, outset): (Vec<_>, Vec<_>) = shadows(t.shadow.low)
            .into_iter()
            .partition(|shadow| shadow.inset);
        let surface = div()
            .id("surface")
            .on_hover(move |&over, window, cx| {
                hover.update(cx, |hover, cx| hover.menu_hovered(over, window, cx));
            })
            .relative()
            .flex()
            .flex_col()
            .min_w(self.min_width.min(viewport.width - gutters))
            .max_w(viewport.width - gutters)
            .max_h(viewport.height - gutters)
            .rounded(px(radius))
            .bg(t.color.background_popover.hsla())
            .text_color(t.color.text_primary.hsla())
            .font_stack(cx.theme().body_font())
            .type_style(&t.text.body)
            .when(!outset.is_empty(), |this| {
                this.child(drop_shadows(outset, [radius; 4], 0.0))
            })
            // Before the content, so the shadow paints under it.
            .when(!inset.is_empty(), |this| {
                this.child(padding_box(0.0, [radius; 4]).shadow(inset))
            })
            .child(content)
            .top(px(-entering.step))
            .when(entering.opacity < 1.0, |this| {
                this.opacity(entering.opacity)
            })
            .child(self.placed.measure_layer());
        PinnedLayer {
            origin: self.origin,
            surface: surface.into_any_element(),
        }
    }
}

/// Draws a popup's surface exactly at `origin`. GPUI Kit's `Popup` keeps 8px
/// from the window's edges whatever its boundary, and moves its content by
/// whole pixels, where a menu that covers its trigger shows the difference.
pub(super) struct PinnedLayer {
    pub(super) origin: Option<Point<Pixels>>,
    pub(super) surface: AnyElement,
}

impl Element for PinnedLayer {
    type RequestLayoutState = ();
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
    ) -> (LayoutId, ()) {
        let surface = on_layer(|| self.surface.request_layout(window, cx));
        // A box of its own, which the surface's entrance step does not move.
        (window.request_layout(Style::default(), [surface], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let shift = self
            .origin
            .map_or_else(Point::default, |origin| origin - bounds.origin);
        window.with_element_offset(shift, |window| self.surface.prepaint(window, cx));
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.surface.paint(window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nav_builder_sets_each_option() {
        let nav = TopNav::new("nav")
            .title("Harbor")
            .child("Home")
            .center_content("Tabs")
            .end_content("Search")
            .end_content("Account")
            .label("Main");
        assert!(matches!(&nav.heading, Some(Heading::Title(title)) if title == "Harbor"));
        assert_eq!(nav.start_content.len(), 1);
        assert_eq!(nav.center_content.len(), 1);
        assert_eq!(nav.end_content.len(), 2);
        assert_eq!(nav.label.as_deref(), Some("Main"));
        let nav = nav.heading(TopNavHeading::new("heading"));
        assert!(matches!(nav.heading, Some(Heading::Element(_))));
    }

    #[test]
    fn item_builder_sets_each_option() {
        let item = TopNavItem::new("home", "Home")
            .icon("⌂")
            .icon_only(true)
            .selected(true)
            .disabled(true)
            .href("https://example.com")
            .on_click(|_, _, _| {})
            .size(ElementSize::Sm)
            .child("Start");
        assert_eq!(item.label.as_ref(), "Home");
        assert!(item.icon.is_some() && item.icon_only && item.selected && item.disabled);
        assert_eq!(item.href.as_deref(), Some("https://example.com"));
        assert!(item.on_click.is_some());
        assert_eq!(item.size, ElementSize::Sm);
        assert_eq!(item.children.len(), 1);
        let item = item.icon_named("search");
        assert!(item.icon.is_none() && item.icon_glyph.is_some());
    }

    #[test]
    fn heading_builder_sets_each_option() {
        let heading = TopNavHeading::new("app")
            .logo(NavIcon::new("H"))
            .logo_label("Harbor home")
            .heading("Harbor")
            .heading_href("/")
            .superheading("Suite")
            .superheading_href("/suite")
            .subheading("Port team")
            .subheading_href("/team")
            .header_end_content("Pro")
            .menu("Menu");
        assert!(heading.logo.is_some() && heading.flush_logo);
        assert_eq!(heading.logo_label.as_deref(), Some("Harbor home"));
        assert_eq!(heading.lines.name().as_ref(), "Suite Harbor Port team");
        assert_eq!(heading.lines.heading_href.as_deref(), Some("/"));
        assert_eq!(heading.lines.superheading_href.as_deref(), Some("/suite"));
        assert_eq!(heading.lines.subheading_href.as_deref(), Some("/team"));
        assert!(heading.header_end_content.is_some() && heading.menu.is_some());
        assert!(!heading.logo("Logo").flush_logo);
    }
}
