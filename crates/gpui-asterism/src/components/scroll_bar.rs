//! The scrollbar of a scroll container, drawn over its content.

use asterism_tokens::Color;
use gpui::{
    App, InteractiveElement, IntoElement, Overflow, RenderOnce, ScrollHandle, Styled as _, Window,
    base::{LayoutDirection, Scrollbar, ScrollbarAxis, ScrollbarMode, ScrollbarPlacement, Theme},
    canvas,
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

/// The scrollbar of the container `handle` tracks, as its last child.
#[derive(IntoElement)]
pub(super) struct ScrollBar {
    handle: ScrollHandle,
    axis: ScrollbarAxis,
    thumb: Option<Color>,
}

impl ScrollBar {
    pub(super) fn new(handle: &ScrollHandle, axis: ScrollbarAxis) -> Self {
        Self {
            handle: handle.clone(),
            axis,
            thumb: None,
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
        Scrollbar::new(&self.handle)
            .axis(self.axis)
            .placement(placement)
            .when(always, |this| this.mode(ScrollbarMode::Always))
            .when_some(self.thumb, |this, color| {
                this.styles(|styles| styles.thumb(|thumb| thumb.bg(color.hsla())))
            })
    }
}
