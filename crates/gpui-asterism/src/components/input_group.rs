//! Astryx's `InputGroup`: an input joined with text and button addons in
//! one row, under one label.

use asterism_tokens::{Component, Property};
use gpui::{
    AnyElement, App, ElementId, InteractiveElement as _, IntoElement, ParentElement, RenderOnce,
    Role, SharedString, StatefulInteractiveElement as _, Styled, Window, div,
    prelude::FluentBuilder as _, px,
};

use super::{
    AstryxValue as _, ElementSize, InputStatus,
    field::{Field, Optionality},
};
use crate::{
    AsterismStyled as _,
    container::{current_size, publish_scoped, publish_size, take_scoped},
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _},
};

/// Astryx's `InputGroup` `styles.disabled`.
pub(crate) const GROUP_DISABLED_OPACITY: f32 = 0.5;

/// Where a child sits in the [`InputGroup`] around it, which the group
/// hands to the first member each of its children renders (Astryx's
/// `InputGroupContext`, with the place CSS reads from `:first-child` and
/// the last-member selector).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct GroupMember {
    pub first: bool,
    pub last: bool,
    /// The group is disabled, which disables its members and fades each of
    /// them with the group's `opacity: 0.5`. Members fade themselves rather
    /// than the row: a button paints what its faded group shows, opaque,
    /// which a faded row would fade again.
    pub disabled: bool,
}

impl GroupMember {
    /// The place of the member rendering now, taken so that the controls
    /// inside it (a field's clear button) are not members too.
    pub(crate) fn take(cx: &App) -> Option<Self> {
        take_scoped::<Self>(cx)
    }

    /// The member's corners, top-left, top-right, bottom-right and
    /// bottom-left: `radius` on the group's outer corners, square inside.
    pub(crate) fn corners(self, radius: f32) -> [f32; 4] {
        let start = if self.first { radius } else { 0.0 };
        let end = if self.last { radius } else { 0.0 };
        [start, end, end, start]
    }

    /// A bordered input's or text cell's place in the row (Astryx's
    /// `groupStyles.inGroup`): it fills the row's height, an input takes
    /// the free width, and a member after another draws its start border
    /// over that member's end border.
    pub(crate) fn place<E: Styled>(self, element: E, border_width: f32, grows: bool) -> E {
        let element = element.h_full();
        let element = if self.disabled {
            element.opacity(GROUP_DISABLED_OPACITY)
        } else {
            element
        };
        let element = if grows {
            element.flex_1().min_w_0()
        } else {
            element
        };
        if self.first {
            element
        } else {
            element.ml(px(-border_width))
        }
    }
}

/// Groups an input with prefix and suffix addons in one connected row, as
/// Astryx's `InputGroup`: [`InputGroupText`] cells, [`Button`](crate::Button)
/// addons and a [`TextInput`](crate::TextInput) or
/// [`NumberInput`](crate::NumberInput). Members drop their own label,
/// description and status icon: the group's label names the row, and its
/// status message shows under it. The group's size and disabled state
/// carry to its members.
#[derive(IntoElement)]
pub struct InputGroup {
    id: ElementId,
    label: SharedString,
    label_hidden: bool,
    description: Option<SharedString>,
    disabled: bool,
    optional: bool,
    required: bool,
    size: Option<ElementSize>,
    status: Option<InputStatus>,
    label_tooltip: Option<SharedString>,
    children: Vec<AnyElement>,
}

impl InputGroup {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            label_hidden: false,
            description: None,
            disabled: false,
            optional: false,
            required: false,
            size: None,
            status: None,
            label_tooltip: None,
            children: Vec::new(),
        }
    }

    /// Hide the label; it still names the group.
    #[must_use]
    pub fn label_hidden(mut self, hidden: bool) -> Self {
        self.label_hidden = hidden;
        self
    }

    /// Help text between the label and the row.
    #[must_use]
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Dim the row and disable every member.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Mark the group "Optional" after its label.
    #[must_use]
    pub fn optional(mut self, optional: bool) -> Self {
        self.optional = optional;
        self
    }

    /// Mark the group "Required" after its label.
    #[must_use]
    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    /// The size of the members that set none; by default the size around
    /// the group, or medium.
    #[must_use]
    pub fn size(mut self, size: ElementSize) -> Self {
        self.size = Some(size);
        self
    }

    /// A status whose message shows under the row; the row's border does
    /// not change.
    #[must_use]
    pub fn status(mut self, status: InputStatus) -> Self {
        self.status = Some(status);
        self
    }

    /// Help for an [`InfoTip`](crate::InfoTip) after the label.
    #[must_use]
    pub fn label_tooltip(mut self, help: impl Into<SharedString>) -> Self {
        self.label_tooltip = Some(help.into());
        self
    }
}

impl ParentElement for InputGroup {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for InputGroup {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let base = cx.tokens();
        let size = self.size.or_else(|| current_size(cx)).unwrap_or_default();
        let status = self.status.as_ref().map(InputStatus::status_type);
        let mut props = vec![("size", size.astryx_name())];
        if let Some(status) = status {
            props.push(("status", status.astryx_name()));
        }
        let scoped = scoped_tokens(&base, Component::InputGroup, &props, cx);
        let t = scoped.as_ref().unwrap_or(&base);
        let disabled = self.disabled;
        let count = self.children.len();
        let members = self.children.into_iter().enumerate().map(|(i, child)| {
            let member = GroupMember {
                first: i == 0,
                last: i + 1 == count,
                disabled,
            };
            publish_scoped(Some(member), child)
        });
        let row = div()
            .id(self.id.clone())
            .role(Role::Group)
            .aria_label(self.label.clone())
            .flex()
            .items_stretch()
            .h(px(size.element(t)))
            .children(members);
        let row = scope(scoped, publish_size(size, row));
        let label_tooltip = self
            .label_tooltip
            .map(|help| ((self.id.clone(), "label-tooltip").into(), help));
        Field {
            description: self.description,
            label_hidden: self.label_hidden,
            disabled,
            optionality: Optionality::new(self.optional, self.required),
            status: self.status.and_then(InputStatus::detached),
            label_tooltip,
            ..Field::new(self.label)
        }
        .render(row, cx)
    }
}

/// A text or icon cell at the start or end of an [`InputGroup`] (a unit,
/// a currency sign, `https://`), as Astryx's `InputGroupText`.
#[derive(IntoElement)]
pub struct InputGroupText {
    children: Vec<AnyElement>,
}

impl InputGroupText {
    pub fn new(child: impl IntoElement) -> Self {
        Self {
            children: vec![child.into_any_element()],
        }
    }
}

impl ParentElement for InputGroupText {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for InputGroupText {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let member = GroupMember::take(cx);
        let base = cx.tokens();
        let scoped = scoped_tokens(&base, Component::InputGroupText, &[], cx);
        let t = scoped.as_ref().unwrap_or(&base);
        let themed = base.component(Component::InputGroupText, &[]);
        let border_width = t.size.border_width;
        let radius = t.radius.element;
        let [tl, tr, br, bl] = themed
            .edges(Property::BorderRadius)
            .unwrap_or_else(|| member.map_or([radius; 4], |m| m.corners(radius)));
        let cell = div()
            .flex()
            .flex_none()
            .items_center()
            .px(px(t.space.s2))
            .bg(t.color.background_muted.hsla())
            .border(px(border_width))
            .border_color(t.color.border_control.hsla())
            .rounded_tl(px(tl))
            .rounded_tr(px(tr))
            .rounded_br(px(br))
            .rounded_bl(px(bl))
            .font_stack(cx.theme().body_font())
            .type_style(&t.text.body)
            .text_color(t.color.text_secondary.hsla())
            .whitespace_nowrap()
            .map(|this| match member {
                Some(member) => member.place(this, border_width, false),
                None => this,
            })
            .children(self.children);
        scope(scoped, cell)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_group_builder() {
        let group = InputGroup::new("price", "Price")
            .label_hidden(true)
            .description("In dollars")
            .disabled(true)
            .optional(true)
            .required(true)
            .size(ElementSize::Lg)
            .status(InputStatus::error("Too low"))
            .label_tooltip("Before tax")
            .child(InputGroupText::new("$"));
        assert!(group.label_hidden && group.disabled && group.optional && group.required);
        assert_eq!(group.size, Some(ElementSize::Lg));
        assert_eq!(group.description.as_deref(), Some("In dollars"));
        assert_eq!(group.label_tooltip.as_deref(), Some("Before tax"));
        assert!(group.status.is_some());
        assert_eq!(group.children.len(), 1);
    }

    #[test]
    fn members_round_only_the_outer_corners() {
        let member = |first, last| GroupMember {
            first,
            last,
            disabled: false,
        };
        assert_eq!(member(true, false).corners(6.0), [6.0, 0.0, 0.0, 6.0]);
        assert_eq!(member(false, false).corners(6.0), [0.0; 4]);
        assert_eq!(member(false, true).corners(6.0), [0.0, 6.0, 6.0, 0.0]);
        assert_eq!(member(true, true).corners(6.0), [6.0; 4]);
    }
}
