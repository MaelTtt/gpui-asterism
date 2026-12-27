//! The three regions of a bar with content at its middle, for [`TopNav`] and
//! [`Toolbar`].
//!
//! [`TopNav`]: super::TopNav
//! [`Toolbar`]: super::Toolbar

use std::{cell::Cell, rc::Rc};

use gpui::{
    AlignItems, AnyElement, App, AvailableSpace, Bounds, Display, Element, ElementId, FlexWrap,
    GlobalElementId, InspectorElementId, IntoElement, LayoutId, Length, Pixels, Position, Size,
    Style, Styled as _, Window, px, relative, size,
};

use crate::mirror::{self, Div};

/// The share of the free width a bar's center takes before its sides
/// (`styles.centerContent` in `TopNav.tsx`, `centerSlot` in `Toolbar.tsx`).
const CENTER_GROW: f32 = 1000.0;

/// The outer two regions share the free width equally, each at least as wide
/// as its content on one line, so the middle one is centered until they leave
/// it no room; the bar wraps when the three do not fit (`styles.leftSection`,
/// `centerContent` and `rightSection` in `TopNav.tsx`, `sideLane` and
/// `centerSlot` in `Toolbar.tsx`).
///
/// GPUI has no `fit-content` or `min-content` sizes, so it measures each
/// region before asking for the bar's own layout.
pub(super) struct CenteredBar {
    regions: [AnyElement; 3],
    gap: Pixels,
    align: AlignItems,
    /// The bar's width in the last frame, which a region is never wider
    /// than.
    width: Rc<Cell<Option<Pixels>>>,
}

impl CenteredBar {
    /// `id` keeps the bar's width from one frame to the next.
    pub(super) fn new(
        id: impl Into<ElementId>,
        regions: [Div; 3],
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let width = window
            .use_keyed_state(id.into(), cx, |_, _| Rc::new(Cell::new(None)))
            .read(cx)
            .clone();
        Self {
            regions: regions
                .map(|region| region.flex_grow(1.0).min_w_0().into_any_element())
                .map(mirror::child),
            gap: Pixels::ZERO,
            align: AlignItems::Center,
            width,
        }
    }

    /// The space between the regions, and between the lines they wrap to.
    pub(super) fn gap(mut self, gap: Pixels) -> Self {
        self.gap = gap;
        self
    }

    /// Makes the regions of a line as high as each other.
    pub(super) fn stretched(mut self) -> Self {
        self.align = AlignItems::Stretch;
        self
    }

    /// The width `region` takes on its own in `space`, up to the next device
    /// pixel. It is measured in a box of its own, as GPUI keeps the position
    /// a node was first read at.
    ///
    /// GPUI rounds the bounds it gives to device pixels, and a region a
    /// fraction of one too narrow cuts or wraps its text: this reads them on
    /// a box many times as wide.
    fn measure(
        region: LayoutId,
        space: AvailableSpace,
        window: &mut Window,
        cx: &mut App,
    ) -> Pixels {
        const TIMES: f32 = 64.0;
        let mut wide = Style {
            position: Position::Absolute,
            ..Style::default()
        };
        wide.size.width = relative(TIMES).into();
        let wide = window.request_layout(wide, [], cx);
        let style = Style {
            display: Display::Flex,
            ..Style::default()
        };
        let probe = window.request_layout(style, [region, wide], cx);
        window.compute_layout(probe, size(space, AvailableSpace::MaxContent), cx);
        let width = window.layout_bounds(wide).size.width / TIMES;
        // A length asked for is rounded as well.
        let scale = window.scale_factor();
        px((f32::from(width) * scale - 1.0 / TIMES).ceil() / scale)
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
            display: Display::Flex,
            flex_grow: grow,
            flex_shrink: 1.0,
            flex_basis: basis.into(),
            min_size: Size {
                width: min.into(),
                ..Style::default().min_size
            },
            max_size: Size {
                width: max.map_or(Length::Auto, Into::into),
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
            display: Display::Flex,
            flex_wrap: FlexWrap::Wrap,
            align_items: Some(self.align),
            gap: size(self.gap.into(), self.gap.into()),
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
