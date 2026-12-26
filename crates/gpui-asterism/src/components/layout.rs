//! Astryx's `Layout`: a header, start panel, content, end panel and footer
//! that take their insets from the container they sit in (a Card, a
//! Dialog), so a Layout's regions line up with the container's edges and
//! collapse the space between them.

use std::{any::Any, sync::Arc};

use asterism_tokens::Component;
use gpui::{
    AnyElement, App, ElementId, FocusHandle, InteractiveElement as _, IntoElement, ParentElement,
    Pixels, Refineable as _, RenderOnce, Role, ScrollHandle, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, base::ElementExt as _,
    prelude::FluentBuilder as _, px,
};

use crate::mirror::{Div, div};

use super::{
    DialogHeader, DrawerHeader, Resizable, SpacingStep,
    resizable::{self, PaneRegion, PaneSlide},
    scroll_chain::ContainScroll as _,
};
use crate::{
    components::astryx_values,
    container::{self, Container, LayoutArea, LayoutSlot, LayoutVars},
    i18n::translate,
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _},
};

/// The width of a region's divider: Astryx draws it 1px wide, not
/// `--border-width` (`LayoutHeader.tsx`, `LayoutPanel.tsx`).
const DIVIDER_WIDTH: f32 = 1.0;

/// How a [`Layout`] takes its height.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LayoutHeight {
    /// Fills its container, up to the container's maximum height (a
    /// dialog's); the content and panels scroll.
    #[default]
    Fill,
    /// Grows with its content.
    Auto,
}

astryx_values!(LayoutHeight { Fill => "fill", Auto => "auto" });

/// A slot's element, and the divider it asks for when it is a
/// [`LayoutHeader`], [`LayoutFooter`] or [`DialogHeader`] (`Some(None)`
/// when it leaves it to the Layout).
struct Slot {
    element: AnyElement,
    edge: Option<Option<bool>>,
}

impl Slot {
    fn new<E: IntoElement + 'static>(element: E) -> Self {
        let any = &element as &dyn Any;
        let edge = any
            .downcast_ref::<LayoutHeader>()
            .map(|header| header.has_divider)
            .or_else(|| any.downcast_ref::<LayoutFooter>().map(|f| f.has_divider))
            .or_else(|| any.downcast_ref::<DialogHeader>().map(|h| h.has_divider))
            .or_else(|| any.downcast_ref::<DrawerHeader>().map(|h| h.0.has_divider));
        Self {
            element: element.into_any_element(),
            edge,
        }
    }
}

/// Regions arranged as Astryx's `Layout`: an optional header and footer
/// across the top and bottom, and between them optional start and end
/// panels around the content.
///
/// Each region pads itself by the enclosing [`Card`](crate::Card) or
/// [`Dialog`](crate::Dialog)'s padding (the spacing scale's step 4
/// elsewhere), and a Layout reaches out through that padding to the
/// container's edges, so a region's divider spans the container. A header
/// or footer without a divider shares one gap with the content.
///
/// ```no_run
/// # use gpui_asterism::*;
/// Card::new().child(
///     Layout::new()
///         .header(LayoutHeader::new().has_divider(true).child(Heading::new(3, "Files")))
///         .content(LayoutContent::new().child(Text::new("Nothing here yet.")))
///         .footer(LayoutFooter::new().child(Button::new("add", "Add file"))),
/// );
/// ```
#[derive(IntoElement)]
pub struct Layout {
    header: Option<Slot>,
    start: Option<AnyElement>,
    content: Option<AnyElement>,
    end: Option<AnyElement>,
    footer: Option<Slot>,
    children: Vec<AnyElement>,
    height: LayoutHeight,
    padding: Option<SpacingStep>,
    content_width: Option<Pixels>,
    default_has_dividers: Option<bool>,
    style: StyleRefinement,
}

impl Layout {
    pub fn new() -> Self {
        Self {
            header: None,
            start: None,
            content: None,
            end: None,
            footer: None,
            children: Vec::new(),
            height: LayoutHeight::default(),
            padding: None,
            content_width: None,
            default_has_dividers: None,
            style: StyleRefinement::default(),
        }
    }

    /// The header, usually a [`LayoutHeader`] or a [`DialogHeader`].
    #[must_use]
    pub fn header<E: IntoElement + 'static>(mut self, header: E) -> Self {
        self.header = Some(Slot::new(header));
        self
    }

    /// The panel before the content (left in a left-to-right layout),
    /// usually a [`LayoutPanel`].
    #[must_use]
    pub fn start(mut self, panel: impl IntoElement) -> Self {
        self.start = Some(panel.into_any_element());
        self
    }

    /// The content, usually a [`LayoutContent`]. Children added with
    /// `child` are the content when this is not set.
    #[must_use]
    pub fn content(mut self, content: impl IntoElement) -> Self {
        self.content = Some(content.into_any_element());
        self
    }

    /// The panel after the content, usually a [`LayoutPanel`].
    #[must_use]
    pub fn end(mut self, panel: impl IntoElement) -> Self {
        self.end = Some(panel.into_any_element());
        self
    }

    /// The footer, usually a [`LayoutFooter`].
    #[must_use]
    pub fn footer<E: IntoElement + 'static>(mut self, footer: E) -> Self {
        self.footer = Some(Slot::new(footer));
        self
    }

    #[must_use]
    pub fn height(mut self, height: LayoutHeight) -> Self {
        self.height = height;
        self
    }

    /// The inset of this Layout's regions on its outer edges,
    /// over the container's padding; `S0` lets them touch the edges.
    #[must_use]
    pub fn padding(mut self, padding: SpacingStep) -> Self {
        self.padding = Some(padding);
        self
    }

    /// The most each region's content spans, centered when the Layout is
    /// wider. Dividers still span the Layout.
    #[must_use]
    pub fn content_width(mut self, width: impl Into<Pixels>) -> Self {
        self.content_width = Some(width.into());
        self
    }

    /// Whether headers and footers that do not say draw their divider.
    #[must_use]
    pub fn default_has_dividers(mut self, has_dividers: bool) -> Self {
        self.default_has_dividers = Some(has_dividers);
        self
    }
}

impl Default for Layout {
    fn default() -> Self {
        Self::new()
    }
}

impl Styled for Layout {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for Layout {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Layout {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        let parent = container::current(cx).unwrap_or_default();
        let [top, right, bottom, left] = parent.padding;
        let default_has_dividers = self
            .default_has_dividers
            .or(parent.layout.default_has_dividers);
        let content = self.content.or_else(|| {
            (!self.children.is_empty()).then(|| div().children(self.children).into_any_element())
        });
        // A header or footer without a divider removes the content's inner
        // padding on that side (Layout.tsx's middle row).
        let flush = |slot: &Option<Slot>| {
            slot.as_ref()
                .and_then(|slot| slot.edge)
                .is_some_and(|divider| !divider.or(default_has_dividers).unwrap_or(false))
        };
        let slots = LayoutSlot {
            area: LayoutArea::Content,
            has_header: self.header.is_some(),
            has_footer: self.footer.is_some(),
            has_start: self.start.is_some(),
            has_end: self.end.is_some(),
            flush_start: flush(&self.header),
            flush_end: flush(&self.footer),
        };
        let vars = LayoutVars {
            own_outer: self.padding.map(|p| [p.px(&t); 2]),
            content_width: self.content_width,
            default_has_dividers,
            max_height: None,
            slot: None,
            ..parent.layout
        };
        // Each region reads its slot; the Layout's own padding is zero to
        // what reaches into it.
        let region = |area: LayoutArea, element: AnyElement| {
            container::publish(
                Container {
                    padding: [0.0; 4],
                    corners: parent.corners,
                    border_width: parent.border_width,
                    first: parent.first,
                    last: parent.last,
                    layout: LayoutVars {
                        slot: Some(LayoutSlot { area, ..slots }),
                        ..vars
                    },
                },
                element,
            )
        };
        let panels = slots.has_start || slots.has_end;
        let fill = self.height == LayoutHeight::Fill;
        let in_container = container::current(cx).is_some();
        let style = self.style;
        div()
            .flex()
            .flex_col()
            .min_w_0()
            // Out through the container's padding to its edges.
            .mt(px(-top))
            .mr(px(-right))
            .mb(px(-bottom))
            .ml(px(-left))
            .when(fill, |this| {
                this.flex_auto()
                    .min_h_0()
                    .when(!in_container, |this| this.h_full())
                    .when_some(parent.layout.max_height, |this, max| this.max_h(max))
            })
            .when(!fill, |this| this.flex_none())
            .when_some(self.header, |this, header| {
                this.child(region(LayoutArea::Header, header.element))
            })
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .min_h_0()
                    // With panels, the whole row keeps to the content width.
                    .when_some(self.content_width.filter(|_| panels), |this, width| {
                        this.w_full().max_w(width).mx_auto()
                    })
                    .when_some(self.start, |this, start| {
                        this.child(region(LayoutArea::Start, start))
                    })
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .when_some(content, |this, content| {
                                this.child(region(LayoutArea::Content, content))
                            }),
                    )
                    .when_some(self.end, |this, end| {
                        this.child(region(LayoutArea::End, end))
                    }),
            )
            .when_some(self.footer, |this, footer| {
                this.child(region(LayoutArea::Footer, footer.element))
            })
            .map(|mut this| {
                this.style().refine(&style);
                this
            })
    }
}

/// The layout variables a region reads, with the spacing scale's step 4
/// for what no container sets.
fn region_vars(cx: &App) -> (LayoutVars, [f32; 4], f32) {
    let t = cx.tokens();
    let parent = container::current(cx).unwrap_or_default();
    (parent.layout, parent.corners, t.space.s4)
}

/// Publishes a region's padding to each of its children, which inherit the
/// rest of the layout variables.
fn publish_children(
    children: Vec<AnyElement>,
    padding: [f32; 4],
    corners: [f32; 4],
    vars: LayoutVars,
) -> Vec<AnyElement> {
    let region = Container {
        padding,
        corners,
        layout: vars.inherited(),
        ..Container::default()
    };
    let count = children.len();
    children
        .into_iter()
        .enumerate()
        .map(|(ix, child)| container::publish(region.at(ix, count), child))
        .collect()
}

/// A region's accessible role and name, as Astryx's `role` and `label`.
#[derive(Default)]
struct Landmark {
    role: Option<Role>,
    label: Option<SharedString>,
}

impl Landmark {
    /// `region` as an accessibility node with the role, when there is one:
    /// a name alone names no node.
    fn apply(self, id: ElementId, region: Div) -> AnyElement {
        match self.role {
            Some(role) => region
                .id(id)
                .role(role)
                .when_some(self.label, |this, label| this.aria_label(label))
                .into_any_element(),
            None => region.into_any_element(),
        }
    }
}

/// A scrolling region's role and name, as Astryx's `useScrollRegionProps`:
/// while its content overflows, a region without a role of its own is a
/// group, named by its `label` or the translated "Content". It is watched
/// through `handle`, and redrawn when it starts or stops overflowing.
struct ScrollRegion {
    handle: Option<ScrollHandle>,
    overflows: bool,
    role: Option<Role>,
    label: Option<SharedString>,
}

impl ScrollRegion {
    fn new(
        id: &ElementId,
        scrollable: bool,
        tracked: Option<ScrollHandle>,
        landmark: Landmark,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let own = tracked.is_none() && scrollable;
        let handle = own.then(|| {
            let key = ElementId::NamedChild(Arc::new(id.clone()), "scroll".into());
            window
                .use_keyed_state(key, cx, |_, _| ScrollHandle::new())
                .read(cx)
                .clone()
        });
        let handle = tracked.or(handle);
        let overflows = handle.as_ref().is_some_and(overflowing);
        let (role, default_name) = scroll_region_role(landmark.role, overflows);
        Self {
            handle,
            overflows,
            role,
            label: landmark
                .label
                .or_else(|| default_name.then(|| translate(cx, "@astryx.scrollRegion.label", &[]))),
        }
    }

    /// `region`, given `id`, scrolling as `scroll` says, with the role and
    /// name. Text selected in it leaves out the text beside it.
    fn apply(self, id: ElementId, region: Div, scroll: bool) -> AnyElement {
        let overflows = self.overflows;
        let selection = (id.clone(), "selection");
        region
            .when_some(self.handle.clone(), |this, handle| {
                this.on_children_prepainted(move |_, window, _| {
                    if overflowing(&handle) != overflows {
                        // `refresh` is ignored while the window draws.
                        window.request_animation_frame();
                    }
                })
            })
            .id(id)
            .map(|this| {
                if scroll {
                    this.overflow_y_scroll()
                } else {
                    this.overflow_hidden()
                }
            })
            .when_some(self.handle, |this, handle| {
                this.track_scroll(&handle)
                    .contain_scroll(&handle)
                    .show_scrollbar(&handle)
            })
            .when_some(self.role, |this, role| this.role(role))
            .when_some(self.label, |this, label| this.aria_label(label))
            .contain_text_selection(selection)
            .into_any_element()
    }
}

/// A scrolling region's role, given the caller's `role`, and whether it
/// takes the default name: the caller's role always wins, and an overflowing
/// region without one is a group.
fn scroll_region_role(role: Option<Role>, overflows: bool) -> (Option<Role>, bool) {
    match role {
        Some(role) => (Some(role), false),
        None if overflows => (Some(Role::Group), true),
        None => (None, false),
    }
}

fn overflowing(handle: &ScrollHandle) -> bool {
    handle.max_offset().y > px(0.0)
}

/// A header or footer row: `edge` says which.
fn edge_region(
    header: bool,
    has_divider: Option<bool>,
    height: Option<Pixels>,
    padding: Option<SpacingStep>,
    padding_block_end: Option<SpacingStep>,
    children: Vec<AnyElement>,
    (id, landmark): (ElementId, Landmark),
    cx: &App,
) -> AnyElement {
    let t = cx.tokens();
    let (vars, corners, fallback) = region_vars(cx);
    let [outer_x, outer_y] = vars.outer(fallback);
    let [_, inner_y] = vars.inner(fallback);
    let divider = has_divider.or(vars.default_has_dividers).unwrap_or(false);
    let (top, bottom) = if header {
        (outer_y, inner_y)
    } else {
        (inner_y, outer_y)
    };
    let mut padding = padding.map_or([top, outer_x, bottom, outer_x], |p| [p.px(&t); 4]);
    if let Some(end) = padding_block_end {
        padding[2] = end.px(&t);
    }
    let [pt, pr, pb, pl] = padding;
    let border = t.color.border.hsla();
    let region = div()
        .flex_none()
        .when(divider, |this| {
            let this = this.border_color(border);
            if header {
                this.border_b(px(DIVIDER_WIDTH))
            } else {
                this.border_t(px(DIVIDER_WIDTH))
            }
        })
        .when_some(height, |this, height| this.h(height))
        .child(
            div()
                .pt(px(pt))
                .pr(px(pr))
                .pb(px(pb))
                .pl(px(pl))
                .when_some(vars.content_width, |this, width| {
                    this.w_full().max_w(width).mx_auto()
                })
                .children(publish_children(children, padding, corners, vars)),
        );
    landmark.apply(id, region)
}

/// The `label` and `role` setters of a region.
macro_rules! landmark_setters {
    ($name:ident) => {
        impl $name {
            /// The region's accessible name. A scrolling content or panel
            /// that overflows takes it as its group's name, else "Content".
            #[must_use]
            pub fn label(mut self, label: impl Into<SharedString>) -> Self {
                self.landmark.label = Some(label.into());
                self
            }

            /// The region's accessible role, such as [`Role::Main`] for a
            /// page's primary content (not in a nested layout), or
            /// [`Role::Navigation`] for a navigation panel.
            #[must_use]
            pub fn role(mut self, role: Role) -> Self {
                self.landmark.role = Some(role);
                self
            }
        }
    };
}

landmark_setters!(LayoutHeader);
landmark_setters!(LayoutFooter);
landmark_setters!(LayoutContent);
landmark_setters!(LayoutPanel);

/// The header of a [`Layout`], as Astryx's `LayoutHeader`: a row inset by
/// the container's padding, with an optional divider along its bottom.
#[derive(IntoElement)]
pub struct LayoutHeader {
    id: ElementId,
    landmark: Landmark,
    has_divider: Option<bool>,
    height: Option<Pixels>,
    padding: Option<SpacingStep>,
    padding_block_end: Option<SpacingStep>,
    children: Vec<AnyElement>,
}

impl LayoutHeader {
    /// Keyed by where it is called, for its accessibility node; give each
    /// header with a [`role`](Self::role) built in a loop its own
    /// [`id`](Self::id).
    #[track_caller]
    pub fn new() -> Self {
        Self {
            id: ElementId::CodeLocation(*core::panic::Location::caller()),
            landmark: Landmark::default(),
            has_divider: None,
            height: None,
            padding: None,
            padding_block_end: None,
            children: Vec::new(),
        }
    }

    /// The id of its accessibility node.
    #[must_use]
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = id.into();
        self
    }

    /// A border along the bottom edge. Without one the header shares one
    /// gap with the content. Defaults to the Layout's
    /// [`default_has_dividers`](Layout::default_has_dividers), else none.
    #[must_use]
    pub fn has_divider(mut self, has_divider: bool) -> Self {
        self.has_divider = Some(has_divider);
        self
    }

    #[must_use]
    pub fn height(mut self, height: impl Into<Pixels>) -> Self {
        self.height = Some(height.into());
        self
    }

    /// Padding on every edge, over the container's.
    #[must_use]
    pub fn padding(mut self, padding: SpacingStep) -> Self {
        self.padding = Some(padding);
        self
    }

    /// Padding on the bottom edge, over [`padding`](Self::padding); `S0`
    /// sets a tab strip's underline on the divider.
    #[must_use]
    pub fn padding_block_end(mut self, padding: SpacingStep) -> Self {
        self.padding_block_end = Some(padding);
        self
    }
}

impl Default for LayoutHeader {
    #[track_caller]
    fn default() -> Self {
        Self::new()
    }
}

impl ParentElement for LayoutHeader {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for LayoutHeader {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        edge_region(
            true,
            self.has_divider,
            self.height,
            self.padding,
            self.padding_block_end,
            self.children,
            (self.id, self.landmark),
            cx,
        )
    }
}

/// The footer of a [`Layout`], as Astryx's `LayoutFooter`: a row inset by
/// the container's padding, with an optional divider along its top.
#[derive(IntoElement)]
pub struct LayoutFooter {
    id: ElementId,
    landmark: Landmark,
    has_divider: Option<bool>,
    height: Option<Pixels>,
    padding: Option<SpacingStep>,
    children: Vec<AnyElement>,
}

impl LayoutFooter {
    /// Keyed by where it is called, for its accessibility node; give each
    /// footer with a [`role`](Self::role) built in a loop its own
    /// [`id`](Self::id).
    #[track_caller]
    pub fn new() -> Self {
        Self {
            id: ElementId::CodeLocation(*core::panic::Location::caller()),
            landmark: Landmark::default(),
            has_divider: None,
            height: None,
            padding: None,
            children: Vec::new(),
        }
    }

    /// The id of its accessibility node.
    #[must_use]
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = id.into();
        self
    }

    /// A border along the top edge. Without one the footer shares one gap
    /// with the content. Defaults to the Layout's
    /// [`default_has_dividers`](Layout::default_has_dividers), else none.
    #[must_use]
    pub fn has_divider(mut self, has_divider: bool) -> Self {
        self.has_divider = Some(has_divider);
        self
    }

    #[must_use]
    pub fn height(mut self, height: impl Into<Pixels>) -> Self {
        self.height = Some(height.into());
        self
    }

    /// Padding on every edge, over the container's.
    #[must_use]
    pub fn padding(mut self, padding: SpacingStep) -> Self {
        self.padding = Some(padding);
        self
    }
}

impl Default for LayoutFooter {
    #[track_caller]
    fn default() -> Self {
        Self::new()
    }
}

impl ParentElement for LayoutFooter {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for LayoutFooter {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        edge_region(
            false,
            self.has_divider,
            self.height,
            self.padding,
            None,
            self.children,
            (self.id, self.landmark),
            cx,
        )
    }
}

/// The slots of the Layout a region is in; none outside a Layout.
fn slot_of(vars: &LayoutVars) -> LayoutSlot {
    vars.slot.unwrap_or(LayoutSlot {
        area: LayoutArea::Content,
        has_header: false,
        has_footer: false,
        has_start: false,
        has_end: false,
        flush_start: false,
        flush_end: false,
    })
}

/// A region's text colors, which some themes set (`layout-content`,
/// `layout-panel`).
fn themed(
    component: Component,
    vars: &LayoutVars,
    element: impl IntoElement,
    cx: &App,
) -> AnyElement {
    let props: &[(&str, &str)] = match vars.kind {
        Some(kind) => &[("container", kind)],
        None => &[],
    };
    scope(scoped_tokens(&cx.tokens(), component, props, cx), element)
}

/// The content of a [`Layout`], as Astryx's `LayoutContent`: inset by the
/// container's padding on the edges it shares with the container and by
/// the space between regions elsewhere. It scrolls when taller than the
/// Layout.
#[derive(IntoElement)]
pub struct LayoutContent {
    id: ElementId,
    landmark: Landmark,
    padding: Option<SpacingStep>,
    scrollable: bool,
    scroll: Option<ScrollHandle>,
    focus: Option<FocusHandle>,
    children: Vec<AnyElement>,
}

impl LayoutContent {
    /// Keyed by where it is called; give each content built in a loop its
    /// own [`id`](Self::id).
    #[track_caller]
    pub fn new() -> Self {
        Self {
            id: ElementId::CodeLocation(*core::panic::Location::caller()),
            landmark: Landmark::default(),
            padding: None,
            scrollable: true,
            scroll: None,
            focus: None,
            children: Vec::new(),
        }
    }

    /// The id its scroll position is kept by.
    #[must_use]
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = id.into();
        self
    }

    /// Padding on every edge, over the automatic insets; `S0`
    /// lets the content touch the edges.
    #[must_use]
    pub fn padding(mut self, padding: SpacingStep) -> Self {
        self.padding = Some(padding);
        self
    }

    /// Scrolls through `handle`, for an owner that moves its content.
    #[must_use]
    pub(crate) fn track_scroll(mut self, handle: &ScrollHandle) -> Self {
        self.scroll = Some(handle.clone());
        self
    }

    /// Takes focus through `handle`, for an owner that moves focus to it. It
    /// is a tab stop only while its content overflows.
    #[must_use]
    pub(crate) fn focus_handle(mut self, handle: FocusHandle) -> Self {
        self.focus = Some(handle);
        self
    }

    /// Whether the content scrolls, as it does by default. A child that
    /// scrolls instead takes the content's height with `h_full`: the content
    /// is not a flex container, so `flex_1` does nothing in it.
    #[must_use]
    pub fn scrollable(mut self, scrollable: bool) -> Self {
        self.scrollable = scrollable;
        self
    }
}

impl Default for LayoutContent {
    #[track_caller]
    fn default() -> Self {
        Self::new()
    }
}

impl ParentElement for LayoutContent {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for LayoutContent {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scroll = ScrollRegion::new(
            &self.id,
            self.scrollable,
            self.scroll,
            self.landmark,
            window,
            cx,
        );
        let t = cx.tokens();
        let (vars, corners, fallback) = region_vars(cx);
        let slot = slot_of(&vars);
        let [outer_x, outer_y] = vars.outer(fallback);
        let [inner_x, inner_y] = vars.inner(fallback);
        let padding = self.padding.map_or_else(
            || {
                let top = match (slot.has_header, slot.flush_start) {
                    (false, _) => outer_y,
                    (true, true) => 0.0,
                    (true, false) => inner_y,
                };
                let bottom = match (slot.has_footer, slot.flush_end) {
                    (false, _) => outer_y,
                    (true, true) => 0.0,
                    (true, false) => inner_y,
                };
                let left = if slot.has_start { inner_x } else { outer_x };
                let right = if slot.has_end { inner_x } else { outer_x };
                [top, right, bottom, left]
            },
            |p| [p.px(&t); 4],
        );
        let [pt, pr, pb, pl] = padding;
        let children = publish_children(self.children, padding, corners, vars);
        // Without panels the content spans the Layout, so it scrolls at the
        // Layout's edge, and aligns its children to the content width, which
        // counts its padding, as a header's does.
        let aligned = vars
            .content_width
            .filter(|_| !slot.has_start && !slot.has_end && self.padding != Some(SpacingStep::S0));
        let content = div()
            .flex_1()
            .min_h_0()
            .pt(px(pt))
            .pr(px(pr))
            .pb(px(pb))
            .pl(px(pl))
            .map(|this| match aligned {
                Some(width) => this.child(
                    div()
                        .w_full()
                        .max_w((width - px(pl + pr)).max(px(0.0)))
                        .mx_auto()
                        .children(children),
                ),
                None => this.children(children),
            });
        let tab_stop = self.scrollable && scroll.overflows;
        let content = content.when_some(self.focus, |this, focus| {
            this.track_focus(&focus.tab_stop(tab_stop))
        });
        let content = scroll.apply(self.id, content, self.scrollable);
        themed(Component::LayoutContent, &vars, content, cx)
    }
}

/// A side panel of a [`Layout`], as Astryx's `LayoutPanel`, in its
/// [`start`](Layout::start) or [`end`](Layout::end) slot: navigation, or
/// details beside the content. Without a divider it shares one gap with
/// the content. It scrolls when taller than the Layout.
#[derive(IntoElement)]
pub struct LayoutPanel {
    id: ElementId,
    landmark: Landmark,
    width: Option<Pixels>,
    has_divider: bool,
    padding: Option<SpacingStep>,
    scrollable: bool,
    /// The region it takes its width from.
    resizable: Option<PaneRegion>,
    children: Vec<AnyElement>,
}

impl LayoutPanel {
    /// Keyed by where it is called; give each panel built in a loop its
    /// own [`id`](Self::id).
    #[track_caller]
    pub fn new() -> Self {
        Self {
            id: ElementId::CodeLocation(*core::panic::Location::caller()),
            landmark: Landmark::default(),
            width: None,
            has_divider: false,
            padding: None,
            scrollable: true,
            resizable: None,
            children: Vec::new(),
        }
    }

    /// The id its scroll position is kept by.
    #[must_use]
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = id.into();
        self
    }

    #[must_use]
    pub fn width(mut self, width: impl Into<Pixels>) -> Self {
        self.width = Some(width.into());
        self
    }

    /// A line on the edge that faces the content.
    #[must_use]
    pub fn has_divider(mut self, has_divider: bool) -> Self {
        self.has_divider = has_divider;
        self
    }

    /// Padding on every edge, over the automatic insets and the
    /// gap shared with the content; `S0` lets the panel's content touch
    /// its edges.
    #[must_use]
    pub fn padding(mut self, padding: SpacingStep) -> Self {
        self.padding = Some(padding);
        self
    }

    /// Whether the panel scrolls, as it does by default.
    #[must_use]
    pub fn scrollable(mut self, scrollable: bool) -> Self {
        self.scrollable = scrollable;
        self
    }

    /// Take the width from `region`, over [`width`](Self::width), with its
    /// [`ResizeHandle`](super::ResizeHandle) beside the panel. While the
    /// region is collapsed the panel shows nothing, and focus inside it moves
    /// to the handle as it collapses.
    #[must_use]
    pub fn resizable(mut self, region: &Resizable) -> Self {
        self.width = Some(px(region.size()));
        self.resizable = Some(PaneRegion::new(region));
        self
    }

    /// The id it was given, or one that tells it from a panel the same line
    /// of a helper has made: its region's, or the slot it is in.
    fn own_id(&self, cx: &App) -> ElementId {
        if !matches!(self.id, ElementId::CodeLocation(_)) {
            return self.id.clone();
        }
        let of = |id: &ElementId, name: &'static str| {
            ElementId::NamedChild(Arc::new(id.clone()), name.into())
        };
        if let Some(region) = &self.resizable {
            return of(&region.id, "panel");
        }
        let slot = container::current(cx).and_then(|parent| parent.layout.slot);
        match slot.map(|slot| slot.area) {
            Some(LayoutArea::Start) => of(&self.id, "start"),
            Some(LayoutArea::End) => of(&self.id, "end"),
            _ => self.id.clone(),
        }
    }
}

impl Default for LayoutPanel {
    #[track_caller]
    fn default() -> Self {
        Self::new()
    }
}

impl ParentElement for LayoutPanel {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for LayoutPanel {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        self.id = self.own_id(cx);
        let slide = self
            .resizable
            .as_ref()
            .and_then(|region| region.slide(window, cx));
        if let Some(slide) = &slide {
            self.width = Some(slide.width);
        }
        let zero_width = self.width.is_some_and(|w| w <= px(0.0));
        let scrolls = self.scrollable && !zero_width;
        let scroll = ScrollRegion::new(&self.id, scrolls, None, self.landmark, window, cx);
        let t = cx.tokens();
        let (vars, corners, fallback) = region_vars(cx);
        let slot = slot_of(&vars);
        let [outer_x, outer_y] = vars.outer(fallback);
        let [inner_x, inner_y] = vars.inner(fallback);
        let area = vars.slot.map(|slot| slot.area);
        let (start, end) = (
            area == Some(LayoutArea::Start),
            area == Some(LayoutArea::End),
        );
        let mut padding = self.padding.map_or_else(
            || {
                [
                    if slot.has_header { inner_y } else { outer_y },
                    if end { outer_x } else { inner_x },
                    if slot.has_footer { inner_y } else { outer_y },
                    if start { outer_x } else { inner_x },
                ]
            },
            |p| [p.px(&t); 4],
        );
        if zero_width {
            padding[1] = 0.0;
            padding[3] = 0.0;
        }
        let [pt, pr, pb, pl] = padding;
        // Without a divider the panel overlaps the content's padding on the
        // side they share, so the two keep one gap.
        let collapse = !self.has_divider && self.padding.is_none() && !zero_width;
        let border = t.color.border.hsla();
        let collapsed = self.resizable.as_ref().is_some_and(|r| r.collapsed);
        let focus = self.resizable.as_ref().map(|region| {
            let focus = window
                .use_keyed_state(
                    ElementId::NamedChild(Arc::new(region.id.clone()), "panel-focus".into()),
                    cx,
                    |_, cx| cx.focus_handle(),
                )
                .read(cx)
                .clone();
            // Focus inside a collapsing panel goes to its handle before the
            // panel stops drawing what holds it.
            if collapsed
                && focus.contains_focused(window, cx)
                && let Some(handle) = resizable::handle_focus(&region.id, window)
            {
                window.defer(cx, move |window, cx| window.focus(&handle, cx));
            }
            focus
        });
        let children = if collapsed && slide.is_none() {
            Vec::new()
        } else {
            publish_children(self.children, padding, corners, vars)
        };
        let panel = div()
            .when_some(focus, |this, focus| this.track_focus(&focus))
            .flex_none()
            .when_some(self.width, |this, width| this.w(width))
            .pt(px(pt))
            .pr(px(pr))
            .pb(px(pb))
            .pl(px(pl))
            .when(self.has_divider && start, |this| {
                this.border_r(px(DIVIDER_WIDTH)).border_color(border)
            })
            .when(self.has_divider && end, |this| {
                this.border_l(px(DIVIDER_WIDTH)).border_color(border)
            })
            .when(slide.is_none(), |this| {
                this.when(collapse && start, |this| this.mr(px(-inner_x)))
                    .when(collapse && end, |this| this.ml(px(-inner_x)))
            })
            .children(children);
        let panel = scroll.apply(self.id, panel, scrolls);
        let panel = themed(Component::LayoutPanel, &vars, panel, cx);
        let Some(PaneSlide { width, shown }) = slide else {
            return panel;
        };
        // The edge that faces the content moves; the panel stays in place
        // behind it.
        div()
            .flex()
            .flex_none()
            .overflow_hidden()
            .w(width * shown)
            .when(end, |this| this.justify_end())
            .when(collapse && start, |this| this.mr(px(-inner_x * shown)))
            .when(collapse && end, |this| this.ml(px(-inner_x * shown)))
            .child(panel)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_builder() {
        let layout = Layout::new()
            .header(LayoutHeader::new().has_divider(true))
            .start(LayoutPanel::new())
            .content(LayoutContent::new())
            .end(LayoutPanel::new())
            .footer(LayoutFooter::new())
            .height(LayoutHeight::Auto)
            .padding(SpacingStep::S2)
            .content_width(px(640.0))
            .default_has_dividers(true);
        assert_eq!(
            layout.header.as_ref().and_then(|h| h.edge),
            Some(Some(true))
        );
        assert_eq!(layout.footer.as_ref().and_then(|f| f.edge), Some(None));
        assert!(layout.start.is_some() && layout.content.is_some() && layout.end.is_some());
        assert_eq!(layout.height, LayoutHeight::Auto);
        assert_eq!(layout.padding, Some(SpacingStep::S2));
        assert_eq!(layout.content_width, Some(px(640.0)));
        assert_eq!(layout.default_has_dividers, Some(true));
        // Any element fills a slot; only Astryx's headers and footers carry
        // a divider.
        assert_eq!(
            Layout::new().header(div()).header.and_then(|h| h.edge),
            None
        );
        assert_eq!(Layout::new().child("Body").children.len(), 1);
    }

    #[test]
    fn region_builders() {
        let header = LayoutHeader::new()
            .has_divider(true)
            .height(px(48.0))
            .padding(SpacingStep::S2)
            .padding_block_end(SpacingStep::S0)
            .child("Title");
        assert_eq!(header.has_divider, Some(true));
        assert_eq!(header.height, Some(px(48.0)));
        assert_eq!(
            (header.padding, header.padding_block_end),
            (Some(SpacingStep::S2), Some(SpacingStep::S0))
        );
        assert_eq!(header.children.len(), 1);

        let footer = LayoutFooter::new()
            .has_divider(false)
            .padding(SpacingStep::S1);
        assert_eq!(
            (footer.has_divider, footer.padding),
            (Some(false), Some(SpacingStep::S1))
        );

        let content = LayoutContent::new()
            .id("c")
            .padding(SpacingStep::S0)
            .scrollable(false);
        assert_eq!(content.id, ElementId::from("c"));
        assert_eq!(
            (content.padding, content.scrollable),
            (Some(SpacingStep::S0), false)
        );
        // Two contents built in different places keep apart.
        assert_ne!(LayoutContent::new().id, LayoutContent::new().id);

        let panel = LayoutPanel::new()
            .width(px(240.0))
            .has_divider(true)
            .padding(SpacingStep::S0_5)
            .scrollable(false);
        assert_eq!(panel.width, Some(px(240.0)));
        assert!(panel.has_divider && !panel.scrollable);
        assert_eq!(panel.padding, Some(SpacingStep::S0_5));

        let header = LayoutHeader::new().id("h").role(Role::Banner).label("Top");
        assert_eq!(header.id, ElementId::from("h"));
        assert_eq!(header.landmark.role, Some(Role::Banner));
        assert_eq!(header.landmark.label.as_deref(), Some("Top"));
        let footer = LayoutFooter::new().role(Role::ContentInfo);
        assert_eq!(footer.landmark.role, Some(Role::ContentInfo));
        let content = LayoutContent::new().role(Role::Main).label("Inbox");
        assert_eq!(content.landmark.role, Some(Role::Main));
        let panel = LayoutPanel::new().label("Details");
        assert_eq!(panel.landmark.label.as_deref(), Some("Details"));
    }

    #[test]
    fn scroll_regions_are_groups_while_they_overflow() {
        assert_eq!(scroll_region_role(None, false), (None, false));
        assert_eq!(scroll_region_role(None, true), (Some(Role::Group), true));
        assert_eq!(
            scroll_region_role(Some(Role::Main), true),
            (Some(Role::Main), false)
        );
    }
}
