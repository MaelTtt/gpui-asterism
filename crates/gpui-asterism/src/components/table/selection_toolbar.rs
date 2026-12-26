//! Astryx's `TableSelectionToolbar`: a [`Toolbar`] for the rows a table
//! has selected, with their count and a command that clears them. The
//! caller places it and owns the actions in it; the table never adds it.

use std::rc::Rc;

use gpui::{
    AnyElement, App, ClickEvent, ElementId, Empty, IntoElement, ParentElement as _, RenderOnce,
    SharedString, StyleRefinement, Styled, Window, prelude::FluentBuilder as _,
};

use crate::components::{
    Button, ButtonVariant, ElementSize, SectionDivider, SectionVariant, Toolbar,
    copied::announcement, search_list::plain_text, wrapped_text::wrapped_content,
};
use crate::{
    i18n::{MessageArg, translate},
    mirror::div,
};

type ClearHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type SelectionLabel = Box<dyn FnOnce(usize) -> AnyElement>;

/// A small, muted [`Toolbar`] shown while rows are selected: the caller's
/// actions in its start (and center) lanes, the selected count and an
/// "Unselect All" ghost button in its end lane. With nothing selected it
/// renders nothing.
#[derive(IntoElement)]
pub struct TableSelectionToolbar {
    id: ElementId,
    selected_count: usize,
    toolbar: Toolbar,
    label: Option<SharedString>,
    clear_label: Option<SharedString>,
    selection_label: Option<SelectionLabel>,
    on_clear: Option<ClearHandler>,
}

impl TableSelectionToolbar {
    /// A toolbar for `selected_count` selected rows (Astryx's
    /// `selection.selectedCount`).
    pub fn new(id: impl Into<ElementId>, selected_count: usize) -> Self {
        let id = id.into();
        Self {
            toolbar: Toolbar::new(id.clone(), SharedString::default())
                .size(ElementSize::Sm)
                .variant(SectionVariant::Muted),
            id,
            selected_count,
            label: None,
            clear_label: None,
            selection_label: None,
            on_clear: None,
        }
    }

    /// Adds an action to the start lane (`startContent`).
    #[must_use]
    pub fn start(mut self, child: impl IntoElement + 'static) -> Self {
        self.toolbar = self.toolbar.start(child);
        self
    }

    /// Adds content to the center lane (`centerContent`).
    #[must_use]
    pub fn center(mut self, child: impl IntoElement + 'static) -> Self {
        self.toolbar = self.toolbar.center(child);
        self
    }

    /// The toolbar's accessible name; "Bulk actions" by default.
    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// The clear button's label; "Unselect All" by default.
    #[must_use]
    pub fn clear_label(mut self, label: impl Into<SharedString>) -> Self {
        self.clear_label = Some(label.into());
        self
    }

    /// What shows the selected count, in place of "N selected"
    /// (`renderSelectionLabel`).
    #[must_use]
    pub fn selection_label<E: IntoElement>(
        mut self,
        render: impl FnOnce(usize) -> E + 'static,
    ) -> Self {
        self.selection_label = Some(Box::new(move |count| render(count).into_any_element()));
        self
    }

    /// Called when the clear button is pressed (`selection.clearSelection`):
    /// clear the table's selected keys.
    #[must_use]
    pub fn on_clear(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_clear = Some(Rc::new(handler));
        self
    }

    /// The size of the toolbar and its buttons; sm by default.
    #[must_use]
    pub fn size(mut self, size: ElementSize) -> Self {
        self.toolbar = self.toolbar.size(size);
        self
    }

    /// The toolbar's surface; muted by default.
    #[must_use]
    pub fn variant(mut self, variant: SectionVariant) -> Self {
        self.toolbar = self.toolbar.variant(variant);
        self
    }

    /// The sides that draw a divider.
    #[must_use]
    pub fn dividers(mut self, dividers: impl IntoIterator<Item = SectionDivider>) -> Self {
        self.toolbar = self.toolbar.dividers(dividers);
        self
    }
}

impl Styled for TableSelectionToolbar {
    fn style(&mut self) -> &mut StyleRefinement {
        self.toolbar.style()
    }
}

impl RenderOnce for TableSelectionToolbar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        if self.selected_count == 0 {
            return Empty.into_any_element();
        }
        let label = self
            .label
            .unwrap_or_else(|| translate(cx, "@astryx.table.selection.bulkActionsLabel", &[]));
        let clear_label = self
            .clear_label
            .unwrap_or_else(|| translate(cx, "@astryx.table.selection.clearAll", &[]));
        let mut count = match self.selection_label {
            Some(render) => render(self.selected_count),
            #[expect(clippy::cast_precision_loss, reason = "a row count")]
            None => translate(
                cx,
                "@astryx.table.selection.selectedCount",
                &[("count", MessageArg::Number(self.selected_count as f64))],
            )
            .into_any_element(),
        };
        let clear = Button::new(
            ElementId::Name(format!("{}-clear", self.id).into()),
            clear_label,
        )
        .variant(ButtonVariant::Ghost)
        .when_some(self.on_clear, |button, handler| {
            button.on_click(move |event, window, cx| handler(event, window, cx))
        });
        let said = plain_text(&mut count).map(|text| announcement(self.id, text));
        let count = div().child(wrapped_content(count)).children(said);
        self.toolbar
            .labelled(label)
            .end(count)
            .end(clear)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_selection_toolbar_builder() {
        let toolbar = TableSelectionToolbar::new("bulk", 3)
            .label("Row actions")
            .clear_label("Clear")
            .selection_label(|count| format!("{count} rows"))
            .on_clear(|_, _, _| {});
        assert_eq!(toolbar.selected_count, 3);
        assert_eq!(toolbar.label.as_deref(), Some("Row actions"));
        assert_eq!(toolbar.clear_label.as_deref(), Some("Clear"));
        assert!(toolbar.selection_label.is_some() && toolbar.on_clear.is_some());
    }
}
