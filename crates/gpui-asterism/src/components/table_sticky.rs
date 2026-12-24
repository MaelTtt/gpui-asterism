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
use crate::mirror::{is_rtl, turned, turned_corners};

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

/// A row's cells, laid out as a flex row over the row's fill, with its
/// pinned runs, if any, kept at the scroll area's edges.
///
/// The fill keeps clear of the dividers, which show what lies behind the
/// row. Chrome paints a row's background so under collapsed borders in the
/// cells that clip their overflow, as Astryx's do.
///
/// The columns between the pinned runs take the pointer only in the room the
/// runs leave, and paint under them. Each pinned cell paints Astryx's opaque
/// base (the cell's background) and its `::before` layer: the row's fill
/// replayed over the base, with the row's divider drawn by the cell itself.
pub(super) struct RowCells {
    pub cells: Vec<AnyElement>,
    pub sticky: Option<Sticky>,
    /// The row's stripe or selection.
    pub fill: Option<Hsla>,
    /// The row's fill while hovered, which replaces `fill`.
    pub hover_fill: Option<Hsla>,
    /// The row's bottom divider.
    pub bottom_border: f32,
    /// The divider between columns, when the table draws them.
    pub column_border: f32,
    /// How far each of those lies past the edge its cells share.
    pub column_border_shift: f32,
    /// The row's corner radii inside a Card: top-left, top-right,
    /// bottom-right, bottom-left.
    pub corners: [f32; 4],
}

/// All of it left to right: [`turned`] as it paints.
pub(super) struct RowPrepaint {
    hitbox: Option<Hitbox>,
    /// Where the row's fill goes, from its start to its end.
    fills: Vec<Bounds<Pixels>>,
    /// Each pinned cell's bounds as shown, by cell index.
    pinned: Vec<(usize, Bounds<Pixels>)>,
    /// What the pinned cells' bases leave of the cells that scroll.
    uncovered: Option<ContentMask<Pixels>>,
    start_edge: Option<Pixels>,
    end_edge: Option<Pixels>,
    shadows: [f32; 2],
}

/// The parts of `row` its fill covers: all of it above the bottom divider,
/// cut at the dividers between `cells` when there are any.
fn fill_bounds(
    row: Bounds<Pixels>,
    cells: impl ExactSizeIterator<Item = Bounds<Pixels>>,
    bottom_border: Pixels,
    column_border: Pixels,
    shift: Pixels,
) -> Vec<Bounds<Pixels>> {
    let bottom = (row.bottom() - bottom_border).max(row.top());
    let part = |left: Pixels, right: Pixels| {
        Bounds::from_corners(point(left, row.top()), point(right.max(left), bottom))
    };
    if column_border <= px(0.0) {
        return vec![part(row.left(), row.right())];
    }
    let count = cells.len();
    let mut parts: Vec<Bounds<Pixels>> = cells
        .enumerate()
        .map(|(index, cell)| {
            let left = if index == 0 { px(0.0) } else { shift };
            let right = if index + 1 == count {
                px(0.0)
            } else {
                shift - column_border
            };
            part(cell.left() + left, cell.right() + right)
        })
        .collect();
    // A pinned cell lies over the columns scrolled under it, whose fill a
    // translucent color must not paint twice.
    parts.sort_by(|a, b| f32::from(a.left()).total_cmp(&f32::from(b.left())));
    parts.dedup_by(|next, kept| {
        let joins = next.left() <= kept.right();
        if joins {
            *kept = part(kept.left(), kept.right().max(next.right()));
        }
        joins
    });
    parts
}

impl RowCells {
    fn is_pinned(&self, index: usize) -> bool {
        let count = self.cells.len();
        self.sticky
            .as_ref()
            .is_some_and(|s| index < s.start || index + s.end >= count)
    }
}

impl Element for RowCells {
    type RequestLayoutState = Vec<LayoutId>;
    type PrepaintState = RowPrepaint;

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
    ) -> RowPrepaint {
        let hitbox = self
            .hover_fill
            .map(|_| window.insert_hitbox(bounds, HitboxBehavior::Normal));
        let mut laid: Vec<Bounds<Pixels>> = Vec::new();
        if self.sticky.is_some() || self.column_border > 0.0 || is_rtl() {
            laid.extend(ids.iter().map(|id| window.layout_bounds(*id)));
        }
        // How far each cell moves from where it was laid out to its place in
        // the app's direction.
        let turns: Vec<Pixels> = laid
            .iter()
            .map(|cell| turned(*cell, bounds).left() - cell.left())
            .collect();
        let turn = |index: usize| turns.get(index).copied().unwrap_or(px(0.0));
        let filled = self.fill.is_some() || self.hover_fill.is_some();
        let fills = |laid: &[Bounds<Pixels>]| {
            if !filled {
                return Vec::new();
            }
            fill_bounds(
                bounds,
                laid.iter().copied(),
                px(self.bottom_border),
                px(self.column_border),
                px(self.column_border_shift),
            )
        };
        let Some(sticky) = self.sticky.clone() else {
            let fills = fills(&laid);
            for (index, cell) in self.cells.iter_mut().enumerate() {
                window.with_element_offset(point(turn(index), px(0.0)), |window| {
                    cell.prepaint(window, cx);
                });
            }
            return RowPrepaint {
                hitbox,
                fills,
                pinned: Vec::new(),
                uncovered: None,
                start_edge: None,
                end_edge: None,
                shadows: [0.0; 2],
            };
        };
        // The scroll area records its bounds before its content prepaints.
        let viewport = sticky.scroll.bounds();
        let has_viewport = viewport.size.width > px(0.0);
        let viewport = turned(viewport, bounds);
        // Sticky offsets: a start cell keeps to the area's start edge, an end
        // cell to its end edge, once the row passes them.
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
        for (index, cell) in laid.iter_mut().enumerate() {
            if !self.is_pinned(index) {
                continue;
            }
            if index < sticky.start {
                cell.origin.x += shift_start;
                start_edge = Some(start_edge.map_or(cell.right(), |e| e.max(cell.right())));
            } else {
                cell.origin.x += shift_end;
                end_edge = Some(end_edge.map_or(cell.left(), |e| e.min(cell.left())));
            }
            pinned.push((index, *cell));
        }
        let fills = fills(&laid);

        let far = px(1.0e6);
        let between = |start: Option<Pixels>| ContentMask {
            bounds: turned(
                Bounds::from_corners(
                    point(start.unwrap_or(bounds.left() - far), bounds.top() - far),
                    point(
                        end_edge.unwrap_or(bounds.right() + far),
                        bounds.bottom() + far,
                    ),
                ),
                bounds,
            ),
        };
        let clip = between(start_edge);
        // The base of the last cell pinned to the start stops at its divider.
        let uncovered = between(start_edge.map(|edge| edge - px(self.column_border)));
        let count = self.cells.len();
        window.with_content_mask(Some(clip), |window| {
            for index in 0..count {
                if !self.is_pinned(index) {
                    window.with_element_offset(point(turn(index), px(0.0)), |window| {
                        self.cells[index].prepaint(window, cx);
                    });
                }
            }
        });
        for (index, cell) in self.cells.iter_mut().enumerate() {
            let shift = if index < sticky.start {
                shift_start
            } else if index + sticky.end >= count {
                shift_end
            } else {
                continue;
            };
            let shift = if is_rtl() { -shift } else { shift };
            window.with_element_offset(point(turn(index) + shift, px(0.0)), |window| {
                cell.prepaint(window, cx);
            });
        }

        let hidden_start = f32::from(shift_start) > SHADOW_TOLERANCE;
        let hidden_end = f32::from(-shift_end) > SHADOW_TOLERANCE;
        let mut shadows = sticky.shadows.borrow_mut();
        let reduce_motion = cx.reduce_motion();
        let (start, start_fading) = shadows.start.opacity(hidden_start, reduce_motion);
        let (end, end_fading) = shadows.end.opacity(hidden_end, reduce_motion);
        if start_fading || end_fading {
            window.request_animation_frame();
        }
        RowPrepaint {
            hitbox,
            fills,
            pinned,
            uncovered: Some(uncovered),
            start_edge: start_edge.filter(|_| sticky.start > 0),
            end_edge: end_edge.filter(|_| sticky.end > 0),
            shadows: [start, end],
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut Vec<LayoutId>,
        state: &mut RowPrepaint,
        window: &mut Window,
        cx: &mut App,
    ) {
        let count = self.cells.len();
        let [tl, tr, br, bl] = self.corners.map(px);
        let hovered = state.hitbox.as_ref().is_some_and(|h| h.is_hovered(window));
        let row_fill = self
            .hover_fill
            .filter(|_| hovered)
            .or(self.fill)
            .filter(|color| color.a > 0.0);
        if let Some(color) = row_fill {
            let last = state.fills.len().saturating_sub(1);
            for (index, part) in state.fills.iter().enumerate() {
                let at = |edge: bool, radius: Pixels| if edge { radius } else { px(0.0) };
                window.paint_quad(
                    fill(turned(*part, bounds), color).corner_radii(turned_corners(Corners {
                        top_left: at(index == 0, tl),
                        top_right: at(index == last, tr),
                        bottom_right: at(index == last, br),
                        bottom_left: at(index == 0, bl),
                    })),
                );
            }
        }
        let Some(sticky) = self.sticky.clone() else {
            for cell in &mut self.cells {
                cell.paint(window, cx);
            }
            return;
        };
        // GPUI takes the Tab order from the order elements paint in, so the
        // cells paint in theirs, and one that scrolls is cut where a pinned
        // one lies over it.
        let mut pinned = state.pinned.iter().copied().peekable();
        for index in 0..count {
            let Some((_, cell)) = pinned.next_if(|(at, _)| *at == index) else {
                window.with_content_mask(state.uncovered, |window| {
                    self.cells[index].paint(window, cx);
                });
                continue;
            };
            let first = index == 0;
            let last = index + 1 == count;
            let radii = turned_corners(Corners {
                top_left: if first { tl } else { px(0.0) },
                top_right: if last { tr } else { px(0.0) },
                bottom_right: if last { br } else { px(0.0) },
                bottom_left: if first { bl } else { px(0.0) },
            });
            // Across, the cell's background and its layer keep to the padding
            // box, inside the column divider the cell draws at its end.
            let inner = if last {
                px(0.0)
            } else {
                px(self.column_border)
            };
            let layer = Bounds::new(
                cell.origin,
                size((cell.size.width - inner).max(px(0.0)), cell.size.height),
            );
            let divider = Bounds::from_corners(
                point(layer.right(), cell.bottom() - px(self.bottom_border)),
                cell.bottom_right(),
            );
            let [cell, layer, divider] = [cell, layer, divider].map(|part| turned(part, bounds));
            // The cell's own background, under its row's divider.
            window.paint_quad(fill(layer, sticky.base).corner_radii(radii));
            // Without a fill the layer only redraws the cell's divider over
            // the same base: the cell's own shows the same.
            let Some(overlay) = row_fill else {
                self.cells[index].paint(window, cx);
                continue;
            };
            // Its `::before`: the row's overlay over the base, reaching the
            // bottom of the cell's divider, which it draws again.
            let mut quad = fill(layer, overlay).corner_radii(radii);
            if self.bottom_border > 0.0 {
                // Astryx draws it over a strip of the base, not over the
                // overlay, which a quad fills under its border.
                let (base, border) = (sticky.base, sticky.border);
                quad = quad
                    .border_widths(gpui::Edges {
                        bottom: px(self.bottom_border),
                        ..gpui::Edges::default()
                    })
                    .border_color(if base.is_opaque() {
                        base.blend(border)
                    } else {
                        border
                    });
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
            // The end of the cell's column divider, beside the layer's.
            if inner > px(0.0) && self.bottom_border > 0.0 {
                let corner = ContentMask { bounds: divider };
                window.with_content_mask(Some(corner), |window| {
                    window.paint_quad(fill(cell, sticky.border));
                });
            }
        }

        // Each strip spans its cell's padding box, above the row's divider.
        let top = bounds.top();
        let bottom = (bounds.bottom() - px(self.bottom_border)).max(top);
        let shadow = |left: Pixels, angle: f32, opacity: f32, window: &mut Window| {
            if opacity <= 0.0 {
                return;
            }
            let color = sticky.shadow;
            let color = Hsla {
                a: color.a * opacity,
                ..color
            };
            let strip =
                Bounds::from_corners(point(left, top), point(left + px(SHADOW_WIDTH), bottom));
            window.paint_quad(fill(
                turned(strip, bounds),
                linear_gradient(
                    if is_rtl() { 360.0 - angle } else { angle },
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
    use gpui::{Bounds, Pixels, point, px, size};

    use super::{ShadowFade, fill_bounds};

    #[test]
    fn a_rows_fill_keeps_clear_of_its_dividers() {
        let at = |x: f32, width: f32, height: f32| {
            Bounds::new(point(px(x), px(10.0)), size(px(width), px(height)))
        };
        let row = at(0.0, 100.0, 21.0);
        let fills = |cells: &[Bounds<Pixels>], bottom: f32, column: f32, shift: f32| {
            let cells = cells.iter().copied();
            fill_bounds(row, cells, px(bottom), px(column), px(shift))
        };
        let cells = [at(0.0, 40.0, 21.0), at(40.0, 60.0, 21.0)];
        assert_eq!(fills(&cells, 0.0, 0.0, 0.0), [row]);
        assert_eq!(fills(&cells, 1.0, 0.0, 0.0), [at(0.0, 100.0, 20.0)]);
        // The divider between two columns is the left cell's right border,
        // or centered on the line between them.
        assert_eq!(
            fills(&cells, 1.0, 1.0, 0.0),
            [at(0.0, 39.0, 20.0), at(40.0, 60.0, 20.0)]
        );
        assert_eq!(
            fills(&cells, 1.0, 1.0, 0.5),
            [at(0.0, 39.5, 20.0), at(40.5, 59.5, 20.0)]
        );
        // The last cell is pinned over the end of the one before it.
        let scrolled = [
            at(0.0, 40.0, 21.0),
            at(40.0, 50.0, 21.0),
            at(70.0, 30.0, 21.0),
        ];
        assert_eq!(
            fills(&scrolled, 1.0, 1.0, 0.0),
            [at(0.0, 39.0, 20.0), at(40.0, 60.0, 20.0)]
        );
    }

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
