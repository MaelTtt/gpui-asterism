use asterism_tokens::Component;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Axis, ElementId, FontWeight, InteractiveElement as _, IntoElement, Length,
    ParentElement as _, RenderOnce, SharedString, StatefulInteractiveElement as _, StyleRefinement,
    Styled as _, Window, prelude::FluentBuilder as _, px,
};

use crate::mirror::{self, Div, div};

use super::{
    AstryxValue as _, ControlSize, InputStatus, Tooltip,
    field::{Field, FieldStatusBox, Optionality, described_by, supporting_text},
    focus::{ControlFocus, hover_group},
    indicator::{IndicatorColors, with_press_overlay},
    list::{ItemAlign, strut},
    nested_press::NestedPress,
    pointer_through::pointer_through,
    wrapped_text::wrapped_text,
};
use crate::{
    AsterismStyled as _,
    aria::{Aria as _, ControlStates},
    fade::Fade,
    scope::scoped_tokens,
    theme::{ActiveTheme as _, ColorExt as _},
};

type ChangeHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

/// One option of a [`RadioList`]: a value, the label shown for it, and an
/// optional description under the label.
pub struct RadioListItem {
    value: SharedString,
    label: SharedString,
    description: Option<SharedString>,
    disabled: bool,
    start_content: Option<AnyElement>,
    end_content: Option<AnyElement>,
    align: ItemAlign,
}

impl RadioListItem {
    /// An option; `value` is what [`RadioList::on_change`] reports, `label`
    /// is shown next to the radio and is its accessible name.
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            description: None,
            disabled: false,
            start_content: None,
            end_content: None,
            align: ItemAlign::Center,
        }
    }

    #[must_use]
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Content right after the radio, such as an icon or an avatar.
    #[must_use]
    pub fn start_content(mut self, content: impl IntoElement) -> Self {
        self.start_content = Some(content.into_any_element());
        self
    }

    /// Content at the row's end, such as a badge or a price.
    #[must_use]
    pub fn end_content(mut self, content: impl IntoElement) -> Self {
        self.end_content = Some(content.into_any_element());
        self
    }

    /// How the radio and the start and end content line up with the label
    /// and description (centered by default).
    #[must_use]
    pub fn align(mut self, align: ItemAlign) -> Self {
        self.align = align;
        self
    }
}

/// An Astryx radio group: a group label and one radio per option, of which
/// at most one is selected.
///
/// Controlled: `on_change` reports the value of the option picked; store it
/// and pass it back through [`RadioList::value`] on the next render.
///
/// ```no_run
/// # use gpui_asterism::*;
/// RadioList::new("plan", "Plan")
///     .value("free")
///     .item(RadioListItem::new("free", "Free").description("One project"))
///     .item(RadioListItem::new("team", "Team"))
///     .on_change(|value, _, _| println!("{value}"));
/// ```
#[derive(IntoElement)]
pub struct RadioList {
    id: ElementId,
    label: SharedString,
    label_hidden: bool,
    description: Option<SharedString>,
    label_tooltip: Option<SharedString>,
    value: Option<SharedString>,
    items: Vec<RadioListItem>,
    orientation: Axis,
    size: ControlSize,
    disabled: bool,
    on_change: Option<ChangeHandler>,
    disabled_message: Option<SharedString>,
    optional: bool,
    required: bool,
    status: Option<InputStatus>,
    width: Option<Length>,
}

impl RadioList {
    /// A radio group; `label` is shown above it and names it.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            label_hidden: false,
            description: None,
            label_tooltip: None,
            value: None,
            items: Vec::new(),
            orientation: Axis::Vertical,
            size: ControlSize::default(),
            disabled: false,
            on_change: None,
            disabled_message: None,
            optional: false,
            required: false,
            status: None,
            width: None,
        }
    }

    /// The selected option's value. With none, or a value no option has,
    /// nothing is selected.
    #[must_use]
    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = Some(value.into());
        self
    }

    #[must_use]
    pub fn item(mut self, item: RadioListItem) -> Self {
        self.items.push(item);
        self
    }

    #[must_use]
    pub fn items(mut self, items: impl IntoIterator<Item = RadioListItem>) -> Self {
        self.items.extend(items);
        self
    }

    /// Supporting text under the group label.
    #[must_use]
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Help for an [`InfoTip`](crate::InfoTip) after the label, named
    /// "About {label}" (`labelTooltip`).
    #[must_use]
    pub fn label_tooltip(mut self, help: impl Into<SharedString>) -> Self {
        self.label_tooltip = Some(help.into());
        self
    }

    /// Lay the options out in a column (the default) or a row.
    #[must_use]
    pub fn orientation(mut self, orientation: Axis) -> Self {
        self.orientation = orientation;
        self
    }

    #[must_use]
    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    /// Disable every option.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Why a disabled group is disabled, shown in a tooltip above the
    /// options while the pointer is over them.
    #[must_use]
    pub fn disabled_message(mut self, message: impl Into<SharedString>) -> Self {
        self.disabled_message = Some(message.into());
        self
    }

    /// Mark the label " ∙ Optional". Takes precedence over
    /// [`RadioList::required`].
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

    /// A validation status. Its message shows in a box below the options; a
    /// status without one shows nothing.
    #[must_use]
    pub fn status(mut self, status: InputStatus) -> Self {
        self.status = Some(status);
        self
    }

    /// The width of the whole field: label, options and status.
    #[must_use]
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = Some(width.into());
        self
    }

    /// Keep the group label as the accessible name without drawing it (or
    /// the description).
    #[must_use]
    pub fn label_hidden(mut self, hidden: bool) -> Self {
        self.label_hidden = hidden;
        self
    }

    /// Called with the value of the option picked, by reference so
    /// `cx.listener` fits. Picking the selected option does not call it.
    #[must_use]
    pub fn on_change(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for RadioList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        let count = self.items.len();
        let description = described_by([
            self.description.as_ref(),
            self.status.as_ref().and_then(InputStatus::message_text),
            self.disabled_message.as_ref().filter(|_| self.disabled),
        ]);
        // Astryx describes each radio with it too.
        let disabled_reason = self.disabled_message.clone().filter(|_| self.disabled);
        let rows: Vec<_> = self
            .items
            .into_iter()
            .enumerate()
            .map(|(i, item)| {
                let checked = self.value.as_ref() == Some(&item.value);
                let disabled = self.disabled || item.disabled;
                let id = ElementId::Name(format!("{}-{}", self.id, item.value).into());
                let focus = ControlFocus::new(&id, disabled, window, cx);
                let group = hover_group("radio", &id);
                let on_change = self.on_change.clone();
                let nested = NestedPress::of(&id, window, cx);
                // Astryx's row is an `Item` carrying the radio's theme
                // props, so a theme's item rules (a selected row's
                // secondary text) reach it.
                let align = item.align;
                let first_line = align == ItemAlign::FirstLine;
                let line = t.text.body.line_height();
                // Astryx's `Item` slots; with `first-line` each centers its
                // content against a line of label text.
                let slot = |content: Div| {
                    content
                        .flex()
                        .flex_none()
                        .when(first_line, |this| this.items_center().child(strut(line)))
                };
                let mut props = vec![
                    ("density", "balanced"),
                    ("align", align.astryx_name()),
                    ("size", self.size.astryx_name()),
                ];
                if checked {
                    props.push(("selected", "selected"));
                }
                if disabled {
                    props.push(("disabled", "disabled"));
                }
                let row_t =
                    scoped_tokens(&t, Component::Item, &props, cx).unwrap_or_else(|| t.clone());
                let value = item.value;
                let item_description =
                    described_by([item.description.as_ref(), disabled_reason.as_ref()]);
                let row = mirror::Radio::new(id)
                    .group(group.clone())
                    .checked(checked)
                    .disabled(disabled)
                    .track_focus(&focus.handle)
                    .accessibility_label(item.label.clone())
                    .when_some(item_description, |this, description| {
                        this.aria_description(description)
                    })
                    .set_position(i + 1, count)
                    .relative()
                    .flex()
                    .map(|this| match align {
                        ItemAlign::Center => this.items_center(),
                        ItemAlign::Start => this.items_start(),
                        ItemAlign::FirstLine => this.items_baseline(),
                    })
                    .gap(px(t.space.s2))
                    .when(!disabled, |this| this.cursor_pointer())
                    .when_some(on_change, |this, on_change| {
                        this.on_any_mouse_down(nested.watch()).on_change(
                            move |_, event, window, cx| {
                                if !nested.claimed(event) {
                                    on_change(&value, window, cx);
                                }
                            },
                        )
                    })
                    // The radio and the start content share the start slot,
                    // without a gap.
                    .child(
                        slot(div())
                            .child(indicator(
                                self.size,
                                checked,
                                disabled,
                                disabled.then(|| Fade::new(0.5, cx)),
                                Some(&focus),
                                group,
                                cx,
                            ))
                            .children(item.start_content),
                    )
                    // Astryx's `Item` content: the label in body type, the
                    // description in supporting type, faded together when
                    // disabled.
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .font_stack(cx.theme().body_font())
                            .font_weight(FontWeight(t.font.weight.normal))
                            .when(disabled, |this| this.opacity(0.5))
                            .child(
                                div()
                                    .type_style(&row_t.text.body)
                                    .text_color(row_t.color.text_primary.hsla())
                                    .child(wrapped_text(item.label)),
                            )
                            .when_some(item.description, |this, description| {
                                this.child(supporting_text(description, &row_t, cx))
                            }),
                    )
                    .when_some(item.end_content, |this, end| {
                        this.child(
                            slot(div())
                                .ml_auto()
                                .when(disabled, |this| this.opacity(0.5))
                                .child(end),
                        )
                    })
                    // Astryx rings the row too, square, around the circle's
                    // own ring.
                    .children(focus.ring(&t, t.focus.outline_color, 0.0, 0.0));
                pointer_through(disabled, row)
            })
            .collect();

        let label_tooltip = self
            .label_tooltip
            .map(|help| ((self.id.clone(), "label-tooltip").into(), help));
        let id = self.id.clone();
        let states = ControlStates {
            disabled: self.disabled,
            required: self.required && !self.optional,
            invalid: self.status.as_ref().is_some_and(InputStatus::is_error),
            ..Default::default()
        };
        let group = mirror::RadioGroup::new(self.id.clone())
            .axis(self.orientation)
            .aria_label(self.label.clone())
            .when_some(description, |this, description| {
                this.aria_description(description)
            })
            .aria(move |node| states.write(node))
            .flex()
            .map(|this| match self.orientation {
                Axis::Vertical => this.flex_col().gap(px(t.space.s2)),
                Axis::Horizontal => this.flex_row().gap(px(t.space.s5)),
            })
            .children(rows);
        // Astryx's disabled-reason tooltip, on the radio group.
        let group = match self.disabled_message.filter(|_| self.disabled) {
            Some(message) => Tooltip::new(ElementId::from((id, "disabled-message")), group)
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
            label_tooltip,
            label_hidden: self.label_hidden,
            disabled: self.disabled,
            optionality: Optionality::new(self.optional, self.required),
            status,
            said,
            width: self.width,
            ..Field::new(self.label)
        }
        .render(&self.id, group, window, cx)
    }
}

/// Astryx's `RadioIndicator`: a circle, filled with the accent and holding a
/// dot when checked, ringed while `focus` shows a ring.
pub(crate) fn indicator(
    size: ControlSize,
    checked: bool,
    disabled: bool,
    fade: Option<Fade>,
    focus: Option<&ControlFocus>,
    group: SharedString,
    cx: &App,
) -> Div {
    let t = cx.tokens();
    let c = &t.color;
    // Circle sizes from `RadioIndicator.tsx`. Its dot is a share of the
    // circle (8/20, 10/24) rounded to whole pixels, which at these sizes is
    // exactly 8 and 10.
    let (side, dot) = match size {
        ControlSize::Sm => (20.0, 8.0),
        ControlSize::Md => (24.0, 10.0),
    };
    let colors = IndicatorColors::new(checked, disabled, c);
    let border_width = t.size.border_width;
    let radius = side / 2.0;
    let dot_color = fade.map_or(c.on_accent, |fade| fade.color(c.on_accent));

    div()
        .relative()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(side))
        .rounded(px(radius))
        .border(px(border_width))
        .map(|this| colors.paint(this, fade, radius, border_width, group.clone()))
        .when(checked, |this| {
            this.child(
                div()
                    .size(px(dot))
                    .rounded(px(dot / 2.0))
                    .bg(dot_color.hsla()),
            )
        })
        .children(
            focus.and_then(|focus| focus.ring(&t, t.focus.outline_color, radius, border_width)),
        )
        .map(|this| with_press_overlay(this, disabled, group, c.overlay_pressed, radius))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn radio_list_builder() {
        let list = RadioList::new("contact", "Contact")
            .value("sms")
            .item(
                RadioListItem::new("email", "Email")
                    .description("Daily digest")
                    .start_content(div())
                    .end_content(div())
                    .align(ItemAlign::FirstLine),
            )
            .items([RadioListItem::new("sms", "SMS").disabled(true)])
            .description("How we reach you")
            .orientation(Axis::Horizontal)
            .size(ControlSize::Sm)
            .disabled(true)
            .label_hidden(true)
            .on_change(|_, _, _| {})
            .disabled_message("Set by your organization")
            .optional(true)
            .required(true)
            .status(InputStatus::error("Pick one"))
            .width(px(320.0));
        assert_eq!(list.value.as_deref(), Some("sms"));
        assert_eq!(list.items.len(), 2);
        assert_eq!(list.items[0].description.as_deref(), Some("Daily digest"));
        assert!(list.items[0].start_content.is_some() && list.items[0].end_content.is_some());
        assert_eq!(list.items[0].align, ItemAlign::FirstLine);
        assert_eq!(list.items[1].align, ItemAlign::Center);
        assert!(list.items[1].disabled);
        assert_eq!(list.description.as_deref(), Some("How we reach you"));
        assert_eq!(list.orientation, Axis::Horizontal);
        assert_eq!(list.size, ControlSize::Sm);
        assert!(list.disabled && list.label_hidden);
        assert!(list.on_change.is_some());
        assert_eq!(
            list.disabled_message.as_deref(),
            Some("Set by your organization")
        );
        assert!(list.optional && list.required);
        assert_eq!(list.status, Some(InputStatus::error("Pick one")));
        assert_eq!(list.width, Some(px(320.0).into()));
    }
}
