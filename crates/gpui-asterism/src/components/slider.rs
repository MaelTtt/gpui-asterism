use std::{cell::RefCell, rc::Rc};

use gpui::{
    AccessibleAction, Along as _, App, AppContext as _, Axis, Context, DispatchPhase, ElementId,
    Empty, Entity, FocusHandle, InteractiveElement as _, IntoElement, KeyDownEvent, Length,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Orientation, ParentElement as _,
    Pixels, Point, Render, RenderOnce, Role, SharedString, Stateful,
    StatefulInteractiveElement as _, StyleRefinement, Styled as _, Subscription, Window,
    accesskit::ActionData,
    base::{
        AxisExt as _, LayoutDirection, SliderIndicator, SliderTrack, TestSupportExt as _,
        slider::{SliderEvent, SliderState},
    },
    canvas,
    prelude::FluentBuilder as _,
    px, relative,
};

use crate::mirror::{Div, div, mirrored};

pub use gpui::base::slider::SliderValue;

use super::{
    InputStatus, PopoverPlacement, Tooltip, astryx_values,
    field::{Field, Optionality, described_by},
    focus::ControlFocus,
    one_stop::OWN_ARROWS,
    wrapped_text::wrapped_text,
};
use crate::{
    AsterismStyled as _,
    aria::{Aria as _, ControlStates},
    fade::{Fade, shown},
    i18n::{MessageArg, translate},
    theme::{ActiveTheme as _, ColorExt as _},
};

// Geometry constants from Astryx's `Slider.tsx`.
const TRACK_SIZE: f32 = 4.0;
const THUMB_SIZE: f32 = 20.0;
const THUMB_INSET: f32 = THUMB_SIZE / 2.0;
const MARK_THICKNESS: f32 = 2.0;
const MARK_LENGTH: f32 = 8.0;
/// Distance from the control's midline to the top of a horizontal mark label
/// (`THUMB_SIZE / 2 + 4` in `Slider.tsx`).
const MARK_LABEL_OFFSET: f32 = THUMB_SIZE / 2.0 + 4.0;
/// Intrinsic height of a vertical slider track (`trackContainerVertical` in `Slider.tsx`).
const VERTICAL_TRACK_HEIGHT: f32 = 160.0;
/// Steps PageUp / PageDown move a range thumb (matches `gpui-base` and Astryx).
const PAGE_STEPS: f32 = 10.0;

type ChangeHandler = Rc<dyn Fn(&SliderValue, &mut Window, &mut App)>;
type FormatValue = Rc<dyn Fn(f32) -> SharedString>;

/// How a [`Slider`] displays its current value (`valueDisplay` in Astryx).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SliderValueDisplay {
    /// Show the formatted value in a tooltip over the active thumb on hover,
    /// keyboard focus, or drag.
    #[default]
    Tooltip,
    /// Show the formatted value as text beside the track.
    Text,
    /// Hide the value display (still exposed to assistive technology).
    None,
}

astryx_values!(SliderValueDisplay {
    Tooltip => "tooltip",
    Text => "text",
    None => "none",
});

/// A tick mark along a [`Slider`] track with an optional label.
#[derive(Clone, Debug, PartialEq)]
pub struct SliderMark {
    /// Numeric value at which the mark sits along `[min, max]`.
    pub value: f32,
    /// Optional label displayed below (horizontal) or beside (vertical) the mark.
    pub label: Option<SharedString>,
}

impl SliderMark {
    /// A tick mark at `value` without a label.
    pub fn new(value: f32) -> Self {
        Self { value, label: None }
    }

    /// Text displayed next to the mark.
    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
}

/// An Astryx slider: single-value or two-thumb range selection along a track,
/// wrapped in field chrome (label, optional description, detached status).
///
/// Controlled: `on_change` reports each value update during dragging or
/// keyboard stepping, and `on_change_end` reports the final value on pointer
/// release or keyboard step. Store the value and pass it back through
/// [`Slider::value`] on the next render.
///
/// ```no_run
/// # use gpui_asterism::*;
/// Slider::new("volume", "Volume")
///     .value(40.0)
///     .step(5.0)
///     .on_change(|value, _, _| println!("{value:?}"));
/// // Two values make it a range.
/// Slider::new("price", "Price").value((20.0, 80.0));
/// ```
#[derive(IntoElement)]
pub struct Slider {
    id: ElementId,
    label: SharedString,
    value: SliderValue,
    min: f32,
    max: f32,
    step: f32,
    orientation: Axis,
    value_display: SliderValueDisplay,
    format_value: Option<FormatValue>,
    marks: Vec<SliderMark>,
    min_steps_between_thumbs: u32,
    disabled: bool,
    disabled_message: Option<SharedString>,
    description: Option<SharedString>,
    label_tooltip: Option<SharedString>,
    label_hidden: bool,
    optional: bool,
    required: bool,
    status: Option<InputStatus>,
    width: Option<Length>,
    on_change: Option<ChangeHandler>,
    on_change_end: Option<ChangeHandler>,
}

impl Slider {
    /// A horizontal single-thumb slider over `0..=100` (step `1`, value `0`).
    /// `label` is shown above it (unless [`label_hidden`](Self::label_hidden))
    /// and names it for assistive technology.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            value: SliderValue::Single(0.0),
            min: 0.0,
            max: 100.0,
            step: 1.0,
            orientation: Axis::Horizontal,
            value_display: SliderValueDisplay::default(),
            format_value: None,
            marks: Vec::new(),
            min_steps_between_thumbs: 0,
            disabled: false,
            disabled_message: None,
            description: None,
            label_tooltip: None,
            label_hidden: false,
            optional: false,
            required: false,
            status: None,
            width: None,
            on_change: None,
            on_change_end: None,
        }
    }

    /// Current value: pass an `f32` for single-thumb mode, or `(f32, f32)` /
    /// `Range<f32>` / `SliderValue::Range(start, end)` for range mode.
    #[must_use]
    pub fn value(mut self, value: impl Into<SliderValue>) -> Self {
        self.value = value.into();
        self
    }

    /// Minimum value (`0.0` by default).
    #[must_use]
    pub fn min(mut self, min: f32) -> Self {
        self.min = min;
        self
    }

    /// Maximum value (`100.0` by default).
    #[must_use]
    pub fn max(mut self, max: f32) -> Self {
        self.max = max;
        self
    }

    /// Step increment (`1.0` by default).
    #[must_use]
    pub fn step(mut self, step: f32) -> Self {
        self.step = step;
        self
    }

    /// Orientation along which the track runs (`Axis::Horizontal` by default).
    #[must_use]
    pub fn orientation(mut self, orientation: Axis) -> Self {
        self.orientation = orientation;
        self
    }

    /// Lay the slider horizontally (the default).
    #[must_use]
    pub fn horizontal(mut self) -> Self {
        self.orientation = Axis::Horizontal;
        self
    }

    /// Lay the slider vertically, growing upward from `min` at the bottom.
    #[must_use]
    pub fn vertical(mut self) -> Self {
        self.orientation = Axis::Vertical;
        self
    }

    /// How the current value is shown (`Tooltip` by default).
    #[must_use]
    pub fn value_display(mut self, display: SliderValueDisplay) -> Self {
        self.value_display = display;
        self
    }

    /// Formats numeric values for the value tooltip, text readout, and
    /// accessibility value text.
    #[must_use]
    pub fn format_value(mut self, format: impl Fn(f32) -> SharedString + 'static) -> Self {
        self.format_value = Some(Rc::new(format));
        self
    }

    /// Tick marks shown along the track.
    #[must_use]
    pub fn marks(mut self, marks: impl IntoIterator<Item = SliderMark>) -> Self {
        self.marks = marks.into_iter().collect();
        self
    }

    /// Minimum number of steps kept between the two thumbs in range mode
    /// (`0` by default).
    #[must_use]
    pub fn min_steps_between_thumbs(mut self, steps: u32) -> Self {
        self.min_steps_between_thumbs = steps;
        self
    }

    /// Dim the slider and refuse pointer and keyboard adjustments.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Explains why the slider is disabled. Shown in a tooltip on hover or
    /// keyboard focus when [`disabled`](Self::disabled) is set.
    #[must_use]
    pub fn disabled_message(mut self, message: impl Into<SharedString>) -> Self {
        self.disabled_message = Some(message.into());
        self
    }

    /// Supporting text between the label and the slider.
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

    /// Hide the visible label while keeping it as the accessible name.
    #[must_use]
    pub fn label_hidden(mut self, hidden: bool) -> Self {
        self.label_hidden = hidden;
        self
    }

    /// Mark the field optional. Takes precedence over [`required`](Self::required).
    #[must_use]
    pub fn optional(mut self, optional: bool) -> Self {
        self.optional = optional;
        self
    }

    /// Mark the field required.
    #[must_use]
    pub fn required(mut self, required: bool) -> Self {
        self.required = required;
        self
    }

    /// Validation status shown below the slider (`detached` style).
    #[must_use]
    pub fn status(mut self, status: InputStatus) -> Self {
        self.status = Some(status);
        self
    }

    /// Width of the whole field (label, control, and status together).
    #[must_use]
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = Some(width.into());
        self
    }

    /// Called whenever the value changes during dragging, clicking, or
    /// keyboard stepping.
    #[must_use]
    pub fn on_change(
        mut self,
        handler: impl Fn(&SliderValue, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Called once when a pointer drag/click ends, or after a keyboard step.
    #[must_use]
    pub fn on_change_end(
        mut self,
        handler: impl Fn(&SliderValue, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change_end = Some(Rc::new(handler));
        self
    }
}

/// Callbacks and constraint config refreshed on each render so subscriptions on
/// the underlying [`SliderState`] always call the latest closures.
struct SliderCallbacks {
    on_change: Option<ChangeHandler>,
    on_change_end: Option<ChangeHandler>,
    min: f32,
    max: f32,
    step: f32,
    min_steps_between_thumbs: u32,
    last_value: SliderValue,
    axis: Axis,
    disabled: bool,
    /// The thumbs' focus handles, the lower one first.
    thumbs: Vec<FocusHandle>,
}

impl SliderCallbacks {
    fn is_stepped(&self) -> bool {
        self.step > 0.0 && self.step.is_finite()
    }

    /// The step of an arrow key: a hundredth of the range without a step.
    fn key_step(&self) -> f32 {
        if self.is_stepped() {
            self.step
        } else {
            (self.max - self.min) / 100.0
        }
    }

    fn min_gap(&self) -> f32 {
        if self.is_stepped() {
            self.min_steps_between_thumbs as f32 * self.step
        } else {
            0.0
        }
    }

    /// `value` on the step grid counted from `min`. The ends stay ends when
    /// the grid does not land on them.
    fn snap(&self, value: f32) -> f32 {
        let value = value.clamp(self.min, self.max);
        if !self.is_stepped() || value == self.min || value == self.max {
            return value;
        }
        let snapped = self.min + ((value - self.min) / self.step).round() * self.step;
        self.rounded(snapped).min(self.max)
    }

    /// Without the error binary fractions add up to on a decimal step.
    fn rounded(&self, value: f32) -> f32 {
        if self.is_stepped() {
            let precision = decimal_precision(self.min).max(decimal_precision(self.step));
            round_precision(value, precision)
        } else {
            value
        }
    }

    /// `values` with `thumb` moved to `value`, or as near as the other thumb
    /// lets it.
    fn moved(&self, values: SliderValue, thumb: usize, value: f32) -> SliderValue {
        let value = self.snap(value);
        let gap = self.min_gap();
        let kept = |value: f32| self.rounded(value).clamp(self.min, self.max);
        match values {
            SliderValue::Single(_) => SliderValue::Single(value),
            SliderValue::Range(_, end) if thumb == 0 => {
                let start = if value > end - gap {
                    kept(end - gap)
                } else {
                    value
                };
                SliderValue::Range(start, end)
            }
            SliderValue::Range(start, _) => {
                let end = if value < start + gap {
                    kept(start + gap)
                } else {
                    value
                };
                SliderValue::Range(start, end)
            }
        }
    }

    /// Applies `min_steps_between_thumbs` and clean step rounding to `next`
    /// relative to `last_value`.
    fn constrain(&self, next: SliderValue) -> SliderValue {
        let last = self.last_value;
        match next {
            SliderValue::Single(value) => self.moved(last, 0, value),
            SliderValue::Range(start, end) => {
                let start_moved = (start - last.start()).abs() > (end - last.end()).abs();
                let (thumb, value) = if start_moved { (0, start) } else { (1, end) };
                self.moved(next, thumb, value)
            }
        }
    }
}

/// What a press landed on, other than the bare track.
#[derive(Clone, Copy)]
enum Target {
    Thumb(usize),
    /// A mark or its label, which stands for the mark's value wherever it is
    /// pressed.
    Mark(f32),
}

/// A press that moves a thumb until it is let go.
#[derive(Clone, Copy)]
struct Press {
    thumb: usize,
    /// How far along the track the pointer holds the thumb from its center.
    grab: f32,
    /// The pointer's value where the press began, until it leaves it.
    waits_at: Option<f32>,
    /// Whether the press began on two thumbs at one value. The first movement
    /// picks the thumb that can go that way, and passing the other thumb
    /// hands the drag to it.
    shared: bool,
}

/// Persistent per-slider state bridging controlled props to `gpui-base`'s
/// `SliderState` entity, which records the track's bounds and follows touch.
struct SliderHost {
    state: Entity<SliderState>,
    callbacks: Rc<RefCell<SliderCallbacks>>,
    press: Option<Press>,
    focus_tip_dismissed: Option<usize>,
    _sub: Subscription,
}

impl SliderHost {
    /// How far `position` is from the track's minimum end.
    fn along(&self, position: Point<Pixels>, cx: &App) -> f32 {
        let bounds = self.state.read(cx).bounds();
        f32::from(if self.callbacks.borrow().axis.is_vertical() {
            bounds.bottom() - position.y
        } else if LayoutDirection::global(cx).is_rtl() {
            bounds.right() - position.x
        } else {
            position.x - bounds.left()
        })
    }

    fn length(&self, cx: &App) -> f32 {
        let size = self.state.read(cx).bounds().size;
        f32::from(size.along(self.callbacks.borrow().axis))
    }

    fn value_at(&self, along: f32, cx: &App) -> f32 {
        let length = self.length(cx);
        let cb = self.callbacks.borrow();
        if length <= 0.0 {
            return cb.min;
        }
        cb.snap(cb.min + (along / length).clamp(0.0, 1.0) * (cb.max - cb.min))
    }

    /// Reports `next` if it changes the value, and whether it does.
    fn change(
        &mut self,
        next: SliderValue,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> bool {
        let current = self.state.read(cx).value();
        if next == current || next.start().is_nan() || next.end().is_nan() {
            return false;
        }
        self.state.update(cx, |s, cx| s.set_value(next, window, cx));
        let handler = {
            let mut cb = self.callbacks.borrow_mut();
            cb.last_value = next;
            cb.on_change.clone()
        };
        if let Some(handler) = handler {
            handler(&next, window, cx);
        }
        cx.notify();
        true
    }

    fn report_end(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        let value = self.state.read(cx).value();
        let handler = self.callbacks.borrow().on_change_end.clone();
        if let Some(handler) = handler {
            handler(&value, window, cx);
        }
    }

    /// Moves `thumb` by a key or an assistive technology: a whole gesture.
    fn step(&mut self, thumb: usize, to: f32, window: &mut Window, cx: &mut Context<'_, Self>) {
        let values = self.state.read(cx).value();
        let next = self.callbacks.borrow().moved(values, thumb, to);
        if self.change(next, window, cx) {
            self.report_end(window, cx);
        }
    }

    fn take_thumb(&mut self, thumb: usize, window: &mut Window, cx: &mut App) {
        if let Some(press) = &mut self.press {
            press.thumb = thumb;
        }
        let focus = self.callbacks.borrow().thumbs.get(thumb).cloned();
        if let Some(focus) = focus {
            focus.focus(window, cx);
        }
    }

    /// A press moves the nearest thumb to it, except on a thumb, which stays
    /// where it is until the pointer moves.
    fn press(
        &mut self,
        target: Option<Target>,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let values = self.state.read(cx).value();
        let (start, end) = (values.start(), values.end());
        let coincide = values.is_range() && start == end;
        let along = self.along(at, cx);
        let (thumb, grab, value) = match target {
            Some(Target::Thumb(thumb)) => {
                let value = if thumb == 0 { start } else { end };
                let center = {
                    let cb = self.callbacks.borrow();
                    fraction(value, cb.min, cb.max) * self.length(cx)
                };
                (thumb, along - center, None)
            }
            target => {
                let value = match target {
                    Some(Target::Mark(value)) => self.callbacks.borrow().snap(value),
                    _ => self.value_at(along, cx),
                };
                let upper = if coincide {
                    value >= start
                } else {
                    (value - start).abs() > (value - end).abs()
                };
                (usize::from(values.is_range() && upper), 0.0, Some(value))
            }
        };
        self.press = Some(Press {
            thumb,
            grab,
            waits_at: Some(self.value_at(along - grab, cx)),
            shared: coincide && value.is_none_or(|value| value == start),
        });
        self.take_thumb(thumb, window, cx);
        if let Some(value) = value {
            let next = self.callbacks.borrow().moved(values, thumb, value);
            self.change(next, window, cx);
        }
        cx.notify();
    }

    fn drag(&mut self, to: Point<Pixels>, window: &mut Window, cx: &mut Context<'_, Self>) {
        let Some(press) = self.press else { return };
        let value = self.value_at(self.along(to, cx) - press.grab, cx);
        let mut values = self.state.read(cx).value();
        let mut thumb = press.thumb;
        if let Some(from) = press.waits_at {
            if value == from {
                return;
            }
            if let Some(press) = &mut self.press {
                press.waits_at = None;
            }
            if press.shared {
                thumb = usize::from(value > from);
            }
        } else if press.shared {
            // The thumb it leaves ends against the other one.
            let (start, end) = (values.start(), values.end());
            if thumb == 0 && value > end {
                (thumb, values) = (1, SliderValue::Range(end, end));
            } else if thumb == 1 && value < start {
                (thumb, values) = (0, SliderValue::Range(start, start));
            }
        }
        if thumb != press.thumb {
            self.take_thumb(thumb, window, cx);
            cx.notify();
        }
        let next = self.callbacks.borrow().moved(values, thumb, value);
        self.change(next, window, cx);
    }

    fn let_go(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.press.take().is_some() {
            self.report_end(window, cx);
            cx.notify();
        }
    }

    fn new(
        min: f32,
        max: f32,
        step: f32,
        value: SliderValue,
        callbacks: SliderCallbacks,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let state = cx.new(|_| {
            SliderState::new()
                .min(min)
                .max(max)
                .step(step)
                .default_value(value)
        });
        let callbacks = Rc::new(RefCell::new(callbacks));
        let sub = Self::subscribe(&state, window, cx);
        Self {
            state,
            callbacks,
            press: None,
            focus_tip_dismissed: None,
            _sub: sub,
        }
    }

    fn subscribe(
        state: &Entity<SliderState>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Subscription {
        cx.subscribe_in(state, window, |host, state, event, window, cx| {
            let (constrained, handler) = match event {
                SliderEvent::Change(next) => {
                    let cb = host.callbacks.borrow();
                    let constrained = cb.constrain(*next);
                    let changes = constrained != cb.last_value;
                    (constrained, cb.on_change.clone().filter(|_| changes))
                }
                SliderEvent::Release(next) => {
                    let cb = host.callbacks.borrow();
                    let constrained = cb.constrain(*next);
                    (constrained, cb.on_change_end.clone())
                }
            };
            if constrained != state.read(cx).value() {
                state.update(cx, |s, cx| s.set_value(constrained, window, cx));
            }
            host.callbacks.borrow_mut().last_value = constrained;
            if let Some(handler) = handler {
                handler(&constrained, window, cx);
            }
            cx.notify();
        })
    }

    fn sync(
        &mut self,
        min: f32,
        max: f32,
        step: f32,
        value: SliderValue,
        callbacks: SliderCallbacks,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if callbacks.disabled {
            self.press = None;
        }
        *self.callbacks.borrow_mut() = callbacks;
        let current = self.state.read(cx);
        let bounds_changed = current.min_value() != min
            || current.max_value() != max
            || current.step_value() != step;
        if bounds_changed {
            let prev_bounds = current.bounds();
            let next_state = cx.new(|_| {
                let mut s = SliderState::new()
                    .min(min)
                    .max(max)
                    .step(step)
                    .default_value(value);
                s.set_bounds(prev_bounds);
                s
            });
            self._sub = Self::subscribe(&next_state, window, cx);
            self.state = next_state;
        } else if current.value() != value {
            self.state
                .update(cx, |s, cx| s.set_value(value, window, cx));
        }
    }

    fn set_focus_tip_dismissed(&mut self, thumb: Option<usize>, cx: &mut Context<'_, Self>) {
        if self.focus_tip_dismissed != thumb {
            self.focus_tip_dismissed = thumb;
            cx.notify();
        }
    }
}

impl RenderOnce for Slider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let min = self.min;
        let max = self.max.max(min);
        let step = self.step;
        let value = normalize_value(self.value, min, max);
        let is_range = value.is_range();
        let description = described_by([
            self.description.as_ref(),
            self.status.as_ref().and_then(InputStatus::message_text),
            Optionality::new(self.optional, self.required)
                .required_text(cx)
                .as_ref(),
            self.disabled_message.as_ref().filter(|_| self.disabled),
        ]);
        let is_horizontal = self.orientation.is_horizontal();
        let disabled = self.disabled;
        let states = ControlStates {
            disabled,
            invalid: self.status.as_ref().is_some_and(InputStatus::is_error),
            ..Default::default()
        };
        let shows_disabled_message = disabled && self.disabled_message.is_some();

        // Keep Tab focus on the thumb(s) even when disabled so keyboard users
        // can discover the slider (and read `disabled_message`, Astryx AST-085).
        let focus_start =
            ControlFocus::new(&(self.id.clone(), "thumb-0").into(), false, window, cx);
        let focus_end = is_range
            .then(|| ControlFocus::new(&(self.id.clone(), "thumb-1").into(), false, window, cx));

        let callbacks = SliderCallbacks {
            on_change: self.on_change,
            on_change_end: self.on_change_end,
            min,
            max,
            step,
            min_steps_between_thumbs: self.min_steps_between_thumbs,
            last_value: value,
            axis: self.orientation,
            disabled,
            thumbs: std::iter::once(&focus_start)
                .chain(&focus_end)
                .map(|focus| focus.handle.clone())
                .collect(),
        };
        let min_gap = callbacks.min_gap();
        let key_step = callbacks.key_step();
        let mut init_callbacks = Some(callbacks);
        let host = window.use_keyed_state((self.id.clone(), "host"), cx, |window, cx| {
            let cb = init_callbacks.take().expect("initialized once");
            SliderHost::new(min, max, step, value, cb, window, cx)
        });
        if let Some(cb) = init_callbacks {
            host.update(cx, |host, cx| {
                host.sync(min, max, step, value, cb, window, cx);
            });
        }

        let focused_thumb = if focus_start.visible {
            Some(0)
        } else if focus_end.as_ref().is_some_and(|f| f.visible) {
            Some(1)
        } else {
            None
        };
        if host.read(cx).focus_tip_dismissed.is_some()
            && host.read(cx).focus_tip_dismissed != focused_thumb
        {
            host.update(cx, |h, _| h.focus_tip_dismissed = None);
        }

        let (state, dragging_thumb, focus_tip_dismissed) = {
            let h = host.read(cx);
            let dragging = h.press.map(|press| press.thumb);
            (h.state.clone(), dragging, h.focus_tip_dismissed)
        };

        let t = cx.tokens();
        let c = &t.color;
        let fade = disabled.then(|| Fade::new(0.5, cx));

        let track_color = fade.map_or(c.track, |f| f.color(c.track));
        let fill_color = shown(fade, c.accent, c.track);
        let mark_unfilled_color = fade.map_or(c.track, |f| f.color(c.track));
        let mark_filled_color = fade.map_or(c.accent, |f| f.color(c.accent));
        let mark_label_color = fade.map_or(c.text_secondary, |f| f.color(c.text_secondary));

        let thumb_normal = if disabled {
            fade.map_or(c.background_muted, |f| f.color(c.background_muted))
        } else {
            c.accent
        };
        let thumb_hover = c.accent.mix(c.tint_hover, 0.15);
        let thumb_pressed = c.overlay_pressed.over(c.accent);
        let thumb_pressed_hover = c.overlay_pressed.over(thumb_hover);

        let (fill_start, fill_end) = match value {
            SliderValue::Single(v) => (0.0, fraction(v, min, max)),
            SliderValue::Range(s, e) => (fraction(s, min, max), fraction(e, min, max)),
        };

        let format_val = |v: f32| -> SharedString {
            match &self.format_value {
                Some(f) => f(v),
                None => format_default(v),
            }
        };

        let full_radius = px(t.radius.full);

        // Background track bar (4px rounded-full spanning the full control,
        // centered along the cross axis).
        let track_bar = div()
            .absolute()
            .rounded(full_radius)
            .bg(track_color.hsla())
            .map(|this| {
                if is_horizontal {
                    this.left_0()
                        .right_0()
                        .h(px(TRACK_SIZE))
                        .top(px((THUMB_SIZE - TRACK_SIZE) / 2.0))
                } else {
                    this.top_0()
                        .bottom_0()
                        .w(px(TRACK_SIZE))
                        .left(relative(0.5))
                        .ml(px(-TRACK_SIZE / 2.0))
                }
            });

        // Filled range bar inside a track-shaped clip: matching Astryx's
        // fillClip + fillMover + filledTrack, the bar is round at both ends.
        // Astryx rounds a single slider's start with the clip and a range's
        // with the mover; GPUI's clips are square, so the bar rounds itself.
        let fill_inner = div().absolute().bg(fill_color.hsla()).map(|this| {
            if is_horizontal {
                this.top_0()
                    .bottom_0()
                    .rounded(full_radius)
                    .map(|d| {
                        if is_range {
                            d.left(relative(fill_start))
                        } else {
                            d.left(px(-THUMB_INSET))
                        }
                    })
                    .right(relative(1.0 - fill_end))
            } else {
                this.left_0()
                    .right_0()
                    .rounded(full_radius)
                    .map(|d| {
                        if is_range {
                            d.bottom(relative(fill_start))
                        } else {
                            d.bottom(px(-THUMB_INSET))
                        }
                    })
                    .top(relative(1.0 - fill_end))
            }
        });
        let fill_clip = div()
            .absolute()
            .overflow_hidden()
            .rounded(full_radius)
            .map(|this| {
                if is_horizontal {
                    this.left(px(-THUMB_INSET))
                        .right(px(-THUMB_INSET))
                        .h(px(TRACK_SIZE))
                        .top(px((THUMB_SIZE - TRACK_SIZE) / 2.0))
                } else {
                    this.top(px(-THUMB_INSET))
                        .bottom(px(-THUMB_INSET))
                        .w(px(TRACK_SIZE))
                        .left(relative(0.5))
                        .ml(px(-TRACK_SIZE / 2.0))
                }
            })
            .child(
                div()
                    .absolute()
                    .map(|this| {
                        if is_horizontal {
                            this.top_0()
                                .bottom_0()
                                .left(px(THUMB_INSET))
                                .right(px(THUMB_INSET))
                        } else {
                            this.left_0()
                                .right_0()
                                .top(px(THUMB_INSET))
                                .bottom(px(THUMB_INSET))
                        }
                    })
                    .child(fill_inner),
            );

        // Marks and optional mark labels, positioned along the inset travel box.
        let has_horizontal_mark_labels =
            is_horizontal && self.marks.iter().any(|m| m.label.is_some());
        let mark_elements: Vec<_> = self
            .marks
            .iter()
            .enumerate()
            .flat_map(|(i, mark)| {
                let p = fraction(mark.value, min, max);
                let is_filled = match value {
                    SliderValue::Single(v) => mark.value <= v,
                    SliderValue::Range(s, e) => mark.value >= s && mark.value <= e,
                };
                let color = if is_filled {
                    mark_filled_color
                } else {
                    mark_unfilled_color
                };
                let target = Some(Target::Mark(mark.value));
                let tick = div()
                    .id((self.id.clone(), SharedString::from(format!("mark-{i}"))))
                    .absolute()
                    .rounded(full_radius)
                    .bg(color.hsla())
                    .map(|this| {
                        if is_horizontal {
                            this.w(px(MARK_THICKNESS))
                                .h(px(MARK_LENGTH))
                                .left(relative(p))
                                .ml(px(-MARK_THICKNESS / 2.0))
                                .top(px((THUMB_SIZE - MARK_LENGTH) / 2.0))
                        } else {
                            this.w(px(MARK_LENGTH))
                                .h(px(MARK_THICKNESS))
                                .bottom(relative(p))
                                .mb(px(-MARK_THICKNESS / 2.0))
                                .left(relative(0.5))
                                // Astryx moves it left by half its length
                                // in both directions (`markVertical`), so
                                // right to left it sits beside the track.
                                .ml(px(if crate::mirror::is_rtl() {
                                    MARK_LENGTH / 2.0
                                } else {
                                    -MARK_LENGTH / 2.0
                                }))
                        }
                    })
                    .when(!disabled, |this| moves(this, &host, target));

                let mut out = vec![tick];
                if let Some(label_text) = &mark.label {
                    let label_el = div()
                        .id((
                            self.id.clone(),
                            SharedString::from(format!("mark-label-{i}")),
                        ))
                        .absolute()
                        .flex()
                        .map(|this| {
                            if is_horizontal {
                                this.left(relative(p))
                                    .top(px(THUMB_SIZE / 2.0 + MARK_LABEL_OFFSET))
                                    .w(px(0.0))
                                    .justify_center()
                            } else {
                                this.bottom(relative(p))
                                    .left(relative(0.5))
                                    .ml(px(THUMB_SIZE / 2.0 + 4.0))
                                    .h(px(0.0))
                                    .items_center()
                            }
                        })
                        .child(
                            div()
                                .id("text")
                                .flex_none()
                                .whitespace_nowrap()
                                .font_stack(cx.theme().body_font())
                                .type_style(&t.text.supporting)
                                .text_color(mark_label_color.hsla())
                                .when(!disabled, |this| {
                                    moves(this.cursor_pointer(), &host, target)
                                })
                                .child(wrapped_text(label_text.clone()).read(window, cx)),
                        );
                    out.push(label_el);
                }
                out
            })
            .collect();

        // Build one or two thumbs.
        let use_value_tooltip =
            self.value_display == SliderValueDisplay::Tooltip && !shows_disabled_message;
        let thumb_values = [value.start(), value.end()]
            .into_iter()
            .zip(std::iter::once(focus_start).chain(focus_end))
            .enumerate();
        let axis = self.orientation;
        let aria_orientation = if is_horizontal {
            Orientation::Horizontal
        } else {
            Orientation::Vertical
        };
        let tooltip_placement = if is_horizontal {
            PopoverPlacement::Above
        } else {
            PopoverPlacement::Start
        };

        let thumbs: Vec<Div> = thumb_values
            .map(|(thumb_idx, (thumb_val, focus))| {
                let p = fraction(thumb_val, min, max);
                let is_dragging = !disabled && dragging_thumb == Some(thumb_idx);
                let dragging_other =
                    !disabled && dragging_thumb.is_some_and(|idx| idx != thumb_idx);
                let aria_min = if is_range && thumb_idx == 1 {
                    (value.start() + min_gap).clamp(min, max)
                } else {
                    min
                };
                let aria_max = if is_range && thumb_idx == 0 {
                    (value.end() - min_gap).clamp(min, max)
                } else {
                    max
                };
                let thumb_label = if is_range {
                    let key = if thumb_idx == 0 {
                        "@astryx.slider.minimumThumb"
                    } else {
                        "@astryx.slider.maximumThumb"
                    };
                    Some(translate(cx, key, &[]))
                } else {
                    Some(self.label.clone())
                };
                let host_for_key = host.clone();
                let value_text = self.format_value.as_ref().map(|format| format(thumb_val));
                let step_to = |delta: f32| {
                    let host = host.clone();
                    move |_: Option<&ActionData>, window: &mut Window, cx: &mut App| {
                        host.update(cx, |h, cx| {
                            h.step(thumb_idx, thumb_val + delta, window, cx);
                        });
                    }
                };
                let (more, less) = (step_to(key_step), step_to(-key_step));
                let host_for_set = host.clone();

                let thumb_el = div()
                    .id((
                        self.id.clone(),
                        SharedString::from(format!("thumb-focus-{thumb_idx}")),
                    ))
                    .test_support()
                    .key_context(OWN_ARROWS)
                    .track_focus(&focus.handle.clone().tab_stop(true))
                    .role(Role::Slider)
                    .when_some(thumb_label, |this, lbl| this.aria_label(lbl))
                    .when_some(description.clone(), |this, description| {
                        this.aria_description(description)
                    })
                    .aria_numeric_value(thumb_val as f64)
                    .aria_min_numeric_value(aria_min as f64)
                    .aria_max_numeric_value(aria_max as f64)
                    .aria_numeric_value_step(key_step as f64)
                    .aria_orientation(aria_orientation)
                    .aria(move |node| {
                        states.write(node);
                        if let Some(text) = value_text {
                            node.set_value(text.as_ref());
                        }
                    })
                    .when(!disabled, |this| {
                        this.on_key_down(move |event: &KeyDownEvent, window, cx| {
                            let rtl = LayoutDirection::global(cx).is_rtl();
                            let Some(delta) =
                                key_delta(&event.keystroke, axis, rtl, key_step, max - min)
                            else {
                                return;
                            };
                            host_for_key.update(cx, |h, cx| {
                                let value = h.state.read(cx).value();
                                let from = if thumb_idx == 0 {
                                    value.start()
                                } else {
                                    value.end()
                                };
                                h.step(thumb_idx, from + delta, window, cx);
                            });
                            cx.stop_propagation();
                        })
                        .on_a11y_action(AccessibleAction::Increment, more)
                        .on_a11y_action(AccessibleAction::Decrement, less)
                        .on_a11y_action(
                            AccessibleAction::SetValue,
                            move |data, window, cx| {
                                let Some(ActionData::NumericValue(value)) = data else {
                                    return;
                                };
                                let value = *value as f32;
                                if value.is_finite() {
                                    host_for_set.update(cx, |h, cx| {
                                        h.step(thumb_idx, value, window, cx);
                                    });
                                }
                            },
                        )
                    })
                    .child(
                        div()
                            .id("thumb")
                            .relative()
                            .size(px(THUMB_SIZE))
                            .rounded(full_radius)
                            .bg(if is_dragging {
                                thumb_pressed.hsla()
                            } else {
                                thumb_normal.hsla()
                            })
                            .when(!disabled, |this| {
                                moves(this, &host, Some(Target::Thumb(thumb_idx)))
                                    .cursor_grab()
                                    .hover(move |s| {
                                        s.bg(if is_dragging {
                                            thumb_pressed_hover.hsla()
                                        } else {
                                            thumb_hover.hsla()
                                        })
                                    })
                                    .active(move |s| s.bg(thumb_pressed_hover.hsla()))
                            })
                            .children(focus.ring(
                                &t,
                                t.focus.outline_color,
                                t.radius.full.min(THUMB_SIZE / 2.0),
                                0.0,
                            )),
                    );

                let focus_open =
                    focus.visible && !disabled && focus_tip_dismissed != Some(thumb_idx);
                let host_for_tip = host.clone();
                let wrapped = if use_value_tooltip {
                    Tooltip::new(
                        (
                            self.id.clone(),
                            SharedString::from(format!("val-tip-{thumb_idx}")),
                        ),
                        thumb_el,
                    )
                    .content(format_val(thumb_val))
                    .placement(tooltip_placement)
                    .when(is_dragging || focus_open, |tip| tip.open(true))
                    .when(dragging_other, |tip| tip.open(false))
                    .on_open_change(move |open, _, cx| {
                        if !*open && focus_open {
                            host_for_tip.update(cx, |h, cx| {
                                h.set_focus_tip_dismissed(Some(thumb_idx), cx);
                            });
                        }
                    })
                    .into_any_element()
                } else {
                    thumb_el.into_any_element()
                };

                div()
                    .absolute()
                    .map(|this| {
                        if is_horizontal {
                            this.left(relative(p)).ml(px(-THUMB_INSET)).top_0()
                        } else {
                            this.bottom(relative(p))
                                .mb(px(-THUMB_INSET))
                                .left(relative(0.5))
                                .ml(px(-THUMB_INSET))
                        }
                    })
                    .child(wrapped)
            })
            .collect();

        // Inset travel box (`SliderIndicator` records these exact bounds so
        // pointer coordinates map over `[THUMB_INSET, size - THUMB_INSET]`).
        let travel_box = mirrored(SliderIndicator::new(&state))
            .absolute()
            .map(|this| {
                if is_horizontal {
                    this.top_0()
                        .bottom_0()
                        .left(px(THUMB_INSET))
                        .right(px(THUMB_INSET))
                } else {
                    this.left_0()
                        .right_0()
                        .top(px(THUMB_INSET))
                        .bottom(px(THUMB_INSET))
                }
            })
            .child(fill_clip)
            .children(mark_elements)
            .children(thumbs);

        let follow = (!disabled).then(|| {
            let host_for_drag = host.clone();
            canvas(
                |_, _, _| {},
                move |_, (), window, _| {
                    let host_for_up = host_for_drag.clone();
                    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                        if phase == DispatchPhase::Capture && host_for_drag.read(cx).press.is_some()
                        {
                            host_for_drag.update(cx, |h, cx| {
                                if event.pressed_button == Some(MouseButton::Left) {
                                    h.drag(event.position, window, cx);
                                } else {
                                    // Let go outside the window.
                                    h.let_go(window, cx);
                                }
                            });
                        }
                    });
                    window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                        if phase == DispatchPhase::Capture
                            && event.button == MouseButton::Left
                            && host_for_up.read(cx).press.is_some()
                        {
                            host_for_up.update(cx, |h, cx| h.let_go(window, cx));
                        }
                    });
                },
            )
            .absolute()
            .size_0()
        });
        // Over the whole track, so that `SliderTrack` only sees touches: its
        // own presses center the thumb under the pointer and drag no range.
        let area = div()
            .id("presses")
            .absolute()
            .inset_0()
            .when(!disabled, |this| moves(this, &host, None))
            .child(track_bar)
            .child(travel_box)
            .children(follow);

        let track_container = mirrored(SliderTrack::new(&state).axis(axis).disabled(disabled))
            .relative()
            .flex()
            .map(|this| {
                if is_horizontal {
                    this.items_center().flex_1().w_full().h(px(THUMB_SIZE))
                } else {
                    this.flex_col()
                        .justify_center()
                        .flex_1()
                        .min_w(px(THUMB_SIZE))
                        .h(px(VERTICAL_TRACK_HEIGHT))
                }
            })
            .when(!disabled, |this| this.cursor_pointer())
            .child(area);

        let track_with_disabled_tip = if let Some(msg) = self.disabled_message.filter(|_| disabled)
        {
            let focus_open = focused_thumb.is_some() && focus_tip_dismissed != focused_thumb;
            let host_for_disabled_tip = host.clone();
            // The tip's box takes the track's place, so it stretches as the
            // track does.
            let sizing = StyleRefinement::default().flex_1();
            Tooltip::new((self.id.clone(), "disabled-tip"), track_container)
                .content(msg)
                .trigger_style(if is_horizontal {
                    sizing.w_full()
                } else {
                    sizing
                })
                .placement(PopoverPlacement::Above)
                .when(focus_open, |tip| tip.open(true))
                .on_open_change(move |open, _, cx| {
                    if !*open && focus_open {
                        host_for_disabled_tip.update(cx, |h, cx| {
                            h.set_focus_tip_dismissed(focused_thumb, cx);
                        });
                    }
                })
                .into_any_element()
        } else {
            track_container.into_any_element()
        };

        // The thumbs are the sliders for assistive technology, and a range the
        // group that names them. `gpui-base`'s root would be one more slider.
        let slider_root = div()
            .id((self.id.clone(), "control"))
            .flex()
            .flex_1()
            .when(is_horizontal, |this| this.w_full())
            .when(is_range, |this| {
                this.role(Role::Group).aria_label(self.label.clone())
            })
            .child(track_with_disabled_tip);

        // Optional text value readout beside the track.
        let text_value = (self.value_display == SliderValueDisplay::Text).then(|| {
            let range_text = |start: SharedString, end: SharedString| {
                translate(
                    cx,
                    "@astryx.slider.rangeValue",
                    &[
                        ("start", MessageArg::from(start)),
                        ("end", MessageArg::from(end)),
                    ],
                )
            };
            let formatted = match value {
                SliderValue::Single(v) => format_val(v),
                SliderValue::Range(s, e) => range_text(format_val(s), format_val(e)),
            };
            // A floor of one `ch` per character of the longest text a value
            // shows, plus one, with the text at its end: the track keeps one
            // length while the value changes, so a dragged thumb stays under
            // the pointer.
            let longest = SharedString::from("0".repeat(longest_text(min, max, step, &format_val)));
            let reserved = if is_range {
                range_text(longest.clone(), longest)
            } else {
                longest
            };
            // Astryx sets the label's size and leaves the weight to the page.
            let weight = gpui::FontWeight(t.font.weight.normal);
            let ch = {
                let mut style = window.text_style();
                style.font_family = cx.theme().body_font().family.clone();
                style.font_weight = weight;
                // Chrome's `ch` is the font's unhinted advance of "0". The
                // platform's advance at a small size is hinted to whole 64ths,
                // so it is measured at a size where hinting changes nothing.
                const LARGE: f32 = 2048.0;
                let text_system = window.text_system();
                let font = text_system.resolve_font(&style.font());
                f32::from(text_system.layout_width(font, px(LARGE), '0')) / LARGE
                    * t.text.label.size
            };
            div()
                .flex_none()
                .min_w(px((reserved.encode_utf16().count() + 1) as f32 * ch))
                .flex()
                .justify_end()
                .whitespace_nowrap()
                .font_stack(cx.theme().body_font())
                .type_style(&t.text.label)
                .font_weight(weight)
                .text_color(c.text_primary.hsla())
                .child(wrapped_text(formatted).read(window, cx))
        });

        let slider_row = div()
            .flex()
            .items_center()
            .gap(px(t.space.s2))
            .when(has_horizontal_mark_labels, |this| {
                this.pb(px(
                    (MARK_LABEL_OFFSET - THUMB_SIZE / 2.0) + t.text.supporting.line_height()
                ))
            })
            .child(slider_root)
            .children(text_value);

        Field {
            description: self.description,
            label_tooltip: self
                .label_tooltip
                .map(|help| ((self.id.clone(), "label-tooltip").into(), help)),
            label_hidden: self.label_hidden,
            disabled,
            optionality: Optionality::new(self.optional, self.required),
            said: self
                .status
                .as_ref()
                .and_then(|status| status.said(&self.id)),
            status: self.status.and_then(InputStatus::detached),
            width: self.width,
            ..Field::new(self.label)
        }
        .render(&self.id, slider_row, window, cx)
    }
}

/// Has a press on `part`, which is `target` or the bare track, move a thumb.
fn moves(part: Stateful<Div>, host: &Entity<SliderHost>, target: Option<Target>) -> Stateful<Div> {
    let host = host.clone();
    part.on_mouse_down(
        MouseButton::Left,
        move |event: &MouseDownEvent, window, cx| {
            host.update(cx, |h, cx| h.press(target, event.position, window, cx));
            // The thumb took focus.
            window.prevent_default();
            cx.stop_propagation();
        },
    )
    // While GPUI drags something, what the pointer passes over does not light
    // up. The value follows the pointer by itself.
    .on_drag(SliderDrag, |_, _, _, cx| cx.new(|_| SliderDrag))
}

struct SliderDrag;

impl Render for SliderDrag {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        Empty
    }
}

fn normalize_value(value: SliderValue, min: f32, max: f32) -> SliderValue {
    match value {
        SliderValue::Single(v) => SliderValue::Single(v.clamp(min, max)),
        SliderValue::Range(s, e) => {
            let s = s.clamp(min, max);
            let e = e.clamp(min, max);
            if s <= e {
                SliderValue::Range(s, e)
            } else {
                SliderValue::Range(e, s)
            }
        }
    }
}

fn fraction(value: f32, min: f32, max: f32) -> f32 {
    let span = max - min;
    if span <= 0.0 {
        0.0
    } else {
        ((value - min) / span).clamp(0.0, 1.0)
    }
}

fn format_default(value: f32) -> SharedString {
    let v = if value == 0.0 { 0.0 } else { value };
    SharedString::from(v.to_string())
}

/// The length, in UTF-16 units as the browser counts it, of the longest text
/// a value shows: every step's up to 200 steps, else the ends and the values
/// one step in from them, and `max` itself, which can lie off the grid.
fn longest_text(min: f32, max: f32, step: f32, format: &dyn Fn(f32) -> SharedString) -> usize {
    let len = |v: f32| format(v).encode_utf16().count();
    let count = if step > 0.0 && step.is_finite() {
        ((max - min) / step).floor() as usize
    } else {
        0
    };
    let precision = decimal_precision(min).max(decimal_precision(step));
    let snapped = |v: f32| {
        let v = if step > 0.0 {
            min + ((v - min) / step).round() * step
        } else {
            v
        };
        round_precision(v.clamp(min, max), precision)
    };
    let shown: Vec<f32> = if count <= 200 {
        (0..=count).map(|i| min + i as f32 * step).collect()
    } else {
        vec![min, min + step, max - step]
    };
    shown
        .into_iter()
        .map(|v| len(snapped(v)))
        .fold(len(max), usize::max)
}

fn decimal_precision(num: f32) -> u32 {
    if !num.is_finite() {
        return 0;
    }
    let s = num.to_string();
    s.split_once('.').map_or(0, |(_, frac)| frac.len() as u32)
}

fn round_precision(value: f32, precision: u32) -> f32 {
    if !value.is_finite() {
        return value;
    }
    let factor = 10f32.powi(precision.min(6) as i32);
    let rounded = (value * factor).round() / factor;
    if rounded == 0.0 { 0.0 } else { rounded }
}

fn key_delta(
    keystroke: &gpui::Keystroke,
    axis: Axis,
    rtl: bool,
    step: f32,
    range: f32,
) -> Option<f32> {
    if keystroke.modifiers.modified() {
        return None;
    }
    let toward_end = if axis.is_horizontal() && rtl {
        -step
    } else {
        step
    };
    match keystroke.key.as_str() {
        "right" => Some(toward_end),
        "left" => Some(-toward_end),
        "up" => Some(step),
        "down" => Some(-step),
        "pageup" => Some(step * PAGE_STEPS),
        "pagedown" => Some(-step * PAGE_STEPS),
        "home" => Some(-range),
        "end" => Some(range),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slider_builder_sets_options() {
        let slider = Slider::new("vol", "Volume")
            .value((20.0, 80.0))
            .min(0.0)
            .max(100.0)
            .step(5.0)
            .vertical()
            .value_display(SliderValueDisplay::Text)
            .marks([
                SliderMark::new(0.0).label("0"),
                SliderMark::new(100.0).label("100"),
            ])
            .min_steps_between_thumbs(2)
            .disabled(true)
            .disabled_message("Locked")
            .description("Output level")
            .optional(true)
            .width(px(240.0));

        assert_eq!(slider.value, SliderValue::Range(20.0, 80.0));
        assert_eq!(slider.min, 0.0);
        assert_eq!(slider.max, 100.0);
        assert_eq!(slider.step, 5.0);
        assert_eq!(slider.orientation, Axis::Vertical);
        assert_eq!(slider.value_display, SliderValueDisplay::Text);
        assert_eq!(slider.marks.len(), 2);
        assert_eq!(slider.min_steps_between_thumbs, 2);
        assert!(slider.disabled);
        assert_eq!(slider.disabled_message.as_deref(), Some("Locked"));
        assert_eq!(slider.description.as_deref(), Some("Output level"));
        assert!(slider.optional);
    }

    #[test]
    fn constrain_enforces_min_steps_between_thumbs() {
        let cb = SliderCallbacks {
            on_change: None,
            on_change_end: None,
            min: 0.0,
            max: 100.0,
            step: 5.0,
            min_steps_between_thumbs: 2,
            last_value: SliderValue::Range(30.0, 50.0),
            axis: Axis::Horizontal,
            disabled: false,
            thumbs: Vec::new(),
        };
        assert_eq!(
            cb.constrain(SliderValue::Range(45.0, 50.0)),
            SliderValue::Range(40.0, 50.0)
        );
        assert_eq!(
            cb.constrain(SliderValue::Range(30.0, 35.0)),
            SliderValue::Range(30.0, 40.0)
        );
    }
}
