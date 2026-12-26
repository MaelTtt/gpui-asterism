use std::time::Duration;

use asterism_tokens::{Component, Property, Tokens};
use gpui::base::motion::{self, Transition};
use gpui::{
    AnyElement, App, ElementId, FontWeight, InteractiveElement as _, IntoElement, Length,
    MouseButton, ParentElement as _, SharedString, Styled as _, Window,
    prelude::FluentBuilder as _, px,
};

use crate::mirror::{Div, div};

use super::{
    AstryxValue as _, Button, ButtonVariant, ElementSize, InfoTip, InputStatusType, astryx_values,
    form_layout::{FormOptionality, LabelPlacement, current_form, label_row},
    icon::{Glyph, current_color_icon, icon},
    wrapped_text::{WrappedText, exact_text, wrapped_text},
};
use crate::{
    AsterismStyled as _,
    aria::ReadAs,
    i18n::{MessageArg, translate},
    theme::{ActiveTheme as _, ColorExt as _},
};

/// The marker Astryx's `FieldLabel` shows after a label.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Optionality {
    #[default]
    Unmarked,
    Optional,
    Required,
}

impl Optionality {
    /// `isOptional` takes precedence over `isRequired`, as in Astryx.
    pub(crate) fn new(optional: bool, required: bool) -> Self {
        if optional {
            Self::Optional
        } else if required {
            Self::Required
        } else {
            Self::Unmarked
        }
    }

    /// The marker shown under a form's `default`: a field that restates
    /// the default shows none (Astryx's `useResolvedOptionality`).
    fn under(self, default: Option<FormOptionality>) -> Self {
        match (self, default) {
            (Self::Optional, Some(FormOptionality::Optional))
            | (Self::Required, Some(FormOptionality::Required)) => Self::Unmarked,
            _ => self,
        }
    }

    /// What tells screen readers the field is required, where its role takes
    /// no `aria-required` (Astryx's `useResolvedRequired` in a Slider).
    pub(crate) fn required_text(self, cx: &App) -> Option<SharedString> {
        let required = match self {
            Self::Unmarked => {
                current_form(cx).default_optionality == Some(FormOptionality::Required)
            }
            Self::Optional => false,
            Self::Required => true,
        };
        required.then(|| Self::Required.text(cx)).flatten()
    }

    /// Astryx's `@astryx.field.optional` and `.required` messages.
    fn text(self, cx: &App) -> Option<SharedString> {
        let key = match self {
            Self::Unmarked => return None,
            Self::Optional => "@astryx.field.optional",
            Self::Required => "@astryx.field.required",
        };
        Some(translate(cx, key, &[]))
    }
}

/// A control's accessible description from the texts Astryx lists in its
/// `aria-describedby`, in order: its help text, status message and disabled
/// reason. GPUI has no relations between nodes, so the text is copied.
pub(crate) fn described_by<const N: usize>(
    texts: [Option<&SharedString>; N],
) -> Option<SharedString> {
    let texts: Vec<&str> = texts
        .into_iter()
        .flatten()
        .map(|text| text.trim())
        .filter(|text| !text.is_empty())
        .collect();
    (!texts.is_empty()).then(|| texts.join(" ").into())
}

/// Astryx's `InputClearButton` height (`Field/InputClearButton.tsx`).
pub(crate) const CLEAR_BUTTON_HEIGHT: f32 = 20.0;

/// Astryx's `InputClearButton`: a small ghost button with the close glyph
/// that empties a field, named by `label`. A press on it does not reach
/// the field's frame; `on_clear` runs on its click, and should give the
/// field its focus back.
pub(crate) fn clear_button(
    id: ElementId,
    label: SharedString,
    on_clear: impl Fn(&mut Window, &mut App) + 'static,
    t: &Tokens,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let rem = f32::from(window.rem_size());
    let icons = &cx.theme().astryx().icons;
    let close = icon(Glyph::Close.of(icons), rem, t.color.icon_secondary.hsla());
    let tooltip = translate(cx, "@astryx.inputClearButton.tooltip", &[]);
    // A press stays out of the field's frame, which would take focus on it,
    // as Astryx's `preventDefault` on `mousedown` keeps focus where it is.
    div()
        .flex()
        .flex_none()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(
            Button::new(id, label)
                .variant(ButtonVariant::Ghost)
                .size(ElementSize::Sm)
                .icon_only(true)
                .icon(close)
                .tooltip(tooltip)
                .w(px(CLEAR_BUTTON_HEIGHT))
                .h(px(CLEAR_BUTTON_HEIGHT))
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    on_clear(window, cx);
                }),
        )
        .into_any_element()
}
/// How a field's status message is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum FieldStatusVariant {
    /// Overlaps the lower corners of a bordered input.
    #[default]
    Attached,
    /// Separate rounded box with a leading status icon below the control.
    Detached,
    /// Message is exposed in a tooltip on the control's status icon.
    Tooltip,
}

astryx_values!(FieldStatusVariant {
    Attached => "attached",
    Detached => "detached",
    Tooltip => "tooltip",
});

/// A status message attached under a bordered control, as Astryx's
/// `FieldStatus` with `variant="attached"` draws it.
pub(crate) struct AttachedStatus {
    pub status: InputStatusType,
    pub message: SharedString,
    /// How far the box reaches up behind the control: half the control's
    /// size, the largest corner radius it can show (`--_field-status-overlap`).
    pub overlap: f32,
}

/// Either an attached or detached `FieldStatus` box.
pub(crate) enum FieldStatusBox {
    Attached(AttachedStatus),
    Detached {
        status: InputStatusType,
        message: SharedString,
    },
}

/// Astryx's `Field`: a label, and an optional description under it, above a
/// control, with an optional status message under the control. With
/// `label_hidden` only the control (and status) is drawn; the caller keeps
/// the label as the control's accessible name.
pub(crate) struct Field {
    pub label: SharedString,
    pub description: Option<SharedString>,
    pub label_hidden: bool,
    pub disabled: bool,
    pub optionality: Optionality,
    pub status: Option<FieldStatusBox>,
    /// What reads the status message out ([`InputStatus::said`]).
    ///
    /// [`InputStatus::said`]: super::InputStatus::said
    pub said: Option<AnyElement>,
    /// Help for an info button after the label (`labelTooltip`), with the
    /// button's id.
    pub label_tooltip: Option<(ElementId, SharedString)>,
    /// An icon before the label text (`labelIcon`), in the label's color.
    pub label_icon: Option<AnyElement>,
    /// The field's width; a horizontal-labels layout ignores it.
    pub width: Option<Length>,
    /// Whether the control's least width is a browser's too, so that a
    /// horizontal-labels layout can narrow its labels for it.
    pub sizes_column: bool,
}

impl Field {
    pub(crate) fn new(label: SharedString) -> Self {
        Self {
            label,
            description: None,
            label_hidden: false,
            disabled: false,
            optionality: Optionality::Unmarked,
            status: None,
            said: None,
            label_tooltip: None,
            label_icon: None,
            width: None,
            sizes_column: false,
        }
    }

    /// `id` is the control's.
    pub(crate) fn render(
        self,
        id: &ElementId,
        control: impl IntoElement,
        window: &mut Window,
        cx: &mut App,
    ) -> Div {
        let t = cx.tokens();
        let entry = StatusEntry::new(id, self.status.is_some(), window, cx);
        let placement = current_form(cx).labels;
        let beside = matches!(placement, Some(LabelPlacement::Beside(_)));
        let (control, detached) = match self.status {
            None => (control.into_any_element(), None),
            // The message box comes first so the control paints over the
            // part it reaches behind; the reversed column still shows it
            // below.
            Some(FieldStatusBox::Attached(status)) => (
                div()
                    .flex()
                    .flex_col_reverse()
                    .child(entry.play(attached_status(status, cx).when(beside, fill_only)))
                    .child(control)
                    .into_any_element(),
                None,
            ),
            Some(FieldStatusBox::Detached { status, message }) => (
                control.into_any_element(),
                Some(entry.play(detached_status(status, message, t.space.s1, cx))),
            ),
        };
        // Astryx's `FieldLabel` puts the info button beside the label, not
        // in it, so a press on it does not reach the control.
        let info_tip = self.label_tooltip.map(|(id, help)| {
            let name = translate(
                cx,
                "@astryx.field.labelTooltip",
                &[("label", MessageArg::from(self.label.clone()))],
            );
            InfoTip::new(id, help)
                .label(name)
                .hidden_until_focus(self.label_hidden)
        });
        let (hidden_info_tip, info_tip) = if self.label_hidden {
            (info_tip, None)
        } else {
            (None, info_tip)
        };
        let label = (!self.label_hidden).then(|| {
            let text: fn(SharedString) -> WrappedText =
                if beside { exact_text } else { wrapped_text };
            let label = field_label(
                self.label,
                self.disabled,
                self.optionality,
                self.label_icon,
                text,
                cx,
            );
            match info_tip {
                Some(info_tip) => div()
                    .flex()
                    .items_center()
                    .gap(px(t.space.s1))
                    .child(label)
                    .child(info_tip)
                    .into_any_element(),
                None => label.into_any_element(),
            }
        });
        let info_tip = hidden_info_tip;
        if let Some(placement) = placement {
            return horizontal_labels(
                placement,
                label.or(info_tip.map(IntoElement::into_any_element)),
                self.description.filter(|_| !self.label_hidden),
                control,
                self.sizes_column,
                detached,
                self.said,
                &t,
                cx,
            );
        }
        div()
            .flex()
            .flex_col()
            .min_w_0()
            .when_some(self.width, |this, width| this.w(width))
            .children(info_tip)
            .when_some(label, |this, label| {
                this.gap(px(t.space.s1)).child(
                    div()
                        .flex()
                        .flex_col()
                        .child(label)
                        .when_some(self.description, |this, description| {
                            this.child(supporting_text(description, &t, cx))
                        }),
                )
            })
            .child(control)
            .children(detached)
            .children(self.said)
    }
}

/// A field in a horizontal-labels [`FormLayout`](super::FormLayout), where
/// Astryx's `Field` draws no box (`display: contents`): its label goes in
/// the layout's label column, with top padding that lines its text up with
/// the control's, and the description, control and status in the column
/// beside it. In a narrow viewport the two stack. The field's width has no
/// effect here, as in Astryx.
fn horizontal_labels(
    placement: LabelPlacement,
    label: Option<AnyElement>,
    description: Option<SharedString>,
    control: AnyElement,
    sizes_column: bool,
    detached: Option<Div>,
    said: Option<AnyElement>,
    t: &Tokens,
    cx: &App,
) -> Div {
    let label_cell = div()
        .pt(px(t.size.border_width + t.space.s1))
        .children(label);
    let description = description.map(|description| supporting_text(description, t, cx));
    let input_cell = div().flex().flex_col().children(said);
    match placement {
        // The labels leave the controls their least width, which in a
        // browser is a text input's. GPUI takes a text's to be all of it on
        // one line, where CSS takes its longest word, so what holds text
        // that wraps has no say here.
        LabelPlacement::Beside(grid) => {
            let input_cell = input_cell
                .children(description.map(fill_only))
                .child(if sizes_column {
                    control
                } else {
                    fill_only(div().flex().flex_col().child(control)).into_any_element()
                })
                .children(detached.map(fill_only));
            div().child(label_row(grid, label_cell, input_cell))
        }
        LabelPlacement::Above => div()
            .flex()
            .flex_col()
            .gap(px(t.space.s4))
            .child(label_cell.flex_none())
            .child(
                input_cell
                    .flex_1()
                    .min_w_0()
                    .children(description)
                    .child(control)
                    .children(detached),
            ),
    }
}

/// `this` as wide as its parent, whose width it has no part in.
fn fill_only(this: Div) -> Div {
    this.w_0().min_w_full()
}

/// The visible label beside a checkbox or switch, or above a field, as
/// Astryx's `FieldLabel` draws it: label type in medium, secondary text,
/// disabled text when the control is disabled (the control's own dimming
/// does not reach it). Its optionality marker stays in supporting type and
/// the secondary color when the label is disabled; an icon before the text
/// (`labelIcon`) takes the label's color.
pub(crate) fn marked_field_label(
    label: SharedString,
    disabled: bool,
    optionality: Optionality,
    icon: Option<AnyElement>,
    cx: &App,
) -> Div {
    // In a row, only an exact text gets as narrow as its longest word.
    field_label(label, disabled, optionality, icon, exact_text, cx)
}

/// [`marked_field_label`], its texts drawn by `text`.
fn field_label(
    label: SharedString,
    disabled: bool,
    optionality: Optionality,
    icon: Option<AnyElement>,
    text: impl Fn(SharedString) -> WrappedText,
    cx: &App,
) -> Div {
    let theme = cx.theme();
    let t = cx.tokens();
    let color = if disabled {
        t.color.text_disabled
    } else {
        t.color.text_secondary
    };
    let label = text(label).own_direction();
    let marker = optionality
        .under(current_form(cx).default_optionality)
        .text(cx)
        .map(|marker| {
            let shown = text(format!("∙ {marker}").into()).said_elsewhere();
            ReadAs(div().child(shown), marker)
        });
    div()
        .font_stack(theme.body_font())
        .type_style(&t.text.label)
        .font_weight(FontWeight(t.font.weight.medium))
        .text_color(color.hsla())
        .map(|this| {
            if marker.is_none() && icon.is_none() {
                return this.child(label);
            }
            // Astryx's label is a flex row; its marker span starts with
            // " ∙ ", whose leading space collapses at the start of the span.
            this.flex()
                .items_center()
                .gap(px(t.space.s1))
                .children(icon)
                .child(label)
                .when_some(marker, |this, marker| {
                    this.child(
                        div()
                            .type_style(&t.text.supporting)
                            .font_weight(FontWeight(t.font.weight.normal))
                            .text_color(t.color.text_secondary.hsla())
                            .child(marker),
                    )
                })
        })
}

/// Supporting text in the secondary color, as Astryx draws descriptions.
/// `t` may be scoped to a theme rule.
pub(crate) fn supporting_text(text: SharedString, t: &Tokens, cx: &App) -> Div {
    div()
        .font_stack(cx.theme().body_font())
        .type_style(&t.text.supporting)
        .font_weight(FontWeight(t.font.weight.normal))
        .text_color(t.color.text_secondary.hsla())
        .child(wrapped_text(text).own_direction())
}

/// Astryx's `useEntryAnimation('slideDown')`: a message fades in and slides
/// down one step (`--spacing-2`) over `--duration-fast-max` when a control
/// already on screen gets one. A control drawn with its message shows it at
/// once, as Astryx's does on page load.
#[derive(Clone, Copy)]
pub(crate) struct StatusEntry {
    shown: f32,
    step: f32,
}

impl StatusEntry {
    /// `id` is the control's; call it without a message too, or the next one
    /// passes for the control's first.
    pub(crate) fn new(id: &ElementId, message: bool, window: &mut Window, cx: &mut App) -> Self {
        let t = cx.tokens();
        let ease = t.motion.ease.standard;
        let timing = if message {
            Transition::new(t.motion.duration.fast_max).ease(move |p| ease.ease(p))
        } else {
            Transition::new(Duration::ZERO)
        };
        let id = ElementId::from((id.clone(), "status-entry"));
        Self {
            shown: motion::transition(id, f32::from(u8::from(message)), timing, window, cx),
            step: t.space.s2,
        }
    }

    pub(crate) fn play(self, status: Div) -> Div {
        status.when(self.shown < 1.0, |this| {
            this.relative()
                .top(px(-self.step * (1.0 - self.shown)))
                .opacity(self.shown)
        })
    }
}

pub(crate) fn attached_status(status: AttachedStatus, cx: &App) -> Div {
    let t = cx.tokens();
    let c = &t.color;
    let (fill, on_fill) = match status.status {
        InputStatusType::Warning => (c.warning_muted, c.on_warning_muted),
        InputStatusType::Error => (c.error_muted, c.on_error_muted),
        InputStatusType::Success => (c.success_muted, c.on_success_muted),
    };
    let props = [
        ("type", status.status.astryx_name()),
        ("variant", "attached"),
    ];
    let themed = t.component(Component::FieldStatus, &props);
    let on_fill = themed.color(Property::Color, on_fill).unwrap_or(on_fill);
    let fill = themed
        .color(Property::BackgroundColor, on_fill)
        .unwrap_or(fill);
    let radius = t.radius.element;
    div()
        .mt(px(-status.overlap))
        .pt(px(status.overlap + t.space.s2))
        .pb(px(t.space.s2))
        .px(px(t.space.s2))
        .rounded_bl(px(radius))
        .rounded_br(px(radius))
        .bg(fill.hsla())
        .text_color(on_fill.hsla())
        .font_stack(cx.theme().body_font())
        .type_style(&t.text.supporting)
        .font_weight(FontWeight(t.font.weight.normal))
        .child(wrapped_text(status.message).own_direction())
}

/// Astryx's detached `FieldStatus`: a rounded box with the status icon,
/// `margin_top` below the control.
pub(crate) fn detached_status(
    status: InputStatusType,
    message: SharedString,
    margin_top: f32,
    cx: &App,
) -> Div {
    let t = cx.tokens();
    let c = &t.color;
    let (fill, on_fill, glyph) = match status {
        InputStatusType::Warning => (c.warning_muted, c.on_warning_muted, Glyph::Warning),
        InputStatusType::Error => (c.error_muted, c.on_error_muted, Glyph::Error),
        InputStatusType::Success => (c.success_muted, c.on_success_muted, Glyph::Success),
    };
    let props = [("type", status.astryx_name()), ("variant", "detached")];
    let themed = t.component(Component::FieldStatus, &props);
    let on_fill = themed.color(Property::Color, on_fill).unwrap_or(on_fill);
    let fill = themed
        .color(Property::BackgroundColor, on_fill)
        .unwrap_or(fill);
    let icon_props = [("type", status.astryx_name())];
    let icon_themed = t.component(Component::FieldStatusIcon, &icon_props);
    let icon_color = icon_themed
        .color(Property::Color, on_fill)
        .unwrap_or(on_fill);
    let icon_size = icon_themed.length(Property::FontSize).unwrap_or(16.0);
    let icons = &cx.theme().astryx().icons;
    div()
        .mt(px(margin_top))
        .py(px(t.space.s2))
        .px(px(t.space.s2))
        .rounded(px(t.radius.element))
        .bg(fill.hsla())
        .text_color(on_fill.hsla())
        .font_stack(cx.theme().body_font())
        .type_style(&t.text.supporting)
        .font_weight(FontWeight(t.font.weight.normal))
        .flex()
        .items_start()
        .gap(px(t.space.s1))
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .h(px(t.text.supporting.line_height()))
                .text_color(icon_color.hsla())
                .child(current_color_icon(glyph.of(icons), icon_size, 0.0)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(wrapped_text(message).own_direction()),
        )
}
