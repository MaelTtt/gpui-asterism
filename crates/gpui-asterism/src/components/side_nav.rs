//! Astryx's `SideNav` family: [`SideNav`], [`SideNavHeading`],
//! [`SideNavSection`], [`SideNavItem`] and [`SideNavCollapseButton`].

use std::{cell::RefCell, rc::Rc};

use asterism_tokens::{Component, TypeStyle};
use gpui::{
    Anchor, AnyElement, App, AppContext as _, Bounds, ClickEvent, CursorStyle, Element, ElementId,
    Empty, EmptyView, Entity, FocusHandle, GlobalElementId, Hsla, InspectorElementId,
    InteractiveElement as _, IntoElement, LayoutId, MouseButton, MouseDownEvent, ParentElement,
    Pixels, Refineable as _, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Window,
    base::{Popover, TestSupportExt as _, motion},
    prelude::FluentBuilder as _,
    px,
};

use crate::{
    aria::{Aria as _, read_as, read_id},
    mirror::{self, div},
};
use gpui::accesskit::AriaCurrent;

use super::{
    AstryxValue as _, Button, ButtonVariant, ElementSize, Link, PopoverPlacement, TextColor,
    TextSize, TextWeight, Tooltip,
    focus::ControlFocus,
    focus_within::focus_within,
    icon::{Glyph, current_color_icon, icon as painted_icon, turned},
    mobile_nav::{MobileNav, ShellNav},
    scroll_chain::{ContainScroll as _, scroll_handle},
    top_nav::TopNavMode,
    truncate::truncated_line,
    unfold::{Unfold, layout_transition},
};
use crate::{
    AsterismStyled as _,
    container::{current_scoped, current_size, publish_scoped, publish_size},
    i18n::translate,
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _, shadows},
};

/// Default expanded sidebar width (`SideNav.tsx`).
const DEFAULT_WIDTH: f32 = 260.0;
/// Height of the bar on a narrow window (`styles.topbar` in `SideNav.tsx`).
const TOP_BAR_HEIGHT: f32 = 48.0;
/// Default minimum resize width (`SideNav.tsx`).
const DEFAULT_MIN_WIDTH: f32 = 180.0;
/// Default maximum resize width (`SideNav.tsx`).
const DEFAULT_MAX_WIDTH: f32 = 480.0;
/// Width below which dragging collapses a collapsible sidebar (`SideNav.tsx`).
const COLLAPSE_THRESHOLD: f32 = 160.0;
/// Overlay drag handle hit zone width (`ResizeHandle.tsx`).
const RESIZE_HIT_AREA: f32 = 16.0;
/// Collapsed submenu flyout minimum width (`SideNavItem.tsx`).
const FLYOUT_MIN_WIDTH: f32 = 180.0;

// =============================================================================
// Scoped contexts (SideNavCollapseContext + SideNavItemDepthContext)
// =============================================================================

type ToggleFn = Rc<dyn Fn(&mut Window, &mut App)>;

/// The background an [`AppShell`](super::AppShell) gives its navigation,
/// which a [`SideNav`] in it paints: Astryx's `background-color: inherit`.
#[derive(Clone, Copy)]
pub(super) struct NavBackground(pub Hsla);

/// Which part of itself a [`SideNav`] draws in an
/// [`AppShell`](super::AppShell) on a narrow window, as Astryx's
/// `SideNavRenderContext`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SideNavMode {
    /// Its header and footer icons, in a row.
    TopBar,
    /// The rest, in a [`MobileNav`] under its header.
    Drawer,
    /// The rest without its header, for the drawer of a
    /// [`TopNav`](super::TopNav).
    DrawerContent,
}

#[derive(Clone, Default)]
struct SideNavContext {
    is_collapsed: bool,
    is_collapsible: bool,
    toggle: Option<ToggleFn>,
    /// The focus of the [`SideNavCollapseButton`] drawn in it.
    toggle_focus: Rc<RefCell<Option<FocusHandle>>>,
}

#[derive(Default)]
struct SideNavScope {
    stack: RefCell<Vec<SideNavContext>>,
}

impl gpui::Global for SideNavScope {}

fn current_side_nav(cx: &App) -> SideNavContext {
    cx.try_global::<SideNavScope>()
        .and_then(|scope| scope.stack.borrow().last().cloned())
        .unwrap_or_default()
}

/// Moves focus on when the nav `inside` collapses over the control that has
/// it: to the button that opens it again, or without one to the rail's first
/// control. A control the rail keeps keeps focus.
fn keep_focus_in_rail(
    inside: FocusHandle,
    toggle: Rc<RefCell<Option<FocusHandle>>>,
    window: &mut Window,
    cx: &mut App,
) {
    if !inside.contains_focused(window, cx) {
        return;
    }
    let held = window.focused(cx);
    // Once the rail is drawn, which tells what it keeps.
    window.on_next_frame(move |window, cx| {
        if window.focused(cx) != held || inside.contains_focused(window, cx) {
            return;
        }
        if let Some(toggle) = toggle.borrow().as_ref() {
            toggle.focus(window, cx);
            return;
        }
        inside.focus(window, cx);
        window.focus_next(cx);
        if !inside.contains_focused(window, cx) {
            inside.focus(window, cx);
        }
    });
}

fn publish_side_nav(ctx: SideNavContext, child: impl IntoElement) -> AnyElement {
    PublishedSideNav {
        ctx,
        child: child.into_any_element(),
    }
    .into_any_element()
}

struct PublishedSideNav {
    ctx: SideNavContext,
    child: AnyElement,
}

impl Element for PublishedSideNav {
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
        cx.default_global::<SideNavScope>()
            .stack
            .borrow_mut()
            .push(self.ctx.clone());
        let layout_id = self.child.request_layout(window, cx);
        cx.global::<SideNavScope>().stack.borrow_mut().pop();
        (layout_id, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.prepaint(window, cx);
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
        self.child.paint(window, cx);
    }
}

#[derive(Default)]
struct DepthScope {
    stack: RefCell<Vec<usize>>,
}

impl gpui::Global for DepthScope {}

fn current_depth(cx: &App) -> usize {
    cx.try_global::<DepthScope>()
        .and_then(|scope| scope.stack.borrow().last().copied())
        .unwrap_or(0)
}

fn publish_depth(depth: usize, child: impl IntoElement) -> AnyElement {
    PublishedDepth {
        depth,
        child: child.into_any_element(),
    }
    .into_any_element()
}

struct PublishedDepth {
    depth: usize,
    child: AnyElement,
}

impl Element for PublishedDepth {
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
        cx.default_global::<DepthScope>()
            .stack
            .borrow_mut()
            .push(self.depth);
        let layout_id = self.child.request_layout(window, cx);
        cx.global::<DepthScope>().stack.borrow_mut().pop();
        (layout_id, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.prepaint(window, cx);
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
        self.child.paint(window, cx);
    }
}

// =============================================================================
// SideNav
// =============================================================================

type CollapseChangeHandler = Rc<dyn Fn(&bool, &mut Window, &mut App)>;
type WidthChangeHandler = Rc<dyn Fn(&Pixels, &mut Window, &mut App)>;
type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

struct SideNavState {
    collapsed: bool,
    /// Whether it was collapsed as it last drew.
    drawn_collapsed: bool,
    /// Contains the focus inside the nav.
    inside: FocusHandle,
    width: f32,
    /// Where a press on the resize handle was, and the width then.
    press: Option<(Pixels, f32)>,
}

/// A resize drag's payload, naming the handle it is of.
struct ResizeDrag(ElementId);

/// Sidebar navigation container as Astryx's `SideNav`.
///
/// Five vertical zones: sticky `header` and `top_content` at top, scrollable
/// `children` in the middle, and sticky `footer` and `footer_icons` at bottom.
/// Supports collapsing into a narrow icon rail and optional edge resizing.
///
/// ```no_run
/// # use gpui_asterism::*;
/// SideNav::new("app-nav")
///     .collapsible(true)
///     .header(SideNavHeading::new("heading", "My App"))
///     .child(
///         SideNavSection::new("Main")
///             .child(SideNavItem::new("dash", "Dashboard").selected(true))
///             .child(SideNavItem::new("projects", "Projects")),
///     );
/// ```
#[derive(IntoElement)]
pub struct SideNav {
    id: ElementId,
    header: Option<AnyElement>,
    top_content: Option<AnyElement>,
    children: Vec<AnyElement>,
    footer: Option<AnyElement>,
    footer_icons: Vec<AnyElement>,
    collapsible: bool,
    default_collapsed: bool,
    collapsed: Option<bool>,
    on_collapsed_change: Option<CollapseChangeHandler>,
    has_collapse_button: bool,
    collapse_button_label: Option<SharedString>,
    resizable: bool,
    default_width: f32,
    width: Option<f32>,
    min_width: f32,
    max_width: f32,
    on_width_change: Option<WidthChangeHandler>,
    style: StyleRefinement,
}

impl SideNav {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            header: None,
            top_content: None,
            children: Vec::new(),
            footer: None,
            footer_icons: Vec::new(),
            collapsible: false,
            default_collapsed: false,
            collapsed: None,
            on_collapsed_change: None,
            has_collapse_button: true,
            collapse_button_label: None,
            resizable: false,
            default_width: DEFAULT_WIDTH,
            width: None,
            min_width: DEFAULT_MIN_WIDTH,
            max_width: DEFAULT_MAX_WIDTH,
            on_width_change: None,
            style: StyleRefinement::default(),
        }
    }

    /// Sticky header area (typically a [`SideNavHeading`]).
    #[must_use]
    pub fn header(mut self, header: impl IntoElement) -> Self {
        self.header = Some(header.into_any_element());
        self
    }

    /// Sticky content pinned below the header (e.g., a primary create button).
    #[must_use]
    pub fn top_content(mut self, content: impl IntoElement) -> Self {
        self.top_content = Some(content.into_any_element());
        self
    }

    /// Sticky footer area above the footer icon row.
    #[must_use]
    pub fn footer(mut self, footer: impl IntoElement) -> Self {
        self.footer = Some(footer.into_any_element());
        self
    }

    /// Appends one control to the sticky footer icon row (sized `sm` via `SizeContext`).
    #[must_use]
    pub fn footer_icon(mut self, icon: impl IntoElement) -> Self {
        self.footer_icons.push(icon.into_any_element());
        self
    }

    /// Appends controls to the sticky footer icon row (sized `sm` via `SizeContext`).
    #[must_use]
    pub fn footer_icons(mut self, icons: impl IntoIterator<Item = impl IntoElement>) -> Self {
        self.footer_icons
            .extend(icons.into_iter().map(IntoElement::into_any_element));
        self
    }

    /// Enables collapse behavior into a narrow icon rail (`--spacing-12` wide).
    #[must_use]
    pub fn collapsible(mut self, collapsible: bool) -> Self {
        self.collapsible = collapsible;
        self
    }

    /// Starts collapsed in uncontrolled mode. Also enables [`collapsible`](Self::collapsible).
    #[must_use]
    pub fn default_collapsed(mut self, collapsed: bool) -> Self {
        self.collapsible = true;
        self.default_collapsed = collapsed;
        self
    }

    /// Controlled collapsed state. Also enables [`collapsible`](Self::collapsible).
    #[must_use]
    pub fn collapsed(mut self, collapsed: bool) -> Self {
        self.collapsible = true;
        self.collapsed = Some(collapsed);
        self
    }

    /// Called when the user toggles collapse or drags past the collapse threshold.
    #[must_use]
    pub fn on_collapsed_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_collapsed_change = Some(Rc::new(handler));
        self
    }

    /// Whether to show the built-in [`SideNavCollapseButton`] in the footer row
    /// when collapsible (default `true`).
    #[must_use]
    pub fn has_collapse_button(mut self, has_button: bool) -> Self {
        self.has_collapse_button = has_button;
        self
    }

    /// Custom accessibility label for the built-in collapse button.
    #[must_use]
    pub fn collapse_button_label(mut self, label: impl Into<SharedString>) -> Self {
        self.collapse_button_label = Some(label.into());
        self
    }

    /// Enables an inline-end drag handle for resizing the sidebar width.
    #[must_use]
    pub fn resizable(mut self, resizable: bool) -> Self {
        self.resizable = resizable;
        self
    }

    /// Initial width in pixels when resizable (default `260`).
    #[must_use]
    pub fn default_width(mut self, width: impl Into<Pixels>) -> Self {
        self.default_width = f32::from(width.into());
        self
    }

    /// Controlled width in pixels when resizable.
    #[must_use]
    pub fn width(mut self, width: impl Into<Pixels>) -> Self {
        self.width = Some(f32::from(width.into()));
        self
    }

    /// Minimum width in pixels when resizable (default `180`).
    #[must_use]
    pub fn min_width(mut self, width: impl Into<Pixels>) -> Self {
        self.min_width = f32::from(width.into());
        self
    }

    /// Maximum width in pixels when resizable (default `480`).
    #[must_use]
    pub fn max_width(mut self, width: impl Into<Pixels>) -> Self {
        self.max_width = f32::from(width.into());
        self
    }

    /// Called when the user drags the resize handle to a new width.
    #[must_use]
    pub fn on_width_change(
        mut self,
        handler: impl Fn(&Pixels, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_width_change = Some(Rc::new(handler));
        self
    }
}

impl ParentElement for SideNav {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for SideNav {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl SideNav {
    /// Its header and footer icons, for a shell's bar on a narrow window.
    fn top_bar(self, cx: &App) -> AnyElement {
        let props = [("mode", "topbar")];
        let base = cx.tokens();
        let scoped = scoped_tokens(&base, Component::SideNav, &props, cx);
        let t = scoped.clone().unwrap_or(base);
        let icons = div()
            .flex()
            .items_center()
            .gap(px(t.space.s1))
            .ml_auto()
            .children(self.footer_icons);
        let mut bar = div()
            .id(self.id)
            .flex()
            .items_center()
            .justify_between()
            .h(px(TOP_BAR_HEIGHT))
            .w_full()
            .overflow_hidden()
            .children(self.header)
            .child(publish_size(ElementSize::Sm, icons));
        bar.style().refine(&self.style);
        scope(scoped, bar)
    }

    /// What its bar leaves out, in the shell's drawer: alone, or under its
    /// header in a drawer of its own.
    fn drawer(self, own: bool, cx: &App) -> AnyElement {
        let t = cx.tokens();
        let has_icons = !self.footer_icons.is_empty();
        let footer = (self.footer.is_some() || has_icons).then(|| {
            let icons = has_icons.then(|| {
                let icons = div()
                    .flex()
                    .items_center()
                    .gap(px(t.space.s1))
                    .children(self.footer_icons);
                publish_size(ElementSize::Sm, icons)
            });
            div()
                .flex()
                .flex_col()
                .gap(px(t.space.s2))
                .pt(px(t.space.s2))
                .children(self.footer)
                .children(icons)
                .into_any_element()
        });
        // Its items read that they are in the drawer, to close it.
        let top_content = self
            .top_content
            .map(|content| div().flex().items_start().child(content).into_any_element());
        let children = top_content
            .into_iter()
            .chain(self.children)
            .chain(footer)
            .map(|child| publish_scoped(SideNavMode::Drawer, child));
        if !own {
            return div().id(self.id).children(children).into_any_element();
        }
        MobileNav::new(self.id)
            .when_some(self.header, MobileNav::header)
            .children(children)
            .into_any_element()
    }
}

impl RenderOnce for SideNav {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        match current_scoped::<SideNavMode>(cx) {
            Some(SideNavMode::TopBar) => return self.top_bar(cx),
            Some(SideNavMode::Drawer) => return self.drawer(true, cx),
            Some(SideNavMode::DrawerContent) => return self.drawer(false, cx),
            None => {}
        }
        let base = cx.tokens();
        let scoped = scoped_tokens(&base, Component::SideNav, &[], cx);
        let t = scoped.clone().unwrap_or_else(|| base.clone());
        let _themed = base.component(Component::SideNav, &[]);

        let id = self.id;
        let state = window.use_keyed_state(
            ElementId::Name(format!("{id}-state").into()),
            cx,
            |_, cx| SideNavState {
                collapsed: self.default_collapsed,
                drawn_collapsed: false,
                inside: cx.focus_handle().tab_stop(false),
                width: self.default_width.clamp(self.min_width, self.max_width),
                press: None,
            },
        );

        let is_collapsible = self.collapsible;
        let collapsed = if is_collapsible {
            self.collapsed.unwrap_or_else(|| state.read(cx).collapsed)
        } else {
            false
        };
        let current_width = self.width.unwrap_or_else(|| state.read(cx).width);
        let is_controlled_collapse = self.collapsed.is_some();

        let on_collapsed_change = self.on_collapsed_change;
        let set_collapsed: Rc<dyn Fn(bool, &mut Window, &mut App)> = {
            let state = state.clone();
            let on_collapsed_change = on_collapsed_change.clone();
            Rc::new(move |next: bool, window: &mut Window, cx: &mut App| {
                if !is_controlled_collapse {
                    state.update(cx, |s, _| s.collapsed = next);
                }
                if let Some(cb) = &on_collapsed_change {
                    cb(&next, window, cx);
                }
                window.refresh();
            })
        };

        let toggle: ToggleFn = {
            let set_collapsed = set_collapsed.clone();
            Rc::new(move |window: &mut Window, cx: &mut App| {
                set_collapsed(!collapsed, window, cx);
            })
        };

        let has_sticky_top = self.header.is_some() || self.top_content.is_some();
        let has_sticky_bottom = self.footer.is_some() || !self.footer_icons.is_empty();
        let show_collapse_button = is_collapsible && self.has_collapse_button;
        let show_footer_row = show_collapse_button || !self.footer_icons.is_empty();

        let expanded_width = if self.resizable {
            current_width
        } else {
            DEFAULT_WIDTH
        };
        let resolved_width = if collapsed {
            t.space.s12
        } else {
            expanded_width
        };

        let ctx = SideNavContext {
            is_collapsed: collapsed,
            is_collapsible,
            toggle: is_collapsible.then(|| toggle.clone()),
            toggle_focus: Rc::default(),
        };
        let inside = state.read(cx).inside.clone();
        if state.read(cx).drawn_collapsed != collapsed {
            state.update(cx, |state, _| state.drawn_collapsed = collapsed);
            if collapsed {
                keep_focus_in_rail(inside.clone(), ctx.toggle_focus.clone(), window, cx);
            }
        }

        let background = current_scoped::<NavBackground>(cx).map(|background| background.0);
        let sticky_top = has_sticky_top.then(|| {
            div()
                .flex()
                .flex_col()
                .flex_none()
                .when_some(background, Styled::bg)
                .pt(px(t.space.s2))
                .pb(px(t.space.s2))
                .px(px(t.space.s2))
                .gap(px(t.space.s2))
                .when(collapsed, |d| d.items_center())
                .when_some(self.header, |d, header| d.child(header))
                .when_some(self.top_content, |d, content| {
                    d.child(div().flex().items_start().child(content))
                })
        });

        let scroll_pt = if has_sticky_top {
            t.space.s1
        } else {
            t.space.s2
        };
        let scroll_pb = if has_sticky_bottom {
            t.space.s1
        } else {
            t.space.s2
        };
        let scroll_id = ElementId::Name(format!("{id}-scroll").into());
        let handle = scroll_handle(&scroll_id, window, cx);
        let scrollable = div()
            .id(scroll_id)
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&handle)
            .contain_scroll(&handle)
            .px(px(t.space.s2))
            .pt(px(scroll_pt))
            .pb(px(scroll_pb))
            .when(collapsed, |d| d.flex().flex_col().items_center())
            .children(self.children)
            .show_scrollbar(&handle);

        let collapse_btn = show_collapse_button.then(|| {
            let mut btn =
                SideNavCollapseButton::new(ElementId::Name(format!("{id}-toggle").into()));
            if let Some(label) = self.collapse_button_label {
                btn = btn.label(label);
            }
            btn.into_any_element()
        });

        let sticky_bottom = (has_sticky_bottom || show_collapse_button).then(|| {
            div()
                .flex()
                .flex_col()
                .flex_none()
                .when_some(background, Styled::bg)
                .mt_auto()
                .gap(px(t.space.s2))
                .px(px(t.space.s2))
                .pt(px(if collapsed { 0.0 } else { t.space.s1 }))
                .pb(px(t.space.s2))
                .when(collapsed, |d| d.items_center())
                .when_some(self.footer, |d, footer| d.child(footer))
                .when(show_footer_row, |d| {
                    let row = div()
                        .flex()
                        .when_else(collapsed, |r| r.flex_col_reverse(), |r| r.flex_row())
                        .items_center()
                        .gap(px(t.space.s1))
                        .when_some(collapse_btn, |r, btn| r.child(btn))
                        .children(self.footer_icons);
                    d.child(publish_size(ElementSize::Sm, row))
                })
        });

        let mut nav = div()
            .id(id.clone())
            .test_support()
            .role(Role::Navigation)
            .aria_label(translate(cx, "@astryx.sideNav.label", &[]))
            .flex()
            .flex_col()
            .h_full()
            .w(px(resolved_width))
            .overflow_hidden()
            .relative()
            .when_some(background, Styled::bg)
            .when_some(sticky_top, |d, el| d.child(el))
            .child(scrollable)
            .when_some(sticky_bottom, |d, el| d.child(el));

        if self.resizable && !collapsed {
            let min_w = self.min_width;
            let max_w = self.max_width;
            let is_controlled_width = self.width.is_some();
            let on_width_change = self.on_width_change;

            let pressed = state.clone();
            let set_collapsed_drag = set_collapsed.clone();
            let rtl = mirror::is_rtl();
            let handle_id = ElementId::Name(format!("{id}-resize").into());

            let handle = div()
                .id(handle_id.clone())
                .absolute()
                .top_0()
                .bottom_0()
                .right_0()
                .w(px(RESIZE_HIT_AREA))
                .cursor(CursorStyle::ResizeLeftRight)
                .on_mouse_down(MouseButton::Left, move |event: &MouseDownEvent, _, cx| {
                    pressed.update(cx, |s, _| s.press = Some((event.position.x, current_width)));
                    cx.stop_propagation();
                })
                .on_drag(ResizeDrag(handle_id.clone()), |_, _, _, cx| {
                    cx.new(|_| EmptyView)
                })
                .on_drag_move::<ResizeDrag>(move |event, window, cx| {
                    if event.drag(cx).0 != handle_id {
                        return;
                    }
                    let Some((start_x, start_width)) = state.read(cx).press else {
                        return;
                    };
                    let moved = f32::from(event.event.position.x - start_x);
                    let raw = start_width + if rtl { -moved } else { moved };
                    if is_collapsible && raw < COLLAPSE_THRESHOLD {
                        state.update(cx, |s, _| s.press = None);
                        set_collapsed_drag(true, window, cx);
                        return;
                    }
                    let clamped = raw.clamp(min_w, max_w);
                    if !is_controlled_width {
                        state.update(cx, |s, _| s.width = clamped);
                    }
                    if let Some(cb) = &on_width_change {
                        cb(&px(clamped), window, cx);
                    }
                    window.refresh();
                });

            nav = nav.child(handle);
        }

        nav.style().refine(&self.style);
        let at_rest = if collapsed { 0.0 } else { 1.0 };
        let opened = motion::transition(
            ElementId::Name(format!("{id}-opened").into()),
            at_rest,
            layout_transition(cx),
            window,
            cx,
        );
        if (opened - at_rest).abs() <= f32::EPSILON {
            return scope(scoped, publish_side_nav(ctx, focus_within(&inside, nav)));
        }
        // The edge beside the content moves; the rail is laid out at the
        // width it ends at.
        let (rail, open) = (t.space.s12, expanded_width);
        let nav = publish_side_nav(ctx, focus_within(&inside, nav.flex_none()));
        let sliding = div()
            .flex()
            .flex_none()
            .h_full()
            .when_some(self.style.size.height, Styled::h)
            .overflow_hidden()
            .w(px(rail + (open - rail) * opened))
            .when_some(background, Styled::bg)
            .child(nav);
        scope(scoped, sliding)
    }
}

// =============================================================================
// SideNavHeading
// =============================================================================

/// Product, suite or account heading for [`SideNav`]'s `header` slot, as
/// Astryx's `SideNavHeading`.
#[derive(IntoElement)]
pub struct SideNavHeading {
    id: ElementId,
    icon: Option<AnyElement>,
    heading: SharedString,
    heading_href: Option<SharedString>,
    on_heading_click: Option<ClickHandler>,
    superheading: Option<SharedString>,
    superheading_href: Option<SharedString>,
    subheading: Option<SharedString>,
    subheading_href: Option<SharedString>,
    header_end_content: Option<AnyElement>,
    menu: Option<AnyElement>,
    style: StyleRefinement,
}

impl SideNavHeading {
    pub fn new(id: impl Into<ElementId>, heading: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            icon: None,
            heading: heading.into(),
            heading_href: None,
            on_heading_click: None,
            superheading: None,
            superheading_href: None,
            subheading: None,
            subheading_href: None,
            header_end_content: None,
            menu: None,
            style: StyleRefinement::default(),
        }
    }

    #[must_use]
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }

    #[must_use]
    pub fn heading_href(mut self, href: impl Into<SharedString>) -> Self {
        self.heading_href = Some(href.into());
        self
    }

    #[must_use]
    pub fn on_heading_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_heading_click = Some(Rc::new(handler));
        self
    }

    #[must_use]
    pub fn superheading(mut self, superheading: impl Into<SharedString>) -> Self {
        self.superheading = Some(superheading.into());
        self
    }

    #[must_use]
    pub fn superheading_href(mut self, href: impl Into<SharedString>) -> Self {
        self.superheading_href = Some(href.into());
        self
    }

    #[must_use]
    pub fn subheading(mut self, subheading: impl Into<SharedString>) -> Self {
        self.subheading = Some(subheading.into());
        self
    }

    #[must_use]
    pub fn subheading_href(mut self, href: impl Into<SharedString>) -> Self {
        self.subheading_href = Some(href.into());
        self
    }

    #[must_use]
    pub fn header_end_content(mut self, content: impl IntoElement) -> Self {
        self.header_end_content = Some(content.into_any_element());
        self
    }

    /// Popover menu content opened from the heading / chevron trigger.
    #[must_use]
    pub fn menu(mut self, menu: impl IntoElement) -> Self {
        self.menu = Some(menu.into_any_element());
        self
    }
}

impl Styled for SideNavHeading {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for SideNavHeading {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let base = cx.tokens();
        let scoped = scoped_tokens(&base, Component::SideNavHeading, &[], cx);
        let t = scoped.clone().unwrap_or_else(|| base.clone());
        let _themed = base.component(Component::SideNavHeading, &[]);

        let nav_ctx = current_side_nav(cx);
        let id = self.id;

        if nav_ctx.is_collapsed {
            let Some(icon_el) = self.icon else {
                return Empty.into_any_element();
            };
            let icon_box = div()
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .child(icon_el);

            let heading_tip = self.heading.clone();
            let trigger: AnyElement = if let Some(href) = self.heading_href {
                let focus = ControlFocus::new(
                    &ElementId::Name(format!("{id}-focus").into()),
                    false,
                    window,
                    cx,
                );
                let on_click = self.on_heading_click;
                let mut btn = mirror::Button::new(id.clone())
                    .role(Role::Link)
                    .accessibility_label(self.heading)
                    .track_focus(&focus.handle)
                    .relative()
                    .flex()
                    .items_center()
                    .justify_center()
                    .w_full()
                    .min_h(px(t.size.element_md))
                    .rounded(px(t.radius.element))
                    .cursor(CursorStyle::PointingHand)
                    .hover(|s| s.bg(t.color.overlay_hover.hsla()))
                    .active(|s| s.bg(t.color.overlay_pressed.hsla()))
                    .child(icon_box)
                    .children(focus.ring(&t, t.focus.outline_color, t.radius.element, 0.0))
                    .on_click(move |event, window, cx| {
                        if let Some(cb) = &on_click {
                            cb(event, window, cx);
                        }
                        cx.open_url(&href);
                    });
                btn.style().refine(&self.style);
                btn.into_any_element()
            } else if let Some(menu) = self.menu {
                let focus = ControlFocus::new(
                    &ElementId::Name(format!("{id}-focus").into()),
                    false,
                    window,
                    cx,
                );
                let heading = self.heading.clone();
                let superheading = self.superheading.clone();
                let subheading = self.subheading.clone();
                let menu_slot = Rc::new(RefCell::new(Some(menu)));
                let surface = t.color.background_popover.hsla();
                let border = t.color.border.hsla();
                let radius = t.radius.container;
                let pad = t.space.s1;
                let icons = cx.theme().astryx().icons;
                let chevron_glyph = Glyph::ChevronDown.of(icons);
                let body_size = t.text.body.size;
                let icon_secondary = t.color.icon_secondary.hsla();
                let text_primary = t.color.text_primary.hsla();
                let text_secondary = t.color.text_secondary.hsla();
                let large_style = TypeStyle {
                    weight: t.font.weight.semibold,
                    ..t.text.large
                };
                let supporting_style = t.text.supporting;
                let s1 = t.space.s1;
                let s2 = t.space.s2;
                let s7 = t.space.s7;
                let s8 = t.space.s8;
                let open = popover_open(&id, window, cx);

                Popover::new(id.clone())
                    .anchor(Anchor::BottomLeft)
                    .offset(px(s1))
                    .trigger(
                        mirror::Button::new(ElementId::Name(format!("{id}-trigger").into()))
                            .accessibility_label(self.heading)
                            .aria_expanded(*open.read(cx))
                            .track_focus(&focus.handle)
                            .relative()
                            .flex()
                            .items_center()
                            .justify_center()
                            .w_full()
                            .min_h(px(t.size.element_md))
                            .rounded(px(t.radius.element))
                            .cursor(CursorStyle::PointingHand)
                            .child(icon_box)
                            .children(focus.ring(&t, t.focus.outline_color, t.radius.element, 0.0)),
                    )
                    .on_open_change(track_open(open))
                    .content(move |_, _, cx| {
                        let popover = cx.entity();
                        let menu_el = menu_slot.borrow_mut().take();
                        div()
                            .id("menu")
                            .role(Role::Group)
                            .aria_label(translate(cx, "@astryx.sideNav.heading.dialogLabel", &[]))
                            .flex()
                            .flex_col()
                            .bg(surface)
                            .border_1()
                            .border_color(border)
                            .rounded(px(radius))
                            .shadow(shadows(cx.tokens().shadow.high))
                            .p(px(pad))
                            .child(
                                mirror::Button::new("popover-heading")
                                    .accessibility_label(heading.clone())
                                    .flex()
                                    .items_center()
                                    .gap(px(s2))
                                    .w_full()
                                    .min_h(px(s8))
                                    .px(px(s2))
                                    .mt(px(s1))
                                    .mb(px(s2))
                                    .mx(px(s1))
                                    .cursor(CursorStyle::PointingHand)
                                    .on_click(move |_, window, cx| {
                                        popover.update(cx, |s, cx| s.dismiss(window, cx));
                                    })
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .flex_col()
                                            .when_some(superheading.clone(), |d, sh| {
                                                d.child(
                                                    div()
                                                        .type_style(&supporting_style)
                                                        .text_color(text_secondary)
                                                        .truncate()
                                                        .child(sh),
                                                )
                                            })
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(s1))
                                                    .child(
                                                        div()
                                                            .type_style(&large_style)
                                                            .text_color(text_primary)
                                                            .truncate()
                                                            .child(truncated_line(heading.clone())),
                                                    )
                                                    .child(
                                                        div()
                                                            .flex_none()
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .min_w(px(s7))
                                                            .min_h(px(s7))
                                                            .text_color(icon_secondary)
                                                            .child(current_color_icon(
                                                                chevron_glyph,
                                                                body_size,
                                                                180.0,
                                                            )),
                                                    ),
                                            )
                                            .when_some(subheading.clone(), |d, sub| {
                                                d.child(
                                                    div()
                                                        .type_style(&supporting_style)
                                                        .text_color(text_secondary)
                                                        .truncate()
                                                        .child(sub),
                                                )
                                            }),
                                    ),
                            )
                            .when_some(menu_el, |d, m| d.child(m))
                    })
                    .into_any_element()
            } else {
                let mut el = div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(t.space.s2))
                    .min_h(px(t.space.s8))
                    .px(px(t.space.s2))
                    .child(icon_box);
                el.style().refine(&self.style);
                el.into_any_element()
            };

            return scope(
                scoped,
                Tooltip::new(ElementId::Name(format!("{id}-tip").into()), trigger)
                    .content(heading_tip)
                    .placement(PopoverPlacement::End),
            );
        }

        // Expanded mode
        let has_menu = self.menu.is_some();
        let has_any_href = self.heading_href.is_some()
            || self.superheading_href.is_some()
            || self.subheading_href.is_some();
        let is_whole_heading_link = self.heading_href.is_some()
            && !has_menu
            && self.superheading_href.is_none()
            && self.subheading_href.is_none();
        let static_independent_links = has_any_href && !is_whole_heading_link && !has_menu;

        let supporting_style = t.text.supporting;
        let heading_style = TypeStyle {
            weight: t.font.weight.semibold,
            ..t.text.large
        };
        let text_primary = t.color.text_primary.hsla();
        let text_secondary = t.color.text_secondary.hsla();
        let icon_secondary = t.color.icon_secondary.hsla();
        let hover_bg = t.color.overlay_hover.hsla();
        let icons = cx.theme().astryx().icons;
        let chevron_glyph = Glyph::ChevronDown.of(icons);
        let body_size = t.text.body.size;

        let head_link_focus = self.heading_href.as_ref().filter(|_| has_menu).map(|_| {
            ControlFocus::new(
                &ElementId::Name(format!("{id}-head-focus").into()),
                false,
                window,
                cx,
            )
        });

        // The whole heading as a link names itself with these.
        let mut read = |text: Option<&SharedString>| {
            let text = text.filter(|_| !is_whole_heading_link)?;
            read_id(text, None, window, cx)
        };
        let read_super = read(self.superheading.as_ref());
        let read_heading = read(Some(&self.heading));
        let read_sub = read(self.subheading.as_ref());
        let build_text_column = |inline_chevron: Option<AnyElement>| -> AnyElement {
            let supporting_link = |part: &str, text: SharedString, href: SharedString| {
                Link::new(ElementId::Name(format!("{id}-{part}").into()), text)
                    .href(href)
                    .color(TextColor::Secondary)
                    .size(TextSize::Xsm)
                    .into_any_element()
            };
            let super_el = self.superheading.clone().map(|text| {
                if let Some(href) = self
                    .superheading_href
                    .clone()
                    .filter(|_| !is_whole_heading_link)
                {
                    supporting_link("super", text, href)
                } else {
                    div()
                        .type_style(&supporting_style)
                        .text_color(text_secondary)
                        .truncate()
                        .child(truncated_line(text).read_with(read_super.clone()))
                        .into_any_element()
                }
            });

            let heading_href = self.heading_href.clone().filter(|_| !is_whole_heading_link);
            let on_click = self.on_heading_click.clone();
            let link_id = ElementId::Name(format!("{id}-head-link").into());
            let heading_el: AnyElement =
                if let Some(href) = heading_href.clone().filter(|_| static_independent_links) {
                    Link::new(link_id, self.heading.clone())
                        .href(href)
                        .color(TextColor::Primary)
                        .weight(TextWeight::Semibold)
                        .when_some(on_click, |this, on_click| {
                            this.on_click(move |event, window, cx| on_click(event, window, cx))
                        })
                        .into_any_element()
                } else if let Some(href) = heading_href {
                    let mut btn = mirror::Button::new(link_id)
                        .role(Role::Link)
                        .accessibility_label(self.heading.clone())
                        .relative()
                        .justify_start()
                        .type_style(&heading_style)
                        .text_color(text_primary)
                        .truncate()
                        .cursor(CursorStyle::PointingHand)
                        .on_click(move |event, window, cx| {
                            if let Some(cb) = &on_click {
                                cb(event, window, cx);
                            }
                            cx.open_url(&href);
                        })
                        .child(truncated_line(self.heading.clone()));
                    if let Some(focus) = &head_link_focus {
                        btn = btn.track_focus(&focus.handle).children(focus.ring(
                            &t,
                            t.focus.outline_color,
                            t.radius.element,
                            0.0,
                        ));
                    }
                    btn.into_any_element()
                } else {
                    div()
                        .type_style(&heading_style)
                        .text_color(text_primary)
                        .truncate()
                        .child(truncated_line(self.heading.clone()).read_with(read_heading.clone()))
                        .into_any_element()
                };

            let sub_el = self.subheading.clone().map(|text| {
                if let Some(href) = self
                    .subheading_href
                    .clone()
                    .filter(|_| !is_whole_heading_link)
                {
                    supporting_link("sub", text, href)
                } else {
                    div()
                        .type_style(&supporting_style)
                        .text_color(text_secondary)
                        .truncate()
                        .child(truncated_line(text).read_with(read_sub.clone()))
                        .into_any_element()
                }
            });

            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .when_some(super_el, |d, el| d.child(el))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(t.space.s1))
                        .child(heading_el)
                        .when_some(inline_chevron, |d, ch| d.child(ch)),
                )
                .when_some(sub_el, |d, el| d.child(el))
                .into_any_element()
        };

        let icon_el = self.icon.map(|ic| {
            div()
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .child(ic)
                .into_any_element()
        });

        let end_el = self.header_end_content.map(|end| {
            div()
                .flex_none()
                .flex()
                .items_center()
                .ml_auto()
                .child(end)
                .into_any_element()
        });

        // Menu mode (either whole heading or mixed links + chevron trigger)
        if let Some(menu) = self.menu {
            let open_menu_label = translate(
                cx,
                "@astryx.sideNav.heading.openMenu",
                &[("heading", self.heading.clone().into())],
            );
            let open = popover_open(&id, window, cx);
            let focus = ControlFocus::new(
                &ElementId::Name(format!("{id}-menu-focus").into()),
                false,
                window,
                cx,
            );

            let chevron_btn = mirror::Button::new(ElementId::Name(format!("{id}-menu").into()))
                .accessibility_label(open_menu_label)
                .aria_expanded(*open.read(cx))
                .track_focus(&focus.handle)
                .relative()
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .min_w(px(t.space.s7))
                .min_h(px(t.space.s7))
                .rounded(px(t.radius.element))
                .text_color(icon_secondary)
                .cursor(CursorStyle::PointingHand)
                .hover(move |s| s.bg(hover_bg))
                .child(current_color_icon(chevron_glyph, body_size, 0.0))
                .children(focus.ring(&t, t.focus.outline_color, t.radius.element, 0.0))
                .into_any_element();

            let mut trigger_row = div()
                .flex()
                .items_center()
                .gap(px(t.space.s2))
                .min_h(px(t.space.s8))
                .px(px(t.space.s2))
                .rounded(px(t.radius.element))
                .when(!has_any_href, |d| d.cursor(CursorStyle::PointingHand))
                .when_some(icon_el, |d, ic| d.child(ic))
                .child(build_text_column(Some(chevron_btn)))
                .when_some(end_el, |d, end| d.child(end));
            trigger_row.style().refine(&self.style);

            let heading = self.heading.clone();
            let superheading = self.superheading.clone();
            let subheading = self.subheading.clone();
            let menu_slot = Rc::new(RefCell::new(Some(menu)));
            let surface = t.color.background_popover.hsla();
            let border = t.color.border.hsla();
            let radius = t.radius.container;
            let s1 = t.space.s1;
            let s2 = t.space.s2;
            let s7 = t.space.s7;
            let s8 = t.space.s8;

            let popover = Popover::new(id)
                .anchor(Anchor::BottomLeft)
                .offset(px(s1))
                .trigger_with(move |_, _, _| trigger_row.into_any_element())
                .on_open_change(track_open(open))
                .content(move |_, _, cx| {
                    let popover = cx.entity();
                    let menu_el = menu_slot.borrow_mut().take();
                    div()
                        .id("menu")
                        .role(Role::Group)
                        .aria_label(translate(cx, "@astryx.sideNav.heading.dialogLabel", &[]))
                        .flex()
                        .flex_col()
                        .bg(surface)
                        .border_1()
                        .border_color(border)
                        .rounded(px(radius))
                        .shadow(shadows(cx.tokens().shadow.high))
                        .p(px(s1))
                        .child(
                            mirror::Button::new("popover-heading")
                                .accessibility_label(heading.clone())
                                .flex()
                                .items_center()
                                .gap(px(s2))
                                .w_full()
                                .min_h(px(s8))
                                .px(px(s2))
                                .mt(px(s1))
                                .mb(px(s2))
                                .mx(px(s1))
                                .cursor(CursorStyle::PointingHand)
                                .on_click(move |_, window, cx| {
                                    popover.update(cx, |s, cx| s.dismiss(window, cx));
                                })
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .when_some(superheading.clone(), |d, sh| {
                                            d.child(
                                                div()
                                                    .type_style(&supporting_style)
                                                    .text_color(text_secondary)
                                                    .truncate()
                                                    .child(sh),
                                            )
                                        })
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(s1))
                                                .child(
                                                    div()
                                                        .type_style(&heading_style)
                                                        .text_color(text_primary)
                                                        .truncate()
                                                        .child(truncated_line(heading.clone())),
                                                )
                                                .child(
                                                    div()
                                                        .flex_none()
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .min_w(px(s7))
                                                        .min_h(px(s7))
                                                        .text_color(icon_secondary)
                                                        .child(current_color_icon(
                                                            chevron_glyph,
                                                            body_size,
                                                            180.0,
                                                        )),
                                                ),
                                        )
                                        .when_some(subheading.clone(), |d, sub| {
                                            d.child(
                                                div()
                                                    .type_style(&supporting_style)
                                                    .text_color(text_secondary)
                                                    .truncate()
                                                    .child(sub),
                                            )
                                        }),
                                ),
                        )
                        .when_some(menu_el, |d, m| d.child(m))
                });
            return scope(scoped, popover);
        }

        // Whole heading is a link (with or without end content)
        if is_whole_heading_link {
            let focus = ControlFocus::new(
                &ElementId::Name(format!("{id}-focus").into()),
                false,
                window,
                cx,
            );
            let href = self.heading_href.clone().unwrap_or_default();
            let on_click = self.on_heading_click.clone();
            let name = [
                self.superheading.as_ref(),
                Some(&self.heading),
                self.subheading.as_ref(),
            ]
            .into_iter()
            .flatten()
            .map(SharedString::as_ref)
            .collect::<Vec<&str>>()
            .join(" ");
            if let Some(end) = end_el {
                let mut root = div()
                    .flex()
                    .items_center()
                    .gap(px(t.space.s2))
                    .min_h(px(t.space.s8))
                    .px(px(t.space.s2))
                    .child(
                        mirror::Button::new(id.clone())
                            .role(Role::Link)
                            .accessibility_label(name)
                            .track_focus(&focus.handle)
                            .relative()
                            .flex()
                            .items_center()
                            .flex_1()
                            .min_w_0()
                            .gap(px(t.space.s2))
                            .rounded(px(t.radius.element))
                            .cursor(CursorStyle::PointingHand)
                            .on_click(move |event, window, cx| {
                                if let Some(cb) = &on_click {
                                    cb(event, window, cx);
                                }
                                cx.open_url(&href);
                            })
                            .when_some(icon_el, |d, ic| d.child(ic))
                            .child(build_text_column(None))
                            .children(focus.ring(&t, t.focus.outline_color, t.radius.element, 0.0)),
                    )
                    .child(end);
                root.style().refine(&self.style);
                return scope(scoped, root);
            }
            let mut link = mirror::Button::new(id.clone())
                .role(Role::Link)
                .accessibility_label(name)
                .track_focus(&focus.handle)
                .relative()
                .flex()
                .items_center()
                .gap(px(t.space.s2))
                .min_h(px(t.space.s8))
                .px(px(t.space.s2))
                .rounded(px(t.radius.element))
                .cursor(CursorStyle::PointingHand)
                .on_click(move |event, window, cx| {
                    if let Some(cb) = &on_click {
                        cb(event, window, cx);
                    }
                    cx.open_url(&href);
                })
                .when_some(icon_el, |d, ic| d.child(ic))
                .child(build_text_column(None))
                .children(focus.ring(&t, t.focus.outline_color, t.radius.element, 0.0));
            link.style().refine(&self.style);
            return scope(scoped, link);
        }

        // Static heading (with or without independent links)
        let mut root = div()
            .flex()
            .items_center()
            .gap(px(t.space.s2))
            .min_h(px(t.space.s8))
            .px(px(t.space.s2))
            .when_some(icon_el, |d, ic| d.child(ic))
            .child(build_text_column(None))
            .when_some(end_el, |d, end| d.child(end));
        root.style().refine(&self.style);
        scope(scoped, root)
    }
}

// =============================================================================
// SideNavSection
// =============================================================================

/// Section grouping for [`SideNavItem`]s, as Astryx's `SideNavSection`.
#[derive(IntoElement)]
pub struct SideNavSection {
    title: SharedString,
    subtitle: Option<SharedString>,
    end_content: Option<AnyElement>,
    header_hidden: bool,
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl SideNavSection {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            subtitle: None,
            end_content: None,
            header_hidden: false,
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    #[must_use]
    pub fn subtitle(mut self, subtitle: impl Into<SharedString>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    #[must_use]
    pub fn end_content(mut self, content: impl IntoElement) -> Self {
        self.end_content = Some(content.into_any_element());
        self
    }

    /// Visually hides the section header while keeping the items grouped.
    #[must_use]
    pub fn header_hidden(mut self, hidden: bool) -> Self {
        self.header_hidden = hidden;
        self
    }
}

impl ParentElement for SideNavSection {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for SideNavSection {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for SideNavSection {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let group = read_id(&self.title, None, window, cx);
        let name = self.title.clone();
        let base = cx.tokens();
        let scoped = scoped_tokens(&base, Component::SideNavSection, &[], cx);
        let t = scoped.clone().unwrap_or_else(|| base.clone());
        let _themed = base.component(Component::SideNavSection, &[]);

        let is_collapsed = current_side_nav(cx).is_collapsed;
        let show_header = !self.header_hidden && !is_collapsed;

        let title_style = TypeStyle {
            weight: t.font.weight.semibold,
            ..t.text.supporting
        };
        let subtitle_style = t.text.supporting;
        let text_secondary = t.color.text_secondary.hsla();

        let header = show_header.then(|| {
            div()
                .flex()
                .items_center()
                .gap(px(t.space.s2))
                .px(px(t.space.s2))
                .py(px(t.space.s1))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .type_style(&title_style)
                                .text_color(text_secondary)
                                .truncate()
                                .child(truncated_line(self.title)),
                        )
                        .when_some(self.subtitle, |d, sub| {
                            let line = div()
                                .type_style(&subtitle_style)
                                .text_color(text_secondary)
                                .truncate()
                                .child(sub.clone());
                            d.child(read_as(line, &sub, None, window, cx))
                        }),
                )
                .when_some(self.end_content, |d, end| {
                    d.child(div().flex_none().flex().items_center().child(end))
                })
        });

        let mut root = div()
            .flex()
            .flex_col()
            .py(px(t.space.s1))
            .when_some(header, |d, h| d.child(h))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(t.space.s0_5))
                    .children(self.children),
            );
        root.style().refine(&self.style);
        let root = match group {
            Some(id) => root
                .id(id)
                .role(Role::Group)
                .aria_label(name)
                .into_any_element(),
            None => root.into_any_element(),
        };
        scope(scoped, root)
    }
}

// =============================================================================
// SideNavItem
// =============================================================================

/// Navigation item for [`SideNav`], as Astryx's `SideNavItem`.
#[derive(IntoElement)]
pub struct SideNavItem {
    id: ElementId,
    label: SharedString,
    icon: Option<AnyElement>,
    icon_glyph: Option<Glyph>,
    selected_icon: Option<AnyElement>,
    selected_icon_glyph: Option<Glyph>,
    selected: bool,
    disabled: bool,
    href: Option<SharedString>,
    on_click: Option<ClickHandler>,
    end_content: Option<AnyElement>,
    actions: Option<AnyElement>,
    children: Vec<AnyElement>,
    collapsible: bool,
    default_collapsed: bool,
    collapsed: Option<bool>,
    on_collapsed_change: Option<CollapseChangeHandler>,
    size: ElementSize,
    style: StyleRefinement,
}

impl SideNavItem {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            icon_glyph: None,
            selected_icon: None,
            selected_icon_glyph: None,
            selected: false,
            disabled: false,
            href: None,
            on_click: None,
            end_content: None,
            actions: None,
            children: Vec::new(),
            // Matches SideNavItem.tsx: `hasChildren && itemCollapsible !== false`.
            collapsible: true,
            default_collapsed: false,
            collapsed: None,
            on_collapsed_change: None,
            size: ElementSize::Md,
            style: StyleRefinement::default(),
        }
    }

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

    #[must_use]
    pub fn selected_icon(mut self, icon: impl IntoElement) -> Self {
        self.selected_icon = Some(icon.into_any_element());
        self.selected_icon_glyph = None;
        self
    }

    #[doc(hidden)]
    #[must_use]
    pub fn selected_icon_named(mut self, name: &str) -> Self {
        self.selected_icon_glyph = Glyph::by_name(name);
        self.selected_icon = None;
        self
    }

    #[must_use]
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    #[must_use]
    pub fn href(mut self, href: impl Into<SharedString>) -> Self {
        self.href = Some(href.into());
        self
    }

    #[must_use]
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// Passive trailing content inside the primary button (badges, counts).
    #[must_use]
    pub fn end_content(mut self, content: impl IntoElement) -> Self {
        self.end_content = Some(content.into_any_element());
        self
    }

    /// Secondary interactive controls rendered as siblings at the trailing edge
    /// of the row (sized `sm` via `SizeContext`).
    #[must_use]
    pub fn actions(mut self, actions: impl IntoElement) -> Self {
        self.actions = Some(actions.into_any_element());
        self
    }

    /// Whether sub-items can collapse (default `true` when children are present,
    /// matching Astryx's `SideNavItem`).
    #[must_use]
    pub fn collapsible(mut self, collapsible: bool) -> Self {
        self.collapsible = collapsible;
        self
    }

    /// Starts sub-items collapsed in uncontrolled mode.
    #[must_use]
    pub fn default_collapsed(mut self, collapsed: bool) -> Self {
        self.default_collapsed = collapsed;
        self
    }

    /// Controlled collapsed state for sub-items.
    #[must_use]
    pub fn collapsed(mut self, collapsed: bool) -> Self {
        self.collapsed = Some(collapsed);
        self
    }

    /// Called when the user toggles sub-item collapse.
    #[must_use]
    pub fn on_collapsed_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_collapsed_change = Some(Rc::new(handler));
        self
    }

    #[must_use]
    pub fn size(mut self, size: ElementSize) -> Self {
        self.size = size;
        self
    }
}

impl ParentElement for SideNavItem {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for SideNavItem {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Whether the popover of the item or heading `id` is open, for its trigger
/// to announce: kept by [`track_open`].
fn popover_open(id: &ElementId, window: &mut Window, cx: &mut App) -> Entity<bool> {
    window.use_keyed_state(
        ElementId::Name(format!("{id}-popover-open").into()),
        cx,
        |_, _| false,
    )
}

fn track_open(open: Entity<bool>) -> impl Fn(&bool, &mut Window, &mut App) + 'static {
    move |next, _, cx| {
        open.update(cx, |open, cx| {
            *open = *next;
            cx.notify();
        });
    }
}

/// `on_click`, which in a shell's drawer then closes it, as Astryx's
/// `useCloseMobileDrawerOnActivate`. A press on a link with the platform's
/// modifier leaves it open for the next one.
pub(super) fn close_drawer_after(
    on_click: Option<ClickHandler>,
    is_link: bool,
    cx: &App,
) -> Option<ClickHandler> {
    let in_drawer = current_scoped::<SideNavMode>(cx) == Some(SideNavMode::Drawer)
        || current_scoped::<TopNavMode>(cx) == Some(TopNavMode::Drawer);
    let Some(shell) = current_scoped::<ShellNav>(cx).filter(|_| in_drawer) else {
        return on_click;
    };
    Some(Rc::new(move |event, window, cx| {
        if let Some(on_click) = &on_click {
            on_click(event, window, cx);
        }
        if !(is_link && event.modifiers().secondary(cx)) {
            (shell.set_open)(false, window, cx);
        }
    }))
}

impl RenderOnce for SideNavItem {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let base = cx.tokens();
        let mut theme_props = vec![("size", self.size.astryx_name())];
        if self.selected {
            theme_props.push(("selected", "selected"));
        }
        if self.disabled {
            theme_props.push(("disabled", "disabled"));
        }
        let scoped = scoped_tokens(&base, Component::SideNavItem, &theme_props, cx);
        let t = scoped.clone().unwrap_or_else(|| base.clone());
        let _themed = base.component(Component::SideNavItem, &theme_props);

        let nav_ctx = current_side_nav(cx);
        let depth = current_depth(cx);
        let has_children = !self.children.is_empty();
        let has_icon = self.icon.is_some() || self.icon_glyph.is_some();

        let id = self.id;
        let selected = self.selected;
        let disabled = self.disabled;
        let row_height = self.size.element(&t);
        let base_px = match self.size {
            ElementSize::Sm => t.space.s1,
            ElementSize::Md | ElementSize::Lg => t.space.s2,
        };
        let label_style = TypeStyle {
            weight: if selected {
                t.font.weight.medium
            } else {
                t.font.weight.normal
            },
            ..t.text.label
        };
        let text_color = if disabled {
            t.color.text_disabled.hsla()
        } else {
            t.color.text_primary.hsla()
        };
        let icon_color = if selected {
            t.color.text_primary.hsla()
        } else if disabled {
            t.color.icon_disabled.hsla()
        } else {
            t.color.icon_secondary.hsla()
        };
        let hover_bg = t.color.overlay_hover.hsla();
        let pressed_bg = t.color.overlay_pressed.hsla();
        let selected_bg = t.color.neutral.hsla();

        let icons = cx.theme().astryx().icons;
        let icon_size = f32::from(window.rem_size());
        let display_icon: Option<AnyElement> = if selected {
            if let Some(el) = self.selected_icon {
                Some(el)
            } else if let Some(g) = self.selected_icon_glyph {
                Some(painted_icon(g.of(icons), icon_size, icon_color).into_any_element())
            } else if let Some(el) = self.icon {
                Some(el)
            } else {
                self.icon_glyph
                    .map(|g| painted_icon(g.of(icons), icon_size, icon_color).into_any_element())
            }
        } else if let Some(el) = self.icon {
            Some(el)
        } else {
            self.icon_glyph
                .map(|g| painted_icon(g.of(icons), icon_size, icon_color).into_any_element())
        };

        // Collapsed rail mode
        if nav_ctx.is_collapsed {
            if !has_icon {
                return Empty.into_any_element();
            }
            let icon_el = display_icon.map(|ic| {
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(icon_color)
                    .child(ic)
            });

            if has_children {
                let submenu_label = translate(
                    cx,
                    "@astryx.sideNavItem.submenuLabel",
                    &[("label", self.label.clone().into())],
                );
                let focus = ControlFocus::new(
                    &ElementId::Name(format!("{id}-focus").into()),
                    disabled,
                    window,
                    cx,
                );
                let label = self.label.clone();
                let children_slot = Rc::new(RefCell::new(Some(self.children)));
                let surface = t.color.background_popover.hsla();
                let border = t.color.border.hsla();
                let radius = t.radius.container;
                let s1 = t.space.s1;
                let s2 = t.space.s2;
                let header_style = TypeStyle {
                    weight: t.font.weight.semibold,
                    ..t.text.supporting
                };
                let text_secondary = t.color.text_secondary.hsla();

                let open = popover_open(&id, window, cx);
                let trigger = mirror::Button::new(ElementId::Name(format!("{id}-trigger").into()))
                    .accessibility_label(self.label)
                    .aria_expanded(*open.read(cx))
                    .when(selected, |b| b.aria_current(AriaCurrent::Page))
                    .track_focus(&focus.handle)
                    .relative()
                    .disabled(disabled)
                    .flex()
                    .items_center()
                    .justify_center()
                    .w(px(row_height))
                    .h(px(row_height))
                    .rounded(px(t.radius.element))
                    .when(selected, |b| b.bg(selected_bg))
                    .when(!selected && !disabled, |b| {
                        b.hover(move |s| s.bg(hover_bg))
                            .active(move |s| s.bg(pressed_bg))
                    })
                    .when(!disabled, |b| b.cursor(CursorStyle::PointingHand))
                    .when_some(icon_el, |b, ic| b.child(ic))
                    .children(focus.ring(&t, t.focus.outline_color, t.radius.element, 0.0));

                let pop = Popover::new(id)
                    .anchor(Anchor::TopRight)
                    .offset(px(s1))
                    .trigger(trigger)
                    .on_open_change(track_open(open))
                    .content(move |_, _, cx| {
                        let popover = cx.entity();
                        let kids = children_slot.borrow_mut().take().unwrap_or_default();
                        let expanded_ctx = SideNavContext {
                            is_collapsed: false,
                            is_collapsible: false,
                            ..Default::default()
                        };
                        div()
                            .id("submenu")
                            .role(Role::Group)
                            .aria_label(submenu_label.clone())
                            .flex()
                            .flex_col()
                            .min_w(px(FLYOUT_MIN_WIDTH))
                            .bg(surface)
                            .border_1()
                            .border_color(border)
                            .rounded(px(radius))
                            .shadow(shadows(cx.tokens().shadow.high))
                            .p(px(s1))
                            .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                                popover.update(cx, |s, cx| s.dismiss(window, cx));
                            })
                            .child(
                                div()
                                    .px(px(s2))
                                    .py(px(s1))
                                    .type_style(&header_style)
                                    .text_color(text_secondary)
                                    .child(label.clone()),
                            )
                            .child(publish_side_nav(
                                expanded_ctx,
                                publish_depth(0, div().flex().flex_col().children(kids)),
                            ))
                    });
                let mut root = div().flex().flex_col().child(pop);
                root.style().refine(&self.style);
                return scope(scoped, root);
            }

            let focus = ControlFocus::new(
                &ElementId::Name(format!("{id}-focus").into()),
                disabled,
                window,
                cx,
            );
            let href = self.href;
            let on_click = self.on_click;
            let leaf = mirror::Button::new(id.clone())
                .when(href.is_some(), |b| b.role(Role::Link))
                .accessibility_label(self.label.clone())
                .when(selected, |b| b.aria_current(AriaCurrent::Page))
                .track_focus(&focus.handle)
                .relative()
                .disabled(disabled)
                .flex()
                .items_center()
                .justify_center()
                .w(px(row_height))
                .h(px(row_height))
                .rounded(px(t.radius.element))
                .when(selected, |b| b.bg(selected_bg))
                .when(!selected && !disabled, |b| {
                    b.hover(move |s| s.bg(hover_bg))
                        .active(move |s| s.bg(pressed_bg))
                })
                .when(!disabled, |b| {
                    b.cursor(CursorStyle::PointingHand)
                        .on_click(move |event, window, cx| {
                            if let Some(cb) = &on_click {
                                cb(event, window, cx);
                            }
                            if let Some(url) = &href {
                                cx.open_url(url);
                            }
                        })
                })
                .when_some(icon_el, |b, ic| b.child(ic))
                .children(focus.ring(&t, t.focus.outline_color, t.radius.element, 0.0));

            let tipped = Tooltip::new(ElementId::Name(format!("{id}-tip").into()), leaf)
                .content(self.label)
                .placement(PopoverPlacement::End);
            let mut root = div().flex().flex_col().child(tipped);
            root.style().refine(&self.style);
            return scope(scoped, root);
        }

        // Expanded mode
        let is_item_collapsible = has_children && self.collapsible;
        let item_state = window.use_keyed_state(
            ElementId::Name(format!("{id}-collapse").into()),
            cx,
            |_, _| self.default_collapsed,
        );
        let is_item_collapsed = if is_item_collapsible {
            self.collapsed.unwrap_or_else(|| *item_state.read(cx))
        } else {
            false
        };
        let is_item_controlled = self.collapsed.is_some();
        let on_collapsed_change = self.on_collapsed_change;
        let toggle_item: Rc<dyn Fn(&mut Window, &mut App)> = {
            Rc::new(move |window: &mut Window, cx: &mut App| {
                let next = !is_item_collapsed;
                if !is_item_controlled {
                    item_state.update(cx, |c, _| *c = next);
                }
                if let Some(cb) = &on_collapsed_change {
                    cb(&next, window, cx);
                }
                window.refresh();
            })
        };

        let has_primary_action = self.href.is_some() || self.on_click.is_some();
        let has_independent_toggle = is_item_collapsible && has_primary_action;
        let has_actions = self.actions.is_some();
        let has_row_wrapper = has_independent_toggle || has_actions;

        let indent = (depth as f32) * t.space.s6;
        let chevron_glyph = Glyph::ChevronDown.of(icons);
        let chevron_size = t.text.label.size;
        let chevron_deg = turned(
            ElementId::Name(format!("{id}-chevron").into()),
            if is_item_collapsed { 0.0 } else { 180.0 },
            window,
            cx,
        );

        let icon_el = display_icon.map(|ic| {
            div()
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .text_color(icon_color)
                .child(ic)
        });
        let label_el = div()
            .flex_1()
            .min_w_0()
            .truncate()
            .child(truncated_line(self.label.clone()));
        let end_el = self
            .end_content
            .map(|end| div().flex_none().flex().items_center().child(end));

        let inline_chevron = (is_item_collapsible && !has_independent_toggle).then(|| {
            div()
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .w(px(t.space.s6))
                .child(current_color_icon(chevron_glyph, chevron_size, chevron_deg))
        });

        let focus = ControlFocus::new(
            &ElementId::Name(format!("{id}-focus").into()),
            disabled,
            window,
            cx,
        );
        let href = self.href;
        let on_click = close_drawer_after(self.on_click, href.is_some(), cx);
        let toggle_for_primary = toggle_item.clone();
        let is_link = href.is_some();
        let row_toggles = is_item_collapsible && !has_independent_toggle;

        let row_element: AnyElement = if has_row_wrapper {
            let expand_focus = has_independent_toggle.then(|| {
                ControlFocus::new(
                    &ElementId::Name(format!("{id}-expand-focus").into()),
                    disabled,
                    window,
                    cx,
                )
            });

            let primary = mirror::Button::new(id.clone())
                .when(is_link, |b| b.role(Role::Link))
                .accessibility_label(self.label.clone())
                .when(row_toggles, |b| b.aria_expanded(!is_item_collapsed))
                .when(selected, |b| b.aria_current(AriaCurrent::Page))
                .track_focus(&focus.handle)
                .relative()
                .disabled(disabled)
                .flex()
                .items_center()
                .gap(px(t.space.s2))
                .flex_1()
                .min_w_0()
                // The row's least height is no height to take a share of.
                .self_stretch()
                .pl(px(indent))
                .type_style(&label_style)
                .text_color(text_color)
                .when(!disabled, |b| {
                    b.cursor(CursorStyle::PointingHand)
                        .on_click(move |event, window, cx| {
                            if row_toggles {
                                toggle_for_primary(window, cx);
                                return;
                            }
                            if let Some(cb) = &on_click {
                                cb(event, window, cx);
                            }
                            if let Some(url) = &href {
                                cx.open_url(url);
                            }
                        })
                })
                .when_some(icon_el, |b, ic| b.child(ic))
                .child(label_el)
                .when_some(end_el, |b, end| b.child(end))
                .when_some(inline_chevron, |b, ch| b.child(ch))
                .when(!has_actions, |b| {
                    b.children(focus.ring(&t, t.focus.outline_color, t.radius.element, 0.0))
                });

            let expand_toggle = expand_focus.map(|ef| {
                let toggle_label = translate(
                    cx,
                    if is_item_collapsed {
                        "@astryx.sideNavItem.expand"
                    } else {
                        "@astryx.sideNavItem.collapse"
                    },
                    &[("label", self.label.clone().into())],
                );
                let toggle_btn_cb = toggle_item.clone();
                mirror::Button::new(ElementId::Name(format!("{id}-expand").into()))
                    .accessibility_label(toggle_label)
                    .aria_expanded(!is_item_collapsed)
                    .track_focus(&ef.handle)
                    .relative()
                    .disabled(disabled)
                    .flex()
                    .items_center()
                    .justify_center()
                    .flex_none()
                    .w(px(t.size.element_sm))
                    .h(px(t.size.element_sm))
                    .rounded(px(t.radius.element))
                    .text_color(text_color)
                    .when(!disabled, |b| {
                        b.cursor(CursorStyle::PointingHand)
                            .hover(move |s| s.bg(hover_bg))
                            .active(move |s| s.bg(pressed_bg))
                            .on_click(move |_, window, cx| {
                                toggle_btn_cb(window, cx);
                            })
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .w(px(t.space.s6))
                            .h(px(t.space.s6))
                            .child(current_color_icon(chevron_glyph, chevron_size, chevron_deg)),
                    )
                    .children(ef.ring(&t, t.focus.outline_color, t.radius.element, 0.0))
            });

            let actions_slot = self.actions.map(|acts| {
                publish_size(
                    ElementSize::Sm,
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(t.space.s1))
                        .child(acts),
                )
            });

            div()
                .id(ElementId::Name(format!("{id}-row").into()))
                .relative()
                .flex()
                .items_center()
                .gap(px(t.space.s2))
                .w_full()
                .min_h(px(row_height))
                .px(px(base_px))
                .rounded(px(t.radius.element))
                .when(selected, |d| d.bg(selected_bg))
                .when(!selected && !disabled, |d| {
                    d.hover(move |s| s.bg(hover_bg))
                        .active(move |s| s.bg(pressed_bg))
                })
                .child(primary)
                .when_some(expand_toggle, |d, btn| d.child(btn))
                .when_some(actions_slot, |d, acts| d.child(acts))
                .when(has_actions, |d| {
                    d.children(focus.ring(&t, t.focus.outline_color, t.radius.element, 0.0))
                })
                .into_any_element()
        } else {
            mirror::Button::new(id.clone())
                .when(is_link, |b| b.role(Role::Link))
                .accessibility_label(self.label.clone())
                .when(row_toggles, |b| b.aria_expanded(!is_item_collapsed))
                .when(selected, |b| b.aria_current(AriaCurrent::Page))
                .track_focus(&focus.handle)
                .relative()
                .disabled(disabled)
                .flex()
                .items_center()
                .gap(px(t.space.s2))
                .w_full()
                .min_h(px(row_height))
                .pl(px(base_px + indent))
                .pr(px(base_px))
                .rounded(px(t.radius.element))
                .type_style(&label_style)
                .text_color(text_color)
                .when(selected, |b| b.bg(selected_bg))
                .when(!selected && !disabled, |b| {
                    b.hover(move |s| s.bg(hover_bg))
                        .active(move |s| s.bg(pressed_bg))
                })
                .when(!disabled, |b| {
                    b.cursor(CursorStyle::PointingHand)
                        .on_click(move |event, window, cx| {
                            if is_item_collapsible {
                                toggle_for_primary(window, cx);
                                return;
                            }
                            if let Some(cb) = &on_click {
                                cb(event, window, cx);
                            }
                            if let Some(url) = &href {
                                cx.open_url(url);
                            }
                        })
                })
                .when_some(icon_el, |b, ic| b.child(ic))
                .child(label_el)
                .when_some(end_el, |b, end| b.child(end))
                .when_some(inline_chevron, |b, ch| b.child(ch))
                .children(focus.ring(&t, t.focus.outline_color, t.radius.element, 0.0))
                .into_any_element()
        };

        let children_id = ElementId::Name(format!("{id}-children").into());
        let shown = Unfold::share(&children_id, !is_item_collapsed, window, cx);
        let nested = (has_children && (!is_item_collapsed || shown > 0.0)).then(|| {
            let children = publish_depth(
                depth + 1,
                div()
                    .id(children_id.clone())
                    .role(Role::Group)
                    .aria_label(self.label)
                    .flex()
                    .flex_col()
                    .children(self.children),
            );
            Unfold::at(&children_id, shown, children, window, cx).spills_open()
        });

        let mut root = div()
            .flex()
            .flex_col()
            .w_full()
            .child(row_element)
            .when_some(nested, |d, kids| d.child(kids));
        root.style().refine(&self.style);
        scope(scoped, root)
    }
}

// =============================================================================
// SideNavCollapseButton
// =============================================================================

/// Composable toggle button for [`SideNav`] collapse, as Astryx's
/// `SideNavCollapseButton`.
///
/// Inside a collapsible [`SideNav`], reads collapse state from context
/// automatically. Outside one, pass [`collapsed`](Self::collapsed) and
/// [`on_toggle`](Self::on_toggle).
#[derive(IntoElement)]
pub struct SideNavCollapseButton {
    id: ElementId,
    label: Option<SharedString>,
    size: Option<ElementSize>,
    collapsed: Option<bool>,
    on_toggle: Option<CollapseChangeHandler>,
    icon: Option<AnyElement>,
    style: StyleRefinement,
}

impl SideNavCollapseButton {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: None,
            size: None,
            collapsed: None,
            on_toggle: None,
            icon: None,
            style: StyleRefinement::default(),
        }
    }

    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    #[must_use]
    pub fn size(mut self, size: ElementSize) -> Self {
        self.size = Some(size);
        self
    }

    /// External controlled collapsed state (for buttons rendered outside [`SideNav`]).
    #[must_use]
    pub fn collapsed(mut self, collapsed: bool) -> Self {
        self.collapsed = Some(collapsed);
        self
    }

    /// External toggle callback (for buttons rendered outside [`SideNav`]).
    #[must_use]
    pub fn on_toggle(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(handler));
        self
    }

    /// Custom icon content overriding the default rotating chevron.
    #[must_use]
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }
}

impl Styled for SideNavCollapseButton {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for SideNavCollapseButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let nav_ctx = current_side_nav(cx);
        let external = self.collapsed.is_some();
        let is_collapsible = external || nav_ctx.is_collapsible;
        if !is_collapsible {
            return Empty.into_any_element();
        }

        let is_collapsed = self.collapsed.unwrap_or(nav_ctx.is_collapsed);
        let resolved_size = self
            .size
            .or_else(|| current_size(cx))
            .unwrap_or(ElementSize::Md);

        let label = self.label.unwrap_or_else(|| {
            translate(
                cx,
                if is_collapsed {
                    "@astryx.sideNavCollapseButton.expandSidebar"
                } else {
                    "@astryx.sideNavCollapseButton.collapseSidebar"
                },
                &[],
            )
        });

        let icons = cx.theme().astryx().icons;
        let icon_el: AnyElement = self.icon.unwrap_or_else(|| {
            let deg = turned(
                (self.id.clone(), "chevron"),
                if is_collapsed { 180.0 } else { 0.0 },
                window,
                cx,
            );
            let glyph = Glyph::ChevronLeft.directional().of(icons);
            let px_size = f32::from(window.rem_size());
            div()
                .flex()
                .items_center()
                .justify_center()
                .child(current_color_icon(glyph, px_size, deg))
                .into_any_element()
        });

        let on_toggle = self.on_toggle;
        let ctx_toggle = nav_ctx.toggle;
        let focus = window
            .use_keyed_state((self.id.clone(), "toggle-focus"), cx, |_, cx| {
                cx.focus_handle()
            })
            .read(cx)
            .clone();
        nav_ctx
            .toggle_focus
            .borrow_mut()
            .get_or_insert_with(|| focus.clone());
        let mut button = Button::new(self.id, label)
            .focus_handle(focus)
            .variant(ButtonVariant::Ghost)
            .size(resolved_size)
            .icon_only(true)
            .icon(icon_el)
            .expanded(!is_collapsed)
            .on_click(move |_, window, cx| {
                if let Some(cb) = &on_toggle {
                    let next = !is_collapsed;
                    cb(&next, window, cx);
                } else if let Some(toggle) = &ctx_toggle {
                    toggle(window, cx);
                }
            });
        button.style().refine(&self.style);
        button.into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn side_nav_builders() {
        let nav = SideNav::new("nav")
            .collapsible(true)
            .default_collapsed(false)
            .has_collapse_button(true)
            .collapse_button_label("Toggle")
            .resizable(true)
            .default_width(px(240.0))
            .min_width(px(180.0))
            .max_width(px(420.0))
            .header(
                SideNavHeading::new("h", "App")
                    .superheading("Suite")
                    .subheading("Team"),
            )
            .child(
                SideNavSection::new("Main")
                    .subtitle("Core")
                    .header_hidden(false)
                    .child(
                        SideNavItem::new("dash", "Dashboard")
                            .selected(true)
                            .disabled(false)
                            .size(ElementSize::Sm)
                            .href("/dash"),
                    ),
            );
        assert!(nav.collapsible && nav.resizable && nav.has_collapse_button);
        assert_eq!(nav.default_width, 240.0);
        assert_eq!(nav.min_width, 180.0);
        assert_eq!(nav.max_width, 420.0);
        assert!(nav.header.is_some());
        assert_eq!(nav.children.len(), 1);

        let btn = SideNavCollapseButton::new("collapse")
            .label("Toggle rail")
            .size(ElementSize::Sm)
            .collapsed(true);
        assert_eq!(btn.label.as_deref(), Some("Toggle rail"));
        assert_eq!(btn.size, Some(ElementSize::Sm));
        assert_eq!(btn.collapsed, Some(true));
    }
}
