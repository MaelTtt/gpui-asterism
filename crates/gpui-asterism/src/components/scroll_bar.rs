//! The scrollbar of a scroll container, drawn over its content.

use asterism_tokens::Color;
use gpui::{
    App, Bounds, InteractiveElement, IntoElement, Overflow, Pixels, Point, RenderOnce,
    ScrollHandle, Size, Styled as _, Window,
    base::{
        LayoutDirection, Scrollbar, ScrollbarAxis, ScrollbarHandle, ScrollbarMode,
        ScrollbarPlacement, Theme,
    },
    canvas, point,
    prelude::FluentBuilder as _,
    px,
};

use crate::theme::ColorExt as _;

/// Hides every scrollbar, as parity's web captures do (Chrome's
/// `--hide-scrollbars`).
struct HiddenScrollbars;

impl gpui::Global for HiddenScrollbars {}

#[doc(hidden)]
pub fn hide_scrollbars(cx: &mut App) {
    cx.set_global(HiddenScrollbars);
}

/// The axes `element` scrolls along. GPUI's handle reports how far the
/// content overflows even along an axis that does not scroll.
pub(super) fn scrolled_axes(element: &mut impl InteractiveElement) -> Option<ScrollbarAxis> {
    let overflow = &element.interactivity().base_style.overflow;
    match (overflow.x, overflow.y) {
        (Some(Overflow::Scroll), Some(Overflow::Scroll)) => Some(ScrollbarAxis::Both),
        (Some(Overflow::Scroll), _) => Some(ScrollbarAxis::Horizontal),
        (_, Some(Overflow::Scroll)) => Some(ScrollbarAxis::Vertical),
        _ => None,
    }
}

/// A container's handle for what GPUI Base does with places in the window.
///
/// The offset of a container that lays its content out right to left (`rtl`)
/// counts from its right edge; GPUI Base reads one from the left.
#[derive(Clone)]
pub(super) struct PhysicalScroll {
    pub(super) handle: ScrollHandle,
    pub(super) rtl: bool,
}

impl PhysicalScroll {
    /// `offset` counted from the other edge, if the container turns.
    fn turned(&self, offset: Point<Pixels>) -> Point<Pixels> {
        if self.rtl {
            point(-self.handle.max_offset().x - offset.x, offset.y)
        } else {
            offset
        }
    }
}

impl ScrollbarHandle for PhysicalScroll {
    fn viewport_bounds(&self) -> Bounds<Pixels> {
        self.handle.bounds()
    }

    fn offset(&self) -> Point<Pixels> {
        self.turned(self.handle.offset())
    }

    fn set_offset(&self, offset: Point<Pixels>) {
        self.handle.set_offset(self.turned(offset));
    }

    fn content_size(&self) -> Size<Pixels> {
        ScrollbarHandle::content_size(&self.handle)
    }
}

/// The scrollbar of the container `handle` tracks, as its last child.
#[derive(IntoElement)]
pub(super) struct ScrollBar {
    handle: ScrollHandle,
    axis: ScrollbarAxis,
    thumb: Option<Color>,
    rtl: bool,
}

impl ScrollBar {
    /// For a container that lays its content out right to left if `rtl`.
    pub(super) fn new(handle: &ScrollHandle, axis: ScrollbarAxis, rtl: bool) -> Self {
        Self {
            handle: handle.clone(),
            axis,
            thumb: None,
            rtl,
        }
    }

    /// Colors the thumb, as CSS `scrollbar-color` does.
    pub(super) fn thumb(mut self, color: Color) -> Self {
        self.thumb = Some(color);
        self
    }
}

impl RenderOnce for ScrollBar {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        canvas(
            move |bounds, window, cx| {
                // The container has measured its content by now, so one whose
                // content fits does without a bar: building one is most of
                // its cost, and a page can hold dozens of such containers.
                if cx.has_global::<HiddenScrollbars>() || !self.overflows() {
                    return None;
                }
                let mut bar = self.bar(cx).into_any_element();
                bar.prepaint_as_root(bounds.origin, bounds.size.into(), window, cx);
                Some(bar)
            },
            |_, bar, window, cx| {
                if let Some(mut bar) = bar {
                    bar.paint(window, cx);
                }
            },
        )
        // Takes no room, so it never makes the content overflow: the bar
        // places itself from the handle's viewport.
        .absolute()
        .size_0()
    }
}

impl ScrollBar {
    fn overflows(&self) -> bool {
        let max = self.handle.max_offset();
        (self.axis.has_horizontal() && max.x > px(0.0))
            || (self.axis.has_vertical() && max.y > px(0.0))
    }

    fn bar(&self, cx: &App) -> Scrollbar {
        // Linux has no such setting, and GPUI answers `false` there.
        let always = cfg!(any(target_os = "macos", target_os = "windows"))
            && Theme::global(cx).scrollbar.mode() == ScrollbarMode::Scrolling
            && !cx.should_auto_hide_scrollbars();
        let placement = if LayoutDirection::global(cx).is_rtl() {
            ScrollbarPlacement::BottomLeft
        } else {
            ScrollbarPlacement::BottomRight
        };
        let handle = PhysicalScroll {
            handle: self.handle.clone(),
            rtl: self.rtl,
        };
        Scrollbar::new(&handle)
            .axis(self.axis)
            .placement(placement)
            .when(always, |this| this.mode(ScrollbarMode::Always))
            .when_some(self.thumb, |this, color| {
                this.styles(|styles| styles.thumb(|thumb| thumb.bg(color.hsla())))
            })
    }
}
