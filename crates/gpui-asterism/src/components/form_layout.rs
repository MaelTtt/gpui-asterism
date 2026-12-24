//! Astryx's `FormLayout`: form fields stacked, in a row, or beside their
//! labels.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use asterism_tokens::Component;
use gpui::{
    AlignItems, AnyElement, App, Bounds, Display, Element, ElementId, GlobalElementId,
    GridLocation, GridPlacement, GridTemplate, GridTemplateMinSize, InspectorElementId,
    IntoElement, LayoutId, ParentElement, Pixels, Position, RenderOnce, Size, Style, Styled as _,
    Window, px, relative, size,
};

use crate::mirror::{self, Div, div};

use super::{AstryxValue as _, EntryErrorBehavior, astryx_values};
use crate::{
    container::{current_scoped, publish_scoped},
    scope::{scope, scoped_tokens},
    theme::ActiveTheme as _,
};

/// The viewport width at and under which a
/// [`HorizontalLabels`](FormLayoutDirection::HorizontalLabels) layout puts
/// labels back above their controls (Astryx's
/// `@media (max-width: 480px)`).
const HORIZONTAL_LABELS_COLLAPSE: f32 = 480.0;

/// How a [`FormLayout`] arranges its fields.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FormLayoutDirection {
    /// Fields stack top to bottom.
    #[default]
    Vertical,
    /// One equal-width column per field, in a row.
    Horizontal,
    /// Each field's label in a shared first column, beside its control;
    /// labels go back above the controls in a viewport 480px wide or less.
    HorizontalLabels,
}

astryx_values!(FormLayoutDirection {
    Vertical => "vertical",
    Horizontal => "horizontal",
    HorizontalLabels => "horizontal-labels",
});

/// The state a [`FormLayout`] treats as its fields' default, so only a
/// field that differs from it shows an optionality marker.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FormOptionality {
    /// Fields read as optional; only a required field is marked.
    Optional,
    /// Fields read as required; only an optional field is marked.
    Required,
}

astryx_values!(FormOptionality { Optional => "optional", Required => "required" });

/// The lines a horizontal-labels layout's columns start at, in Astryx's
/// `auto 1fr` grid. GPUI's grid has only equal tracks, so the controls'
/// column is its one track, and the labels go before it, where a grid adds
/// an `auto` track of its own.
const LABELS: i16 = -3;
const CONTROLS: i16 = 1;
const END: i16 = -1;

/// The cells of a horizontal-labels layout's grid. Its fields draw no box
/// of their own there (`display: contents` in Astryx): each hands its cells
/// to the layout as it is laid out.
#[derive(Default)]
pub(crate) struct LabelGrid {
    rows: Cell<i16>,
    cells: RefCell<Vec<LayoutId>>,
}

impl LabelGrid {
    fn add_row(&self) -> i16 {
        self.rows.set(self.rows.get() + 1);
        self.rows.get()
    }
}

/// Where a field in a horizontal-labels layout puts its label.
#[derive(Clone)]
pub(crate) enum LabelPlacement {
    /// In the layout's label column, beside the control.
    Beside(Rc<LabelGrid>),
    /// Above the control, in a narrow viewport.
    Above,
}

/// A field's row in a [`LabelGrid`]: `label` and `control` are laid out in
/// the grid's columns, wherever the field is among the layout's children.
pub(crate) fn label_row(grid: Rc<LabelGrid>, label: Div, control: Div) -> impl IntoElement {
    LabelRow {
        grid,
        cells: [(LABELS, label), (CONTROLS, control)].map(|(column, cell)| {
            let cell = cell.col_start(column);
            (Some(cell), None)
        }),
    }
}

struct LabelRow {
    grid: Rc<LabelGrid>,
    /// Each cell, until it is laid out in its row, and the element it is
    /// from then on.
    cells: [(Option<Div>, Option<AnyElement>); 2],
}

impl Element for LabelRow {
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
        let row = self.grid.add_row();
        for (cell, element) in &mut self.cells {
            let Some(cell) = cell.take() else { continue };
            // Placed in the grid's box, the one [`LabelRows`] prepaints in.
            let mut cell = mirror::child(cell.row_start(row).into_any_element());
            let id = cell.request_layout(window, cx);
            self.grid.cells.borrow_mut().push(id);
            *element = Some(cell);
        }
        (window.request_layout(out_of_flow(), [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        for cell in self.cells.iter_mut().filter_map(|(_, cell)| cell.as_mut()) {
            cell.prepaint(window, cx);
        }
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
        for cell in self.cells.iter_mut().filter_map(|(_, cell)| cell.as_mut()) {
            cell.paint(window, cx);
        }
    }
}

fn out_of_flow() -> Style {
    Style {
        position: Position::Absolute,
        ..Style::default()
    }
}

/// The grid around a horizontal-labels layout's children.
struct LabelRows {
    grid: Rc<LabelGrid>,
    /// Between columns, and between rows.
    gap: Size<Pixels>,
    children: Vec<AnyElement>,
}

impl Element for LabelRows {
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
        self.grid.rows.set(0);
        self.grid.cells.borrow_mut().clear();
        // What is left of the fields once their cells are the grid's.
        let mut fields = Vec::new();
        for child in &mut self.children {
            let rows = self.grid.rows.get();
            let id = child.request_layout(window, cx);
            if self.grid.rows.get() > rows {
                fields.push(id);
                continue;
            }
            // Anything else takes a row of its own, as wide as the columns
            // are without it.
            let row = self.grid.add_row();
            let mut style = Style {
                grid_location: Some(GridLocation {
                    row: GridPlacement::Line(row)..GridPlacement::Auto,
                    column: GridPlacement::Line(LABELS)..GridPlacement::Line(END),
                }),
                ..Style::default()
            };
            style.size.width = px(0.0).into();
            style.min_size.width = relative(1.0).into();
            let id = window.request_layout(style, [id], cx);
            self.grid.cells.borrow_mut().push(id);
        }
        let mut cells = self.grid.cells.take();
        cells.push(window.request_layout(out_of_flow(), fields, cx));
        let style = Style {
            display: Display::Grid,
            grid_cols: Some(GridTemplate {
                repeat: 1,
                min_size: GridTemplateMinSize::MinContent,
            }),
            align_items: Some(AlignItems::Start),
            gap: self.gap.map(Into::into),
            ..Style::default()
        };
        (window.request_layout(style, cells, cx), ())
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
            for child in &mut self.children {
                child.prepaint(window, cx);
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
        for child in &mut self.children {
            child.paint(window, cx);
        }
    }
}

/// What a [`FormLayout`] tells the fields in it.
#[derive(Clone, Default)]
pub(crate) struct FormContext {
    pub default_optionality: Option<FormOptionality>,
    pub default_entry_error_behavior: Option<EntryErrorBehavior>,
    /// Set in a horizontal-labels layout: the field draws no box of its
    /// own, its label and its control taking the layout's columns.
    pub labels: Option<LabelPlacement>,
}

/// The innermost [`FormLayout`] around the field rendering now.
pub(crate) fn current_form(cx: &App) -> FormContext {
    current_scoped::<FormContext>(cx).unwrap_or_default()
}

/// A layout for form fields, as Astryx's `FormLayout`: it stacks fields
/// (the default), puts them in a row of equal columns, or puts each label
/// beside its control in a shared label column. It can also set which
/// optionality marker its fields show (`default_optionality`).
///
/// ```no_run
/// # use gpui_asterism::*;
/// FormLayout::new("profile")
///     .direction(FormLayoutDirection::HorizontalLabels)
///     .child(TextInput::new("name", "Name"))
///     .child(TextInput::new("email", "Email"));
/// ```
#[derive(IntoElement)]
pub struct FormLayout {
    #[expect(dead_code, reason = "a form keeps no state between frames")]
    id: ElementId,
    direction: FormLayoutDirection,
    default_optionality: Option<FormOptionality>,
    default_entry_error_behavior: Option<EntryErrorBehavior>,
    children: Vec<AnyElement>,
}

impl FormLayout {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            direction: FormLayoutDirection::default(),
            default_optionality: None,
            default_entry_error_behavior: None,
            children: Vec::new(),
        }
    }

    /// How the fields are arranged (vertical by default).
    #[must_use]
    pub fn direction(mut self, direction: FormLayoutDirection) -> Self {
        self.direction = direction;
        self
    }

    /// The state the fields read as by default: a field marked optional
    /// under [`FormOptionality::Optional`], or required under
    /// [`FormOptionality::Required`], shows no marker. Unset, each field
    /// shows its own.
    #[must_use]
    pub fn default_optionality(mut self, optionality: FormOptionality) -> Self {
        self.default_optionality = Some(optionality);
        self
    }

    /// When the fields show their own entry errors. Astryx's date and time
    /// inputs read it; a [`NumberInput`](super::NumberInput) shows them at
    /// Enter or blur under both values.
    #[must_use]
    pub fn default_entry_error_behavior(mut self, behavior: EntryErrorBehavior) -> Self {
        self.default_entry_error_behavior = Some(behavior);
        self
    }
}

impl ParentElement for FormLayout {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for FormLayout {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let direction = self.direction;
        let tokens = scoped_tokens(
            &cx.tokens(),
            Component::FormLayout,
            &[("direction", direction.astryx_name())],
            cx,
        );
        let t = tokens.clone().unwrap_or_else(|| cx.tokens());
        let collapsed = direction == FormLayoutDirection::HorizontalLabels
            && f32::from(window.viewport_size().width) <= HORIZONTAL_LABELS_COLLAPSE;
        let (labels, layout) = match direction {
            FormLayoutDirection::HorizontalLabels if !collapsed => {
                let grid = Rc::<LabelGrid>::default();
                let rows = LabelRows {
                    grid: grid.clone(),
                    gap: size(px(t.space.s4), px(t.space.s3)),
                    children: self.children.into_iter().map(mirror::child).collect(),
                };
                (Some(LabelPlacement::Beside(grid)), rows.into_any_element())
            }
            FormLayoutDirection::Horizontal => {
                let count = u16::try_from(self.children.len())
                    .unwrap_or(u16::MAX)
                    .max(1);
                let columns = div().grid().grid_cols(count).gap(px(t.space.s4));
                (None, columns.children(self.children).into_any_element())
            }
            _ => {
                let stack = div().flex().flex_col().gap(px(t.space.s4));
                (
                    collapsed.then_some(LabelPlacement::Above),
                    stack.children(self.children).into_any_element(),
                )
            }
        };
        let context = FormContext {
            default_optionality: self.default_optionality,
            default_entry_error_behavior: self.default_entry_error_behavior,
            labels,
        };
        scope(tokens, publish_scoped(context, layout))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder_sets_direction_and_defaults() {
        let layout = FormLayout::new("form")
            .direction(FormLayoutDirection::HorizontalLabels)
            .default_optionality(FormOptionality::Required)
            .default_entry_error_behavior(EntryErrorBehavior::BlurOrEnter)
            .child("field");
        assert_eq!(layout.direction, FormLayoutDirection::HorizontalLabels);
        assert_eq!(layout.default_optionality, Some(FormOptionality::Required));
        assert_eq!(
            layout.default_entry_error_behavior,
            Some(EntryErrorBehavior::BlurOrEnter)
        );
        assert_eq!(layout.children.len(), 1);
    }
}
