//! The scrollbar of a scroll container, drawn over its content.

use asterism_tokens::Color;
use gpui::{
    App, InteractiveElement, IntoElement, Overflow, ParentElement as _, RenderOnce, ScrollHandle,
    Styled as _, Window,
    base::{LayoutDirection, Scrollbar, ScrollbarAxis, ScrollbarMode, ScrollbarPlacement, Theme},
    div,
    prelude::FluentBuilder as _,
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
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        // Takes no room, so it never makes the content overflow: the bar
        // places itself from the handle's viewport.
        let holder = div().absolute().size_0();
        if cx.has_global::<HiddenScrollbars>() {
            return holder;
        }
        // Linux has no such setting, and GPUI answers `false` there.
        let always = cfg!(any(target_os = "macos", target_os = "windows"))
            && Theme::global(cx).scrollbar.mode() == ScrollbarMode::Scrolling
            && !cx.should_auto_hide_scrollbars();
        let placement = if LayoutDirection::global(cx).is_rtl() {
            ScrollbarPlacement::BottomLeft
        } else {
            ScrollbarPlacement::BottomRight
        };
        holder.child(
            Scrollbar::new(&self.handle)
                .axis(self.axis)
                .placement(placement)
                .when(always, |this| this.mode(ScrollbarMode::Always))
                .when_some(self.thumb, |this, color| {
                    this.styles(|styles| styles.thumb(|thumb| thumb.bg(color.hsla())))
                }),
        )
    }
}
