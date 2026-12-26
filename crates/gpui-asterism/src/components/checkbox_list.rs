//! Astryx's `CheckboxList`: a labelled group of checkbox rows on a `List`.

use std::rc::Rc;

use gpui::{
    App, ElementId, InteractiveElement as _, IntoElement, ParentElement as _, Pixels, RenderOnce,
    Role, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled as _, Window,
    base::CheckboxState, prelude::FluentBuilder as _,
};

use crate::mirror::{self, div};

use super::{
    ControlSize, InputStatus, ItemAlign, List, ListDensity, ListEdge, ListItem, Tooltip,
    checkbox::indicator_pressed_by,
    field::{Field, FieldStatusBox, Optionality, described_by},
    focus::{ControlFocus, hover_group},
    list::RowControl,
    nested_press::keep_presses,
};
use crate::{
    aria::{Aria, ControlStates},
    fade::Fade,
};

type ChangeHandler = Rc<dyn Fn(&Vec<SharedString>, &mut Window, &mut App)>;
type CheckHandler = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// One option of a [`CheckboxList`], Astryx's `CheckboxListItem`: a row
/// whose checkbox is its one tab stop, and which a press anywhere on it
/// toggles.
pub struct CheckboxListItem {
    value: SharedString,
    label: SharedString,
    content: Option<gpui::AnyElement>,
    description: Option<SharedString>,
    end_content: Option<gpui::AnyElement>,
    disabled: bool,
    loading: bool,
    checked: bool,
    indeterminate: bool,
    on_check: Option<CheckHandler>,
    align: ItemAlign,
    rtl: Option<bool>,
}

impl CheckboxListItem {
    /// An option; `value` is what [`CheckboxList::on_change`] lists while it
    /// is checked, `label` is shown in the row and names the checkbox.
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            content: None,
            description: None,
            end_content: None,
            disabled: false,
            loading: false,
            checked: false,
            indeterminate: false,
            on_check: None,
            align: ItemAlign::Center,
            rtl: None,
        }
    }

    /// The row's `dir`. See [`ListItem::direction`].
    #[must_use]
    pub(crate) fn direction(mut self, rtl: bool) -> Self {
        self.rtl = Some(rtl);
        self
    }

    /// Draws `content`, of any height, in place of the label, which still
    /// names the checkbox.
    #[must_use]
    pub(crate) fn content(mut self, content: impl IntoElement) -> Self {
        self.content = Some(content.into_any_element());
        self
    }

    /// Supporting text under the label, which also describes the checkbox.
    #[must_use]
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Content at the row's end, such as a badge or a count.
    #[must_use]
    pub fn end_content(mut self, content: impl IntoElement) -> Self {
        self.end_content = Some(content.into_any_element());
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Show a spinner in the checkbox, for a change under way; the item
    /// does not toggle meanwhile.
    #[must_use]
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// The item's own state, for a list without [`CheckboxList::value`]
    /// (such as a "select all" row); ignored in a list with one.
    #[must_use]
    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    /// Show the mixed state (a dash); activating it reports `true`. For a
    /// list without [`CheckboxList::value`].
    #[must_use]
    pub fn indeterminate(mut self, indeterminate: bool) -> Self {
        self.indeterminate = indeterminate;
        self
    }

    /// Reports the item's next state, in a list without
    /// [`CheckboxList::value`].
    #[must_use]
    pub fn on_check(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_check = Some(Rc::new(handler));
        self
    }

    /// How the checkbox and end content line up with the label and
    /// description (centered by default).
    #[must_use]
    pub fn align(mut self, align: ItemAlign) -> Self {
        self.align = align;
        self
    }
}

/// An Astryx checkbox group: a group label over a list of checkbox rows, any
/// number of which are checked.
///
/// Controlled: with [`CheckboxList::value`], `on_change` reports the next
/// checked values; store them and pass them back on the next render.
///
/// ```no_run
/// # use gpui_asterism::*;
/// CheckboxList::new("notify", "Notify me by")
///     .value(["email"])
///     .item(CheckboxListItem::new("email", "Email").description("Once a day"))
///     .item(CheckboxListItem::new("push", "Push"))
///     .on_change(|values, _, _| println!("{values:?}"));
/// ```
#[derive(IntoElement)]
pub struct CheckboxList {
    id: ElementId,
    label: SharedString,
    label_hidden: bool,
    description: Option<SharedString>,
    value: Option<Vec<SharedString>>,
    items: Vec<CheckboxListItem>,
    on_change: Option<ChangeHandler>,
    density: ListDensity,
    dividers: bool,
    disabled: bool,
    disabled_message: Option<SharedString>,
    read_only: bool,
    optional: bool,
    required: bool,
    status: Option<InputStatus>,
    width: Option<Pixels>,
    /// Whether its rows have no side padding and nothing is cut at its
    /// sides, as in Markdown.
    flush: bool,
}

impl CheckboxList {
    /// A checkbox group; `label` is shown above it and names it.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            label_hidden: false,
            description: None,
            value: None,
            items: Vec::new(),
            on_change: None,
            density: ListDensity::default(),
            dividers: false,
            disabled: false,
            disabled_message: None,
            read_only: false,
            optional: false,
            required: false,
            status: None,
            width: None,
            flush: false,
        }
    }

    #[must_use]
    pub(crate) fn flush(mut self) -> Self {
        self.flush = true;
        self
    }

    /// The checked values; the items' own state is ignored then.
    #[must_use]
    pub fn value<V: Into<SharedString>>(mut self, value: impl IntoIterator<Item = V>) -> Self {
        self.value = Some(value.into_iter().map(Into::into).collect());
        self
    }

    #[must_use]
    pub fn item(mut self, item: CheckboxListItem) -> Self {
        self.items.push(item);
        self
    }

    #[must_use]
    pub fn items(mut self, items: impl IntoIterator<Item = CheckboxListItem>) -> Self {
        self.items.extend(items);
        self
    }

    /// Reports the next checked values, in the order they were checked.
    #[must_use]
    pub fn on_change(
        mut self,
        handler: impl Fn(&Vec<SharedString>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    #[must_use]
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Hide the group label, which still names the group.
    #[must_use]
    pub fn label_hidden(mut self, hidden: bool) -> Self {
        self.label_hidden = hidden;
        self
    }

    /// The rows' spacing; a compact list has small checkboxes.
    #[must_use]
    pub fn density(mut self, density: ListDensity) -> Self {
        self.density = density;
        self
    }

    #[must_use]
    pub fn dividers(mut self, dividers: bool) -> Self {
        self.dividers = dividers;
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Why the disabled group is disabled, shown in a tooltip while the
    /// pointer is over it; its checkboxes keep their tab stops.
    #[must_use]
    pub fn disabled_message(mut self, message: impl Into<SharedString>) -> Self {
        self.disabled_message = Some(message.into());
        self
    }

    /// Show the values at full strength but take no changes.
    #[must_use]
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    /// Mark the label " ∙ Optional". Takes precedence over `required`.
    #[must_use]
    pub fn optional(mut self, optional: bool) -> Self {
        self.optional = optional;
        self
    }

    /// Mark the label " ∙ Required".
    #[must_use]
    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    /// A validation status; its message shows in a box below the list.
    #[must_use]
    pub fn status(mut self, status: InputStatus) -> Self {
        self.status = Some(status);
        self
    }

    /// The width of the whole field: label, list and status together.
    #[must_use]
    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }
}

impl RenderOnce for CheckboxList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let size = match self.density {
            ListDensity::Compact => ControlSize::Sm,
            ListDensity::Balanced | ListDensity::Spacious => ControlSize::Md,
        };
        let description = described_by([
            self.description.as_ref(),
            self.status.as_ref().and_then(InputStatus::message_text),
            self.disabled_message.as_ref().filter(|_| self.disabled),
        ]);
        // Astryx describes each checkbox with it too.
        let disabled_reason = self.disabled_message.clone().filter(|_| self.disabled);
        let values = self.value.clone();
        let mut list = List::new(self.id.clone())
            .density(self.density)
            .dividers(self.dividers)
            .when(self.flush, |list| list.edge(ListEdge::Flush).unclipped());
        for item in self.items {
            let disabled = self.disabled || item.disabled;
            let state = match &values {
                Some(values) if values.contains(&item.value) => CheckboxState::Checked,
                Some(_) => CheckboxState::Unchecked,
                None if item.indeterminate => CheckboxState::Indeterminate,
                None if item.checked => CheckboxState::Checked,
                None => CheckboxState::Unchecked,
            };
            let checked = state == CheckboxState::Checked;
            // What toggling reports: the list's next values, or the item's
            // next state.
            let toggle: Option<Rc<dyn Fn(&mut Window, &mut App)>> =
                match (&values, self.on_change.clone(), item.on_check) {
                    (Some(values), Some(on_change), _) => {
                        let next: Vec<SharedString> = if checked {
                            values
                                .iter()
                                .filter(|v| **v != item.value)
                                .cloned()
                                .collect()
                        } else {
                            values.iter().cloned().chain([item.value.clone()]).collect()
                        };
                        Some(Rc::new(move |window, cx| on_change(&next, window, cx)))
                    }
                    (None, _, Some(on_check)) => {
                        Some(Rc::new(move |window, cx| on_check(&!checked, window, cx)))
                    }
                    _ => None,
                };
            let toggle = toggle.filter(|_| !disabled && !self.read_only && !item.loading);
            let id = ElementId::Name(format!("{}-{}", self.id, item.value).into());
            let checkbox_id = ElementId::from((id.clone(), "checkbox"));
            // A disabled checkbox is out of the tab order, unless the group
            // explains why it is disabled.
            let unfocusable = disabled && disabled_reason.is_none();
            let focus = ControlFocus::new(&checkbox_id, unfocusable, window, cx);
            let group = hover_group("checkbox-list", &checkbox_id);
            let row_group = hover_group("checkbox-list-row", &checkbox_id);
            // The row rings while its checkbox has keyboard focus.
            let row_focus = ControlFocus::new(&checkbox_id, unfocusable, window, cx);
            let item_description =
                described_by([item.description.as_ref(), disabled_reason.as_ref()]);
            let states = ControlStates {
                disabled: disabled && !unfocusable,
                busy: item.loading,
                read_only: self.read_only,
                invalid: self.status.as_ref().is_some_and(InputStatus::is_error),
                ..Default::default()
            };
            let checkbox = mirror::Checkbox::new(checkbox_id)
                .group(group.clone())
                .state(state)
                .disabled(unfocusable)
                .track_focus(&focus.handle)
                .accessibility_label(item.label.clone())
                .when_some(item_description, |this, description| {
                    this.aria_description(description)
                })
                .aria(move |node| states.write(node))
                .flex()
                .when(unfocusable, keep_presses)
                .when_some(toggle.clone(), |this, toggle| {
                    this.on_change(move |_, _, window, cx| toggle(window, cx))
                })
                .child(indicator_pressed_by(
                    size,
                    state,
                    disabled,
                    item.loading,
                    disabled.then(|| Fade::new(0.5, cx)),
                    Some(&focus),
                    group,
                    row_group.clone(),
                    cx,
                ));
            let interactive = !self.read_only && (values.is_some() || toggle.is_some());
            let row = ListItem::new(id, item.label)
                .align(item.align)
                .disabled(disabled)
                .selected(checked && !disabled && !self.read_only)
                .start_content(checkbox)
                .when_some(item.rtl, ListItem::direction)
                .when_some(item.content, ListItem::content)
                .when_some(item.description, ListItem::description)
                .when_some(item.end_content, ListItem::end_content)
                .when(interactive, |row| {
                    row.control(RowControl {
                        group: row_group,
                        focus: row_focus,
                        on_press: toggle.map(|toggle| {
                            Rc::new(
                                move |_: &gpui::ClickEvent, window: &mut Window, cx: &mut App| {
                                    toggle(window, cx)
                                },
                            ) as _
                        }),
                    })
                });
            list = list.item(row);
        }
        let group = div()
            .id((self.id.clone(), "group"))
            .role(Role::Group)
            .aria_label(self.label.clone())
            .when_some(description, |this, description| {
                this.aria_description(description)
            })
            .when(self.disabled, Aria::aria_disabled)
            .flex()
            .flex_col()
            .child(list);
        // Astryx's disabled-reason tooltip, on the group.
        let group = match self.disabled_message.filter(|_| self.disabled) {
            Some(message) => Tooltip::new(
                ElementId::from((self.id.clone(), "disabled-message")),
                group,
            )
            .content(message)
            .trigger_style(StyleRefinement::default().flex().flex_col())
            .into_any_element(),
            None => group.into_any_element(),
        };
        let said = self
            .status
            .as_ref()
            .and_then(|status| status.said(&self.id));
        let status = self.status.and_then(|status| {
            let message = status.message_text().cloned()?;
            Some(FieldStatusBox::Detached {
                status: status.status_type(),
                message,
            })
        });
        Field {
            description: self.description,
            label_hidden: self.label_hidden,
            disabled: self.disabled,
            optionality: Optionality::new(self.optional, self.required),
            status,
            said,
            width: self.width.map(Into::into),
            ..Field::new(self.label)
        }
        .render(&self.id, group, window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checkbox_list_builder() {
        let list = CheckboxList::new("notify", "Notifications")
            .value(["email"])
            .item(CheckboxListItem::new("email", "Email").description("Daily"))
            .items([CheckboxListItem::new("sms", "SMS")
                .disabled(true)
                .loading(true)])
            .on_change(|_, _, _| {})
            .density(ListDensity::Compact)
            .dividers(true)
            .disabled(true)
            .disabled_message("Locked")
            .read_only(true)
            .optional(true)
            .label_hidden(true)
            .width(gpui::px(240.0));
        assert_eq!(list.value.as_deref(), Some(&["email".into()][..]));
        assert_eq!(list.items.len(), 2);
        assert!(list.items[1].disabled && list.items[1].loading);
        assert!(list.on_change.is_some() && list.dividers && list.read_only);
        let item = CheckboxListItem::new("all", "All")
            .checked(true)
            .indeterminate(true)
            .on_check(|_, _, _| {});
        assert!(item.checked && item.indeterminate && item.on_check.is_some());
    }
}
