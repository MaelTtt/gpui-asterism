//! Astryx's `FormLayout`: form fields stacked, in a row, or beside their
//! labels.

use std::{cell::Cell, rc::Rc};

use asterism_tokens::Component;
use gpui::{
    AnyElement, App, ElementId, IntoElement, ParentElement, RenderOnce, Styled as _, Window, div,
    prelude::FluentBuilder as _, px,
};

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

/// The widest label a horizontal-labels layout drew in its last frame,
/// which sizes its label column (Astryx's `auto` grid track; GPUI's grid
/// has only equal tracks).
#[derive(Default)]
pub(crate) struct LabelColumn {
    widest: Cell<f32>,
}

impl LabelColumn {
    /// Records a label of `width` this frame.
    pub(crate) fn record(&self, width: f32) {
        self.widest.set(self.widest.get().max(width));
    }
}

/// Where a field in a horizontal-labels layout puts its label.
#[derive(Clone)]
pub(crate) enum LabelPlacement {
    /// In the layout's label column, `width` wide, beside the control.
    Beside { width: f32, column: Rc<LabelColumn> },
    /// Above the control, in a narrow viewport.
    Above,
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
        let column =
            (direction == FormLayoutDirection::HorizontalLabels && !collapsed).then(|| {
                window
                    .use_keyed_state(self.id.clone(), cx, |_, _| Rc::new(LabelColumn::default()))
                    .read(cx)
                    .clone()
            });
        let labels = match (&column, direction) {
            (Some(column), _) => Some(LabelPlacement::Beside {
                width: column.widest.replace(0.0),
                column: column.clone(),
            }),
            (None, FormLayoutDirection::HorizontalLabels) => Some(LabelPlacement::Above),
            (None, _) => None,
        };
        let width = match &labels {
            Some(LabelPlacement::Beside { width, .. }) => *width,
            _ => 0.0,
        };
        let count = u16::try_from(self.children.len())
            .unwrap_or(u16::MAX)
            .max(1);
        let layout = div()
            .map(|this| match direction {
                FormLayoutDirection::Horizontal => this.grid().grid_cols(count).gap(px(t.space.s4)),
                // The rows of Astryx's `auto 1fr` grid; each field lays out
                // its own two cells.
                FormLayoutDirection::HorizontalLabels if !collapsed => {
                    this.flex().flex_col().gap(px(t.space.s3))
                }
                _ => this.flex().flex_col().gap(px(t.space.s4)),
            })
            .when_some(column, |this, column| {
                // A label wider than last frame's column widens it on the
                // next frame.
                this.on_children_prepainted(move |_, window, _| {
                    if (column.widest.get() - width).abs() > 0.01 {
                        // `refresh` is ignored while the window draws.
                        window.request_animation_frame();
                    }
                })
            })
            .children(self.children);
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
