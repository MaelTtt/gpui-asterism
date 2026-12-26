//! Astryx's `ScrollableArea`: a scroll viewport with a padded content box,
//! a tab stop while it scrolls, and keyboard scrolling.

use std::sync::Arc;

use asterism_tokens::Component;
use gpui::{
    AnyElement, App, ElementId, FocusHandle, InteractiveElement as _, IntoElement, KeyDownEvent,
    Length, ParentElement, Pixels, Point, Refineable as _, RenderOnce, Role, ScrollHandle,
    SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, Window,
    base::{ScrollbarAxis, TestSupportExt as _},
    point,
    prelude::FluentBuilder as _,
    px, relative,
};

use crate::mirror::{div, is_rtl};

use super::{
    AstryxValue as _, SpacingStep, astryx_values, focus::ControlFocus, scroll_bar::ScrollBar,
    scroll_chain::ContainScroll as _,
};
use crate::{
    container::{self, Container},
    scope::{scope, scoped_tokens},
    theme::ActiveTheme as _,
};

/// The axis or axes a [`ScrollableArea`] scrolls along, as Astryx's logical
/// `axis`: inline is horizontal and block vertical in left-to-right text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ScrollAxis {
    Inline,
    #[default]
    Block,
    Both,
}

astryx_values!(ScrollAxis {
    Inline => "inline",
    Block => "block",
    Both => "both",
});

impl ScrollAxis {
    fn inline(self) -> bool {
        self != Self::Block
    }

    fn block(self) -> bool {
        self != Self::Inline
    }

    fn scrollbars(self) -> ScrollbarAxis {
        match self {
            Self::Inline => ScrollbarAxis::Horizontal,
            Self::Block => ScrollbarAxis::Vertical,
            Self::Both => ScrollbarAxis::Both,
        }
    }
}

/// How assistive technology presents a [`ScrollableArea`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ScrollableAreaRole {
    /// An ordinary named scroll container.
    #[default]
    Group,
    /// A landmark, listed in screen readers' landmark navigation.
    Region,
}

astryx_values!(ScrollableAreaRole {
    Group => "group",
    Region => "region",
});

/// How far an arrow key scrolls, as Chrome scrolls a focused viewport.
const LINE_STEP: f32 = 40.0;
/// The share of the viewport Page Up and Page Down scroll, as Chrome does.
const PAGE_SHARE: f32 = 0.875;

/// A scroll viewport around a padded content box, as Astryx's
/// `ScrollableArea`. It scrolls along `axis` when its content overflows, and
/// then becomes a tab stop named by its label that arrow, Page, Home, End
/// and Space keys scroll. Its padding reaches full-bleed children as a
/// container's does.
///
/// ```no_run
/// # use gpui_asterism::*;
/// ScrollableArea::new("log", "Build log")
///     .height(px(200.0))
///     .child(Text::new("Compiling gpui-asterism"));
/// ```
#[derive(IntoElement)]
pub struct ScrollableArea {
    id: ElementId,
    label: SharedString,
    axis: ScrollAxis,
    role: ScrollableAreaRole,
    width: Option<Length>,
    height: Option<Length>,
    max_width: Option<Length>,
    min_height: Option<Length>,
    max_height: Option<Length>,
    ring_inside: Option<[f32; 2]>,
    padding: SpacingStep,
    padding_inline: Option<SpacingStep>,
    padding_inline_start: Option<SpacingStep>,
    padding_inline_end: Option<SpacingStep>,
    padding_block: Option<SpacingStep>,
    padding_block_start: Option<SpacingStep>,
    padding_block_end: Option<SpacingStep>,
    full_bleed: bool,
    scroll_handle: Option<ScrollHandle>,
    /// Whether content of an inline-scrolling area takes the viewport's
    /// width, and overflows it only by what cannot wrap.
    wraps: bool,
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl Styled for ScrollableArea {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ScrollableArea {
    /// A block-scrolling area; `label` names it while it scrolls.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            axis: ScrollAxis::default(),
            role: ScrollableAreaRole::default(),
            width: None,
            height: None,
            max_width: None,
            min_height: None,
            max_height: None,
            ring_inside: None,
            padding: SpacingStep::S0,
            padding_inline: None,
            padding_inline_start: None,
            padding_inline_end: None,
            padding_block: None,
            padding_block_start: None,
            padding_block_end: None,
            full_bleed: false,
            scroll_handle: None,
            wraps: false,
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    #[must_use]
    pub(crate) fn wraps(mut self) -> Self {
        self.wraps = true;
        self
    }

    #[must_use]
    pub fn axis(mut self, axis: ScrollAxis) -> Self {
        self.axis = axis;
        self
    }

    #[must_use]
    pub fn role(mut self, role: ScrollableAreaRole) -> Self {
        self.role = role;
        self
    }

    #[must_use]
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = Some(width.into());
        self
    }

    #[must_use]
    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.height = Some(height.into());
        self
    }

    #[must_use]
    pub fn max_width(mut self, max_width: impl Into<Length>) -> Self {
        self.max_width = Some(max_width.into());
        self
    }

    #[must_use]
    pub fn min_height(mut self, min_height: impl Into<Length>) -> Self {
        self.min_height = Some(min_height.into());
        self
    }

    /// How tall the viewport grows with its content before it scrolls.
    #[must_use]
    pub(crate) fn max_height(mut self, max_height: impl Into<Length>) -> Self {
        self.max_height = Some(max_height.into());
        self
    }

    /// Draws the focus ring inside the viewport, for one its parent clips.
    /// `corners` are the parent's inner radii at the viewport's top and
    /// bottom: GPUI clips to a rectangle, so the ring rounds itself.
    #[must_use]
    pub(crate) fn ring_inside(mut self, corners: [f32; 2]) -> Self {
        self.ring_inside = Some(corners);
        self
    }

    /// The content's padding on every edge.
    #[must_use]
    pub fn padding(mut self, padding: SpacingStep) -> Self {
        self.padding = padding;
        self
    }

    /// The content's start and end padding, over [`padding`](Self::padding).
    #[must_use]
    pub fn padding_inline(mut self, padding: SpacingStep) -> Self {
        self.padding_inline = Some(padding);
        self
    }

    #[must_use]
    pub fn padding_inline_start(mut self, padding: SpacingStep) -> Self {
        self.padding_inline_start = Some(padding);
        self
    }

    #[must_use]
    pub fn padding_inline_end(mut self, padding: SpacingStep) -> Self {
        self.padding_inline_end = Some(padding);
        self
    }

    /// The content's top and bottom padding, over [`padding`](Self::padding).
    #[must_use]
    pub fn padding_block(mut self, padding: SpacingStep) -> Self {
        self.padding_block = Some(padding);
        self
    }

    #[must_use]
    pub fn padding_block_start(mut self, padding: SpacingStep) -> Self {
        self.padding_block_start = Some(padding);
        self
    }

    #[must_use]
    pub fn padding_block_end(mut self, padding: SpacingStep) -> Self {
        self.padding_block_end = Some(padding);
        self
    }

    /// Lets the viewport reach past the padding of the container around it.
    #[must_use]
    pub fn full_bleed(mut self, full_bleed: bool) -> Self {
        self.full_bleed = full_bleed;
        self
    }

    /// Scrolls with `handle`, so that the app can read and set how far.
    #[must_use]
    pub fn scroll_handle(mut self, handle: &ScrollHandle) -> Self {
        self.scroll_handle = Some(handle.clone());
        self
    }

    /// The content padding's steps: top, right, bottom and left, the
    /// narrowest setting winning on each edge.
    fn padding_steps(&self) -> [SpacingStep; 4] {
        let inline = self.padding_inline.unwrap_or(self.padding);
        let block = self.padding_block.unwrap_or(self.padding);
        [
            self.padding_block_start.unwrap_or(block),
            self.padding_inline_end.unwrap_or(inline),
            self.padding_block_end.unwrap_or(block),
            self.padding_inline_start.unwrap_or(inline),
        ]
    }
}

impl ParentElement for ScrollableArea {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

/// Whether `handle`'s content overflows along the requested axes.
fn scrolls(handle: &ScrollHandle, axis: ScrollAxis) -> bool {
    let max = handle.max_offset();
    (axis.inline() && max.x > px(0.0)) || (axis.block() && max.y > px(0.0))
}

/// Whether a key pressed in a container that scrolls is for the control
/// inside that has the focus, and not for the container with `focus`: Space
/// presses a button and types in a field.
pub(super) fn is_for_a_control(event: &KeyDownEvent, focus: &FocusHandle, window: &Window) -> bool {
    event.keystroke.key == "space" && !focus.is_focused(window)
}

/// Where a key moves a viewport's scroll offset, GPUI's offsets running
/// from zero down to minus the most it scrolls; `None` for other keys.
pub(super) fn key_scroll(
    key: &str,
    shift: bool,
    offset: Point<Pixels>,
    max: Point<Pixels>,
    page: Point<Pixels>,
    axis: ScrollAxis,
) -> Option<Point<Pixels>> {
    let (x, y) = (
        axis.inline() && max.x > px(0.0),
        axis.block() && max.y > px(0.0),
    );
    let line = px(LINE_STEP);
    let page_y = page.y * PAGE_SHARE;
    let next = match key {
        "up" if y => point(offset.x, offset.y + line),
        "down" if y => point(offset.x, offset.y - line),
        "left" if x => point(offset.x + line, offset.y),
        "right" if x => point(offset.x - line, offset.y),
        "pageup" if y => point(offset.x, offset.y + page_y),
        "pagedown" if y => point(offset.x, offset.y - page_y),
        "space" if y && shift => point(offset.x, offset.y + page_y),
        "space" if y => point(offset.x, offset.y - page_y),
        "home" if y => point(offset.x, px(0.0)),
        "end" if y => point(offset.x, -max.y),
        "home" if x => point(px(0.0), offset.y),
        "end" if x => point(-max.x, offset.y),
        _ => return None,
    };
    Some(point(
        next.x.clamp(-max.x, px(0.0)),
        next.y.clamp(-max.y, px(0.0)),
    ))
}

impl RenderOnce for ScrollableArea {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let base = cx.tokens();
        let axis = self.axis;
        let scoped = scoped_tokens(
            &base,
            Component::ScrollableArea,
            &[("axis", axis.astryx_name())],
            cx,
        );
        let t = scoped.clone().unwrap_or(base);
        let key = ElementId::NamedChild(Arc::new(self.id.clone()), "scroll".into());
        let own = self.scroll_handle.clone();
        let handle = own.unwrap_or_else(|| {
            window
                .use_keyed_state(key, cx, |_, _| ScrollHandle::new())
                .read(cx)
                .clone()
        });
        let scrollable = scrolls(&handle, axis);
        let focus = ControlFocus::new(&self.id, !scrollable, window, cx);
        let padding = self.padding_steps().map(|step| step.px(&t));
        let outer = container::current(cx);
        // A full-bleed viewport reaches past its container's padding: the
        // top only as the container's first child, the bottom as its last.
        let bleed = self
            .full_bleed
            .then_some(outer)
            .flatten()
            .map(|c| {
                [
                    if c.first { c.padding[0] } else { 0.0 },
                    c.padding[1],
                    if c.last { c.padding[2] } else { 0.0 },
                    c.padding[3],
                ]
            })
            .unwrap_or_default();
        let layout = outer.map(|c| c.layout).unwrap_or_default();
        let last = self.children.len().saturating_sub(1);
        let children = self.children.into_iter().enumerate().map(|(i, child)| {
            container::publish(
                Container {
                    padding,
                    first: i == 0,
                    last: i == last,
                    layout,
                    ..Container::default()
                },
                child,
            )
        });
        let [top, right, bottom, left] = padding;
        let content = div()
            .flex()
            .flex_col()
            // A flex item is at least as wide as its min-content.
            .map(|this| match self.wraps {
                true => this.flex_1(),
                false => this.flex_none().min_w(relative(1.0)),
            })
            .min_h(relative(1.0))
            // Astryx sizes the content to its max-content width along the
            // inline axis; GPUI lays a scroll container's children out in
            // its width, so its text keeps to one line instead.
            .when(axis.inline() && !self.wraps, |this| {
                this.whitespace_nowrap()
            })
            .pt(px(top))
            .pr(px(right))
            .pb(px(bottom))
            .pl(px(left))
            .children(children);
        let watched = handle.clone();
        let (keys, own) = (handle.clone(), focus.handle.clone());
        let rtl = is_rtl();
        let viewport = div()
            .on_children_prepainted(move |_, window, _| {
                if scrolls(&watched, axis) != scrollable {
                    // `refresh` is ignored while the window draws.
                    window.request_animation_frame();
                }
            })
            .id(self.id.clone())
            .test_support()
            .role(match self.role {
                ScrollableAreaRole::Group => Role::Group,
                ScrollableAreaRole::Region => Role::Region,
            })
            .aria_label(self.label)
            .track_focus(&focus.handle.clone().tab_stop(scrollable))
            .size_full()
            .when_some(self.max_height, |this, max| this.h_auto().max_h(max))
            .flex()
            .when(axis.block() && !axis.inline(), |this| this.flex_col())
            // Stretched to the viewport's height, the content would never
            // overflow it.
            .when(axis == ScrollAxis::Both, |this| this.items_start())
            .map(|this| match axis {
                ScrollAxis::Inline => this.overflow_x_scroll(),
                ScrollAxis::Block => this.overflow_y_scroll(),
                ScrollAxis::Both => this.overflow_scroll(),
            })
            .track_scroll(&handle)
            .contain_scroll(&handle)
            .on_key_down(move |event: &KeyDownEvent, window, cx| {
                let keystroke = &event.keystroke;
                let modifiers = keystroke.modifiers;
                if modifiers.control
                    || modifiers.alt
                    || modifiers.platform
                    || is_for_a_control(event, &own, window)
                {
                    return;
                }
                let page = keys.bounds().size;
                // The offset counts from the side the content starts at.
                let key = match keystroke.key.as_str() {
                    "left" if rtl => "right",
                    "right" if rtl => "left",
                    key => key,
                };
                if let Some(offset) = key_scroll(
                    key,
                    modifiers.shift,
                    keys.offset(),
                    keys.max_offset(),
                    point(page.width, page.height),
                    axis,
                ) {
                    keys.set_offset(offset);
                    cx.stop_propagation();
                    window.refresh();
                }
            })
            .child(content)
            .child(ScrollBar::new(&handle, axis.scrollbars(), rtl).thumb(t.color.neutral));
        let area = div()
            .relative()
            .flex()
            .flex_col()
            .when_some(self.width, |this, width| this.w(width))
            .when_some(self.height, |this, height| this.h(height))
            .when_some(self.max_width, |this, max| this.max_w(max))
            .when_some(self.min_height, |this, min| this.min_h(min))
            .mt(px(-bleed[0]))
            .mr(px(-bleed[1]))
            .mb(px(-bleed[2]))
            .ml(px(-bleed[3]))
            .map(|mut this| {
                this.style().refine(&self.style);
                this
            })
            .child(viewport)
            .children(match self.ring_inside {
                Some([top, bottom]) => focus
                    .inset_ring(&t, t.focus.outline_color, 0.0)
                    .map(|ring| ring.rounded_t(px(top)).rounded_b(px(bottom))),
                None => focus.ring(&t, t.focus.outline_color, 0.0, 0.0),
            });
        scope(scoped, area)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder() {
        let area = ScrollableArea::new("log", "Activity")
            .axis(ScrollAxis::Both)
            .role(ScrollableAreaRole::Region)
            .height(px(120.0))
            .padding(SpacingStep::S2)
            .padding_inline(SpacingStep::S4)
            .padding_block_end(SpacingStep::S0)
            .full_bleed(true);
        assert_eq!(area.axis, ScrollAxis::Both);
        assert!(area.full_bleed);
        assert_eq!(
            area.padding_steps(),
            [
                SpacingStep::S2,
                SpacingStep::S4,
                SpacingStep::S0,
                SpacingStep::S4
            ]
        );
    }

    #[test]
    fn keys_scroll_only_the_axes_that_overflow() {
        let max = point(px(0.0), px(300.0));
        let page = point(px(200.0), px(160.0));
        let at = |y: f32| point(px(0.0), px(y));
        let key = |k: &str, y: f32| key_scroll(k, false, at(y), max, page, ScrollAxis::Block);
        assert_eq!(key("down", 0.0), Some(at(-40.0)));
        assert_eq!(key("up", 0.0), Some(at(0.0)), "clamped at the start");
        assert_eq!(key("pagedown", 0.0), Some(at(-140.0)));
        assert_eq!(key("end", 0.0), Some(at(-300.0)));
        assert_eq!(key("down", -290.0), Some(at(-300.0)), "clamped at the end");
        assert_eq!(key("right", 0.0), None, "no inline overflow");
        assert_eq!(
            key_scroll("space", true, at(-200.0), max, page, ScrollAxis::Block),
            Some(at(-60.0))
        );
        assert_eq!(key("a", 0.0), None);
    }
}
