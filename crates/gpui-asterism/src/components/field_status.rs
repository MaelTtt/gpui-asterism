use gpui::{App, ElementId, IntoElement, ParentElement as _, RenderOnce, SharedString, Window};

use super::{
    InputStatus, InputStatusType, astryx_values,
    field::{AttachedStatus, attached_status, detached_status},
};
use crate::{aria::read_as, theme::ActiveTheme as _};

/// Where a [`FieldStatus`] box sits (Astryx's `variant`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FieldStatusPlacement {
    /// Tucked under the control above it, its lower corners rounded.
    #[default]
    Attached,
    /// A rounded box with a leading status icon, a step below.
    Detached,
}

astryx_values!(FieldStatusPlacement { Attached => "attached", Detached => "detached" });

/// A status message for a form field, as Astryx's `FieldStatus`: an
/// attached box that tucks under the control above it, or a detached
/// rounded box with a leading status icon. The fields of this crate draw
/// one from their `status`; use it alone under a control of your own.
///
/// The attached box reaches up behind the control by `--spacing-1-5` and
/// paints over what came before it. To keep the control on top, add the
/// status first in a `flex_col_reverse` column.
///
/// ```no_run
/// # use gpui_asterism::*;
/// FieldStatus::new(InputStatusType::Error, "This field is required")
///     .placement(FieldStatusPlacement::Detached);
/// ```
#[derive(IntoElement)]
pub struct FieldStatus {
    status: InputStatusType,
    message: SharedString,
    placement: FieldStatusPlacement,
    id: Option<ElementId>,
}

impl FieldStatus {
    pub fn new(status: InputStatusType, message: impl Into<SharedString>) -> Self {
        Self {
            status,
            message: message.into(),
            placement: FieldStatusPlacement::default(),
            id: None,
        }
    }

    #[must_use]
    pub fn placement(mut self, placement: FieldStatusPlacement) -> Self {
        self.placement = placement;
        self
    }

    /// Reads the message out when it appears or changes, an error at once.
    /// `id` tells this status from the others around it: without one,
    /// screen readers are not told of the message.
    #[must_use]
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = Some(id.into());
        self
    }
}

impl RenderOnce for FieldStatus {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        let message = self.message.clone();
        let said = self.id.and_then(|id| {
            InputStatus::new(self.status)
                .message(self.message.clone())
                .said(&id)
        });
        let status = match self.placement {
            FieldStatusPlacement::Detached => {
                detached_status(self.status, self.message, t.space.s1, cx)
            }
            // Alone, the box reaches up by Astryx's fallback overlap
            // (`--_field-status-overlap`).
            FieldStatusPlacement::Attached => attached_status(
                AttachedStatus {
                    status: self.status,
                    message: self.message,
                    overlap: t.space.s1_5,
                },
                cx,
            ),
        };
        match said {
            Some(said) => status.child(said).into_any_element(),
            None => read_as(status, &message, None, window, cx),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder_sets_placement() {
        let status = FieldStatus::new(InputStatusType::Warning, "Visible to others");
        assert_eq!(status.placement, FieldStatusPlacement::Attached);
        let status = status.placement(FieldStatusPlacement::Detached);
        assert_eq!(status.status, InputStatusType::Warning);
        assert_eq!(status.message.as_ref(), "Visible to others");
        assert_eq!(status.placement, FieldStatusPlacement::Detached);
        assert_eq!(status.id("visibility").id, Some("visibility".into()));
    }
}
