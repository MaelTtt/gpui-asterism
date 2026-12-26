//! Astryx's `Stepper` and `Step`: progress through a sequence of steps, each
//! with a progress bar (or a node on one connector track), an indicator and
//! a label.

use std::{rc::Rc, time::Duration};

use asterism_tokens::{
    Color, Component, Icon, IconPaint, StrokeCap, StrokeJoin, Tokens, TypeStyle,
};
use gpui::{
    AnyElement, App, Axis, CursorStyle, ElementId, InteractiveElement as _, IntoElement,
    ParentElement, RenderOnce, Role, SharedString, StatefulInteractiveElement as _, Styled as _,
    Window,
    base::motion::{self, Transition},
    canvas,
    prelude::FluentBuilder as _,
    px, relative,
};

use crate::{
    aria::Aria,
    mirror::{self, Div, div},
};
use gpui::accesskit::AriaCurrent;

use super::{
    AstryxValue as _, ButtonVariant, IconButton, astryx_values,
    focus::ControlFocus,
    icon::{Glyph, current_color_icon, icon},
    truncate::truncated_line,
    wrapped_text::wrapped_text,
};
use crate::{
    AsterismStyled as _,
    fade::Fade,
    i18n::{MessageArg, translate},
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _},
};

/// The width per step under which a horizontal stepper collapses
/// (`DEFAULT_MIN_STEP_WIDTH` in Astryx's `Stepper.tsx`).
const DEFAULT_MINIMUM_STEP_WIDTH: f32 = 112.0;

/// The share of an on-track span drawn by the segment arriving at the far
/// node, horizontally and vertically, and the share of the leaving half a
/// vertical step's rail keeps when a content slot continues it
/// (`OT_ARRIVAL_SHARE_H`, `OT_ARRIVAL_SHARE_V`, `OT_RAIL_SHARE_OF_LEAVING`
/// in Astryx's `Step.tsx`).
const ARRIVAL_SHARE_H: f32 = 0.5;
const ARRIVAL_SHARE_V: f32 = 0.3;
const RAIL_SHARE_OF_LEAVING: f32 = 0.25;

/// The opacity a disabled step's indicator fades to (`iconDisabled`,
/// `numberDisabled` in `Step.tsx`).
const DISABLED_OPACITY: f32 = 0.5;

/// The size of the progress glyphs below, whose SVGs are a fixed 16px
/// (`width="16" height="16"` in `Step.tsx`), whatever the indicator box.
const PROGRESS_GLYPH_SIZE: f32 = 16.0;

/// `CheckCircleIcon` in `Step.tsx`: a filled circle, with a check drawn in
/// the surface color over it. Local to Astryx's Step rather than from the
/// icon registry.
static CHECK_DISC: Icon = Icon {
    view_box: 16.0,
    paint: IconPaint::Fill { even_odd: false },
    paths: &["M0 8A8 8 0 1 0 16 8A8 8 0 1 0 0 8Z"],
};
static CHECK_MARK: Icon = Icon {
    view_box: 16.0,
    paint: IconPaint::Stroke {
        width: 1.75,
        cap: StrokeCap::Round,
        join: StrokeJoin::Round,
    },
    paths: &["M4.75 8.25L7 10.5L11.25 6"],
};
/// `CurrentIcon` in `Step.tsx`: a dot in a ring (its 2px stroke about
/// radius 7), as one even-odd shape so it paints once, as its SVG does.
static CURRENT: Icon = Icon {
    view_box: 16.0,
    paint: IconPaint::Fill { even_odd: true },
    paths: &[
        "M0 8A8 8 0 1 0 16 8A8 8 0 1 0 0 8ZM2 8A6 6 0 1 0 14 8A6 6 0 1 0 2 8ZM4 8A4 4 0 1 0 12 8A4 4 0 1 0 4 8Z",
    ],
};

/// How much padding a [`Stepper`]'s steps get.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum StepperDensity {
    /// `--spacing-1` above and below each step.
    Compact,
    /// `--spacing-2` above and below each step.
    #[default]
    Balanced,
    /// `--spacing-3` around each step.
    Spacious,
}

astryx_values!(StepperDensity {
    Compact => "compact",
    Balanced => "balanced",
    Spacious => "spacious",
});

/// Where a [`Stepper`]'s indicators sit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum StepIndicatorPosition {
    /// In the label row, apart from each step's progress bar.
    #[default]
    Separated,
    /// On one connector track, as its nodes.
    OnTrack,
}

astryx_values!(StepIndicatorPosition { Separated => "separated", OnTrack => "on-track" });

/// What a horizontal [`Stepper`] shows once its steps are too narrow for
/// their labels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum StepperCollapsedVariant {
    /// The current step's label under the track, between previous and next
    /// step buttons (with [`Stepper::on_step_click`] only).
    #[default]
    WithLabelAndControls,
    /// The current step's label under the track.
    WithLabel,
    /// The bare track.
    HiddenLabel,
}

astryx_values!(StepperCollapsedVariant {
    WithLabelAndControls => "withLabelAndControls",
    WithLabel => "withLabel",
    HiddenLabel => "hiddenLabel",
});

/// A [`Step`]'s semantic status: the indicator's color and, for success,
/// warning and error, its glyph. It never recolors the track.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StepStatus {
    Accent,
    Success,
    Warning,
    Error,
}

astryx_values!(StepStatus {
    Accent => "accent",
    Success => "success",
    Warning => "warning",
    Error => "error",
});

/// What a [`Step`] shows as its indicator; see also
/// [`Step::indicator_element`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum StepIndicator {
    /// A number until the step is reached, then a check once completed and
    /// a ring while current.
    #[default]
    Auto,
    /// Always a number.
    Number,
    /// None: the bar and the label only.
    None,
}

astryx_values!(StepIndicator { Auto => "auto", Number => "number", None => "none" });

/// Where a step stands against the stepper's active step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Progress {
    Completed,
    Current,
    NotStarted,
}

impl Progress {
    fn of(index: usize, active: usize) -> Self {
        match index.cmp(&active) {
            std::cmp::Ordering::Less => Self::Completed,
            std::cmp::Ordering::Equal => Self::Current,
            std::cmp::Ordering::Greater => Self::NotStarted,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Completed => "completed",
            Self::Current => "in-progress",
            Self::NotStarted => "not-started",
        }
    }
}

/// One step of a [`Stepper`]: its label, an optional description and
/// trailing content, and content below it (its children).
pub struct Step {
    label: SharedString,
    description: Option<SharedString>,
    content: Vec<AnyElement>,
    status: Option<StepStatus>,
    disabled: bool,
    optional: bool,
    end_content: Option<AnyElement>,
    indicator: StepIndicator,
    indicator_element: Option<AnyElement>,
    density: Option<StepperDensity>,
}

// For `when` and `when_some` in a builder chain.
impl gpui::prelude::FluentBuilder for Step {}

impl ParentElement for Step {
    /// The content shown below the label and description: in a horizontal
    /// stepper too narrow for its labels it is hidden.
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.content.extend(elements);
    }
}

impl Step {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            description: None,
            content: Vec::new(),
            status: None,
            disabled: false,
            optional: false,
            end_content: None,
            indicator: StepIndicator::Auto,
            indicator_element: None,
            density: None,
        }
    }

    /// Text below the label.
    #[must_use]
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// The step's semantic status.
    #[must_use]
    pub fn status(mut self, status: StepStatus) -> Self {
        self.status = Some(status);
        self
    }

    /// Dims the indicator and label; a clickable step no longer activates.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Appends "• Optional" after the label.
    #[must_use]
    pub fn optional(mut self, optional: bool) -> Self {
        self.optional = optional;
        self
    }

    /// Content at the end of the label row.
    #[must_use]
    pub fn end_content(mut self, content: impl IntoElement) -> Self {
        self.end_content = Some(content.into_any_element());
        self
    }

    #[must_use]
    pub fn indicator(mut self, indicator: StepIndicator) -> Self {
        self.indicator = indicator;
        self
    }

    /// An element shown as the indicator instead, in the indicator's color
    /// (a glyph drawn in the inherited text color follows it).
    #[must_use]
    pub fn indicator_element(mut self, indicator: impl IntoElement) -> Self {
        self.indicator_element = Some(indicator.into_any_element());
        self
    }

    /// This step's density, instead of the stepper's.
    #[must_use]
    pub fn density(mut self, density: StepperDensity) -> Self {
        self.density = Some(density);
        self
    }
}

type StepHandler = Rc<dyn Fn(&usize, &mut Window, &mut App)>;

/// A multi-step flow's progress, as Astryx's `Stepper`: a row (or column)
/// of [`Step`]s, each derived from the active step as completed, current or
/// not started. A completed step's bar fills with the accent color; a step
/// forward fills the next one along the track, the other changes land at
/// once.
///
/// With [`on_step_click`](Self::on_step_click) each step is a button.
/// A horizontal stepper whose steps get less than
/// [`minimum_step_width`](Self::minimum_step_width) each drops their labels
/// and names the current step below the track instead
/// ([`collapsed_variant`](Self::collapsed_variant)).
///
/// ```no_run
/// # use gpui_asterism::*;
/// Stepper::new("checkout", 1)
///     .step(Step::new("Account"))
///     .step(Step::new("Payment").description("Card details"))
///     .step(Step::new("Review"));
/// ```
#[derive(IntoElement)]
pub struct Stepper {
    id: ElementId,
    active_step: usize,
    steps: Vec<Step>,
    orientation: Axis,
    on_step_click: Option<StepHandler>,
    label: Option<SharedString>,
    density: StepperDensity,
    indicator_position: StepIndicatorPosition,
    minimum_step_width: f32,
    collapsed_variant: StepperCollapsedVariant,
}

impl Stepper {
    /// A stepper at `active_step`, counted from zero.
    pub fn new(id: impl Into<ElementId>, active_step: usize) -> Self {
        Self {
            id: id.into(),
            active_step,
            steps: Vec::new(),
            orientation: Axis::Horizontal,
            on_step_click: None,
            label: None,
            density: StepperDensity::Balanced,
            indicator_position: StepIndicatorPosition::Separated,
            minimum_step_width: DEFAULT_MINIMUM_STEP_WIDTH,
            collapsed_variant: StepperCollapsedVariant::WithLabelAndControls,
        }
    }

    /// Adds the next step.
    #[must_use]
    pub fn step(mut self, step: Step) -> Self {
        self.steps.push(step);
        self
    }

    /// Adds the next steps.
    #[must_use]
    pub fn steps(mut self, steps: impl IntoIterator<Item = Step>) -> Self {
        self.steps.extend(steps);
        self
    }

    /// Horizontal (the default) or vertical.
    #[must_use]
    pub fn orientation(mut self, orientation: Axis) -> Self {
        self.orientation = orientation;
        self
    }

    /// Makes each step a button reporting its index, by reference so
    /// `cx.listener` fits, as do a collapsed stepper's previous and next
    /// buttons.
    #[must_use]
    pub fn on_step_click(
        mut self,
        handler: impl Fn(&usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_step_click = Some(Rc::new(handler));
        self
    }

    /// The list's accessible name: "Progress" by default.
    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    #[must_use]
    pub fn density(mut self, density: StepperDensity) -> Self {
        self.density = density;
        self
    }

    #[must_use]
    pub fn indicator_position(mut self, position: StepIndicatorPosition) -> Self {
        self.indicator_position = position;
        self
    }

    /// The width each step of a horizontal stepper needs to keep its label
    /// (112 by default).
    #[must_use]
    pub fn minimum_step_width(mut self, width: f32) -> Self {
        self.minimum_step_width = width;
        self
    }

    /// What a collapsed horizontal stepper shows.
    #[must_use]
    pub fn collapsed_variant(mut self, variant: StepperCollapsedVariant) -> Self {
        self.collapsed_variant = variant;
        self
    }
}

/// What every step of one render shares.
struct Shared {
    id: ElementId,
    active: usize,
    /// The step the stepper was at before it moved to `active`.
    previous: usize,
    count: usize,
    vertical: bool,
    on_track: bool,
    compact: bool,
    /// Steps are buttons: a handler, and not collapsed.
    buttons: bool,
    density: StepperDensity,
    handler: Option<StepHandler>,
    rem: f32,
    fill_time: Duration,
}

impl Shared {
    /// The fill (0 to 1) of the connector covering `[offset, offset +
    /// share)` of the span leaving node `span`, toward `filled`. Only a
    /// single step forward animates, along the span it crosses, linearly;
    /// every other change lands at once.
    fn fill(
        &self,
        channel: String,
        filled: bool,
        span: Option<usize>,
        offset: f32,
        share: f32,
        window: &mut Window,
        cx: &mut App,
    ) -> f32 {
        let animates = self.active == self.previous + 1 && span == Some(self.previous);
        let policy = if animates {
            Transition::new(self.fill_time.mul_f32(share))
                .delay(self.fill_time.mul_f32(offset))
                .ease(|p| p)
        } else {
            Transition::new(Duration::ZERO)
        };
        motion::transition(
            (self.id.clone(), SharedString::from(channel)),
            if filled { 1.0 } else { 0.0 },
            policy,
            window,
            cx,
        )
    }

    fn named(&self, name: String) -> ElementId {
        ElementId::Name(format!("{}-{name}", self.id).into())
    }
}

/// A connector: the track in the border color, the accent `fill` grown from
/// its start along `axis`. `shown: false` keeps its place but draws nothing,
/// as CSS `visibility: hidden`.
fn connector(t: &Tokens, axis: Axis, fill: f32, radius: f32, shown: bool) -> Div {
    div().relative().when(shown, |this| {
        this.bg(t.color.border.hsla())
            .when(radius > 0.0, |this| this.rounded(px(radius)))
            .when(fill > 0.0, |this| {
                this.child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .bg(t.color.accent.hsla())
                        .when(radius > 0.0, |this| this.rounded(px(radius)))
                        .map(|this| match axis {
                            Axis::Horizontal => this.h_full().w(relative(fill)),
                            Axis::Vertical => this.w_full().h(relative(fill)),
                        }),
                )
            })
    })
}

/// The parts of one step, built once and placed by its layout.
struct Parts {
    indicator: Option<AnyElement>,
    label: AnyElement,
    optional: Option<[AnyElement; 2]>,
    end_content: Option<AnyElement>,
    description: Option<SharedString>,
    description_style: TypeStyle,
    description_color: Color,
}

impl Parts {
    /// Astryx's `iconLabelRow`: the indicator (when given), label, optional
    /// mark and trailing content, `--spacing-2` apart.
    fn icon_label_row(&mut self, t: &Tokens, with_indicator: bool) -> Div {
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(t.space.s2))
            .min_w_0()
            .when(with_indicator, |this| this.children(self.indicator.take()))
            .child(std::mem::replace(&mut self.label, div().into_any_element()))
            .children(self.optional.take().into_iter().flatten())
            .children(self.end_content.take())
    }

    /// The on-track label row: the label, optional mark and trailing
    /// content, centered and `--spacing-1` apart horizontally, or from the
    /// start `--spacing-2` apart vertically.
    fn label_line(&mut self, t: &Tokens, vertical: bool) -> Div {
        div()
            .flex()
            .flex_row()
            .items_center()
            .map(|this| {
                if vertical {
                    this.gap(px(t.space.s2))
                } else {
                    this.justify_center().flex_wrap().gap(px(t.space.s1))
                }
            })
            .child(std::mem::replace(&mut self.label, div().into_any_element()))
            .children(self.optional.take().into_iter().flatten())
            .children(self.end_content.take())
    }

    /// The description text, centered when `centered`.
    fn description_text(&self, centered: bool) -> Option<Div> {
        self.description.clone().map(|description| {
            div()
                .type_style(&self.description_style)
                .text_color(self.description_color.hsla())
                .when(centered, |this| this.text_center())
                .child(wrapped_text(description))
        })
    }
}

impl RenderOnce for Stepper {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = self.id.clone();
        let active = self.active_step;
        let count = self.steps.len();
        let horizontal = self.orientation == Axis::Horizontal;
        let on_track = self.indicator_position == StepIndicatorPosition::OnTrack;

        // The step the stepper last rendered at, so a step forward can
        // animate (`seen` in Astryx's `Stepper.tsx`).
        let seen = window.use_keyed_state((id.clone(), "seen"), cx, move |_, _| (active, active));
        let previous = seen.update(cx, |(current, previous), _| {
            if *current != active {
                *previous = *current;
                *current = active;
            }
            *previous
        });

        // The list's width from the last frame, as Astryx's resize observer
        // reports it; zero until it is measured.
        let width = window.use_keyed_state((id.clone(), "width"), cx, |_, _| 0.0f32);
        let measured = *width.read(cx);
        let compact = horizontal
            && measured > 0.0
            && count > 0
            && measured / (count as f32) < self.minimum_step_width;

        let base = cx.tokens();
        let frame_scope = horizontal
            .then(|| scoped_tokens(&base, Component::StepperFrame, &[], cx))
            .flatten();
        let t_frame = frame_scope.clone().unwrap_or_else(|| base.clone());
        let list_props = [
            ("orientation", self.orientation.astryx_name()),
            ("indicatorPosition", self.indicator_position.astryx_name()),
        ];
        let list_scope = scoped_tokens(&t_frame, Component::Stepper, &list_props, cx);
        let t_list = list_scope.clone().unwrap_or_else(|| t_frame.clone());
        let summary_scope = horizontal
            .then(|| scoped_tokens(&t_frame, Component::StepperSummary, &[], cx))
            .flatten();
        let t_summary = summary_scope.clone().unwrap_or(t_frame);

        let shared = Shared {
            id: id.clone(),
            active,
            previous,
            count,
            vertical: !horizontal,
            on_track,
            compact,
            buttons: self.on_step_click.is_some() && !compact,
            density: self.density,
            handler: self.on_step_click.clone(),
            rem: f32::from(window.rem_size()),
            fill_time: base.motion.duration.medium,
        };

        let shows_summary =
            compact && self.collapsed_variant != StepperCollapsedVariant::HiddenLabel;
        let disabled: Vec<bool> = self.steps.iter().map(|step| step.disabled).collect();
        let mut summary = None;
        let steps: Vec<AnyElement> = self
            .steps
            .into_iter()
            .enumerate()
            .map(|(index, step)| {
                let (element, step_summary) = render_step(
                    step,
                    index,
                    &shared,
                    &t_list,
                    shows_summary.then_some(&t_summary),
                    window,
                    cx,
                );
                if step_summary.is_some() {
                    summary = step_summary;
                }
                element
            })
            .collect();

        let label = self
            .label
            .unwrap_or_else(|| translate(cx, "@astryx.stepper.label", &[]));
        let measure = horizontal.then(|| {
            let width = width.clone();
            canvas(
                move |bounds, window, cx| {
                    let now = f32::from(bounds.size.width);
                    if width.update(cx, |width, _| std::mem::replace(width, now) != now) {
                        window.request_animation_frame();
                    }
                },
                |_, (), _, _| {},
            )
            .absolute()
            .inset_0()
        });
        let list = div()
            .id(id)
            .role(Role::List)
            .aria_label(label)
            .relative()
            .flex()
            .w_full()
            .map(|this| {
                if horizontal {
                    this.flex_row().items_start()
                } else {
                    this.flex_col()
                }
            })
            .when(!on_track, |this| this.gap(px(t_list.space.s1)))
            .children(steps)
            .children(measure);
        let list = scope(list_scope, list);
        if !horizontal {
            return list;
        }

        let shows_controls = self.collapsed_variant
            == StepperCollapsedVariant::WithLabelAndControls
            && self.on_step_click.is_some();
        let summary_row = shows_summary.then(|| {
            let control = |forward: bool, cx: &mut App| {
                let target = if forward {
                    (active + 1..count).find(|&i| !disabled[i])
                } else {
                    (0..active.min(count)).rev().find(|&i| !disabled[i])
                };
                let (key, name, glyph) = if forward {
                    ("@astryx.stepper.nextStep", "next", Glyph::ChevronRight)
                } else {
                    (
                        "@astryx.stepper.previousStep",
                        "previous",
                        Glyph::ChevronLeft,
                    )
                };
                let label = translate(cx, key, &[]);
                let handler = self.on_step_click.clone();
                let icons = &cx.theme().astryx().icons;
                IconButton::new(
                    shared.named(name.into()),
                    label.clone(),
                    // An md Button's icons are "sm" (`iconSizeByButtonSize`).
                    current_color_icon(glyph.directional().of(icons), shared.rem, 0.0),
                )
                .variant(ButtonVariant::Ghost)
                .tooltip(label)
                .disabled(target.is_none())
                .on_click(move |_, window, cx| {
                    if let (Some(target), Some(handler)) = (target, &handler) {
                        handler(&target, window, cx);
                    }
                })
                .into_any_element()
            };
            let previous = shows_controls.then(|| control(false, cx));
            let next = shows_controls.then(|| control(true, cx));
            scope(
                summary_scope,
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap(px(t_summary.space.s2))
                    .min_w_0()
                    .children(previous)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_grow(1.0)
                            .min_w_0()
                            .text_center()
                            .children(summary),
                    )
                    .children(next),
            )
        });
        scope(
            frame_scope,
            div()
                .flex()
                .flex_col()
                .w_full()
                .child(list)
                .children(summary_row),
        )
    }
}

/// One step's list item, and its summary row when the stepper collapsed and
/// this is the current step (`summary` the tokens there).
fn render_step(
    mut step: Step,
    index: usize,
    shared: &Shared,
    t_list: &Rc<Tokens>,
    summary: Option<&Rc<Tokens>>,
    window: &mut Window,
    cx: &mut App,
) -> (AnyElement, Option<AnyElement>) {
    let progress = Progress::of(index, shared.active);
    let is_active = progress == Progress::Current;
    let disabled = step.disabled;
    let status = step.status.map(StepStatus::astryx_name);
    let density = step.density.unwrap_or(shared.density);

    // `themeProps` of the step and of its indicator, label and description.
    let mut step_props = vec![("progress", progress.name())];
    step_props.extend(status.map(|s| ("status", s)));
    let mut part_props = step_props.clone();
    if disabled {
        part_props.push(("disabled", "disabled"));
    }
    if is_active {
        step_props.push(("selected", "selected"));
        part_props.push(("selected", "selected"));
    }
    let description_props = &step_props[..1 + usize::from(status.is_some())];
    let step_scope = scoped_tokens(t_list, Component::Step, &step_props, cx);
    let t = step_scope.clone().unwrap_or_else(|| t_list.clone());
    let part = |component, props: &[(&str, &str)]| {
        scoped_tokens(&t, component, props, cx).unwrap_or_else(|| t.clone())
    };
    let t_indicator = part(Component::StepIndicator, &part_props);
    let t_label = part(Component::StepLabel, &part_props);
    let t_description = part(Component::StepDescription, description_props);
    let t_bar = part(Component::StepBar, &[]);
    let t_connector = part(Component::StepConnector, &[]);

    let space = &t.space;
    let inline_pad = if density == StepperDensity::Spacious {
        space.s3
    } else {
        space.s2
    };
    let density_space = match density {
        StepperDensity::Compact => space.s1,
        StepperDensity::Balanced => space.s2,
        StepperDensity::Spacious => space.s3,
    };
    let has_indicator = step.indicator != StepIndicator::None;
    let indicator = indicator(&mut step, index, progress, &t_indicator, shared.rem, cx);

    let label_color = if disabled {
        t_label.color.text_disabled
    } else if progress == Progress::NotStarted {
        t_label.color.text_secondary
    } else {
        t_label.color.text_primary
    };
    let label_style = TypeStyle {
        weight: if is_active {
            t_label.font.weight.semibold
        } else {
            t_label.font.weight.normal
        },
        ..t_label.text.body
    };
    let label = div()
        .min_w_0()
        .overflow_hidden()
        .type_style(&label_style)
        .text_color(label_color.hsla())
        .child(truncated_line(step.label.clone()))
        .into_any_element();
    let optional_text = step
        .optional
        .then(|| translate(cx, "@astryx.step.optional", &[]));
    let optional = optional_text.clone().map(|optional| {
        let secondary = |text: SharedString| {
            div()
                .flex_none()
                .type_style(&t.text.body)
                .text_color(t.color.text_secondary.hsla())
                .child(wrapped_text(text).said_elsewhere())
                .into_any_element()
        };
        [secondary("•".into()), secondary(optional)]
    });
    let supporting = t_description.text.supporting;
    let mut parts = Parts {
        indicator,
        label,
        optional,
        end_content: step.end_content.take(),
        description: step.description.clone(),
        description_style: TypeStyle {
            weight: t_description.font.weight.normal,
            // A 16px line box (`--spacing-4`) rather than the supporting
            // leading, as Astryx's description sets it.
            leading: space.s4 / supporting.size,
            ..supporting
        },
        description_color: t_description.color.text_secondary,
    };

    // The status word assistive technology hears, as Astryx's hidden text.
    let status_text = match step.status {
        Some(StepStatus::Error) => Some(translate(cx, "@astryx.step.status.error", &[])),
        Some(StepStatus::Warning) => Some(translate(cx, "@astryx.step.status.warning", &[])),
        Some(StepStatus::Success) => Some(translate(cx, "@astryx.step.status.completed", &[])),
        _ if progress == Progress::Completed => {
            Some(translate(cx, "@astryx.step.status.completed", &[]))
        }
        _ => None,
    };
    let number = MessageArg::Number((index + 1) as f64);
    let button_label = match &status_text {
        Some(status) => translate(
            cx,
            "@astryx.step.goToStepWithStatus",
            &[
                ("stepNumber", number),
                ("label", MessageArg::from(step.label.clone())),
                ("status", MessageArg::from(status.clone())),
            ],
        ),
        None => translate(
            cx,
            "@astryx.step.goToStep",
            &[
                ("stepNumber", number),
                ("label", MessageArg::from(step.label.clone())),
            ],
        ),
    };

    // The step's own summary row below a collapsed track; it takes the
    // label row, which the collapsed step itself no longer draws.
    let summary_row = (shared.compact && is_active)
        .then_some(summary)
        .flatten()
        .map(|t_summary| {
            let t_step = scoped_tokens(t_summary, Component::Step, &step_props, cx);
            let row = parts.icon_label_row(&t, !shared.on_track);
            let description = parts.description_text(true);
            scope(
                t_step,
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(space.s0_5))
                    .min_w_0()
                    .child(row)
                    .children(description),
            )
        });

    let button_description = {
        let words: Vec<SharedString> = optional_text
            .iter()
            .chain(&step.description)
            .cloned()
            .collect();
        (!words.is_empty()).then(|| words.join(", "))
    };
    // A clickable step's button around `children`, or a plain box.
    let button_id = shared.named(format!("step-{index}"));
    let focus = shared
        .buttons
        .then(|| ControlFocus::new(&button_id, false, window, cx));
    let target = |children: Vec<AnyElement>, style: &dyn Fn(Div) -> Div| -> AnyElement {
        match &focus {
            Some(focus) => {
                let handler = shared.handler.clone();
                let (hover, pressed) =
                    (t.color.overlay_hover.hsla(), t.color.overlay_pressed.hsla());
                let radius = t.radius.element;
                let inner = style(div().size_full());
                mirror::Button::new(button_id.clone())
                    .track_focus(&focus.handle)
                    .accessibility_label(button_label.clone())
                    .when_some(button_description.clone(), |this, description| {
                        this.aria_description(description)
                    })
                    .when(disabled, Aria::aria_disabled)
                    .relative()
                    .w_full()
                    .rounded(px(radius))
                    .when(!disabled, |this| {
                        this.cursor(CursorStyle::PointingHand)
                            .hover(move |s| s.bg(hover))
                            .active(move |s| s.bg(pressed))
                    })
                    .on_click(move |_, window, cx| {
                        if !disabled && let Some(handler) = &handler {
                            handler(&index, window, cx);
                        }
                    })
                    .child(inner.children(children))
                    .children(focus.ring(&t, t.focus.outline_color, radius, 0.0))
                    .into_any_element()
            }
            None => style(div().w_full()).children(children).into_any_element(),
        }
    };

    let first = index == 0;
    let last = index + 1 == shared.count;
    let hidden_content = shared.compact;
    let content = std::mem::take(&mut step.content);

    let element = if shared.on_track {
        let vertical = shared.vertical;
        let axis = if vertical {
            Axis::Vertical
        } else {
            Axis::Horizontal
        };
        let arrival = if vertical {
            ARRIVAL_SHARE_V
        } else {
            ARRIVAL_SHARE_H
        };
        let leaving = 1.0 - arrival;
        let content_segment = vertical && !content.is_empty();
        let rail_share = leaving
            * if content_segment {
                RAIL_SHARE_OF_LEAVING
            } else {
                1.0
            };
        let before = shared.fill(
            format!("before-{index}"),
            index <= shared.active,
            index.checked_sub(1),
            leaving,
            arrival,
            window,
            cx,
        );
        let after_filled = index < shared.active;
        let rail = shared.fill(
            format!("rail-{index}"),
            after_filled,
            Some(index),
            0.0,
            rail_share,
            window,
            cx,
        );
        let content_fill = shared.fill(
            format!("content-{index}"),
            after_filled,
            Some(index),
            rail_share,
            leaving - rail_share,
            window,
            cx,
        );
        let bar = space.s1;

        if vertical {
            let column = div()
                .flex()
                .flex_col()
                .items_center()
                .flex_none()
                .w(px(space.s4))
                // Bridges the row's padding so the line meets the steps
                // around it.
                .my(px(-density_space))
                .child(
                    connector(&t_connector, axis, before, 0.0, !first)
                        .flex_none()
                        .w(px(bar))
                        .h(px(density_space)),
                )
                .children(parts.indicator.take())
                .child(
                    connector(&t_connector, axis, rail, 0.0, !last)
                        .w(px(bar))
                        .flex_grow(1.0)
                        .flex_basis(relative(0.0))
                        .min_h(px(space.s2)),
                );
            let body = div()
                .flex()
                .flex_col()
                .flex_1()
                .gap(px(space.s0_5))
                .min_w_0()
                .child(parts.label_line(&t, true))
                .children(parts.description_text(false));
            let row = target(
                vec![column.into_any_element(), body.into_any_element()],
                &|this| {
                    this.flex()
                        .flex_row()
                        .gap(px(space.s2))
                        .p(px(density_space))
                },
            );
            let content = (!content.is_empty()).then(|| {
                div()
                    .relative()
                    .child(
                        connector(&t_connector, axis, content_fill, 0.0, !last)
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .left(px(density_space + (space.s4 - bar) / 2.0))
                            .w(px(bar)),
                    )
                    .child(
                        div()
                            .pt(px(space.s2))
                            .pl(px(density_space + space.s6))
                            .pr(px(density_space))
                            .children(content),
                    )
            });
            div()
                .flex()
                .flex_col()
                .relative()
                .child(row)
                .children(content)
        } else {
            let track = div()
                .flex()
                .flex_row()
                .items_center()
                .w_full()
                .child(
                    connector(&t_connector, axis, before, 0.0, !first)
                        .flex_1()
                        .min_w(px(space.s2))
                        .h(px(bar)),
                )
                .children(parts.indicator.take())
                .child(
                    connector(&t_connector, axis, rail, 0.0, !last)
                        .flex_1()
                        .min_w(px(space.s2))
                        .h(px(bar)),
                );
            let labels = (!shared.compact).then(|| {
                div()
                    .flex()
                    .flex_col()
                    .gap(px(space.s0_5))
                    .mt(px(density_space))
                    .child(parts.label_line(&t, false))
                    .children(parts.description_text(true))
                    .into_any_element()
            });
            let column = target(
                std::iter::once(track.into_any_element())
                    .chain(labels)
                    .collect(),
                &|this| this.flex().flex_col().py(px(density_space)),
            );
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(column)
                .when(!content.is_empty(), |this| {
                    this.child(
                        div()
                            .pt(px(space.s2))
                            .when(hidden_content, |this| this.hidden())
                            .children(content),
                    )
                })
        }
    } else {
        let filled = progress != Progress::NotStarted;
        let fill = shared.fill(
            format!("bar-{index}"),
            filled,
            index.checked_sub(1),
            0.0,
            1.0,
            window,
            cx,
        );
        let radius = t_bar.radius.full;
        let content_slot = (!content.is_empty()).then(|| {
            div()
                .pt(px(space.s2))
                .pl(px(inline_pad + if has_indicator { space.s6 } else { 0.0 }))
                .pr(px(inline_pad))
                .when(hidden_content, |this| this.hidden())
                .children(content)
        });
        let label_box = (!shared.compact).then(|| {
            let row = parts.icon_label_row(&t, true).into_any_element();
            let description = parts.description_text(false).map(|text| {
                div()
                    .when(has_indicator, |this| this.pl(px(space.s6)))
                    .child(text)
                    .into_any_element()
            });
            target(std::iter::once(row).chain(description).collect(), &|this| {
                this.flex()
                    .flex_col()
                    .py(px(match density {
                        StepperDensity::Compact => space.s1,
                        StepperDensity::Balanced => space.s2,
                        StepperDensity::Spacious => space.s3,
                    }))
                    .px(px(inline_pad))
            })
        });
        if shared.vertical {
            div()
                .flex()
                .flex_row()
                .gap(px(space.s0_5))
                .relative()
                .child(
                    connector(&t_bar, Axis::Vertical, fill, radius, true)
                        .flex_none()
                        .w(px(space.s1)),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .children(label_box)
                        .children(content_slot),
                )
        } else {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .child(
                    connector(&t_bar, Axis::Horizontal, fill, radius, true)
                        .flex_none()
                        .w_full()
                        .h(px(space.s1))
                        .mb(px(space.s0_5)),
                )
                .children(label_box)
                .children(content_slot)
        }
    };

    // A step that is not a button names itself in the list (a collapsed
    // one has lost its visible label) and describes its status.
    let unavailable =
        (shared.compact && disabled).then(|| translate(cx, "@astryx.step.status.unavailable", &[]));
    let item = element
        .id(shared.named(format!("item-{index}")))
        .role(Role::ListItem)
        .when(is_active, |this| this.aria_current(AriaCurrent::Step))
        .when(shared.compact || !shared.buttons, |this| {
            this.aria_label(step.label.clone())
        })
        .when_some(
            (!shared.buttons)
                .then(|| {
                    let words: Vec<SharedString> = optional_text
                        .into_iter()
                        .chain(status_text)
                        .chain(unavailable)
                        .chain(step.description.clone())
                        .collect();
                    (!words.is_empty()).then(|| words.join(", "))
                })
                .flatten(),
            |this, description| this.aria_description(description),
        );
    (scope(step_scope, item), summary_row)
}

/// The step's indicator, in Astryx's precedence: none, an element, a status
/// glyph (not on the current step), a number, or the progress glyph.
fn indicator(
    step: &mut Step,
    index: usize,
    progress: Progress,
    t: &Tokens,
    rem: f32,
    cx: &App,
) -> Option<AnyElement> {
    if step.indicator == StepIndicator::None {
        return None;
    }
    let size = t.space.s4;
    let c = &t.color;
    let disabled = step.disabled;
    let fade = disabled.then(|| Fade::new(DISABLED_OPACITY, cx));
    let custom = step.indicator_element.take();
    let is_active = progress == Progress::Current;
    let status_glyph = match step.status {
        Some(status @ (StepStatus::Success | StepStatus::Warning | StepStatus::Error))
            if step.indicator == StepIndicator::Auto && custom.is_none() && !is_active =>
        {
            Some(status)
        }
        _ => None,
    };
    let boxed = || {
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(size))
    };

    let number = custom.is_none()
        && status_glyph.is_none()
        && (step.indicator == StepIndicator::Number || progress == Progress::NotStarted);
    if number {
        let reached = progress != Progress::NotStarted;
        let (fill, text) = match step.status {
            _ if disabled => (c.background_muted, c.text_disabled),
            Some(StepStatus::Accent) if reached => (c.accent, c.on_accent),
            Some(StepStatus::Success) if reached => (c.success, c.on_success),
            Some(StepStatus::Warning) if reached => (c.warning, c.on_warning),
            Some(StepStatus::Error) if reached => (c.error, c.on_error),
            _ if reached => (c.accent, c.background_surface),
            _ => (c.background_muted, c.text_secondary),
        };
        let (fill, text) = match fade {
            Some(fade) => (fade.color(fill), fade.over(text, fill)),
            None => (fill, text),
        };
        return Some(
            boxed()
                .rounded(px(t.radius.full))
                .bg(fill.hsla())
                .text_color(text.hsla())
                .type_style(&TypeStyle {
                    size: t.font.size.xs,
                    weight: t.font.weight.semibold,
                    leading: size / t.font.size.xs,
                })
                .child(wrapped_text(SharedString::from((index + 1).to_string())))
                .into_any_element(),
        );
    }

    let status_color = |status: StepStatus| match status {
        StepStatus::Accent => c.accent,
        StepStatus::Success => c.icon_success,
        StepStatus::Warning => c.icon_warning,
        StepStatus::Error => c.icon_error,
    };
    let progress_color = match progress {
        Progress::Completed | Progress::Current => c.accent,
        Progress::NotStarted => c.icon_secondary,
    };
    let color = if disabled {
        c.icon_disabled
    } else if custom.is_some() {
        step.status.map_or(progress_color, status_color)
    } else {
        status_glyph.map_or(progress_color, status_color)
    };
    let shown = |color: Color| fade.map_or(color, |fade| fade.color(color));
    let icons = &cx.theme().astryx().icons;
    let glyph = match (custom, status_glyph) {
        (Some(custom), _) => custom,
        (None, Some(status)) => {
            let glyph = match status {
                StepStatus::Success => Glyph::Success,
                StepStatus::Warning => Glyph::Warning,
                _ => Glyph::Error,
            };
            icon(glyph.of(icons), rem, shown(color).hsla()).into_any_element()
        }
        (None, None) if progress == Progress::Completed => {
            let disc = shown(color);
            let mark = fade.map_or(c.background_surface, |fade| {
                fade.over(c.background_surface, color)
            });
            div()
                .relative()
                .size(px(PROGRESS_GLYPH_SIZE))
                .child(icon(&CHECK_DISC, PROGRESS_GLYPH_SIZE, disc.hsla()))
                .child(div().absolute().inset_0().child(icon(
                    &CHECK_MARK,
                    PROGRESS_GLYPH_SIZE,
                    mark.hsla(),
                )))
                .into_any_element()
        }
        (None, None) => icon(&CURRENT, PROGRESS_GLYPH_SIZE, shown(color).hsla()).into_any_element(),
    };
    Some(
        boxed()
            .text_color(shown(color).hsla())
            .child(glyph)
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_follows_the_active_step() {
        assert_eq!(Progress::of(0, 1), Progress::Completed);
        assert_eq!(Progress::of(1, 1), Progress::Current);
        assert_eq!(Progress::of(2, 1), Progress::NotStarted);
    }

    #[test]
    fn stepper_builder() {
        let stepper = Stepper::new("flow", 2)
            .step(Step::new("Account"))
            .steps([
                Step::new("Payment")
                    .description("Card")
                    .status(StepStatus::Error)
                    .disabled(true)
                    .optional(true)
                    .end_content(div())
                    .indicator(StepIndicator::Number)
                    .indicator_element(div())
                    .density(StepperDensity::Compact)
                    .child(div()),
                Step::new("Review"),
            ])
            .orientation(Axis::Vertical)
            .on_step_click(|_, _, _| {})
            .label("Checkout")
            .density(StepperDensity::Spacious)
            .indicator_position(StepIndicatorPosition::OnTrack)
            .minimum_step_width(160.0)
            .collapsed_variant(StepperCollapsedVariant::HiddenLabel);
        assert_eq!(stepper.active_step, 2);
        assert_eq!(stepper.steps.len(), 3);
        let payment = &stepper.steps[1];
        assert_eq!(payment.description.as_deref(), Some("Card"));
        assert_eq!(payment.status, Some(StepStatus::Error));
        assert!(payment.disabled && payment.optional);
        assert!(payment.end_content.is_some() && payment.indicator_element.is_some());
        assert_eq!(payment.indicator, StepIndicator::Number);
        assert_eq!(payment.density, Some(StepperDensity::Compact));
        assert_eq!(payment.content.len(), 1);
        assert_eq!(stepper.orientation, Axis::Vertical);
        assert!(stepper.on_step_click.is_some());
        assert_eq!(stepper.label.as_deref(), Some("Checkout"));
        assert_eq!(stepper.density, StepperDensity::Spacious);
        assert_eq!(stepper.indicator_position, StepIndicatorPosition::OnTrack);
        assert_eq!(stepper.minimum_step_width, 160.0);
        assert_eq!(
            stepper.collapsed_variant,
            StepperCollapsedVariant::HiddenLabel
        );
    }

    #[test]
    fn defaults_follow_astryx() {
        let stepper = Stepper::new("flow", 0);
        assert_eq!(stepper.orientation, Axis::Horizontal);
        assert_eq!(stepper.density, StepperDensity::Balanced);
        assert_eq!(stepper.indicator_position, StepIndicatorPosition::Separated);
        assert_eq!(stepper.minimum_step_width, 112.0);
        assert_eq!(
            stepper.collapsed_variant,
            StepperCollapsedVariant::WithLabelAndControls
        );
        let step = Step::new("Account");
        assert_eq!(step.indicator, StepIndicator::Auto);
        assert!(!step.disabled && !step.optional && step.status.is_none());
    }
}
