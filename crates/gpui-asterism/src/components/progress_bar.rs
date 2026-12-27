use asterism_tokens::{Color, Component, Property};
use std::{rc::Rc, sync::Arc, time::Duration};

use gpui::{
    App, ElementId, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    Refineable as _, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Window,
    base::motion::{self, Transition},
    ease_in_out,
    prelude::FluentBuilder as _,
    px, relative,
};

use crate::mirror::div;

use super::wrapped_text::wrapped_text;
use crate::{
    AsterismStyled as _,
    components::{
        AstryxValue as _, Tooltip, astryx_values,
        endless::{Endless, FADE_STEP},
        focus::ControlFocus,
    },
    fade::{Fade, shown},
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _},
};

/// The track's height, from Astryx's `ProgressBar.tsx`.
const TRACK_HEIGHT: f32 = 8.0;
/// The indeterminate fill's share of the track and its loop, from
/// `ProgressBar.tsx`.
const INDETERMINATE_WIDTH: f32 = 0.4;
const INDETERMINATE_LOOP: Duration = Duration::from_millis(1500);
/// The reduced-motion pulse: each way's duration and lowest opacity, from
/// Astryx's progress motion table (`motion/uikit/progressBar.ts`).
const PULSE: Duration = Duration::from_millis(2000);
const PULSE_FLOOR: f32 = 0.84;
/// A mark's size: the defaults of `--_progressbar-mark-width` and
/// `--_progressbar-mark-height` in Astryx's `ProgressBar.tsx`.
const MARK_WIDTH: f32 = 2.0;
const MARK_HEIGHT: f32 = 8.0;

type FormatValue = Rc<dyn Fn(f32, f32) -> SharedString>;

/// The fill color of a [`ProgressBar`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ProgressBarVariant {
    #[default]
    Accent,
    Success,
    Warning,
    Error,
    Neutral,
}

astryx_values!(ProgressBarVariant { Accent => "accent", Success => "success", Warning => "warning", Error => "error", Neutral => "neutral" });

/// An Astryx progress bar: a label, an optional value label, and a track
/// filled to `value` out of `max`, or an animated fill when the amount is
/// unknown.
///
/// It fills the width of its container; set a width with [`Styled`].
///
/// [`mark`](Self::mark) adds target marks on the track, each named by a
/// label that a tooltip shows on hover and keyboard focus.
///
/// ```no_run
/// # use gpui_asterism::*;
/// ProgressBar::new("upload", "Uploading").value(40.0).value_label(true);
/// ```
#[derive(IntoElement)]
pub struct ProgressBar {
    id: ElementId,
    label: SharedString,
    label_hidden: bool,
    value: f32,
    max: f32,
    value_label: bool,
    format_value: Option<FormatValue>,
    variant: ProgressBarVariant,
    indeterminate: bool,
    disabled: bool,
    marks: Vec<(f32, SharedString)>,
    style: StyleRefinement,
}

impl ProgressBar {
    /// A progress bar; `label` is shown above it and names it. `id` keys the
    /// indeterminate animation.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            label_hidden: false,
            value: 0.0,
            max: 100.0,
            value_label: false,
            format_value: None,
            variant: ProgressBarVariant::default(),
            indeterminate: false,
            disabled: false,
            marks: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// The current value, from 0 to [`ProgressBar::max`].
    #[must_use]
    pub fn value(mut self, value: f32) -> Self {
        self.value = value;
        self
    }

    /// The value of a full bar; 100 by default.
    #[must_use]
    pub fn max(mut self, max: f32) -> Self {
        self.max = max;
        self
    }

    /// Show the value next to the label, as a rounded percentage unless
    /// [`ProgressBar::format_value_label`] says otherwise.
    #[must_use]
    pub fn value_label(mut self, shown: bool) -> Self {
        self.value_label = shown;
        self
    }

    /// Formats the value label from the value and the maximum.
    #[must_use]
    pub fn format_value_label(
        mut self,
        format: impl Fn(f32, f32) -> SharedString + 'static,
    ) -> Self {
        self.format_value = Some(Rc::new(format));
        self
    }

    #[must_use]
    pub fn variant(mut self, variant: ProgressBarVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Animate the fill for progress of unknown amount; the value and value
    /// label are ignored. Under reduced motion the fill pulses in place.
    #[must_use]
    pub fn indeterminate(mut self, indeterminate: bool) -> Self {
        self.indeterminate = indeterminate;
        self
    }

    /// Dim the bar, for a canceled or inactive operation.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Add a target mark, such as a goal, at `value` on the same scale as
    /// [`ProgressBar::value`]; a value off the track sits at its nearest end
    /// and one that is not a finite number is left out. `label` names the
    /// mark for assistive technology and shows in a tooltip while the mark
    /// is hovered or has keyboard focus (it takes Tab focus).
    ///
    /// A mark inside the fill takes a color that reads on it, one on the
    /// bare track the primary text color (secondary when disabled); marks
    /// do not dim with a disabled bar. An indeterminate bar draws none.
    #[must_use]
    pub fn mark(mut self, value: f32, label: impl Into<SharedString>) -> Self {
        self.marks.push((value, label.into()));
        self
    }

    /// Keep the label as the accessible name without drawing it.
    #[must_use]
    pub fn label_hidden(mut self, hidden: bool) -> Self {
        self.label_hidden = hidden;
        self
    }

    /// The filled share of the track, from 0 to 1. A value or maximum that
    /// is not a finite number counts as no progress.
    fn share(&self) -> (f32, f32) {
        let max = if self.max.is_finite() { self.max } else { 0.0 };
        let value = if self.value.is_finite() {
            self.value.clamp(0.0, max.max(0.0))
        } else {
            0.0
        };
        let share = if max > 0.0 { value / max } else { 0.0 };
        (value, share)
    }

    /// The marks drawn: each one's share of the track and label.
    fn mark_shares(&self) -> Vec<(f32, SharedString)> {
        if self.indeterminate {
            return Vec::new();
        }
        let max = if self.max.is_finite() { self.max } else { 0.0 };
        self.marks
            .iter()
            .filter(|(value, _)| value.is_finite())
            .map(|(value, label)| {
                let share = if max > 0.0 {
                    value.max(0.0).min(max) / max
                } else {
                    0.0
                };
                (share, label.clone())
            })
            .collect()
    }
}

impl Styled for ProgressBar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for ProgressBar {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let marks: Vec<_> = self
            .mark_shares()
            .into_iter()
            .enumerate()
            .map(|(i, (share, label))| {
                let id =
                    ElementId::NamedChild(Arc::new(self.id.clone()), format!("mark-{i}").into());
                let focus = ControlFocus::new(&id, false, window, cx);
                (id, share, label, focus)
            })
            .collect();
        // A new value slides the fill there, as Astryx's transform
        // transition does; under reduced motion it lands at once.
        let sliding = (!self.indeterminate).then(|| {
            let motion = &cx.tokens().motion;
            let (duration, ease) = (motion.duration.medium, motion.ease.standard);
            motion::transition(
                (self.id.clone(), "fill"),
                self.share().1,
                Transition::new(duration).ease(move |p| ease.ease(p)),
                window,
                cx,
            )
        });
        let base = cx.tokens();
        let variant = self.variant.astryx_name();
        // A theme can scope tokens to the whole bar (neutral's track color).
        let t = scoped_tokens(&base, Component::ProgressBar, &[("variant", variant)], cx)
            .unwrap_or_else(|| base.clone());
        let c = &t.color;
        let (value, share) = self.share();
        let show_value = self.value_label && !self.indeterminate;
        let said_value: SharedString = match &self.format_value {
            Some(format) => format(value, self.max),
            None => format!("{}%", (share * 100.0).round()).into(),
        };
        let value_text = show_value.then(|| said_value.clone());

        let fill_variant = if self.disabled { "disabled" } else { variant };
        let fill = match self.variant {
            _ if self.disabled => c.text_secondary,
            ProgressBarVariant::Accent => c.accent,
            ProgressBarVariant::Success => c.text_success,
            ProgressBarVariant::Warning => c.text_warning,
            ProgressBarVariant::Error => c.text_error,
            ProgressBarVariant::Neutral => c.text_secondary,
        };
        let fill = t
            .component(Component::ProgressBarFill, &[("variant", fill_variant)])
            .color(Property::BackgroundColor, fill)
            .unwrap_or(fill);
        let track = t
            .component(Component::ProgressBarTrack, &[])
            .color(Property::BackgroundColor, c.background_muted)
            .unwrap_or(c.background_muted);
        let (label_color, value_color) = if self.disabled {
            (c.text_disabled, c.text_disabled)
        } else {
            (c.text_primary, c.text_secondary)
        };
        // What a mark sits on picks its color. One at the fill's leading
        // edge counts as on the fill, except at no progress.
        let mark_color = |on_fill: bool| {
            let (placement, color) = match (on_fill, self.variant) {
                (true, ProgressBarVariant::Accent) if !self.disabled => ("fill", c.on_accent),
                (true, _) => ("fill", c.background_surface),
                (false, _) if self.disabled => ("track", c.text_secondary),
                (false, _) => ("track", c.text_primary),
            };
            t.component(
                Component::ProgressBarMark,
                &[("variant", fill_variant), ("placement", placement)],
            )
            .color(Property::BackgroundColor, color)
            .unwrap_or(color)
        };
        let marks = marks.into_iter().map(|(id, at, label, focus)| {
            let color = mark_color(share > 0.0 && at <= share);
            let mark = div()
                .id(id.clone())
                .role(Role::Image)
                .aria_label(label.clone())
                .track_focus(&focus.handle.clone().tab_index(0).tab_stop(true))
                .w(px(MARK_WIDTH))
                .h(px(MARK_HEIGHT))
                .bg(color.hsla())
                .children(focus.ring(&t, t.focus.outline_color, 0.0, 0.0));
            // Centered on its value and on the track, as Astryx's
            // `translate(-50%, -50%)`.
            div().absolute().top_0().left(relative(at)).child(
                div()
                    .absolute()
                    .left(px(-MARK_WIDTH / 2.0))
                    .top(px((TRACK_HEIGHT - MARK_HEIGHT) / 2.0))
                    .child(
                        Tooltip::new(ElementId::NamedChild(Arc::new(id), "tooltip".into()), mark)
                            .content(label),
                    ),
            )
        });
        let reduce_motion = cx.reduce_motion();
        let busy = self.indeterminate.then(|| {
            let busy = Endless::new((self.id.clone(), "busy"), window, cx);
            (busy.elapsed(cx), busy)
        });
        let body = cx.theme().body_font();
        let style = self.style;

        // Astryx dims the track and fill together; GPUI paints what that shows.
        let fade = self.disabled.then(|| Fade::new(0.5, cx));
        let fill = shown(fade, fill, track);
        let track = shown(fade, track, Color::rgba(0));
        let fill_bar = div().h_full().rounded(px(t.radius.full)).bg(fill.hsla());
        let fill_bar = if let Some((elapsed, _)) = &busy {
            let part = |of: Duration| (elapsed.as_secs_f32() / of.as_secs_f32()).fract();
            if reduce_motion {
                // There and back: one pass each way.
                let part = part(PULSE * 2) * 2.0;
                let there = if part < 1.0 { part } else { 2.0 - part };
                let there = t.motion.ease.r#move.ease(there);
                fill_bar.w_full().opacity(1.0 - (1.0 - PULSE_FLOOR) * there)
            } else {
                // Slides from one fill width before the track to one and a
                // half after it, as Astryx's `translateX(-100%)` to
                // `translateX(250%)`.
                let slid = ease_in_out(part(INDETERMINATE_LOOP));
                fill_bar
                    .absolute()
                    .top_0()
                    .w(relative(INDETERMINATE_WIDTH))
                    .left(relative(INDETERMINATE_WIDTH * (3.5 * slid - 1.0)))
            }
        } else {
            fill_bar.w(relative(sliding.unwrap_or(share)))
        };

        scope(
            (!Rc::ptr_eq(&t, &base)).then(|| t.clone()),
            div()
                .flex()
                .flex_col()
                .w_full()
                .min_w(px(48.0))
                .gap(px(t.space.s1))
                .font_stack(body)
                .when(!self.label_hidden || show_value, |this| {
                    this.child(
                        div()
                            .flex()
                            .justify_between()
                            // Astryx lines up the baselines of the first
                            // lines, which are as high as each other; the
                            // baseline of a GPUI text is its last line's.
                            .items_start()
                            .type_style(&t.text.body)
                            .when(!self.label_hidden, |this| {
                                this.child(
                                    div()
                                        .font_weight(FontWeight(t.font.weight.medium))
                                        .text_color(label_color.hsla())
                                        .child(wrapped_text(self.label.clone())),
                                )
                            })
                            .when_some(value_text, |this, text| {
                                this.child(
                                    div()
                                        // GPUI rounds a text element's width
                                        // up; aligning the text inside a box
                                        // that grows keeps it on the edge.
                                        .when(!self.label_hidden, |this| this.flex_1().text_right())
                                        .font_weight(FontWeight(t.font.weight.normal))
                                        .text_color(value_color.hsla())
                                        .child(wrapped_text(text)),
                                )
                            }),
                    )
                })
                .child(
                    // Marks sit outside the clipped track, so a tall one
                    // could overhang it.
                    div()
                        .relative()
                        .w_full()
                        .child(
                            div()
                                .id(self.id)
                                .role(Role::ProgressIndicator)
                                .aria_label(self.label)
                                .when(!self.indeterminate, |this| {
                                    this.aria_value(said_value)
                                        .aria_numeric_value(f64::from(value))
                                        .aria_min_numeric_value(0.0)
                                        .aria_max_numeric_value(f64::from(self.max))
                                })
                                .relative()
                                .w_full()
                                .h(px(TRACK_HEIGHT))
                                .rounded(px(t.radius.full))
                                .overflow_hidden()
                                .bg(track.hsla())
                                .when(self.indeterminate || share > 0.0, |this| {
                                    this.child(fill_bar)
                                })
                                .when_some(busy, |this, (elapsed, busy)| {
                                    if reduce_motion {
                                        this.child(busy.next_at(elapsed + FADE_STEP))
                                    } else {
                                        this.child(Endless::next_frame())
                                    }
                                }),
                        )
                        .children(marks),
                )
                .map(|mut this| {
                    this.style().refine(&style);
                    this
                }),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_bar_builder() {
        let bar = ProgressBar::new("upload", "Upload")
            .value(3.0)
            .max(4.0)
            .value_label(true)
            .format_value_label(|v, m| format!("{v} of {m}").into())
            .variant(ProgressBarVariant::Success)
            .indeterminate(true)
            .disabled(true)
            .label_hidden(true)
            .mark(2.0, "Goal");
        assert_eq!(bar.share(), (3.0, 0.75));
        assert_eq!(bar.marks, [(2.0, SharedString::from("Goal"))]);
        assert!(bar.mark_shares().is_empty(), "no marks while indeterminate");
        assert!(bar.value_label && bar.indeterminate && bar.disabled && bar.label_hidden);
        assert_eq!(bar.variant, ProgressBarVariant::Success);
        assert_eq!(
            bar.format_value.as_ref().map(|f| f(3.0, 4.0)),
            Some("3 of 4".into())
        );
    }

    #[test]
    fn progress_bar_clamps_its_share() {
        let share = |value, max| ProgressBar::new("p", "P").value(value).max(max).share().1;
        assert_eq!(share(150.0, 100.0), 1.0);
        assert_eq!(share(-5.0, 100.0), 0.0);
        assert_eq!(share(5.0, 0.0), 0.0);
        assert_eq!(share(f32::NAN, 100.0), 0.0);
        assert_eq!(share(5.0, f32::INFINITY), 0.0);
    }

    #[test]
    fn progress_bar_places_marks_on_the_track() {
        let bar = ProgressBar::new("p", "P")
            .max(200.0)
            .mark(50.0, "Quarter")
            .mark(-10.0, "Before")
            .mark(500.0, "After")
            .mark(f32::NAN, "Nowhere");
        let shares: Vec<_> = bar.mark_shares().into_iter().map(|(s, _)| s).collect();
        assert_eq!(shares, [0.25, 0.0, 1.0]);
        let unscaled = ProgressBar::new("p", "P").max(0.0).mark(5.0, "M");
        assert_eq!(unscaled.mark_shares()[0].0, 0.0);
    }
}
