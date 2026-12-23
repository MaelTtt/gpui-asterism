use std::{rc::Rc, sync::Arc};

use asterism_tokens::{Component, Property};
use gpui::{
    AnyElement, App, ElementId, Focusable as _, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, RenderOnce, SharedString, StyleRefinement, Styled as _, Window,
    base::input::{Enter, Input, InputState},
    div,
    prelude::FluentBuilder as _,
    px,
};

use super::{
    Spinner, SpinnerSize, Tooltip, astryx_values,
    field::{AttachedStatus, FieldStatusBox, FieldStatusVariant, clear_button},
    focus::hover_group,
    icon::{Glyph, icon},
    text_field::{
        EditorSlot, EnterHandler, FieldFrame, FieldProps, Handlers, Sync, control_type,
        editor_style, field_setters, shows_focus, status_icon,
    },
};
use crate::{
    AsterismStyled as _,
    i18n::translate,
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _},
};

astryx_values!(InputStatusType { Warning => "warning", Error => "error", Success => "success" });

/// The kind of an [`InputStatus`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum InputStatusType {
    Warning,
    Error,
    Success,
}

/// A validation status for a field: a colored border and status icon, and
/// an optional message attached under the control.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InputStatus {
    status_type: InputStatusType,
    message: Option<SharedString>,
}

impl InputStatus {
    pub fn new(status_type: InputStatusType) -> Self {
        Self {
            status_type,
            message: None,
        }
    }

    pub fn warning(message: impl Into<SharedString>) -> Self {
        Self::new(InputStatusType::Warning).message(message)
    }

    pub fn error(message: impl Into<SharedString>) -> Self {
        Self::new(InputStatusType::Error).message(message)
    }

    pub fn success(message: impl Into<SharedString>) -> Self {
        Self::new(InputStatusType::Success).message(message)
    }

    /// The text that says what is wrong (or right), shown under the control.
    #[must_use]
    pub fn message(mut self, message: impl Into<SharedString>) -> Self {
        self.message = Some(message.into());
        self
    }

    pub fn status_type(&self) -> InputStatusType {
        self.status_type
    }

    pub(super) fn message_text(&self) -> Option<&SharedString> {
        self.message.as_ref()
    }

    /// The message box attached under a control, if there is a message.
    pub(super) fn attached(self, overlap: f32) -> Option<FieldStatusBox> {
        self.message.map(|message| {
            FieldStatusBox::Attached(AttachedStatus {
                status: self.status_type,
                message,
                overlap,
            })
        })
    }

    /// The message box detached below a control, if there is a message.
    pub(super) fn detached(self) -> Option<FieldStatusBox> {
        self.message.map(|message| FieldStatusBox::Detached {
            status: self.status_type,
            message,
        })
    }
}

/// An Astryx text input: a label and an optional description above a
/// one-line text field, with an optional status under it.
///
/// Controlled: `on_change` reports the text after each edit; store it and
/// pass it back through [`TextInput::value`] on the next render. Editing,
/// selection, clipboard and IME come from `gpui-base`'s input engine.
#[derive(IntoElement)]
pub struct TextInput {
    field: FieldProps,
    masked: bool,
    on_enter: Option<EnterHandler>,
    start_icon: Option<AnyElement>,
    start_glyph: Option<Glyph>,
    loading: bool,
    has_clear: bool,
    status_variant: FieldStatusVariant,
    disabled_message: Option<SharedString>,
}

impl TextInput {
    /// A text input; `label` is shown above it and names it.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            field: FieldProps::new(id.into(), label.into()),
            masked: false,
            on_enter: None,
            start_icon: None,
            start_glyph: None,
            loading: false,
            has_clear: false,
            status_variant: FieldStatusVariant::default(),
            disabled_message: None,
        }
    }

    /// An icon before the text, in the secondary icon color at Astryx's
    /// `sm` icon size (1rem).
    #[must_use]
    pub fn start_icon(mut self, icon: impl IntoElement) -> Self {
        self.start_icon = Some(icon.into_any_element());
        self.start_glyph = None;
        self
    }

    #[doc(hidden)]
    #[must_use]
    pub fn start_icon_named(mut self, name: &str) -> Self {
        self.start_glyph = Glyph::by_name(name);
        self.start_icon = None;
        self
    }

    /// Show a spinner after the text, for work under way on the value
    /// (a lookup, a check). The field stays editable.
    #[must_use]
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// Show a clear (×) button while the field holds text and is editable.
    /// It reports an empty value through
    /// [`on_change`](Self::on_change) and focuses the field.
    #[must_use]
    pub fn has_clear(mut self, has_clear: bool) -> Self {
        self.has_clear = has_clear;
        self
    }

    /// How the [`status`](Self::status) message shows: attached under the
    /// field (the default), in its own box below it, or in a tooltip on the
    /// status icon.
    #[must_use]
    pub fn status_variant(mut self, variant: FieldStatusVariant) -> Self {
        self.status_variant = variant;
        self
    }

    /// Why a disabled field is disabled, shown in a tooltip when the pointer
    /// is over it.
    #[must_use]
    pub fn disabled_message(mut self, message: impl Into<SharedString>) -> Self {
        self.disabled_message = Some(message.into());
        self
    }

    /// Hide the text behind bullets, as Astryx's `type="password"`.
    #[must_use]
    pub fn masked(mut self, masked: bool) -> Self {
        self.masked = masked;
        self
    }

    /// Called when Enter is pressed in the field, unless it is disabled. A
    /// read-only field still calls it, as Astryx's `onEnter`.
    #[must_use]
    pub fn on_enter(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_enter = Some(Rc::new(handler));
        self
    }
}

field_setters!(TextInput);

impl RenderOnce for TextInput {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let member = self.field.join(cx);
        let base = cx.tokens();
        let f = &self.field;
        let props = f.theme_props();
        let scoped = scoped_tokens(&base, Component::TextInput, &props, cx);
        let t = scoped.clone().unwrap_or_else(|| base.clone());
        let icons = cx.theme().astryx().icons;
        let themed = base.component(Component::TextInput, &props);

        let traits = f.traits;
        let slot = window.use_keyed_state(f.id.clone(), cx, move |window, cx| {
            EditorSlot::<InputState>::new(traits, window, cx)
        });
        let sync = Sync {
            config: f.engine_config(self.masked, 1),
            style: editor_style(&t),
            paddings: Default::default(),
            value: f.value.clone(),
            handlers: Handlers {
                change: f.on_change.clone(),
                enter: self.on_enter.clone().filter(|_| !f.disabled),
                ..Handlers::default()
            },
            traits,
            autofocus: f.autofocus,
        };
        slot.update(cx, |slot, cx| slot.sync(sync, window, cx));
        let editor = slot.read(cx).editor.clone();

        let focus = editor.read(cx).focus_handle(cx);
        let disabled = f.disabled;
        let status = f.status_type();
        let mut frame = FieldFrame::new(
            &t,
            &themed,
            status,
            shows_focus(&focus, disabled, window),
            disabled,
        );
        if let Some(member) = member
            && themed.edges(Property::BorderRadius).is_none()
        {
            frame.corners = member.corners(t.radius.element);
        }
        let border_width = frame.border_width;
        let [pad_start, pad_end] = super::themed_padding_inline(&themed).unwrap_or([t.space.s2; 2]);
        let height = f
            .size
            .element(&t)
            .max(t.text.body.line_height() + 2.0 * border_width);
        let group = hover_group("text-input", &f.id);
        let rem = f32::from(window.rem_size());
        let named = |name: &'static str| ElementId::NamedChild(Arc::new(f.id.clone()), name.into());
        let clear =
            (self.has_clear && !f.value.is_empty() && !disabled && !f.read_only).then(|| {
                let label = translate(
                    cx,
                    "@astryx.textInput.clearLabel",
                    &[("label", f.label.as_ref().into())],
                );
                let (on_change, focus) = (f.on_change.clone(), focus.clone());
                clear_button(
                    named("clear"),
                    label,
                    move |window, cx| {
                        if let Some(on_change) = &on_change {
                            on_change(&SharedString::default(), window, cx);
                        }
                        focus.focus(window, cx);
                    },
                    &t,
                    window,
                    cx,
                )
            });
        // Icon size `md`, 1.25rem (`Icon/IconSize.stylex.ts`). A detached
        // status shows its icon in its own box instead, and a group's
        // status shows under the group.
        let start_icon = self.start_icon.or_else(|| {
            self.start_glyph.map(|glyph| {
                icon(glyph.of(icons), rem, t.color.icon_secondary.hsla()).into_any_element()
            })
        });
        let trailing_status = status
            .filter(|_| member.is_none() && self.status_variant != FieldStatusVariant::Detached)
            .map(|status| {
                let icon = status_icon(status, &t, icons, 20.0, disabled);
                match f.status.as_ref().and_then(InputStatus::message_text) {
                    Some(message) if self.status_variant == FieldStatusVariant::Tooltip => {
                        Tooltip::new(named("status-tooltip"), icon)
                            .content(message.clone())
                            .into_any_element()
                    }
                    _ => icon.into_any_element(),
                }
            });

        let control = div()
            .id(f.id.clone())
            .group(group.clone())
            .relative()
            .flex()
            .items_center()
            .gap(px(t.space.s2))
            .h(px(height))
            .when_some(member, |this, member| {
                member.place(this, border_width, true)
            })
            .pl(px(border_width + pad_start))
            .pr(px(border_width + pad_end))
            .font_stack(cx.theme().body_font())
            .map(|this| control_type(this, &t.text.body))
            .text_color(t.color.text_primary.hsla())
            .child(frame.render(&t, group))
            .when_some(start_icon, |this, start_icon| {
                this.child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size(px(rem))
                        .text_size(px(rem))
                        .text_color(t.color.icon_secondary.hsla())
                        .when(disabled, |this| this.opacity(0.5))
                        .child(start_icon),
                )
            })
            .child(div().flex_1().min_w_0().child(Input::new(&editor)))
            // Before the clear button, which keeps its place as the field
            // turns busy.
            .when(self.loading, |this| {
                this.child(
                    div()
                        .flex_none()
                        .when(disabled, |this| this.opacity(0.5))
                        .child(
                            Spinner::new(named("spinner"))
                                .size(SpinnerSize::Sm)
                                .decorative(),
                        ),
                )
            })
            .children(clear)
            .children(trailing_status)
            // The engine handles Enter only while the field is editable; a
            // read-only field's Enter reaches the frame instead.
            .when_some(
                self.on_enter.clone().filter(|_| f.read_only && !disabled),
                |this, handler| this.on_action(move |_: &Enter, window, cx| handler(window, cx)),
            )
            .when(!disabled, |this| {
                // A press anywhere on the frame (padding, icons) focuses the
                // field, as Astryx's `useInputContainer`.
                this.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    focus.focus(window, cx);
                })
            });
        let control = scope(scoped, control);
        // Astryx's disabled-reason tooltip, above the whole control.
        let control = match self.disabled_message.filter(|_| disabled) {
            Some(message) => Tooltip::new(named("disabled-message"), control)
                .content(message)
                .trigger_style(match member {
                    Some(_) => StyleRefinement::default().flex_col().flex_1().min_w_0(),
                    None => StyleRefinement::default().flex_col(),
                })
                .into_any_element(),
            None => control.into_any_element(),
        };
        // In a group, the group's field draws the label and status.
        match member {
            Some(_) => control,
            None => self
                .field
                .wrap(control, self.status_variant, &t, cx)
                .into_any_element(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ElementSize;

    #[test]
    fn text_input_builder() {
        let input = TextInput::new("name", "Name")
            .value("Ada")
            .placeholder("Your name")
            .description("As on your passport")
            .size(ElementSize::Lg)
            .disabled(true)
            .read_only(true)
            .masked(true)
            .optional(true)
            .required(true)
            .status(InputStatus::error("Too short"))
            .label_hidden(true)
            .width(px(320.0))
            .on_change(|_, _, _| {})
            .on_enter(|_, _| {})
            .enter_key_hint(crate::EnterKeyHint::Go)
            .auto_capitalize(crate::AutoCapitalize::Words)
            .auto_correct(false)
            .autofocus(true)
            .start_icon(gpui::div())
            .loading(true)
            .has_clear(true)
            .status_variant(FieldStatusVariant::Tooltip)
            .disabled_message("Locked");
        assert!(input.start_icon.is_some() && input.loading && input.has_clear);
        assert_eq!(input.status_variant, FieldStatusVariant::Tooltip);
        assert_eq!(input.disabled_message.as_deref(), Some("Locked"));
        let f = &input.field;
        assert_eq!(f.value.as_ref(), "Ada");
        assert_eq!(f.placeholder.as_ref(), "Your name");
        assert_eq!(f.description.as_deref(), Some("As on your passport"));
        assert_eq!(f.size, ElementSize::Lg);
        assert!(f.disabled && f.read_only && input.masked);
        assert!(f.optional && f.required && f.label_hidden);
        assert_eq!(
            f.status,
            Some(InputStatus::new(InputStatusType::Error).message("Too short"))
        );
        assert_eq!(f.width, Some(px(320.0)));
        assert!(f.on_change.is_some() && input.on_enter.is_some());
        assert_eq!(f.traits.enter_key_hint, Some(crate::EnterKeyHint::Go));
        assert_eq!(f.traits.auto_capitalize, Some(crate::AutoCapitalize::Words));
        assert_eq!(f.traits.auto_correct, Some(false));
        assert!(f.autofocus);
    }
}
