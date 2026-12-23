use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, IntoElement, RenderOnce, SharedString, Window,
    prelude::FluentBuilder as _,
};

use super::{
    Button, ButtonVariant, DropdownMenu, DropdownMenuEntry, ElementSize, PopoverAlignment,
    PopoverPlacement,
    icon::{Glyph, current_color_icon},
};
use crate::{container::current_size, i18n::translate, theme::ActiveTheme as _};

type OpenChange = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// An overflow menu behind a three-dot icon button, as Astryx's `MoreMenu`:
/// a [`DropdownMenu`] whose trigger is a ghost, icon-only button named
/// "More options" (Astryx's `@astryx.moreMenu.label`) with that name as its
/// tooltip.
///
/// ```no_run
/// # use gpui_asterism::*;
/// MoreMenu::new("row-actions")
///     .child(DropdownMenuItem::new("Edit"))
///     .child(DropdownMenuItem::new("Delete").variant(DropdownMenuItemVariant::Destructive));
/// ```
#[derive(IntoElement)]
pub struct MoreMenu {
    id: ElementId,
    entries: Vec<DropdownMenuEntry>,
    label: Option<SharedString>,
    variant: ButtonVariant,
    size: Option<ElementSize>,
    icon: Option<AnyElement>,
    disabled: bool,
    placement: PopoverPlacement,
    alignment: PopoverAlignment,
    open: Option<bool>,
    on_open_change: Option<OpenChange>,
}

impl MoreMenu {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            entries: Vec::new(),
            label: None,
            variant: ButtonVariant::Ghost,
            size: None,
            icon: None,
            disabled: false,
            placement: PopoverPlacement::default(),
            alignment: PopoverAlignment::default(),
            open: None,
            on_open_change: None,
        }
    }

    /// One menu row, as a [`DropdownMenu`]'s.
    #[must_use]
    pub fn child(mut self, entry: impl Into<DropdownMenuEntry>) -> Self {
        self.entries.push(entry.into());
        self
    }

    #[must_use]
    pub fn children<E: Into<DropdownMenuEntry>>(
        mut self,
        entries: impl IntoIterator<Item = E>,
    ) -> Self {
        self.entries.extend(entries.into_iter().map(Into::into));
        self
    }

    /// The trigger's accessible name and tooltip.
    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// The trigger button's variant (ghost by default).
    #[must_use]
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    /// The trigger's size; without it, the surrounding size, else medium.
    #[must_use]
    pub fn size(mut self, size: ElementSize) -> Self {
        self.size = Some(size);
        self
    }

    /// An icon in place of the three dots.
    #[must_use]
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    #[must_use]
    pub fn placement(mut self, placement: PopoverPlacement) -> Self {
        self.placement = placement;
        self
    }

    #[must_use]
    pub fn alignment(mut self, alignment: PopoverAlignment) -> Self {
        self.alignment = alignment;
        self
    }

    /// Shows the menu while `open`; report the user's requests with
    /// [`on_open_change`](Self::on_open_change).
    #[must_use]
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    /// Called with the open state the user asks for.
    #[must_use]
    pub fn on_open_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for MoreMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let label = self
            .label
            .unwrap_or_else(|| translate(cx, "@astryx.moreMenu.label", &[]));
        let size = self.size.or_else(|| current_size(cx)).unwrap_or_default();
        let icon = self.icon.unwrap_or_else(|| {
            // The button's icon box (Astryx's `iconSizeByButtonSize`).
            let side = f32::from(window.rem_size())
                * match size {
                    ElementSize::Lg => 1.25,
                    _ => 1.0,
                };
            current_color_icon(
                Glyph::MoreHorizontal.of(cx.theme().astryx().icons),
                side,
                0.0,
            )
            .into_any_element()
        });
        let button_id =
            ElementId::NamedChild(std::sync::Arc::new(self.id.clone()), "button".into());
        let button = Button::new(button_id, label.clone())
            .icon(icon)
            .icon_only(true)
            .variant(self.variant)
            .size(size)
            .disabled(self.disabled)
            .tooltip(label);
        let on_open_change = self.on_open_change;
        DropdownMenu::new(self.id)
            .button(button)
            .has_chevron(false)
            .placement(self.placement)
            .alignment(self.alignment)
            .when_some(self.open, DropdownMenu::open)
            .when_some(on_open_change, |menu, handler| {
                menu.on_open_change(move |open, window, cx| handler(open, window, cx))
            })
            .children(self.entries)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DropdownMenuItem;

    #[test]
    fn builder_takes_rows_and_trigger_options() {
        let _ = MoreMenu::new("more")
            .child(DropdownMenuItem::new("Edit"))
            .children([DropdownMenuItem::new("Archive")])
            .label("Row actions")
            .variant(ButtonVariant::Secondary)
            .size(ElementSize::Sm)
            .icon("⋯")
            .disabled(true)
            .placement(PopoverPlacement::Above)
            .alignment(PopoverAlignment::End)
            .open(true)
            .on_open_change(|_, _, _| {});
    }
}
