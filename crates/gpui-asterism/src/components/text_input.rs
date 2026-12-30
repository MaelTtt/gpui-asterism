use std::{cell::RefCell, rc::Rc};

use asterism_tokens::Component;
use gpui::{
    AnyElement, App, ElementId, FocusHandle, Focusable as _, InteractiveElement as _, IntoElement,
    MouseButton, ParentElement as _, RenderOnce, SharedString, Styled as _, Window,
    base::input::{Enter, Input, InputState},
    prelude::FluentBuilder as _,
    px,
};

use crate::mirror::div;

use super::{
    Spinner, SpinnerSize, astryx_values,
    copied::announcement_as,
    field::{AttachedStatus, FieldStatusBox, FieldStatusVariant, LabelPress, clear_button},
    focus::hover_group,
    icon::{Glyph, icon},
    text_field::{
        EditorSlot, EnterHandler, FieldFrame, FieldProps, Handlers, Sync, control_type,
        editor_style, field_setters, input_box, start_icon,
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

    pub(super) fn is_error(&self) -> bool {
        self.status_type == InputStatusType::Error
    }

    pub(super) fn message_text(&self) -> Option<&SharedString> {
        self.message.as_ref()
    }

    /// Reads the message out for the field `id`, an error at once, wherever
    /// the message is shown (Astryx's `useFieldStatusAnnouncement`).
    pub(super) fn said(&self, id: &ElementId) -> Option<AnyElement> {
        let message = self.message.clone().filter(|message| !message.is_empty())?;
        let id = (id.clone(), "status-said").into();
        Some(announcement_as(id, message, self.is_error()).into_any_element())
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
///
/// ```no_run
/// # use gpui_asterism::*;
/// # struct Profile { name: SharedString }
/// # impl Profile { fn field(&self, cx: &mut Context<'_, Self>) -> TextInput {
/// // In a view's `render`; without `on_change` storing it, what is typed
/// // goes away again.
/// TextInput::new("name", "Name")
///     .value(self.name.clone())
///     .placeholder("Ada Lovelace")
///     .on_change(cx.listener(|this, text: &SharedString, _, cx| {
///         this.name = text.clone();
///         cx.notify();
///     }))
/// # } }
/// ```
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
    text_focus: Option<Rc<RefCell<Option<FocusHandle>>>>,
    fits_content: bool,
}

impl TextInput {
    /// Keeps in `slot` what focuses the text.
    #[must_use]
    pub(super) fn text_focus(mut self, slot: Rc<RefCell<Option<FocusHandle>>>) -> Self {
        self.text_focus = Some(slot);
        self
    }

    /// As tall as its text and padding, not its size: how a field that
    /// shares out a column's height (Astryx's `flex: 1` on it) comes out.
    #[must_use]
    pub(super) fn fits_content(mut self) -> Self {
        self.fits_content = true;
        self
    }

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
            text_focus: None,
            fits_content: false,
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

    /// Called with the text when Enter is pressed in the field, unless it is
    /// disabled. A read-only field still calls it, as Astryx's `onEnter`.
    #[must_use]
    pub fn on_enter(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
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
        if let Some(slot) = &self.text_focus {
            *slot.borrow_mut() = Some(focus.clone());
        }
        let disabled = f.disabled;
        let status = f.status_type();
        let frame = FieldFrame::new(
            &t,
            &themed,
            status,
            slot.read(cx).shows_focus(disabled, window, cx),
            disabled,
        )
        .join(member, &themed, &t, cx);
        let border_width = frame.border_width;
        let [pad_start, pad_end] = super::themed_padding_inline(&themed).unwrap_or([t.space.s2; 2]);
        let rem = f32::from(window.rem_size());
        let line = t.text.body.line_height();
        let height = if self.fits_content {
            let [top, bottom] = super::themed_padding_block(&themed).unwrap_or([t.space.s1; 2]);
            line.max(rem) + top + bottom + 2.0 * border_width
        } else {
            f.size.element(&t).max(line + 2.0 * border_width)
        };
        let group = hover_group("text-input", &f.id);
        let clear =
            (self.has_clear && !f.value.is_empty() && !disabled && !f.read_only).then(|| {
                let label = translate(
                    cx,
                    "@astryx.textInput.clearLabel",
                    &[("label", f.label.as_ref().into())],
                );
                let (on_change, focus) = (f.on_change.clone(), focus.clone());
                clear_button(
                    f.named("clear"),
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
        let start = self.start_icon.or_else(|| {
            self.start_glyph.map(|glyph| {
                icon(glyph.of(icons), rem, t.color.icon_secondary.hsla()).into_any_element()
            })
        });
        let trailing_status =
            f.trailing_status(self.status_variant, member, disabled, &t, window, cx);
        let label_press = LabelPress::focus(focus.clone());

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
            .children(start.map(|icon| start_icon(icon, disabled, &t, window)))
            .child(
                input_box(t.text.body.size, window, cx)
                    .child(slot.read(cx).with_menu(Input::new(&editor))),
            )
            // Before the clear button, which keeps its place as the field
            // turns busy.
            .when(self.loading, |this| {
                this.child(
                    div()
                        .flex_none()
                        .when(disabled, |this| this.opacity(0.5))
                        .child(
                            Spinner::new(f.named("spinner"))
                                .size(SpinnerSize::Sm)
                                .announced(),
                        ),
                )
            })
            .children(clear)
            .children(trailing_status)
            // The engine handles Enter only while the field is editable; a
            // read-only field's Enter reaches the frame instead.
            .when_some(
                self.on_enter.clone().filter(|_| f.read_only && !disabled),
                |this, handler| {
                    let value = f.value.clone();
                    this.on_action(move |_: &Enter, window, cx| handler(&value, window, cx))
                },
            )
            .when(!disabled, |this| {
                // A press anywhere on the frame (padding, icons) focuses the
                // field, as Astryx's `useInputContainer`.
                this.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    focus.focus(window, cx);
                })
            });
        let control = scope(scoped, slot.read(cx).framed(control));
        let control = self.field.explain_editor(
            control,
            self.disabled_message,
            member,
            self.loading,
            window,
            cx,
        );
        // In a group, the group's field draws the label and status.
        match member {
            Some(_) => control,
            None => self
                .field
                .wrap(control, label_press, self.status_variant, &t, window, cx)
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
            .on_enter(|_, _, _| {})
            .enter_key_hint(crate::EnterKeyHint::Go)
            .auto_capitalize(crate::AutoCapitalize::Words)
            .auto_correct(false)
            .autofocus(true)
            .start_icon(crate::mirror::div())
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
        assert_eq!(f.width, Some(px(320.0).into()));
        assert!(f.on_change.is_some() && input.on_enter.is_some());
        assert_eq!(f.traits.enter_key_hint, Some(crate::EnterKeyHint::Go));
        assert_eq!(f.traits.auto_capitalize, Some(crate::AutoCapitalize::Words));
        assert_eq!(f.traits.auto_correct, Some(false));
        assert!(f.autofocus);
    }
}
