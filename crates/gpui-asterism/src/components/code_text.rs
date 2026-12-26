//! The text of a `CodeBlock`, which the pointer selects from anywhere in the
//! block, its gutter and padding included. Code that doesn't wrap lays out
//! only the lines in view, so a long file scrolls as a short one does.

use std::{cell::RefCell, ops::Range, rc::Rc};

use gpui::{
    AnyElement, App, AvailableSpace, Bounds, Element, ElementId, Font, GlobalElementId,
    HighlightStyle, Hitbox, HitboxBehavior, Hsla, InspectorElementId, IntoElement, LayoutId,
    Pixels, Point, Role, ShapedLine, SharedString, Style, StyledText, Subscription, TextLayout,
    Window, fill, point, px, size,
};
use gpui_kit::base::{TextSelectionHandle, TextSelectionRegistration, TextSelectionRun};

use super::{code_lines::CodeLines, code_tokens::TokenKind};

/// The first line laid out is a multiple of this: at any scale in quarters,
/// it is then a whole number of device pixels below the text's top, and
/// scrolling moves no line against its number.
const LINES_ON_PIXELS: usize = 4;

pub(super) struct CodeText {
    pub(super) id: ElementId,
    pub(super) lines: Rc<CodeLines>,
    pub(super) color: Box<dyn Fn(TokenKind) -> Hsla>,
    pub(super) wrapped: bool,
    /// Top, right, bottom and left.
    pub(super) padding: [f32; 4],
}

/// The lines laid out in this frame.
struct Built {
    /// Where their text is in the code.
    range: Range<usize>,
    text: SharedString,
    layout: TextLayout,
    element: AnyElement,
}

/// The line that was the widest of `lines`, in `font` at `font_size`.
struct Widest {
    lines: Rc<CodeLines>,
    font: Font,
    font_size: Pixels,
    line: usize,
}

/// What is kept from one frame to the next.
struct Kept {
    selection: TextSelectionHandle,
    /// What was selected when it was last painted.
    selected: Rc<RefCell<SharedString>>,
    widest: RefCell<Option<Widest>>,
    // A drag changes the selection without a frame of its own.
    _refresh: Subscription,
}

impl Kept {
    fn of(id: Option<&GlobalElementId>, window: &mut Window, cx: &mut App) -> Rc<Self> {
        window.with_optional_element_state(id, |kept: Option<Option<Rc<Self>>>, window| {
            let kept = kept.flatten().unwrap_or_else(|| {
                let selection = TextSelectionHandle::new(String::new(), cx);
                let selected = Rc::new(RefCell::new(SharedString::default()));
                selection.copy_with(
                    {
                        let selected = selected.clone();
                        move |_| selected.borrow().to_string()
                    },
                    cx,
                );
                let refresh = selection.refresh_window_on_change(window, cx);
                Rc::new(Self {
                    selection,
                    selected,
                    widest: RefCell::default(),
                    _refresh: refresh,
                })
            });
            (kept.clone(), Some(kept))
        })
    }
}

impl CodeText {
    /// `lines`, in the code's colors.
    fn build(&self, lines: Range<usize>) -> Built {
        let range = self.lines.range(lines);
        let text = if range.len() == self.lines.text.len() {
            self.lines.text.clone()
        } else {
            SharedString::from(&self.lines.text[range.clone()])
        };
        let colors = self
            .lines
            .tokens(range.clone())
            .map(|(range, kind)| (range, HighlightStyle::color((self.color)(kind))));
        let styled = StyledText::new(text.clone()).with_highlights(colors);
        Built {
            range,
            text,
            layout: styled.layout().clone(),
            element: styled.into_any_element(),
        }
    }

    /// One line of code that doesn't wrap.
    fn shape(&self, line: usize, window: &Window) -> ShapedLine {
        let style = window.text_style();
        let text = SharedString::from(&self.lines.text[self.lines.range(line..line + 1)]);
        let run = style.to_run(text.len());
        let font_size = style.font_size.to_pixels(window.rem_size());
        window
            .text_system()
            .shape_line(text, font_size, &[run], None)
    }

    /// The width of the widest line, which is searched for only when the
    /// code or its font changes.
    fn width(&self, kept: &Kept, window: &Window) -> Pixels {
        let style = window.text_style();
        let (font, font_size) = (style.font(), style.font_size.to_pixels(window.rem_size()));
        let mut widest = kept.widest.borrow_mut();
        let line = match widest.as_ref().filter(|widest| {
            Rc::ptr_eq(&widest.lines, &self.lines)
                && widest.font == font
                && widest.font_size == font_size
        }) {
            Some(widest) => widest.line,
            None => {
                let code = self.lines.text.clone();
                let run = style.to_run(code.len());
                let line = window
                    .text_system()
                    .shape_text(code, font_size, &[run], None, None)
                    .unwrap_or_default()
                    .iter()
                    .enumerate()
                    .max_by(|(_, a), (_, b)| f32::from(a.width()).total_cmp(&b.width().into()))
                    .map_or(0, |(line, _)| line);
                *widest = Some(Widest {
                    lines: self.lines.clone(),
                    font,
                    font_size,
                    line,
                });
                line
            }
        };
        self.shape(line, window).width().ceil()
    }

    /// The bounds within the padding.
    fn inside(&self, bounds: Bounds<Pixels>) -> Bounds<Pixels> {
        let [top, right, bottom, left] = self.padding.map(px);
        Bounds::from_corners(
            bounds.origin + point(left, top),
            bounds.bottom_right() - point(right, bottom),
        )
    }

    /// The character of code that doesn't wrap that starts nearest to `at`,
    /// from the text's corner.
    fn offset_at(&self, at: Point<Pixels>, line_height: Pixels, window: &Window) -> usize {
        // A double click gives a line's own top, which subtracting the
        // text's can leave just above it.
        let line = ((at.y + px(0.01)) / line_height).floor();
        if line < 0.0 {
            return 0;
        }
        let line = line as usize;
        if line >= self.lines.count() {
            return self.lines.text.len();
        }
        self.lines.range(line..line + 1).start + self.shape(line, window).closest_index_for_x(at.x)
    }
}

/// The lines of `count` that show between `top` and `bottom`, both from the
/// first one's top, and one more past each edge for glyphs that reach out of
/// theirs.
fn lines_shown(count: usize, line_height: f32, top: f32, bottom: f32) -> Range<usize> {
    if line_height <= 0.0 || bottom <= top {
        return 0..0;
    }
    let first = ((top / line_height).floor().max(0.0) as usize).saturating_sub(1);
    let end = ((bottom / line_height).ceil().max(0.0) as usize).saturating_add(1);
    let end = end.min(count);
    let first = first - first % LINES_ON_PIXELS;
    first.min(end)..end
}

/// The areas behind text selected from `start` to `end`, the tops of the
/// first and last characters' edges.
fn selected_areas(
    start: Point<Pixels>,
    end: Point<Pixels>,
    text: Bounds<Pixels>,
    line_height: Pixels,
) -> Vec<Bounds<Pixels>> {
    if start.y == end.y {
        return vec![Bounds::from_corners(
            start,
            point(end.x, end.y + line_height),
        )];
    }
    let second = start.y + line_height;
    vec![
        Bounds::from_corners(start, point(text.right(), second)),
        Bounds::from_corners(point(text.left(), second), point(text.right(), end.y)),
        Bounds::from_corners(point(text.left(), end.y), point(end.x, end.y + line_height)),
    ]
}

pub(super) struct CodeLayout {
    kept: Rc<Kept>,
    /// All of the code, when it wraps.
    wrapped: Option<Built>,
}

pub(super) struct CodePrepaint {
    hitbox: Hitbox,
    built: Option<Built>,
}

impl Element for CodeText {
    type RequestLayoutState = CodeLayout;
    type PrepaintState = CodePrepaint;

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn a11y_role(&self) -> Option<Role> {
        Some(Role::Label)
    }

    fn write_a11y_info(&self, node: &mut gpui::accesskit::Node) {
        node.set_value(self.lines.text.to_string());
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, CodeLayout) {
        let kept = Kept::of(id, window, cx);
        let [top, right, bottom, left] = self.padding.map(px);
        let mut style = Style::default();
        if self.wrapped {
            style.padding.top = top.into();
            style.padding.right = right.into();
            style.padding.bottom = bottom.into();
            style.padding.left = left.into();
            let mut built = self.build(0..self.lines.count());
            let text = built.element.request_layout(window, cx);
            let layout = window.request_layout(style, [text], cx);
            let wrapped = Some(built);
            return (layout, CodeLayout { kept, wrapped });
        }
        let line_height = window.text_style().line_height_in_pixels(window.rem_size());
        style.min_size.width = (left + self.width(&kept, window) + right).into();
        style.size.height = (top + line_height * self.lines.count() as f32 + bottom).into();
        let layout = window.request_layout(style, [], cx);
        let wrapped = None;
        (layout, CodeLayout { kept, wrapped })
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut CodeLayout,
        window: &mut Window,
        cx: &mut App,
    ) -> CodePrepaint {
        let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
        if let Some(mut built) = layout.wrapped.take() {
            built.element.prepaint(window, cx);
            let built = Some(built);
            return CodePrepaint { hitbox, built };
        }
        let line_height = window.text_style().line_height_in_pixels(window.rem_size());
        let origin = window.pixel_snap_point(self.inside(bounds).origin);
        let seen = window.content_mask().bounds.intersect(&bounds);
        let lines = lines_shown(
            self.lines.count(),
            line_height.into(),
            (seen.top() - origin.y).into(),
            (seen.bottom() - origin.y).into(),
        );
        let built = (!lines.is_empty()).then(|| {
            let top = line_height * lines.start as f32;
            let mut built = self.build(lines);
            let room = size(AvailableSpace::MaxContent, AvailableSpace::MaxContent);
            built.element.layout_as_root(room, window, cx);
            built
                .element
                .prepaint_at(origin + point(px(0.0), top), window, cx);
            built
        });
        CodePrepaint { hitbox, built }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        layout: &mut CodeLayout,
        prepaint: &mut CodePrepaint,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Kept {
            selection,
            selected,
            ..
        } = &*layout.kept;
        // A gesture selects only when it starts or ends in the text's
        // bounds, and one that starts in the gutter is meant for the lines
        // beside it.
        let registration = TextSelectionRegistration::new(prepaint.hitbox.clone(), bounds)
            .with_text_bounds(vec![bounds])
            .with_rendered_element(selection, window, cx)
            .in_paint_order();
        selection.register(registration, window, cx);
        // A double click finds its word in these.
        let runs: Vec<_> = prepaint
            .built
            .iter()
            .map(|built| {
                let bounds = built.layout.bounds();
                TextSelectionRun::new(built.text.clone(), built.layout.clone(), bounds)
            })
            .collect();
        let projection = selection.update_runs(&runs, cx);
        let text = self.inside(bounds);
        let line_height = window.text_style().line_height_in_pixels(window.rem_size());
        let range = if self.wrapped {
            projection.ranges().iter().flatten().next().cloned()
        } else {
            let points = selection
                .snapshot(cx)
                .and_then(|snapshot| snapshot.window_points());
            points.map(|points| {
                let [a, b] = [points.anchor(), points.cursor()]
                    .map(|at| self.offset_at(at - text.origin, line_height, window));
                a.min(b)..a.max(b)
            })
        };
        let range = range.unwrap_or_default();
        *selected.borrow_mut() = if range.is_empty() {
            SharedString::default()
        } else {
            SharedString::from(&self.lines.text[range.clone()])
        };
        let Some(built) = &mut prepaint.built else {
            return;
        };
        let shown = range.start.max(built.range.start)..range.end.min(built.range.end);
        if shown.start < shown.end {
            let color = gpui_kit::base::Theme::global(cx).tokens.colors.selection;
            let place = |at: usize| built.layout.position_for_index(at - built.range.start);
            if let (Some(start), Some(end)) = (place(shown.start), place(shown.end)) {
                for area in selected_areas(start, end, text, line_height) {
                    window.paint_quad(fill(area, color));
                }
            }
        }
        built.element.paint(window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_lines_in_view_are_laid_out() {
        assert_eq!(lines_shown(5000, 20.0, 0.0, 100.0), 0..6);
        assert_eq!(lines_shown(5000, 20.0, 1000.0, 1100.0), 48..56);
        assert_eq!(lines_shown(10, 20.0, 100.0, 900.0), 4..10);
        assert_eq!(lines_shown(10, 20.0, 300.0, 300.0), 0..0);
        assert_eq!(lines_shown(10, 20.0, 900.0, 1000.0), 10..10);
    }
}
