//! `useTableStickyColumns`: a row whose leading and trailing runs of cells
//! stay at the edges of the table's scroll area, as CSS `position: sticky`
//! keeps Astryx's pinned cells there.

use std::{cell::RefCell, rc::Rc, time::Instant};

use gpui::{
    AnyElement, App, Bounds, ContentMask, Corners, Display, Element, ElementId, FlexDirection,
    GlobalElementId, Hitbox, HitboxBehavior, Hsla, InspectorElementId, LayoutId, Pixels,
    ScrollHandle, Style, Window, fill, linear_color_stop, linear_gradient, point, px, relative,
    size,
};

use super::table::css_ease;

/// The soft shadow a pinned run casts over the scrolled columns
/// (`useTableStickyColumns.tsx`: `SHADOW_WIDTH`).
const SHADOW_WIDTH: f32 = 6.0;
/// The shadow's `transition: opacity 150ms ease`. Under reduced motion it
/// shows and hides at once.
const SHADOW_FADE_SECONDS: f32 = 0.15;
/// How far the content must hide behind an edge for its shadow to show
/// (the scroll listener's tolerance of 1px).
const SHADOW_TOLERANCE: f32 = 1.0;

/// One edge shadow's opacity, eased toward shown or hidden.
#[derive(Default)]
struct ShadowFade {
    shown: Option<bool>,
    from: f32,
    since: Option<Instant>,
}

impl ShadowFade {
    fn current(&self) -> (f32, bool) {
        let target = if self.shown == Some(true) { 1.0 } else { 0.0 };
        match self.since {
            Some(since) => {
                let progress = since.elapsed().as_secs_f32() / SHADOW_FADE_SECONDS;
                if progress >= 1.0 {
                    (target, false)
                } else {
                    (self.from + (target - self.from) * css_ease(progress), true)
                }
            }
            None => (target, false),
        }
    }

    /// The opacity to paint, and whether it is still fading. The first
    /// frame shows the shadow as it is, without a fade, and so does every
    /// frame under reduced motion.
    fn opacity(&mut self, show: bool, reduce_motion: bool) -> (f32, bool) {
        if reduce_motion {
            self.shown = Some(show);
            self.since = None;
            return self.current();
        }
        match self.shown {
            None => {
                self.shown = Some(show);
                (if show { 1.0 } else { 0.0 }, false)
            }
            Some(shown) if shown == show => {
                let (opacity, fading) = self.current();
                if !fading {
                    self.since = None;
                }
                (opacity, fading)
            }
            Some(_) => {
                let (opacity, _) = self.current();
                self.from = opacity;
                self.since = Some(Instant::now());
                self.shown = Some(show);
                (opacity, true)
            }
        }
    }
}

/// The two edge shadows of one table, shared by its rows.
#[derive(Default)]
pub(super) struct StickyShadows {
    start: ShadowFade,
    end: ShadowFade,
}

/// What every pinned row of a table shares.
#[derive(Clone)]
pub(super) struct Sticky {
    /// How many leading tracks are pinned to the start edge.
    pub start: usize,
    /// How many trailing tracks are pinned to the end edge.
    pub end: usize,
    pub scroll: ScrollHandle,
    /// The opaque base under a pinned cell (`--table-sticky-background`,
    /// the card background by default).
    pub base: Hsla,
    pub border: Hsla,
    pub shadow: Hsla,
    pub shadows: Rc<RefCell<StickyShadows>>,
}

impl Sticky {
    pub(super) fn new(
        start: usize,
        end: usize,
        scroll: ScrollHandle,
        base: Hsla,
        border: Hsla,
        shadow: Hsla,
    ) -> Self {
        Self {
            start,
            end,
            scroll,
            base,
            border,
            shadow,
            shadows: Rc::default(),
        }
    }

    pub(super) fn with_shadows(mut self, shadows: Rc<RefCell<StickyShadows>>) -> Self {
        self.shadows = shadows;
        self
    }
}

/// A row's cells, laid out as a flex row, with its pinned runs kept at the
/// scroll area's edges. The columns between them take the pointer only in
/// the room the runs leave, and paint under them. Each pinned cell paints
/// Astryx's opaque base (the cell's background) and its `::before` layer:
/// the row's overlay (its stripe, selection or hover) replayed over the
/// base, with the row's divider drawn by the cell itself.
pub(super) struct StickyCells {
    pub cells: Vec<AnyElement>,
    pub sticky: Sticky,
    /// The row's stripe or selection fill.
    pub overlay: Option<Hsla>,
    /// The row's fill while hovered, which replaces `overlay`.
    pub hover_overlay: Option<Hsla>,
    /// The divider above the row, half of which the cells share in CSS's
    /// collapsed borders.
    pub top_border: f32,
    /// The row's bottom divider.
    pub bottom_border: f32,
    /// The divider between columns, when the table draws them.
    pub column_border: f32,
    /// The row's corner radii inside a Card: top-left, top-right,
    /// bottom-right, bottom-left.
    pub corners: [f32; 4],
}

pub(super) struct StickyPrepaint {
    hitbox: Hitbox,
    /// Each pinned cell's bounds as shown, by cell index.
    pinned: Vec<(usize, Bounds<Pixels>)>,
    start_edge: Option<Pixels>,
    end_edge: Option<Pixels>,
    shadows: [f32; 2],
}

impl StickyCells {
    fn is_pinned(&self, index: usize) -> bool {
        let count = self.cells.len();
        index < self.sticky.start || index + self.sticky.end >= count
    }
}

impl Element for StickyCells {
    type RequestLayoutState = Vec<LayoutId>;
    type PrepaintState = StickyPrepaint;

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
    ) -> (LayoutId, Vec<LayoutId>) {
        let ids: Vec<LayoutId> = self
            .cells
            .iter_mut()
            .map(|cell| cell.request_layout(window, cx))
            .collect();
        let mut style = Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            ..Style::default()
        };
        style.size.width = relative(1.0).into();
        (window.request_layout(style, ids.iter().copied(), cx), ids)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        ids: &mut Vec<LayoutId>,
        window: &mut Window,
        cx: &mut App,
    ) -> StickyPrepaint {
        let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
        // The scroll area records its bounds before its content prepaints.
        let viewport = self.sticky.scroll.bounds();
        let has_viewport = viewport.size.width > px(0.0);
        // Sticky offsets: a start cell keeps to the area's left edge, an end
        // cell to its right edge, once the row passes them.
        let shift_start = if has_viewport {
            (viewport.left() - bounds.left()).max(px(0.0))
        } else {
            px(0.0)
        };
        let shift_end = if has_viewport {
            (viewport.right() - bounds.right()).min(px(0.0))
        } else {
            px(0.0)
        };

        let mut pinned = Vec::new();
        let mut start_edge: Option<Pixels> = None;
        let mut end_edge: Option<Pixels> = None;
        for (index, id) in ids.iter().enumerate() {
            if !self.is_pinned(index) {
                continue;
            }
            let mut laid = window.layout_bounds(*id);
            if index < self.sticky.start {
                laid.origin.x += shift_start;
                start_edge = Some(start_edge.map_or(laid.right(), |e| e.max(laid.right())));
            } else {
                laid.origin.x += shift_end;
                end_edge = Some(end_edge.map_or(laid.left(), |e| e.min(laid.left())));
            }
            pinned.push((index, laid));
        }

        let far = px(1.0e6);
        let clip = ContentMask {
            bounds: Bounds::from_corners(
                point(
                    start_edge.unwrap_or(bounds.left() - far),
                    bounds.top() - far,
                ),
                point(
                    end_edge.unwrap_or(bounds.right() + far),
                    bounds.bottom() + far,
                ),
            ),
        };
        let count = self.cells.len();
        window.with_content_mask(Some(clip), |window| {
            for index in 0..count {
                if !self.is_pinned(index) {
                    self.cells[index].prepaint(window, cx);
                }
            }
        });
        for index in 0..count {
            if index < self.sticky.start {
                window.with_element_offset(point(shift_start, px(0.0)), |window| {
                    self.cells[index].prepaint(window, cx);
                });
            } else if index + self.sticky.end >= count {
                window.with_element_offset(point(shift_end, px(0.0)), |window| {
                    self.cells[index].prepaint(window, cx);
                });
            }
        }

        let hidden_start = f32::from(shift_start) > SHADOW_TOLERANCE;
        let hidden_end = f32::from(-shift_end) > SHADOW_TOLERANCE;
        let mut shadows = self.sticky.shadows.borrow_mut();
        let reduce_motion = cx.reduce_motion();
        let (start, start_fading) = shadows.start.opacity(hidden_start, reduce_motion);
        let (end, end_fading) = shadows.end.opacity(hidden_end, reduce_motion);
        if start_fading || end_fading {
            window.request_animation_frame();
        }
        StickyPrepaint {
            hitbox,
            pinned,
            start_edge: start_edge.filter(|_| self.sticky.start > 0),
            end_edge: end_edge.filter(|_| self.sticky.end > 0),
            shadows: [start, end],
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Vec<LayoutId>,
        state: &mut StickyPrepaint,
        window: &mut Window,
        cx: &mut App,
    ) {
        let count = self.cells.len();
        // Painted whole, as CSS paints them: the pinned cells cover them.
        for index in 0..count {
            if !self.is_pinned(index) {
                self.cells[index].paint(window, cx);
            }
        }
        let overlay = if state.hitbox.is_hovered(window) {
            self.hover_overlay.or(self.overlay)
        } else {
            self.overlay
        };
        let [tl, tr, br, bl] = self.corners.map(px);
        for &(index, cell) in &state.pinned {
            let first = index == 0;
            let last = index + 1 == count;
            let radii = Corners {
                top_left: if first { tl } else { px(0.0) },
                top_right: if last { tr } else { px(0.0) },
                bottom_right: if last { br } else { px(0.0) },
                bottom_left: if first { bl } else { px(0.0) },
            };
            // The cell's own background, under its divider.
            window.paint_quad(fill(cell, self.sticky.base).corner_radii(radii));
            // Without an overlay the layer only redraws the cell's divider
            // over the same base: the cell's own shows the same.
            let Some(overlay) = overlay.filter(|o| o.a > 0.0) else {
                self.cells[index].paint(window, cx);
                continue;
            };
            // Its `::before`: the row's overlay over the base, reaching the
            // bottom of the cell's divider, which it draws again. CSS gives
            // the cell half of each collapsed divider; the layer fills the
            // padding box across (inside the column divider the cell draws
            // on its right), starts at the cell's top and ends below its own
            // divider.
            let height =
                cell.size.height - px(self.top_border * 0.5) + px(self.bottom_border * 0.5);
            let inner = if last {
                px(0.0)
            } else {
                px(self.column_border)
            };
            let layer = Bounds::new(
                cell.origin,
                size((cell.size.width - inner).max(px(0.0)), height.max(px(0.0))),
            );
            let mut quad = fill(layer, overlay).corner_radii(radii);
            if self.bottom_border > 0.0 {
                quad = quad
                    .border_widths(gpui::Edges {
                        bottom: px(self.bottom_border),
                        ..gpui::Edges::default()
                    })
                    .border_color(self.sticky.border);
            }
            window.paint_quad(quad);
            // The layer's divider stands in for the cell's own, which in CSS
            // lies under the layer's opaque strip: the cell paints above it.
            let far = px(1.0e6);
            let above = ContentMask {
                bounds: Bounds::from_corners(
                    point(cell.left() - far, cell.top() - far),
                    point(cell.right() + far, cell.bottom() - px(self.bottom_border)),
                ),
            };
            window.with_content_mask(Some(above), |window| {
                self.cells[index].paint(window, cx);
            });
        }

        // Each strip spans its cell's padding box, which a collapsed
        // divider shares half of.
        let top = bounds.top() + px(self.top_border * 0.5);
        let bottom = (bounds.bottom() - px(self.bottom_border * 0.5)).max(top);
        let shadow = |left: Pixels, angle: f32, opacity: f32, window: &mut Window| {
            if opacity <= 0.0 {
                return;
            }
            let color = self.sticky.shadow;
            let color = Hsla {
                a: color.a * opacity,
                ..color
            };
            window.paint_quad(fill(
                Bounds::from_corners(point(left, top), point(left + px(SHADOW_WIDTH), bottom)),
                linear_gradient(
                    angle,
                    linear_color_stop(color, 0.0),
                    linear_color_stop(color.opacity(0.0), 1.0),
                ),
            ));
        };
        if let Some(edge) = state.start_edge {
            shadow(edge, 90.0, state.shadows[0], window);
        }
        if let Some(edge) = state.end_edge {
            // The strip ends where the end run's padding box starts: the
            // divider before it is the previous column's, so that is the
            // run's edge.
            shadow(edge - px(SHADOW_WIDTH), 270.0, state.shadows[1], window);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ShadowFade;

    #[test]
    fn a_shadow_fades_unless_motion_is_reduced() {
        let mut fade = ShadowFade::default();
        assert_eq!(fade.opacity(false, false), (0.0, false), "first frame");
        let (opacity, fading) = fade.opacity(true, false);
        assert!(opacity < 1.0 && fading);
        // Reducing motion ends a fade under way.
        assert_eq!(fade.opacity(true, true), (1.0, false));
        assert_eq!(fade.opacity(false, true), (0.0, false));
        assert_eq!(fade.opacity(false, false), (0.0, false));
    }
}
