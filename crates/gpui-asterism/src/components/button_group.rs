//! Astryx's `ButtonGroup`: buttons joined into one control, sharing their
//! borders and rounding only the group's outer corners.

use gpui::{
    AnyElement, App, Axis, ElementId, IntoElement, ParentElement, Refineable as _, RenderOnce,
    SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, Window,
    prelude::FluentBuilder as _,
};

use crate::mirror;

use super::{ElementSize, Elevation, drop_shadows, one_stop::OneTabStop, padding_box};
use crate::{
    container::{ButtonGroupMember, current_size, publish_button_group_member, publish_size},
    theme::{ActiveTheme as _, shadows},
};

/// Related actions joined into one control: [`Button`](super::Button)s and
/// [`IconButton`](super::IconButton)s in a row or a column, with a divider
/// between each and square inner corners.
///
/// Each child hands its place in the group to the first button it renders,
/// so a button wrapped in a [`Tooltip`](super::Tooltip) or a
/// [`DropdownMenu`](super::DropdownMenu)'s trigger joins the group too. The
/// group's size is the default size of its buttons, its elevation lifts them
/// as one surface (a member's own elevation is ignored), and disabling it
/// disables every member. Left and Right (Up and Down when vertical) move
/// focus between its buttons.
///
/// ```no_run
/// # use gpui_asterism::*;
/// ButtonGroup::new("clipboard", "Clipboard")
///     .child(Button::new("copy", "Copy"))
///     .child(Button::new("cut", "Cut"))
///     .child(Button::new("paste", "Paste"));
/// ```
#[derive(IntoElement)]
pub struct ButtonGroup {
    id: ElementId,
    label: SharedString,
    orientation: Axis,
    size: Option<ElementSize>,
    elevation: Elevation,
    disabled: bool,
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl ButtonGroup {
    /// A group that assistive technology names `label`.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            orientation: Axis::Horizontal,
            size: None,
            elevation: Elevation::None,
            disabled: false,
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// Vertical stacks the buttons, as wide as the widest, and moves focus
    /// with Up and Down.
    #[must_use]
    pub fn orientation(mut self, orientation: Axis) -> Self {
        self.orientation = orientation;
        self
    }

    /// The default size of the buttons in the group; a button's own size
    /// wins. Defaults to the enclosing size, else `Md`.
    #[must_use]
    pub fn size(mut self, size: ElementSize) -> Self {
        self.size = Some(size);
        self
    }

    /// A resting shadow under the whole group, for actions floating over
    /// content.
    #[must_use]
    pub fn elevation(mut self, elevation: Elevation) -> Self {
        self.elevation = elevation;
        self
    }

    /// Disables every button in the group.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl Styled for ButtonGroup {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for ButtonGroup {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ButtonGroup {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        let size = self.size.or_else(|| current_size(cx)).unwrap_or_default();
        let vertical = self.orientation == Axis::Vertical;
        let count = self.children.len();
        let members = self.children.into_iter().enumerate().map(|(i, child)| {
            let member = ButtonGroupMember {
                vertical,
                disabled: self.disabled,
                first: i == 0,
                last: i + 1 == count,
            };
            publish_button_group_member(member, child)
        });
        // Astryx rounds the group's shadow with the element radius, whatever
        // radius a theme gives its buttons.
        let (inset, outset): (Vec<_>, Vec<_>) = shadows(self.elevation.layers(&t))
            .into_iter()
            .partition(|shadow| shadow.inset);
        let radius = t.radius.element;
        // GPUI Kit's toolbar moves focus between the members with the arrow
        // keys, as Astryx's roving focus does.
        let mut group = mirror::Toolbar::new(self.id.clone())
            .axis(self.orientation)
            .aria_label(self.label)
            .flex()
            .flex_none()
            .items_stretch()
            .when(vertical, |this| this.flex_col())
            .when(!outset.is_empty(), |this| {
                this.child(drop_shadows(outset, [radius; 4], 0.0))
            })
            // Under the members, as CSS paints a box's inset shadow under
            // its children.
            .when(!inset.is_empty(), |this| {
                this.child(padding_box(0.0, [radius; 4]).shadow(inset))
            })
            .children(members);
        group.style().refine(&self.style);
        publish_size(size, OneTabStop::new(self.id, group))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Button;

    #[test]
    fn button_group_builder() {
        let group = ButtonGroup::new("clipboard", "Clipboard")
            .orientation(Axis::Vertical)
            .size(ElementSize::Sm)
            .elevation(Elevation::Low)
            .disabled(true)
            .child(Button::new("copy", "Copy"))
            .child(Button::new("paste", "Paste"));
        assert_eq!(group.label.as_ref(), "Clipboard");
        assert_eq!(group.orientation, Axis::Vertical);
        assert_eq!(group.size, Some(ElementSize::Sm));
        assert_eq!(group.elevation, Elevation::Low);
        assert!(group.disabled);
        assert_eq!(group.children.len(), 2);
    }

    #[test]
    fn member_corners_and_dividers() {
        let member = |vertical, first, last| ButtonGroupMember {
            vertical,
            disabled: false,
            first,
            last,
        };
        assert_eq!(
            member(false, true, false).corners(6.0),
            [6.0, 0.0, 0.0, 6.0]
        );
        assert_eq!(
            member(false, false, true).corners(6.0),
            [0.0, 6.0, 6.0, 0.0]
        );
        assert_eq!(member(false, false, false).corners(6.0), [0.0; 4]);
        assert_eq!(member(true, true, false).corners(6.0), [6.0, 6.0, 0.0, 0.0]);
        assert_eq!(member(true, false, true).corners(6.0), [0.0, 0.0, 6.0, 6.0]);
        assert_eq!(member(false, true, true).corners(6.0), [6.0; 4]);
        assert_eq!(member(false, true, false).dividers(1.0), [0.0; 4]);
        assert_eq!(
            member(false, false, true).dividers(1.0),
            [0.0, 0.0, 0.0, 1.0]
        );
        assert_eq!(
            member(true, false, false).dividers(1.0),
            [1.0, 0.0, 0.0, 0.0]
        );
    }
}
