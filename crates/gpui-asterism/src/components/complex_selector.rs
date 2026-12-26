//! Astryx's `ComplexSelector`: a selector's field and trigger over a popup
//! that holds any content.

use std::rc::Rc;

use asterism_tokens::Component;
use gpui::{
    AnyElement, App, ElementId, InteractiveElement as _, IntoElement, KeyDownEvent,
    ParentElement as _, Pixels, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, Window, accesskit::HasPopup, prelude::FluentBuilder as _, px,
};

use crate::mirror::div;

use super::{
    ElementSize, InputStatus, Popover, PopoverAlignment, PopoverPlacement, SelectorVariant,
    SpacingStep,
    field::{Field, FieldStatusVariant, LabelPress, Optionality, described_by},
    focus::ControlFocus,
    icon::{Glyph, current_color_icon},
    selector_field::{
        OpenChangeHandler, Opening, TriggerBox, field, hold_closed, named, resolve_status_variant,
        track_open, trailing_icon, trigger_text, trigger_theme_props,
    },
};
use crate::{
    i18n::translate,
    scope::{scope, scoped_tokens},
    theme::ActiveTheme as _,
};

/// The popup content's height cap (`CONTENT_BLOCK_CAP` in
/// `ComplexSelector.tsx`).
const CONTENT_MAX_HEIGHT: f32 = 480.0;

/// Closes the popup and gives focus back to the trigger.
type Close = Rc<dyn Fn(&mut Window, &mut App)>;
type Content = Box<dyn FnOnce(Close, &mut Window, &mut App) -> AnyElement>;

/// Astryx's `ComplexSelector`: a field whose trigger opens a popup with
/// content of your own, for a choice a list of options cannot hold.
///
/// Your app keeps the value: show it with
/// [`trigger_label`](Self::trigger_label), and change it from the controls
/// in [`content`](Self::content). Clicking the trigger, or pressing Enter,
/// Space or Down on it, opens the popup and moves focus to its first
/// control; Escape and a click outside close it.
///
/// ```no_run
/// # use gpui_asterism::*;
/// ComplexSelector::new("berth", "Berth")
///     .trigger_label("Pier 4")
///     .content(|close, _, _| {
///         Button::new("pier-5", "Pier 5").on_click(move |_, window, cx| {
///             // Keep the new value, then:
///             close(window, cx);
///         })
///     });
/// ```
#[derive(IntoElement)]
pub struct ComplexSelector {
    id: ElementId,
    label: SharedString,
    label_hidden: bool,
    description: Option<SharedString>,
    label_tooltip: Option<SharedString>,
    optional: bool,
    required: bool,
    disabled: bool,
    disabled_message: Option<SharedString>,
    loading: bool,
    trigger_label: Option<SharedString>,
    placeholder: Option<SharedString>,
    size: ElementSize,
    variant: SelectorVariant,
    status: Option<InputStatus>,
    status_variant: Option<FieldStatusVariant>,
    start_icon: Option<AnyElement>,
    start_glyph: Option<Glyph>,
    width: Option<Pixels>,
    placement: PopoverPlacement,
    alignment: PopoverAlignment,
    open: Option<bool>,
    default_open: bool,
    on_open_change: Option<OpenChangeHandler>,
    content: Option<Content>,
    bare_popup: Option<Pixels>,
}

impl ComplexSelector {
    /// Gives the popup this width and no padding, for content that keeps to
    /// the window's height and scrolls on its own.
    pub(super) fn bare_popup(mut self, width: Pixels) -> Self {
        self.bare_popup = Some(width);
        self
    }

    /// A selector; `label` is shown above it, and names it and its popup.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            label_hidden: false,
            description: None,
            label_tooltip: None,
            optional: false,
            required: false,
            disabled: false,
            disabled_message: None,
            loading: false,
            trigger_label: None,
            placeholder: None,
            size: ElementSize::default(),
            variant: SelectorVariant::default(),
            status: None,
            status_variant: None,
            start_icon: None,
            start_glyph: None,
            width: None,
            placement: PopoverPlacement::default(),
            alignment: PopoverAlignment::default(),
            open: None,
            default_open: false,
            on_open_change: None,
            content: None,
            bare_popup: None,
        }
    }

    /// What the popup shows, made while it is open. The function it is given
    /// closes the popup: call it when a choice is made.
    #[must_use]
    pub fn content<E: IntoElement>(
        mut self,
        content: impl FnOnce(Rc<dyn Fn(&mut Window, &mut App)>, &mut Window, &mut App) -> E + 'static,
    ) -> Self {
        self.content = Some(Box::new(move |close, window, cx| {
            content(close, window, cx).into_any_element()
        }));
        self
    }

    /// The value as the trigger shows it. Omit for the placeholder.
    #[must_use]
    pub fn trigger_label(mut self, label: impl Into<SharedString>) -> Self {
        self.trigger_label = Some(label.into());
        self
    }

    #[must_use]
    pub fn placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = Some(placeholder.into());
        self
    }

    #[must_use]
    pub fn label_hidden(mut self, hidden: bool) -> Self {
        self.label_hidden = hidden;
        self
    }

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

    #[must_use]
    pub fn optional(mut self, optional: bool) -> Self {
        self.optional = optional;
        self
    }

    #[must_use]
    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    /// Keeps the popup closed, and closes it if it is open.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Why a disabled selector is disabled, shown in a tooltip above the
    /// trigger while the pointer is over it.
    #[must_use]
    pub fn disabled_message(mut self, message: impl Into<SharedString>) -> Self {
        self.disabled_message = Some(message.into());
        self
    }

    /// Shows a spinner in the trigger, which still opens the popup.
    #[must_use]
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    #[must_use]
    pub fn size(mut self, size: ElementSize) -> Self {
        self.size = size;
        self
    }

    #[must_use]
    pub fn variant(mut self, variant: SelectorVariant) -> Self {
        self.variant = variant;
        self
    }

    #[must_use]
    pub fn status(mut self, status: InputStatus) -> Self {
        self.status = Some(status);
        self
    }

    /// How the status message sits below the control. Defaults to
    /// [`FieldStatusVariant::Attached`] for [`SelectorVariant::Input`] and
    /// [`FieldStatusVariant::Detached`] for `Secondary` and `Ghost`.
    #[must_use]
    pub fn status_variant(mut self, variant: FieldStatusVariant) -> Self {
        self.status_variant = Some(variant);
        self
    }

    /// Drawn at the trigger's start in the secondary icon color.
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

    #[must_use]
    pub fn width(mut self, width: impl Into<Pixels>) -> Self {
        self.width = Some(width.into());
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

    /// Controls whether the popup is open; report requests with
    /// [`on_open_change`](Self::on_open_change).
    #[must_use]
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    /// Start with the popup open on first mount (uncontrolled).
    #[must_use]
    pub fn default_open(mut self, default_open: bool) -> Self {
        self.default_open = default_open;
        self
    }

    /// Called as the popup opens and closes, by reference so `cx.listener`
    /// fits.
    #[must_use]
    pub fn on_open_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for ComplexSelector {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id;
        let disabled = self.disabled;
        let can_open = !disabled;
        let Opening { open, request, .. } = track_open(
            &id,
            self.open,
            self.default_open,
            can_open,
            self.on_open_change,
            window,
            cx,
        );

        let base = cx.tokens();
        let status_type = self.status.as_ref().map(InputStatus::status_type);
        let status_variant = resolve_status_variant(self.variant, self.status_variant);
        let theme_props =
            trigger_theme_props(self.variant, self.size, status_type, disabled, false);
        let scoped = scoped_tokens(&base, Component::ComplexSelector, &theme_props, cx);
        let t = scoped.clone().unwrap_or_else(|| base.clone());
        let themed = base.component(Component::ComplexSelector, &theme_props);
        let rem = f32::from(window.rem_size());

        let focus = ControlFocus::new(&named(&id, "trigger"), false, window, cx);
        let trailing = trailing_icon(
            &id,
            Component::ComplexSelectorIndicatorIcon,
            self.status.as_ref(),
            status_variant,
            open,
            false,
            &t,
            window,
            cx,
        );
        let leading = self.start_icon.or_else(|| {
            let icons = cx.theme().astryx().icons;
            self.start_glyph
                .map(|glyph| current_color_icon(glyph.of(icons), rem, 0.0).into_any_element())
        });
        let value = self.trigger_label.clone();
        let text = self
            .trigger_label
            .or(self.placeholder)
            .unwrap_or_else(|| translate(cx, "@astryx.selector.placeholder", &[]));
        let trigger_box = TriggerBox {
            id: &id,
            label: self.label.clone(),
            popup: HasPopup::Dialog,
            description: described_by([
                self.description.as_ref(),
                self.status.as_ref().and_then(InputStatus::message_text),
                self.disabled_message.as_ref().filter(|_| disabled),
            ]),
            variant: self.variant,
            size: self.size,
            fixed_height: true,
            plain_frame: true,
            status: status_type,
            disabled,
            can_open,
            value,
            loading: self.loading,
            said: None,
            open,
            required: self.required && !self.optional,
            leading,
            placeholder: Some(text.clone()),
            content: Box::new(move |_, _| trigger_text(text)),
            clear: None,
            trailing,
            themed: &themed,
            focus: &focus,
        }
        .render(&t, window, cx);

        // A press beside the trigger's text acts as one on it, so focus comes
        // back to it from the popup.
        let press_focus = focus.handle.clone();
        let label_press = LabelPress::focus(focus.handle.clone()).opens(open, {
            let request = request.clone();
            move |window, cx| request(&true, window, cx)
        });
        let open_on_down = {
            let request = request.clone();
            move |event: &KeyDownEvent, window: &mut Window, cx: &mut App| {
                let key = &event.keystroke;
                if can_open && !open && key.key == "down" && !key.modifiers.modified() {
                    request(&true, window, cx);
                    cx.stop_propagation();
                }
            }
        };
        let trigger = hold_closed(div(), can_open)
            .flex()
            .flex_col()
            .w_full()
            .capture_key_down(open_on_down)
            .capture_any_mouse_down(move |_, window, cx| window.focus(&press_focus, cx))
            .child(trigger_box);

        let content = self.content.filter(|_| open).map(|content| {
            let request = request.clone();
            let close: Close = Rc::new(move |window, cx| request(&false, window, cx));
            div()
                .id(named(&id, "content"))
                .role(Role::Group)
                .aria_label(self.label.clone())
                .flex()
                .flex_col()
                .child(content(close, window, cx))
        });
        let popover = Popover::new(named(&id, "popup"), trigger)
            .themed_as(Component::ComplexSelectorPopup)
            .fills(self.variant != SelectorVariant::Ghost)
            .map(|popover| match self.bare_popup {
                Some(width) => popover.width(width).padding(SpacingStep::S0),
                None => popover.max_height(px(CONTENT_MAX_HEIGHT)),
            })
            .has_close_button(false)
            .placement(self.placement)
            .alignment(self.alignment)
            .open(open)
            .on_open_change(move |next, window, cx| request(next, window, cx))
            .when_some(content, Popover::content);

        let wrapper = Field {
            description: self.description,
            label_tooltip: self
                .label_tooltip
                .map(|help| (named(&id, "label-tooltip"), help)),
            label_hidden: self.label_hidden,
            disabled,
            optionality: Optionality::new(self.optional, self.required),
            width: self.width.map(Into::into),
            sizes_column: true,
            label_press: Some(label_press),
            ..Field::new(self.label)
        };
        let wrapped = field(
            &id,
            wrapper,
            popover.into_any_element(),
            self.size,
            self.status,
            status_variant,
            self.disabled_message.filter(|_| disabled),
            &t,
            window,
            cx,
        );
        scope(scoped, wrapped)
    }
}

#[cfg(test)]
mod tests {
    use super::{super::InputStatusType, *};

    #[test]
    fn complex_selector_builder() {
        let selector = ComplexSelector::new("berth", "Berth")
            .trigger_label("Pier 4")
            .placeholder("Pick a berth")
            .label_hidden(true)
            .description("Where she ties up")
            .label_tooltip("Ask the harbor")
            .optional(true)
            .required(true)
            .disabled(true)
            .disabled_message("In dry dock")
            .loading(true)
            .size(ElementSize::Lg)
            .variant(SelectorVariant::Ghost)
            .status(InputStatus::new(InputStatusType::Error).message("Taken"))
            .status_variant(FieldStatusVariant::Tooltip)
            .start_icon("icon")
            .width(px(240.0))
            .placement(PopoverPlacement::Above)
            .alignment(PopoverAlignment::End)
            .open(true)
            .default_open(true)
            .on_open_change(|_, _, _| {})
            .content(|_, _, _| "Piers");
        assert_eq!(selector.trigger_label.as_deref(), Some("Pier 4"));
        assert_eq!(selector.placeholder.as_deref(), Some("Pick a berth"));
        assert!(selector.label_hidden && selector.optional && selector.required);
        assert!(selector.disabled && selector.loading && selector.default_open);
        assert_eq!(selector.disabled_message.as_deref(), Some("In dry dock"));
        assert_eq!(selector.size, ElementSize::Lg);
        assert_eq!(selector.variant, SelectorVariant::Ghost);
        assert_eq!(selector.status_variant, Some(FieldStatusVariant::Tooltip));
        assert_eq!(selector.width, Some(px(240.0)));
        assert_eq!(selector.placement, PopoverPlacement::Above);
        assert_eq!(selector.alignment, PopoverAlignment::End);
        assert_eq!(selector.open, Some(true));
        assert!(selector.start_icon.is_some() && selector.status.is_some());
        assert!(selector.on_open_change.is_some() && selector.content.is_some());
    }
}
