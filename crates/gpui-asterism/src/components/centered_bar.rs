//! The three regions of a bar with content at its middle, for [`TopNav`] and
//! [`Toolbar`].
//!
//! [`TopNav`]: super::TopNav
//! [`Toolbar`]: super::Toolbar

use gpui::{
    AlignItems, AnyElement, App, AvailableSpace, Bounds, Display, Element, ElementId,
    FlexDirection, FlexWrap, GlobalElementId, InspectorElementId, IntoElement, LayoutId, Length,
    Pixels, Position, Style, Styled as _, Window, px, relative, size,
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
}

impl CenteredBar {
    pub(super) fn new(regions: [Div; 3]) -> Self {
        Self {
            regions: regions
                .map(|region| region.flex_grow(1.0).min_w_0().into_any_element())
                .map(mirror::child),
            gap: Pixels::ZERO,
            align: AlignItems::Center,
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
        let scale = window.scale_factor();
        px((f32::from(width) * scale - 1.0 / TIMES).ceil() / scale)
    }

    /// A node without a height that asks for `natural`, or for `least` where
    /// its parent asks how narrow it can be.
    fn asks(least: Pixels, natural: Pixels, window: &mut Window) -> LayoutId {
        window.request_measured_layout(Style::default(), move |known, available, _, _| {
            let asked = match available.width {
                AvailableSpace::MinContent => least,
                _ => natural,
            };
            size(known.width.unwrap_or(asked), Pixels::ZERO)
        })
    }
}

/// A column that is `width` wide.
fn column(width: Length) -> Style {
    let mut style = Style {
        display: Display::Flex,
        flex_direction: FlexDirection::Column,
        ..Style::default()
    };
    style.size.width = width;
    style
}

impl Element for CenteredBar {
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
        let regions = self
            .regions
            .each_mut()
            .map(|region| region.request_layout(window, cx));
        let least =
            regions.map(|region| Self::measure(region, AvailableSpace::MinContent, window, cx));
        let natural =
            regions.map(|region| Self::measure(region, AvailableSpace::MaxContent, window, cx));

        // As narrow as its content on one line, or as the bar when that is
        // narrower: a limit applies to a flex item's automatic minimum.
        let side = |i: usize, window: &mut Window, cx: &mut App| {
            let asks = Self::asks(natural[i], natural[i], window);
            let mut style = Style {
                flex_grow: 1.0,
                flex_basis: Pixels::ZERO.into(),
                ..column(Length::Auto)
            };
            style.max_size.width = relative(1.0).into();
            window.request_layout(style, [asks, regions[i]], cx)
        };
        let start = side(0, window, cx);
        let end = side(2, window, cx);
        let mut center = Style {
            flex_grow: CENTER_GROW,
            flex_basis: least[1].into(),
            ..column(Length::Auto)
        };
        center.min_size.width = Pixels::ZERO.into();
        center.max_size.width = natural[1].into();
        let center = window.request_layout(center, [regions[1]], cx);

        // The bar fills its parent and has no say in its width: the sides
        // would ask for their content on one line where they can wrap it.
        let mut bar = Style {
            display: Display::Flex,
            flex_grow: 1.0,
            flex_wrap: FlexWrap::Wrap,
            align_items: Some(self.align),
            gap: size(self.gap.into(), self.gap.into()),
            ..Style::default()
        };
        bar.size.width = Pixels::ZERO.into();
        bar.min_size.width = relative(1.0).into();
        let bar = window.request_layout(bar, [start, center, end], cx);
        let widest = least.into_iter().fold(Pixels::ZERO, Pixels::max);
        let line = natural.into_iter().sum::<Pixels>() + self.gap * 2.0;
        let asks = Self::asks(widest, line, window);
        let layout = window.request_layout(column(relative(1.0).into()), [asks, bar], cx);
        (layout, ())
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
        (): &mut (),
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        for region in &mut self.regions {
            region.paint(window, cx);
        }
    }
}
