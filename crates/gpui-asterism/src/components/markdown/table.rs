//! A Markdown table, its columns sized to their text as CSS automatic table
//! layout sizes them, with collapsed borders.

use std::rc::Rc;

use gpui::{
    AnyElement, App, AvailableSpace, BorderStyle, Bounds, ContentMask, Element, ElementId,
    GlobalElementId, Hsla, InspectorElementId, IntoElement, LayoutId, Pixels, Point, Role,
    SharedString, Size, Style, Window, accesskit, point, px, quad, relative, size,
    transparent_black,
};

use crate::{
    components::flow::{Flow, FlowFont, Measured},
    mirror::{is_rtl, turned},
};

pub(super) struct Grid {
    pub id: ElementId,
    pub name: SharedString,
    /// The least width of each column's text, in CSS `ch` of the header's
    /// font.
    pub floors: Vec<usize>,
    pub header_font: FlowFont,
    /// The header's cells, then each row's.
    pub rows: Vec<Vec<Flow>>,
    /// Around each cell's text, inline and block.
    pub padding: Size<f32>,
    pub border: f32,
    pub border_color: Hsla,
}

/// A column's narrowest and widest cell, borders and padding included.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Column {
    min: f32,
    max: f32,
}

/// The columns' widths in a table with `room` for them.
fn column_widths(columns: &[Column], room: f32) -> Vec<f32> {
    let min: f32 = columns.iter().map(|column| column.min).sum();
    let max: f32 = columns.iter().map(|column| column.max).sum();
    columns
        .iter()
        .map(|column| {
            if room >= max && max > 0.0 {
                column.max + (room - max) * column.max / max
            } else if room > min {
                column.min + (column.max - column.min) * (room - min) / (max - min)
            } else {
                column.min
            }
        })
        .collect()
}

/// The table as it was measured.
pub(super) struct Sizes {
    columns: Vec<Column>,
    cells: Vec<Vec<Rc<Measured>>>,
    padding: Size<f32>,
    border: f32,
}

/// The table at one width: each column's and row's edges, from the center
/// of its first border.
pub(super) struct Edges {
    x: Vec<f32>,
    y: Vec<f32>,
}

impl Sizes {
    fn min_width(&self) -> f32 {
        self.columns.iter().map(|column| column.min).sum::<f32>() + self.border
    }

    fn max_width(&self) -> f32 {
        self.columns.iter().map(|column| column.max).sum::<f32>() + self.border
    }

    /// What a cell's padding and its halves of the borders around it take.
    fn around(&self) -> Size<f32> {
        self.padding.map(|padding| 2.0 * padding + self.border)
    }

    fn edges(&self, width: f32) -> Edges {
        let around = self.around();
        let widths = column_widths(&self.columns, width - self.border);
        let running = |lengths: &mut dyn Iterator<Item = f32>| {
            let mut edges = vec![0.0];
            let mut end = 0.0;
            for length in lengths {
                end += length;
                edges.push(end);
            }
            edges
        };
        let mut heights = self.cells.iter().map(|row| {
            row.iter()
                .zip(&widths)
                .map(|(cell, width)| cell.height(width - around.width))
                .fold(0.0, f32::max)
                + around.height
        });
        Edges {
            x: running(&mut widths.iter().copied()),
            y: running(&mut heights),
        }
    }
}

impl Element for Grid {
    type RequestLayoutState = Rc<Sizes>;
    type PrepaintState = (Edges, Vec<AnyElement>);

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn a11y_role(&self) -> Option<Role> {
        Some(Role::Table)
    }

    fn write_a11y_info(&self, node: &mut accesskit::Node) {
        node.set_label(self.name.to_string());
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Rc<Sizes>) {
        let cells: Vec<Vec<_>> = self
            .rows
            .iter_mut()
            .map(|row| {
                row.iter_mut()
                    .map(|cell| cell.measure_ahead(window, cx))
                    .collect()
            })
            .collect();
        let count = cells.iter().map(Vec::len).max().unwrap_or(0);
        let mut sizes = Sizes {
            columns: vec![Column::default(); count],
            cells,
            padding: self.padding,
            border: self.border,
        };
        let around = sizes.around().width;
        let font = &self.header_font;
        let text_system = window.text_system();
        let ch = text_system
            .ch_advance(text_system.resolve_font(&font.font), px(font.size))
            .map_or(font.size / 2.0, f32::from);
        for (ix, column) in sizes.columns.iter_mut().enumerate() {
            let floor = self.floors.get(ix).map_or(0.0, |&chars| chars as f32 * ch);
            let cells = sizes.cells.iter().filter_map(|row| row.get(ix));
            for cell in cells {
                column.min = column.min.max(cell.min_width() + around);
                column.max = column.max.max(cell.max_width() + around);
            }
            column.min = column.min.max(floor + around);
            column.max = column.max.max(column.min);
        }
        let sizes = Rc::new(sizes);
        let mut style = Style::default();
        style.size.width = relative(1.0).into();
        style.min_size.width = px(sizes.min_width()).into();
        style.flex_shrink = 0.0;
        let layout = window.request_measured_layout(style, {
            let sizes = sizes.clone();
            move |known, available, _, _| {
                let width = match (known.width, available.width) {
                    (Some(width), _) | (None, AvailableSpace::Definite(width)) => f32::from(width),
                    (None, AvailableSpace::MinContent) => sizes.min_width(),
                    (None, AvailableSpace::MaxContent) => sizes.max_width(),
                };
                let height = sizes.edges(width).y.last().copied().unwrap_or(0.0) + sizes.border;
                size(px(width), known.height.unwrap_or(px(height)))
            }
        });
        (layout, sizes)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        sizes: &mut Rc<Sizes>,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let edges = sizes.edges(f32::from(bounds.size.width));
        let half = sizes.border / 2.0;
        let around = sizes.around();
        let width = f32::from(bounds.size.width);
        // Halfway between two device pixels, where a cell in the middle of
        // its row can be, Chrome draws text on the lower one. GPUI would
        // place its box on the upper.
        let (origin, scale) = (f32::from(bounds.origin.y), window.scale_factor());
        let snapped = |y: f32| ((origin + y) * scale + 0.5).floor() / scale - origin;
        let rows = std::mem::take(&mut self.rows)
            .into_iter()
            .enumerate()
            .map(|(r, cells)| {
                let height = edges.y[r + 1] - edges.y[r];
                let top = half + edges.y[r];
                let role = if r == 0 {
                    Role::ColumnHeader
                } else {
                    Role::Cell
                };
                let cells = cells
                    .into_iter()
                    .enumerate()
                    .map(|(c, mut cell)| {
                        let cell_width = edges.x[c + 1] - edges.x[c];
                        let room = cell_width - around.width;
                        cell.set_room(room);
                        // `vertical-align: middle`.
                        let slack = height - around.height - sizes.cells[r][c].height(room);
                        let text = top + half + sizes.padding.height + slack / 2.0;
                        let at = point(half + sizes.padding.width, snapped(text) - snapped(top));
                        let cell = Placed {
                            id: ("cell", c).into(),
                            role,
                            size: size(cell_width, height),
                            children: vec![(at, room, cell.into_any_element())],
                        };
                        let at = point(half + edges.x[c], 0.0);
                        (at, cell_width, cell.into_any_element())
                    })
                    .collect();
                let row = Placed {
                    id: ("row", r).into(),
                    role: Role::Row,
                    size: size(width, height),
                    children: cells,
                };
                (point(0.0, snapped(top)), width, row.into_any_element())
            })
            .collect();
        let rows = place(rows, bounds, window, cx);
        (edges, rows)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        sizes: &mut Rc<Sizes>,
        (edges, rows): &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        for row in rows {
            row.paint(window, cx);
        }
        let border = px(sizes.border);
        let outlined = |bounds: Bounds<Pixels>, widths: gpui::Edges<Pixels>| {
            quad(
                bounds,
                px(0.0),
                transparent_black(),
                widths,
                self.border_color,
                BorderStyle::Solid,
            )
        };
        window.paint_quad(outlined(bounds, gpui::Edges::all(border)));
        // Each cell draws the lines after and below it. Those of the last
        // cells stop at the table's own border, so a translucent color does
        // not show twice.
        let inside = ContentMask {
            bounds: bounds.inset(border),
        };
        window.with_content_mask(Some(inside), |window| {
            let count = sizes.cells.len();
            for (r, cells) in sizes.cells.iter().enumerate() {
                for c in 0..cells.len() {
                    let (left, top) = (edges.x[c], edges.y[r]);
                    let area = Bounds::new(
                        bounds.origin + point(px(left), px(top)) + point(border, border),
                        size(px(edges.x[c + 1] - left), px(edges.y[r + 1] - top)),
                    );
                    let none = px(0.0);
                    let after = if c + 1 < cells.len() { border } else { none };
                    let widths = gpui::Edges {
                        top: none,
                        right: if is_rtl() { none } else { after },
                        bottom: if r + 1 < count { border } else { none },
                        left: if is_rtl() { after } else { none },
                    };
                    let mut area = turned(area, bounds);
                    if is_rtl() {
                        // Chrome draws the line between two cells on the
                        // same side of the middle in both directions.
                        let right = area.right() + if c > 0 { border } else { none };
                        area.origin.x += border;
                        area.size.width = right - area.left();
                    }
                    window.paint_quad(outlined(area, widths));
                }
            }
        });
    }
}

/// Lays `children` out at their places inside `within`, unrounded, each in
/// room of a width.
fn place(
    children: Vec<(Point<f32>, f32, AnyElement)>,
    within: Bounds<Pixels>,
    window: &mut Window,
    cx: &mut App,
) -> Vec<AnyElement> {
    children
        .into_iter()
        .map(|(at, width, mut child)| {
            let room = size(AvailableSpace::MaxContent, AvailableSpace::MaxContent);
            let height = child.layout_as_root(room, window, cx).height;
            let area = Bounds::new(within.origin + at.map(px), size(px(width), height));
            let place = turned(area, within);
            child.prepaint_at(place.origin, window, cx);
            child
        })
        .collect()
}

/// A row or a cell: a box of a known size around children at known places.
struct Placed {
    id: ElementId,
    role: Role,
    size: Size<f32>,
    children: Vec<(Point<f32>, f32, AnyElement)>,
}

impl Element for Placed {
    type RequestLayoutState = ();
    type PrepaintState = Vec<AnyElement>;

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn a11y_role(&self) -> Option<Role> {
        Some(self.role)
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let style = Style {
            size: self.size.map(|length| px(length).into()),
            ..Style::default()
        };
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<AnyElement> {
        place(std::mem::take(&mut self.children), bounds, window, cx)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        children: &mut Vec<AnyElement>,
        window: &mut Window,
        cx: &mut App,
    ) {
        for child in children {
            child.paint(window, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn columns_share_the_room_as_automatic_table_layout_does() {
        let columns = [
            Column {
                min: 50.0,
                max: 100.0,
            },
            Column {
                min: 50.0,
                max: 300.0,
            },
        ];
        assert_eq!(column_widths(&columns, 800.0), [200.0, 600.0]);
        assert_eq!(column_widths(&columns, 400.0), [100.0, 300.0]);
        assert_eq!(column_widths(&columns, 250.0), [75.0, 175.0]);
        assert_eq!(column_widths(&columns, 60.0), [50.0, 50.0]);
        assert!(column_widths(&[], 60.0).is_empty());
    }
}
