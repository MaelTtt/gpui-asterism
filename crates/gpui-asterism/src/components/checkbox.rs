use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, Hsla, InteractiveElement as _, IntoElement, Length, LineCap,
    LineJoin, ParentElement as _, PathBuilder, PathStyle, RenderOnce, SharedString,
    StatefulInteractiveElement as _, StrokeOptions, StyleRefinement, Styled as _, Window,
    base::CheckboxState, canvas, point, prelude::FluentBuilder as _, px,
};

use crate::{
    aria::{Aria as _, ControlStates},
    mirror::{self, Div, div},
};

use super::{
    ControlSize, InputStatus, Spinner, SpinnerShade, SpinnerSize, Tooltip,
    field::{
        Optionality, StatusEntry, described_by, detached_status, marked_field_label,
        supporting_text,
    },
    focus::{ControlFocus, FocusChangeHandler, hover_group, watch_focus},
    icon::{Glyph, current_color_icon},
    indicator::{IndicatorColors, with_press_overlay},
    nested_press::keep_presses,
    toggle_setters,
};
use crate::{
    fade::Fade,
    theme::{ActiveTheme as _, ColorExt as _},
};

type ChangeHandler = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// An Astryx checkbox with its label, an optional description under the
/// label and an optional status message under the row.
///
/// Controlled: `on_change` reports the next value; store it and pass it back
/// through [`Checkbox::checked`] on the next render.
///
/// ```no_run
/// # use gpui_asterism::*;
/// # let accepted = false;
/// Checkbox::new("terms", "I accept the terms")
///     .checked(accepted)
///     .on_change(|next, _, _| println!("accepted: {next}"));
/// ```
#[derive(IntoElement)]
pub struct Checkbox {
    id: ElementId,
    label: SharedString,
    label_hidden: bool,
    checked: bool,
    indeterminate: bool,
    disabled: bool,
    size: ControlSize,
    on_change: Option<ChangeHandler>,
    description: Option<SharedString>,
    label_icon: Option<AnyElement>,
    label_glyph: Option<Glyph>,
    optional: bool,
    required: bool,
    status: Option<InputStatus>,
    disabled_message: Option<SharedString>,
    loading: bool,
    read_only: bool,
    width: Option<Length>,
    on_focus: Option<FocusChangeHandler>,
    on_blur: Option<FocusChangeHandler>,
}

impl Checkbox {
    /// A checkbox; `label` is shown next to it and is its accessible name.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            label_hidden: false,
            checked: false,
            indeterminate: false,
            disabled: false,
            size: ControlSize::default(),
            on_change: None,
            description: None,
            label_icon: None,
            label_glyph: None,
            optional: false,
            required: false,
            status: None,
            disabled_message: None,
            loading: false,
            read_only: false,
            width: None,
            on_focus: None,
            on_blur: None,
        }
    }

    /// Show the mixed state (a dash), as for a parent of partly selected
    /// items. It wins over [`Checkbox::checked`]; activating it reports
    /// `true`.
    #[must_use]
    pub fn indeterminate(mut self, indeterminate: bool) -> Self {
        self.indeterminate = indeterminate;
        self
    }

    /// Supporting text under the label. A press on it toggles the checkbox,
    /// as a press on the label does.
    #[must_use]
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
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

    /// Mark the label " ∙ Optional". Takes precedence over
    /// [`Checkbox::required`].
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

    /// Why a disabled checkbox is disabled, shown in a tooltip while the
    /// pointer is over it.
    #[must_use]
    pub fn disabled_message(mut self, message: impl Into<SharedString>) -> Self {
        self.disabled_message = Some(message.into());
        self
    }

    /// Show a spinner in place of the mark, for a change under way. The
    /// checkbox keeps its focus but does not toggle while it is busy.
    #[must_use]
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// Keep the value as it is: the checkbox looks and focuses as usual but
    /// does not toggle.
    #[must_use]
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    /// The width of the whole field: the row and the status together.
    #[must_use]
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = Some(width.into());
        self
    }

    /// Called when the checkbox takes focus.
    #[must_use]
    pub fn on_focus(mut self, handler: impl Fn(&(), &mut Window, &mut App) + 'static) -> Self {
        self.on_focus = Some(Rc::new(move |window, cx| handler(&(), window, cx)));
        self
    }

    /// Called when the checkbox loses focus.
    #[must_use]
    pub fn on_blur(mut self, handler: impl Fn(&(), &mut Window, &mut App) + 'static) -> Self {
        self.on_blur = Some(Rc::new(move |window, cx| handler(&(), window, cx)));
        self
    }
}

toggle_setters!(Checkbox);

impl RenderOnce for Checkbox {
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
        let state = if self.indeterminate {
            CheckboxState::Indeterminate
        } else if self.checked {
            CheckboxState::Checked
        } else {
            CheckboxState::Unchecked
        };
        let disabled = self.disabled;
        let group = hover_group("checkbox", &self.id);
        // Astryx's `onChange` returns early while the checkbox is disabled,
        // busy or read-only.
        let on_change = self
            .on_change
            .filter(|_| !disabled && !self.loading && !self.read_only);

        let description = described_by([
            self.description.as_ref(),
            self.status.as_ref().and_then(InputStatus::message_text),
            self.disabled_message.as_ref().filter(|_| disabled),
        ]);
        let states = ControlStates {
            disabled: false,
            busy: self.loading,
            required: self.required && !self.optional,
            read_only: self.read_only,
            invalid: self.status.as_ref().is_some_and(InputStatus::is_error),
        };
        // Astryx's `FieldLabel` and description, in a column beside the box.
        let label = (!self.label_hidden).then(|| {
            let rem = f32::from(window.rem_size());
            let icons = &cx.theme().astryx().icons;
            let icon = self.label_icon.or_else(|| {
                self.label_glyph
                    .map(|glyph| current_color_icon(glyph.of(icons), rem, 0.0).into_any_element())
            });
            div()
                .flex()
                .flex_col()
                .min_w_0()
                .child(marked_field_label(
                    self.label.clone(),
                    disabled,
                    Optionality::new(self.optional, self.required),
                    icon,
                    cx,
                ))
                .when_some(self.description, |this, description| {
                    this.child(supporting_text(description, &t, cx))
                })
        });

        let row = mirror::Checkbox::new(self.id.clone())
            .group(group.clone())
            .state(state)
            .disabled(disabled)
            .track_focus(&focus.handle)
            .accessibility_label(self.label)
            .when_some(description, |this, description| {
                this.aria_description(description)
            })
            .aria(move |node| states.write(node))
            .flex()
            .items_center()
            .min_w_0()
            .gap(px(t.space.s2))
            .when(!disabled, |this| this.cursor_pointer())
            .when(disabled, keep_presses)
            .when_some(on_change, |this, on_change| {
                this.on_change(move |state, _, window, cx| {
                    on_change(&(state == CheckboxState::Checked), window, cx);
                })
            })
            .child(indicator(
                self.size,
                state,
                disabled,
                self.loading,
                disabled.then(|| Fade::new(0.5, cx)),
                Some(&focus),
                group,
                cx,
            ))
            .children(label);
        // Astryx's disabled-reason tooltip. Its row spans the field, but only
        // the box and label take presses, which this row hugs.
        let row = match self.disabled_message.filter(|_| disabled) {
            Some(message) => {
                Tooltip::new(ElementId::from((self.id.clone(), "disabled-message")), row)
                    .content(message)
                    .trigger_style(StyleRefinement::default().flex_col().min_w_0())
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
                t.space.s1,
                cx,
            ))
        });
        let entry = StatusEntry::new(&self.id, status.is_some(), window, cx);
        div()
            .flex()
            .flex_col()
            .when_some(self.width, |this, width| this.w(width))
            .child(div().flex().child(row))
            .children(status.map(|status| entry.play(status)))
            .children(said)
    }
}

/// Astryx's `CheckboxIndicator`: the box, its check or dash (or a spinner
/// while `loading`), the ring while `focus` shows one, and the press layer
/// while `group` is pressed. `fade` is the opacity of the control it sits in,
/// if that is faded.
pub(crate) fn indicator(
    size: ControlSize,
    state: CheckboxState,
    disabled: bool,
    loading: bool,
    fade: Option<Fade>,
    focus: Option<&ControlFocus>,
    group: SharedString,
    cx: &App,
) -> Div {
    indicator_pressed_by(
        size,
        state,
        disabled,
        loading,
        fade,
        focus,
        group.clone(),
        group,
        cx,
    )
}

/// The [`indicator`] of a checkbox that hovers with `group` but shows a
/// press of the wider `press_group` (a `CheckboxListItem`'s row).
pub(crate) fn indicator_pressed_by(
    size: ControlSize,
    state: CheckboxState,
    disabled: bool,
    loading: bool,
    fade: Option<Fade>,
    focus: Option<&ControlFocus>,
    group: SharedString,
    press_group: SharedString,
    cx: &App,
) -> Div {
    let t = cx.tokens();
    let c = &t.color;
    // Box and mark sizes from Astryx's `CheckboxIndicator.tsx`.
    let (side, check) = match size {
        ControlSize::Sm => (20.0, 12.0),
        ControlSize::Md => (24.0, 14.0),
    };
    let filled = state != CheckboxState::Unchecked;
    let colors = IndicatorColors::new(filled, disabled, c);
    let mark = fade
        .map_or(c.on_accent, |fade| fade.color(c.on_accent))
        .hsla();
    // The spinner takes the box's text color (`shade="inherit"`): the
    // accent on an empty box, the on-accent color on a filled one.
    let spinner = loading.then(|| {
        let arc = if filled { c.on_accent } else { c.accent };
        let track = arc.with_alpha_factor(SpinnerShade::Inherit.track_opacity());
        let (arc, track) = match fade {
            Some(fade) => (
                fade.over(arc, colors.fill()),
                fade.over(track, colors.fill()),
            ),
            None => (arc, track),
        };
        Spinner::new("spinner")
            .size(SpinnerSize::Sm)
            .shade(SpinnerShade::Inherit)
            .announced()
            .paint(arc.hsla(), track.hsla())
    });
    let border_width = t.size.border_width;
    with_press_overlay(
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(side))
            .rounded(px(t.radius.inner))
            .border(px(border_width))
            .map(|this| colors.paint(this, fade, t.radius.inner, border_width, group.clone()))
            .map(|this| match (spinner, state) {
                (Some(spinner), _) => this.child(spinner),
                (None, CheckboxState::Checked) => this.child(checkmark(check, mark)),
                (None, CheckboxState::Indeterminate) => this.child(
                    div()
                        .w(px(side / 2.0))
                        .h(px(2.0))
                        .rounded(px(t.radius.full))
                        .bg(mark),
                ),
                (None, CheckboxState::Unchecked) => this,
            })
            .children(focus.and_then(|focus| {
                focus.ring(&t, t.focus.outline_color, t.radius.inner, border_width)
            })),
        disabled,
        press_group,
        c.overlay_pressed,
        t.radius.inner,
    )
}
/// Astryx's check: `M8.5 2.5L4 7.5L1.5 5` stroked 1.5 wide with round caps
/// and joins on a 10 × 10 view box, drawn `side` pixels square.
fn checkmark(side: f32, color: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, (), window, _| {
            let scale = side / 10.0;
            let at = |x: f32, y: f32| {
                point(
                    bounds.origin.x + px(x * scale),
                    bounds.origin.y + px(y * scale),
                )
            };
            let mut path =
                PathBuilder::stroke(px(1.5 * scale)).with_style(PathStyle::Stroke(StrokeOptions {
                    line_width: 1.5 * scale,
                    line_cap: LineCap::Round,
                    line_join: LineJoin::Round,
                    ..StrokeOptions::default()
                }));
            path.move_to(at(8.5, 2.5));
            path.line_to(at(4.0, 7.5));
            path.line_to(at(1.5, 5.0));
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
        },
    )
    .flex_none()
    .size(px(side))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checkbox_builder() {
        let checkbox = Checkbox::new("terms", "Accept")
            .checked(true)
            .indeterminate(true)
            .disabled(true)
            .size(ControlSize::Sm)
            .label_hidden(true)
            .on_change(|_, _, _| {})
            .description("Read them first")
            .label_icon_named("search")
            .optional(true)
            .required(true)
            .status(InputStatus::error("Required"))
            .disabled_message("Already accepted")
            .loading(true)
            .read_only(true)
            .width(px(320.0))
            .on_focus(|_, _, _| {})
            .on_blur(|_, _, _| {});
        assert!(checkbox.checked && checkbox.indeterminate);
        assert!(checkbox.disabled && checkbox.label_hidden);
        assert_eq!(checkbox.size, ControlSize::Sm);
        assert!(checkbox.on_change.is_some());
        assert_eq!(checkbox.description.as_deref(), Some("Read them first"));
        assert_eq!(checkbox.label_glyph, Some(Glyph::Search));
        assert!(checkbox.optional && checkbox.required);
        assert!(checkbox.loading && checkbox.read_only);
        assert_eq!(checkbox.status, Some(InputStatus::error("Required")));
        assert_eq!(
            checkbox.disabled_message.as_deref(),
            Some("Already accepted")
        );
        assert_eq!(checkbox.width, Some(px(320.0).into()));
        assert!(checkbox.on_focus.is_some() && checkbox.on_blur.is_some());
    }
}
