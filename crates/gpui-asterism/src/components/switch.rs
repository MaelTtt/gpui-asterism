use asterism_tokens::{Color, Component, Property};
use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, InteractiveElement as _, IntoElement, Length, ParentElement as _,
    RenderOnce, SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled as _,
    Window, prelude::FluentBuilder as _, px,
};

use crate::{
    aria::{Aria as _, ControlStates},
    base::motion::{self, Transition},
    mirror::{self, div},
};

use super::{
    AstryxValue as _, ControlSize, InfoTip, InputStatus, Spinner, SpinnerSize, Tooltip,
    astryx_values,
    copied::announcement,
    field::{
        Optionality, StatusEntry, described_by, detached_status, marked_field_label,
        supporting_text,
    },
    focus::{ControlFocus, FocusChangeHandler, hover_group, watch_focus},
    icon::{Glyph, current_color_icon},
    toggle_setters,
};
use crate::{
    fade::{Fade, shown},
    i18n::{MessageArg, translate},
    scope::scoped_tokens,
    theme::{ActiveTheme as _, ColorExt as _},
};

type ChangeHandler = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// Which side of a [`Switch`] its label sits on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SwitchLabelPosition {
    /// Before the switch.
    Start,
    /// After the switch.
    #[default]
    End,
}

astryx_values!(SwitchLabelPosition { Start => "start", End => "end" });

/// How a [`Switch`] spaces its label and control.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SwitchLabelSpacing {
    /// Side by side.
    #[default]
    Hug,
    /// Pushed to opposite ends of the field's width.
    Spread,
}

astryx_values!(SwitchLabelSpacing { Hug => "hug", Spread => "spread" });

/// An Astryx switch: an on/off control that applies immediately, with its
/// label, an optional description under the label and an optional status
/// message under the row.
///
/// Controlled: `on_change` reports the next value; store it and pass it back
/// through [`Switch::checked`] on the next render. A press on the track or
/// the label (and its description) toggles it; Space and Enter toggle it
/// while it has focus.
///
/// ```no_run
/// # use gpui_asterism::*;
/// # struct Settings { wifi: bool }
/// # impl Settings { fn row(&self, cx: &mut Context<'_, Self>) -> Switch {
/// // In a view's `render`:
/// Switch::new("wifi", "Wi-Fi")
///     .checked(self.wifi)
///     .on_change(cx.listener(|this, next, _, cx| {
///         this.wifi = *next;
///         cx.notify();
///     }))
/// # } }
/// ```
#[derive(IntoElement)]
pub struct Switch {
    id: ElementId,
    label: SharedString,
    label_hidden: bool,
    checked: bool,
    disabled: bool,
    size: ControlSize,
    on_change: Option<ChangeHandler>,
    description: Option<SharedString>,
    label_tooltip: Option<SharedString>,
    label_icon: Option<AnyElement>,
    label_glyph: Option<Glyph>,
    label_position: SwitchLabelPosition,
    label_spacing: SwitchLabelSpacing,
    optional: bool,
    required: bool,
    status: Option<InputStatus>,
    disabled_message: Option<SharedString>,
    loading: bool,
    width: Option<Length>,
    on_focus: Option<FocusChangeHandler>,
    on_blur: Option<FocusChangeHandler>,
}

impl Switch {
    /// A switch; `label` is shown next to it and is its accessible name.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            label_hidden: false,
            checked: false,
            disabled: false,
            size: ControlSize::default(),
            on_change: None,
            description: None,
            label_tooltip: None,
            label_icon: None,
            label_glyph: None,
            label_position: SwitchLabelPosition::default(),
            label_spacing: SwitchLabelSpacing::default(),
            optional: false,
            required: false,
            status: None,
            disabled_message: None,
            loading: false,
            width: None,
            on_focus: None,
            on_blur: None,
        }
    }

    /// Supporting text under the label. A press on it toggles the switch,
    /// as a press on the label does.
    #[must_use]
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Help for an [`InfoTip`] after the label, named "About {label}"
    /// (`labelTooltip`). A press on it does not toggle the switch.
    #[must_use]
    pub fn label_tooltip(mut self, help: impl Into<SharedString>) -> Self {
        self.label_tooltip = Some(help.into());
        self
    }

    /// An icon before the label text, in the label's color. Astryx draws a
    /// semantic icon at its `sm` size (1rem).
    #[must_use]
    pub fn label_icon(mut self, icon: impl IntoElement) -> Self {
        self.label_icon = Some(icon.into_any_element());
        self.label_glyph = None;
        self
    }

    #[doc(hidden)]
    #[must_use]
    pub fn label_icon_named(mut self, name: &str) -> Self {
        self.label_glyph = Glyph::by_name(name);
        self.label_icon = None;
        self
    }

    /// Put the label before the switch or after it (the default).
    #[must_use]
    pub fn label_position(mut self, position: SwitchLabelPosition) -> Self {
        self.label_position = position;
        self
    }

    /// Keep the label beside the switch (the default), or push them to
    /// opposite ends of the field's width.
    #[must_use]
    pub fn label_spacing(mut self, spacing: SwitchLabelSpacing) -> Self {
        self.label_spacing = spacing;
        self
    }

    /// Mark the label " ∙ Optional". Takes precedence over
    /// [`Switch::required`].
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

    /// A validation status. Its message shows in a box below the row; a
    /// status without one shows nothing.
    #[must_use]
    pub fn status(mut self, status: InputStatus) -> Self {
        self.status = Some(status);
        self
    }

    /// Why a disabled switch is disabled, shown in a tooltip while the
    /// pointer is over its row.
    #[must_use]
    pub fn disabled_message(mut self, message: impl Into<SharedString>) -> Self {
        self.disabled_message = Some(message.into());
        self
    }

    /// Show a spinner in the thumb, for a change under way. The switch keeps
    /// its focus but does not toggle while it is busy.
    #[must_use]
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// The width of the whole field: the row and the status together.
    #[must_use]
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = Some(width.into());
        self
    }

    /// Called when the switch takes focus.
    #[must_use]
    pub fn on_focus(mut self, handler: impl Fn(&(), &mut Window, &mut App) + 'static) -> Self {
        self.on_focus = Some(Rc::new(move |window, cx| handler(&(), window, cx)));
        self
    }

    /// Called when the switch loses focus.
    #[must_use]
    pub fn on_blur(mut self, handler: impl Fn(&(), &mut Window, &mut App) + 'static) -> Self {
        self.on_blur = Some(Rc::new(move |window, cx| handler(&(), window, cx)));
        self
    }
}

toggle_setters!(Switch);

impl RenderOnce for Switch {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let focus = ControlFocus::new(&self.id, self.disabled, window, cx);
        watch_focus(
            &self.id,
            &focus.handle,
            self.on_focus.take(),
            self.on_blur.take(),
            window,
            cx,
        );
        let t = cx.tokens();
        let c = &t.color;
        // Track and thumb sizes from Astryx's `Switch.tsx` (`THUMB_SIZE` and
        // the track size styles). The thumb grows when the switch turns on and
        // keeps equal gaps to the track's end, top and bottom.
        let (width, height, thumb_off, thumb_on) = match self.size {
            ControlSize::Sm => (32.0, 20.0, 14.0, 16.0),
            ControlSize::Md => (40.0, 24.0, 16.0, 20.0),
        };
        // How far on the switch is: the thumb slides and grows, and the
        // track's color fades, between its two states.
        let on = {
            let (duration, ease) = (t.motion.duration.fast, t.motion.ease.standard);
            motion::transition(
                ElementId::from((self.id.clone(), "thumb")),
                if self.checked { 1.0_f32 } else { 0.0 },
                Transition::new(duration).ease(move |p| ease.ease(p)),
                window,
                cx,
            )
        };
        let thumb = thumb_off + (thumb_on - thumb_off) * on;
        let padding = (height - thumb) / 2.0;
        let travel = (width - height) * on;
        // Themes restyle the track (Astryx's `switch` theme target), such as
        // its `--color-background-gray`.
        let track_colors = |checked: bool| {
            let mut props = vec![("size", self.size.astryx_name())];
            if checked {
                props.push(("checked", "checked"));
            }
            if self.disabled {
                props.push(("disabled", "disabled"));
            }
            let track_tokens =
                scoped_tokens(&t, Component::Switch, &props, cx).unwrap_or_else(|| t.clone());
            let (track, hover_tint) = if checked {
                (track_tokens.color.accent, 0.15)
            } else {
                (track_tokens.color.background_gray, 0.05)
            };
            let track = track_tokens
                .component(Component::Switch, &props)
                .color(Property::BackgroundColor, c.text_primary)
                .unwrap_or(track);
            (track, track.mix(track_tokens.color.tint_hover, hover_tint))
        };
        let (track, track_hover) = if on <= 0.0 {
            track_colors(false)
        } else if on >= 1.0 {
            track_colors(true)
        } else {
            let (off, on_colors) = (track_colors(false), track_colors(true));
            (off.0.mix(on_colors.0, on), off.1.mix(on_colors.1, on))
        };
        // Pressed with a mouse, the overlay covers the track and the thumb
        // alike (Switch.tsx's `pressedImage` on both).
        let track_pressed = c.overlay_pressed.over(track_hover).hsla();
        let thumb_pressed = c.overlay_pressed.over(c.background_surface).hsla();
        let track_hover = track_hover.hsla();
        // The row is the hover and press group, as Astryx's row carries the
        // switch's scope marker: pointing anywhere on it tints the track.
        let group = hover_group("switch", &self.id);
        let disabled = self.disabled;
        // Astryx fades the whole switch; GPUI paints what that shows.
        let fade = disabled.then(|| Fade::new(0.5, cx));
        // A busy switch ignores changes, as Astryx's `onChange` returns
        // early while it is loading.
        let toggle: Option<Rc<dyn Fn(&mut Window, &mut App)>> = self
            .on_change
            .filter(|_| !disabled && !self.loading)
            .map(|on_change| {
                let next = !self.checked;
                Rc::new(move |window: &mut Window, cx: &mut App| on_change(&next, window, cx))
                    as Rc<dyn Fn(&mut Window, &mut App)>
            });
        let interactive = !disabled && !self.loading;

        let description = described_by([
            self.description.as_ref(),
            self.status.as_ref().and_then(InputStatus::message_text),
            self.disabled_message.as_ref().filter(|_| disabled),
        ]);
        let states = ControlStates {
            busy: self.loading,
            required: self.required && !self.optional,
            invalid: self.status.as_ref().is_some_and(InputStatus::is_error),
            ..ControlStates::default()
        };
        let busy = self.loading.then(|| {
            announcement(
                (self.id.clone(), "busy").into(),
                translate(cx, "@astryx.switch.loading", &[]),
            )
        });
        let control = mirror::Switch::new(self.id.clone())
            .checked(self.checked)
            .disabled(disabled)
            .track_focus(&focus.handle)
            .accessibility_label(self.label.clone())
            .when_some(description, |this, description| {
                this.aria_description(description)
            })
            .aria(move |node| states.write(node))
            .flex_none()
            .when(interactive, |this| this.cursor_pointer())
            .when_some(toggle.clone(), |this, toggle| {
                this.on_change(move |_, _, window, cx| toggle(window, cx))
            })
            .child(
                div()
                    .id("track")
                    .flex()
                    .flex_none()
                    .items_center()
                    .w(px(width))
                    .h(px(height))
                    .p(px(padding))
                    .rounded(px(t.radius.full))
                    .bg(shown(fade, track, Color::rgba(0)).hsla())
                    .when(!disabled, |this| {
                        this.group_hover(group.clone(), move |s| s.bg(track_hover))
                            .group_active(group.clone(), move |s| s.bg(track_pressed))
                    })
                    .child(
                        // Astryx rounds the thumb by 50%, not `--radius-full`,
                        // so it stays a circle when a theme squares pills.
                        div()
                            .id("thumb")
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .ml(px(travel))
                            .size(px(thumb))
                            .rounded(px(thumb / 2.0))
                            .bg(shown(fade, c.background_surface, track).hsla())
                            .when(!disabled, |this| {
                                // A hitbox, which `group_active` needs (see
                                // `indicator::with_press_overlay`).
                                this.group_hover(group.clone(), |s| s)
                                    .group_active(group.clone(), move |s| s.bg(thumb_pressed))
                            })
                            .when(self.loading, |this| {
                                this.child(
                                    div()
                                        .flex_none()
                                        .when(disabled, |this| this.opacity(0.5))
                                        .child(
                                            Spinner::new("spinner")
                                                .size(SpinnerSize::Sm)
                                                .decorative(),
                                        ),
                                )
                            }),
                    )
                    .children(focus.ring(&t, t.focus.outline_color, t.radius.full, 0.0)),
            );

        // Astryx's `FieldLabel` beside the switch, in a column as tall as the
        // track at least (`labelWrapper`).
        let info_tip = self.label_tooltip.map(|help| {
            let name = translate(
                cx,
                "@astryx.field.labelTooltip",
                &[("label", MessageArg::from(self.label.clone()))],
            );
            InfoTip::new(ElementId::from((self.id.clone(), "label-tooltip")), help)
                .label(name)
                .hidden_until_focus(self.label_hidden)
        });
        let label_column = || {
            div()
                .flex()
                .flex_col()
                .justify_center()
                .min_w_0()
                .min_h(px(height))
        };
        let label = if self.label_hidden {
            // A hidden label leaves only its info button, which takes no
            // room until it has keyboard focus.
            info_tip.map(|info_tip| label_column().child(info_tip).into_any_element())
        } else {
            let rem = f32::from(window.rem_size());
            let icons = &cx.theme().astryx().icons;
            let icon = self.label_icon.or_else(|| {
                self.label_glyph
                    .map(|glyph| current_color_icon(glyph.of(icons), rem, 0.0).into_any_element())
            });
            let text = marked_field_label(
                self.label,
                disabled,
                Optionality::new(self.optional, self.required),
                icon,
                cx,
            );
            // The info button sits beside the label, so a press on it does
            // not toggle the switch (it stops its own click).
            let text = match info_tip {
                Some(info_tip) => div()
                    .flex()
                    .items_center()
                    .gap(px(t.space.s1))
                    .child(text)
                    .child(info_tip),
                None => text,
            };
            let handle = focus.handle;
            Some(
                label_column()
                    .id(ElementId::from((self.id.clone(), "label")))
                    .child(text)
                    .when_some(self.description, |this, description| {
                        this.child(supporting_text(description, &t, cx))
                    })
                    .when(interactive, |this| this.cursor_pointer())
                    // A press on the label or its description acts on the
                    // switch, as a `<label>` does on its input.
                    .when_some(toggle, |this, toggle| {
                        this.on_click(move |_, window, cx| {
                            handle.focus(window, cx);
                            toggle(window, cx);
                        })
                    })
                    .into_any_element(),
            )
        };

        let spread = self.label_spacing == SwitchLabelSpacing::Spread;
        let (first, second) = match self.label_position {
            SwitchLabelPosition::Start => (label, Some(control.into_any_element())),
            SwitchLabelPosition::End => (Some(control.into_any_element()), label),
        };
        let row = div()
            .id(ElementId::from((self.id.clone(), "row")))
            .group(group)
            .flex()
            .items_center()
            // A hidden label takes no room, so no gap shows beside the track.
            .gap(px(if self.label_hidden { 0.0 } else { t.space.s2 }))
            .when(spread, |this| this.w_full().justify_between())
            .children(first)
            .children(second)
            .children(busy);
        // Astryx's disabled-reason tooltip, on the whole row.
        let row = match self.disabled_message.filter(|_| disabled) {
            Some(message) => {
                Tooltip::new(ElementId::from((self.id.clone(), "disabled-message")), row)
                    .content(message)
                    .trigger_style(StyleRefinement::default().flex_col())
                    .into_any_element()
            }
            None => row.into_any_element(),
        };
        let said = self
            .status
            .as_ref()
            .and_then(|status| status.said(&self.id));
        let status = self.status.and_then(|status| {
            let message = status.message_text().cloned()?;
            Some(detached_status(
                status.status_type(),
                message,
                t.space.s2,
                cx,
            ))
        });
        let entry = StatusEntry::new(&self.id, status.is_some(), window, cx);
        div()
            .flex()
            .flex_col()
            .when_some(self.width, |this, width| this.w(width))
            .child(row)
            .children(status.map(|status| entry.play(status)))
            .children(said)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn switch_builder() {
        let switch = Switch::new("wifi", "Wi-Fi")
            .checked(true)
            .disabled(true)
            .size(ControlSize::Sm)
            .label_hidden(true)
            .on_change(|_, _, _| {})
            .description("Use nearby networks")
            .label_tooltip("Turns off in flight mode")
            .label_icon_named("search")
            .label_position(SwitchLabelPosition::Start)
            .label_spacing(SwitchLabelSpacing::Spread)
            .optional(true)
            .required(true)
            .status(InputStatus::error("No signal"))
            .disabled_message("Managed by your organization")
            .loading(true)
            .width(px(320.0))
            .on_focus(|_, _, _| {})
            .on_blur(|_, _, _| {});
        assert!(switch.checked && switch.disabled && switch.label_hidden);
        assert_eq!(switch.size, ControlSize::Sm);
        assert!(switch.on_change.is_some());
        assert_eq!(switch.description.as_deref(), Some("Use nearby networks"));
        assert_eq!(
            switch.label_tooltip.as_deref(),
            Some("Turns off in flight mode")
        );
        assert_eq!(switch.label_glyph, Some(Glyph::Search));
        assert_eq!(switch.label_position, SwitchLabelPosition::Start);
        assert_eq!(switch.label_spacing, SwitchLabelSpacing::Spread);
        assert!(switch.optional && switch.required && switch.loading);
        assert_eq!(switch.status, Some(InputStatus::error("No signal")));
        assert_eq!(
            switch.disabled_message.as_deref(),
            Some("Managed by your organization")
        );
        assert_eq!(switch.width, Some(px(320.0).into()));
        assert!(switch.on_focus.is_some() && switch.on_blur.is_some());
    }

    #[test]
    fn defaults_follow_astryx() {
        let switch = Switch::new("wifi", "Wi-Fi");
        assert_eq!(switch.label_position, SwitchLabelPosition::End);
        assert_eq!(switch.label_spacing, SwitchLabelSpacing::Hug);
        assert!(!switch.loading && switch.status.is_none());
    }
}
