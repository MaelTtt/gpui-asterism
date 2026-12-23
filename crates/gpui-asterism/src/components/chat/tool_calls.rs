use std::rc::Rc;

use asterism_tokens::{Tokens, TypeStyle};
use gpui::{
    AnyElement, App, Bounds, ContentMask, CursorStyle, Display, Div, Element, ElementId, Entity,
    FlexDirection, GlobalElementId, InspectorElementId, InteractiveElement as _, IntoElement,
    LayoutId, Overflow, ParentElement as _, Pixels, Refineable as _, RenderOnce, Role,
    SharedString, StatefulInteractiveElement as _, Style, StyleRefinement, Styled, Window, base,
    base::motion::{self, Transition},
    div, font, point,
    prelude::FluentBuilder,
    px,
};

use crate::{
    AsterismStyled as _,
    components::{
        Badge, Spinner, SpinnerShade, SpinnerSize, Tooltip, TooltipFocusTrigger, astryx_values,
        focus::ControlFocus,
        icon::{Glyph, current_color_icon},
        truncate::truncated_line,
    },
    i18n::translate,
    theme::{ActiveTheme as _, ColorExt as _},
};

type OpenHandler = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

// The sizes Astryx hard-codes in ChatToolCalls.tsx, and its `xsm` and `sm`
// icon sizes.
const ROW_MIN_HEIGHT: f32 = 24.0;
const STATUS_BOX: f32 = 16.0;
const CHEVRON_BOX: f32 = 14.0;
const ICON_XSM: f32 = 12.0;
const ICON_SM: f32 = 16.0;
/// `callName`'s `minWidth: '4ch'`.
const NAME_MIN_CHARS: f32 = 4.0;
/// `callLabel`'s `flexShrink`: the target gives way before the name does.
const TARGET_SHRINK: f32 = 10.0;

/// How far a [`ChatToolCall`] has got.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ChatToolCallStatus {
    Pending,
    Running,
    #[default]
    Complete,
    Error,
}

astryx_values!(ChatToolCallStatus {
    Pending => "pending",
    Running => "running",
    Complete => "complete",
    Error => "error",
});

/// One call in a [`ChatToolCalls`].
pub struct ChatToolCall {
    key: Option<SharedString>,
    name: SharedString,
    status: ChatToolCallStatus,
    target: Option<SharedString>,
    duration: Option<SharedString>,
    node: Option<SharedString>,
    additions: Option<usize>,
    deletions: Option<usize>,
    stats: Option<AnyElement>,
    error_message: Option<SharedString>,
    result_detail: Option<AnyElement>,
}

impl ChatToolCall {
    /// A completed call of the tool `name`.
    pub fn new(name: impl Into<SharedString>) -> Self {
        Self {
            key: None,
            name: name.into(),
            status: ChatToolCallStatus::default(),
            target: None,
            duration: None,
            node: None,
            additions: None,
            deletions: None,
            stats: None,
            error_message: None,
            result_detail: None,
        }
    }

    /// Names the call among the others, so that it keeps its open detail
    /// when calls are added before it. Its place in the list otherwise.
    #[must_use]
    pub fn key(mut self, key: impl Into<SharedString>) -> Self {
        self.key = Some(key.into());
        self
    }

    #[must_use]
    pub fn status(mut self, status: ChatToolCallStatus) -> Self {
        self.status = status;
        self
    }

    /// What the tool acted on: a file, a command, a search.
    #[must_use]
    pub fn target(mut self, target: impl Into<SharedString>) -> Self {
        self.target = Some(target.into());
        self
    }

    /// How long it took, as "1.2s". Shown once the call is complete.
    #[must_use]
    pub fn duration(mut self, duration: impl Into<SharedString>) -> Self {
        self.duration = Some(duration.into());
        self
    }

    /// Where it ran: a sandbox or a machine, shown in a badge.
    #[must_use]
    pub fn node(mut self, node: impl Into<SharedString>) -> Self {
        self.node = Some(node.into());
        self
    }

    /// Lines added, as "+12".
    #[must_use]
    pub fn additions(mut self, additions: usize) -> Self {
        self.additions = Some(additions);
        self
    }

    /// Lines removed, as "-3".
    #[must_use]
    pub fn deletions(mut self, deletions: usize) -> Self {
        self.deletions = Some(deletions);
        self
    }

    /// Anything else to show after the added and removed lines.
    #[must_use]
    pub fn stats(mut self, stats: impl IntoElement) -> Self {
        self.stats = Some(stats.into_any_element());
        self
    }

    /// Why a call with [`ChatToolCallStatus::Error`] failed: read with the
    /// row, and shown in a tooltip on its status icon.
    #[must_use]
    pub fn error_message(mut self, message: impl Into<SharedString>) -> Self {
        self.error_message = Some(message.into());
        self
    }

    /// Shown below the row once it is pressed: a diff, a command's output.
    #[must_use]
    pub fn result_detail(mut self, detail: impl IntoElement) -> Self {
        self.result_detail = Some(detail.into_any_element());
        self
    }

    /// What the row says to assistive technology, which reads a button by
    /// its name alone.
    fn description(&self, cx: &App) -> SharedString {
        let mut parts = vec![announcement(self.status, self.error_message.as_ref(), cx)];
        parts.push(self.name.clone());
        parts.extend(self.node.clone());
        parts.extend(self.target.clone());
        parts.extend(self.additions.map(|n| format!("+{n}").into()));
        parts.extend(self.deletions.map(|n| format!("-{n}").into()));
        parts.extend(self.shown_duration());
        parts.join(" ").into()
    }

    fn shown_duration(&self) -> Option<SharedString> {
        self.duration
            .clone()
            .filter(|_| self.status == ChatToolCallStatus::Complete)
    }
}

// For `when` and `when_some` in a builder chain.
impl FluentBuilder for ChatToolCall {}

/// The tools an assistant called, as Astryx's `ChatToolCalls`: one call on
/// a row of its own, or several behind the latest one, which opens the list
/// of them all.
///
/// ```
/// # use gpui_asterism::*;
/// ChatToolCalls::new(
///     "calls",
///     [
///         ChatToolCall::new("read_file").target("Button.tsx").duration("120ms"),
///         ChatToolCall::new("run_tests").status(ChatToolCallStatus::Running),
///     ],
/// );
/// ```
#[derive(IntoElement)]
pub struct ChatToolCalls {
    id: ElementId,
    calls: Vec<ChatToolCall>,
    label: Option<SharedString>,
    open: Option<bool>,
    default_open: bool,
    on_open_change: Option<OpenHandler>,
    style: StyleRefinement,
}

impl ChatToolCalls {
    pub fn new(id: impl Into<ElementId>, calls: impl IntoIterator<Item = ChatToolCall>) -> Self {
        Self {
            id: id.into(),
            calls: calls.into_iter().collect(),
            label: None,
            open: None,
            default_open: false,
            on_open_change: None,
            style: StyleRefinement::default(),
        }
    }

    /// The heading of the open list, over the number of calls.
    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Lists the calls when `true`, whatever a press does; report presses
    /// back through [`on_open_change`](Self::on_open_change).
    #[must_use]
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    /// Whether calls without [`open`](Self::open) start listed. Closed by
    /// default.
    #[must_use]
    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    /// Called with the next open state when the heading is pressed, by
    /// reference so `cx.listener` fits.
    #[must_use]
    pub fn on_open_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }
}

impl Styled for ChatToolCalls {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

fn announcement(
    status: ChatToolCallStatus,
    error_message: Option<&SharedString>,
    cx: &App,
) -> SharedString {
    let key = match (status, error_message) {
        (ChatToolCallStatus::Error, Some(message)) => {
            return translate(
                cx,
                "@astryx.chatToolCalls.error",
                &[("message", message.clone().into())],
            );
        }
        (ChatToolCallStatus::Pending, _) => "@astryx.chatToolCalls.status.pending",
        (ChatToolCallStatus::Running, _) => "@astryx.chatToolCalls.status.running",
        (ChatToolCallStatus::Complete, _) => "@astryx.chatToolCalls.status.complete",
        (ChatToolCallStatus::Error, None) => "@astryx.chatToolCalls.status.error",
    };
    translate(cx, key, &[])
}

/// The status icon, or a ring while the call waits or runs.
fn status_icon(status: ChatToolCallStatus, id: &ElementId, cx: &App) -> Div {
    let color = cx.tokens().color;
    let icons = cx.theme().astryx().icons;
    let (glyph, color) = match status {
        ChatToolCallStatus::Pending | ChatToolCallStatus::Running => (None, color.text_secondary),
        ChatToolCallStatus::Complete => (Some(Glyph::Success), color.icon_success),
        ChatToolCallStatus::Error => (Some(Glyph::Error), color.icon_error),
    };
    let icon = match glyph {
        Some(glyph) => current_color_icon(glyph.of(icons), ICON_XSM, 0.0).into_any_element(),
        None => Spinner::new(ElementId::from((id.clone(), "spinner")))
            .size(SpinnerSize::Sm)
            .shade(SpinnerShade::Subtle)
            .decorative()
            .into_any_element(),
    };
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(STATUS_BOX))
        .text_color(color.hsla())
        .child(icon)
}

/// The tool's name, cut when it does not fit but never below four digits of
/// its font.
fn call_name(name: SharedString, window: &Window, cx: &App) -> Div {
    let t = cx.tokens();
    let code = cx.theme().code_font();
    let style = TypeStyle {
        weight: t.font.weight.medium,
        ..t.text.supporting
    };
    let mut face = font(code.family.clone());
    face.fallbacks = Some(code.fallbacks.clone());
    face.weight = gpui::FontWeight(style.weight);
    let text_system = window.text_system();
    let ch = text_system
        .ch_advance(text_system.resolve_font(&face), px(style.size))
        .map_or(style.size * 0.6, f32::from);
    div()
        .min_w(px(NAME_MIN_CHARS * ch))
        .overflow_hidden()
        .type_style(&style)
        .font_stack(code)
        .child(truncated_line(name))
}

fn call_target(target: SharedString) -> Div {
    let mut this = div()
        .min_w_0()
        .overflow_hidden()
        .child(truncated_line(target));
    this.style().flex_shrink = Some(TARGET_SHRINK);
    this
}

/// A row's look, shared by the heading and the calls. Its text is
/// secondary, in the body font.
fn row_style<E: Styled>(row: E, t: &Tokens, cx: &App) -> E {
    // `base::Button` centers its content.
    row.flex()
        .justify_start()
        .items_center()
        .gap(px(t.space.s1_5))
        .min_h(px(ROW_MIN_HEIGHT))
        .py(px(t.space.s0_5))
        .font_stack(cx.theme().body_font())
        .type_style(&TypeStyle {
            weight: t.font.weight.normal,
            ..t.text.supporting
        })
        .text_color(t.color.text_secondary.hsla())
}

/// A chevron pointing down, turning up as its content opens.
fn chevron(id: &ElementId, open: bool, window: &mut Window, cx: &mut App) -> Div {
    let motion = cx.tokens().motion;
    let (duration, ease) = (motion.duration.fast, motion.ease.standard);
    let turn = motion::transition(
        ElementId::from((id.clone(), "chevron")),
        if open { 180.0 } else { 0.0 },
        Transition::new(duration).ease(move |p| ease.ease(p)),
        window,
        cx,
    );
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(CHEVRON_BOX))
        .child(current_color_icon(
            Glyph::ChevronDown.of(cx.theme().astryx().icons),
            ICON_XSM,
            turn,
        ))
}

/// One call. `clipped` rows sit in the list, which clips what is outside it
/// and so takes the focus outline inside the row.
fn call_row(
    call: ChatToolCall,
    id: ElementId,
    clipped: bool,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let t = cx.tokens();
    let description = call.description(cx);
    let status = announcement(call.status, call.error_message.as_ref(), cx);
    let has_detail = call.result_detail.is_some();
    let open = window.use_keyed_state(ElementId::from((id.clone(), "detail")), cx, |_, _| false);
    let is_open = has_detail && *open.read(cx);

    let icon = status_icon(call.status, &id, cx);
    let icon = match call.error_message.clone() {
        Some(message) if call.status == ChatToolCallStatus::Error => {
            Tooltip::new(ElementId::from((id.clone(), "error")), icon)
                .content(message)
                .focus_trigger(TooltipFocusTrigger::Never)
                .trigger_style(StyleRefinement::default().flex_none())
                .into_any_element()
        }
        _ => icon.into_any_element(),
    };
    let shown_duration = call.shown_duration();
    let has_stats = call.additions.is_some() || call.deletions.is_some() || call.stats.is_some();
    let mut parts = vec![call_name(call.name, window, cx).into_any_element()];
    parts.extend(call.node.map(|node| Badge::new(node).into_any_element()));
    parts.extend(
        call.target
            .map(|target| call_target(target).into_any_element()),
    );
    if has_stats {
        parts.push(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(t.space.s1))
                .when_some(call.additions, |this, n| {
                    this.child(
                        div()
                            .text_color(t.color.text_success.hsla())
                            .child(format!("+{n}")),
                    )
                })
                .when_some(call.deletions, |this, n| {
                    this.child(
                        div()
                            .text_color(t.color.text_error.hsla())
                            .child(format!("-{n}")),
                    )
                })
                .children(call.stats)
                .into_any_element(),
        );
    }
    parts.extend(
        shown_duration.map(|duration| div().flex_none().child(duration).into_any_element()),
    );

    let Some(detail) = call.result_detail else {
        return row_style(div(), &t, cx)
            .child(
                div()
                    .id(ElementId::from((id, "status")))
                    .role(Role::Label)
                    .aria_label(status)
                    .flex_none()
                    .child(icon),
            )
            .children(parts)
            .into_any_element();
    };

    let button_id = ElementId::from((id.clone(), "toggle"));
    let focus = ControlFocus::new(&button_id, false, window, cx);
    let radius = t.radius.element;
    let ring = if clipped {
        focus.ring_at(&t, t.focus.outline_color, radius, -t.focus.outline_width)
    } else {
        focus.ring(&t, t.focus.outline_color, radius, 0.0)
    };
    let hover = t.color.overlay_hover.hsla();
    let turning = chevron(&id, is_open, window, cx).ml_auto();
    let row = row_style(base::Button::new(button_id), &t, cx)
        .track_focus(&focus.handle)
        .relative()
        .rounded(px(radius))
        .px(px(t.space.s1))
        .mx(px(-t.space.s1))
        .cursor(CursorStyle::PointingHand)
        .hover(move |style| style.bg(hover))
        .on_click(move |_, _, cx| {
            open.update(cx, |open, cx| {
                *open = !*open;
                cx.notify();
            });
        })
        .aria_expanded(is_open)
        .accessibility_label(description)
        .child(icon)
        .children(parts)
        .child(turning)
        .children(ring);
    div()
        .flex()
        .flex_col()
        .child(row)
        .when(is_open, |this| {
            this.child(
                div()
                    .pl(px(STATUS_BOX + t.space.s1_5))
                    .pb(px(t.space.s2))
                    .child(detail),
            )
        })
        .into_any_element()
}

impl RenderOnce for ChatToolCalls {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        let style = self.style;
        let root = div()
            .flex()
            .flex_col()
            .max_w_full()
            .mt(px(t.space.s2))
            .map(|mut this| {
                this.style().refine(&style);
                this
            });
        let count = self.calls.len();
        let row_id = |call: &ChatToolCall, ix: usize| {
            let key = call.key.clone().unwrap_or_else(|| ix.to_string().into());
            ElementId::from((self.id.clone(), SharedString::from(format!("call-{key}"))))
        };
        if count <= 1 {
            let Some(call) = self.calls.pop() else {
                return gpui::Empty.into_any_element();
            };
            let id = row_id(&call, 0);
            return root
                .child(call_row(call, id, false, window, cx))
                .into_any_element();
        }

        let default_open = self.default_open;
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| default_open);
        let is_open = self.open.unwrap_or(*state.read(cx));
        let latest = &self.calls[count - 1];
        let heading = self.label.unwrap_or_else(|| {
            translate(
                cx,
                "@astryx.chatToolCalls.groupLabel",
                &[("count", count.into())],
            )
        });
        let button_id = ElementId::from((self.id.clone(), "heading"));
        let focus = ControlFocus::new(&button_id, false, window, cx);
        let wrench =
            |size| current_color_icon(Glyph::Wrench.of(cx.theme().astryx().icons), size, 0.0);
        let (description, parts) = if is_open {
            let parts = vec![
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(STATUS_BOX))
                    .child(wrench(ICON_SM))
                    .into_any_element(),
                div()
                    .font_weight(gpui::FontWeight(t.font.weight.medium))
                    .child(heading.clone())
                    .into_any_element(),
                // Astryx's count stays as an empty item, with its gap.
                div().flex_none().into_any_element(),
            ];
            (heading, parts)
        } else {
            let mut description = vec![
                announcement(latest.status, latest.error_message.as_ref(), cx),
                latest.name.clone(),
            ];
            description.extend(latest.target.clone());
            description.push(count.to_string().into());
            let mut parts = vec![
                status_icon(latest.status, &button_id, cx).into_any_element(),
                call_name(latest.name.clone(), window, cx).into_any_element(),
            ];
            parts.extend(
                latest
                    .target
                    .clone()
                    .map(|target| call_target(target).into_any_element()),
            );
            parts.push(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(t.space.s0_5))
                    .child(wrench(ICON_XSM))
                    .child(count.to_string())
                    .into_any_element(),
            );
            (description.join(" ").into(), parts)
        };
        let uncontrolled = self.open.is_none();
        let on_open_change = self.on_open_change;
        let header = row_style(base::Button::new(button_id.clone()), &t, cx)
            .track_focus(&focus.handle)
            .relative()
            .cursor(CursorStyle::PointingHand)
            .on_click(move |_, window, cx| {
                let next = !is_open;
                if uncontrolled {
                    state.update(cx, |open, cx| {
                        *open = next;
                        cx.notify();
                    });
                }
                if let Some(handler) = &on_open_change {
                    handler(&next, window, cx);
                }
            })
            .aria_expanded(is_open)
            .accessibility_label(description)
            .children(parts)
            .child(chevron(&button_id, is_open, window, cx))
            .children(focus.ring(&t, t.focus.outline_color, 0.0, 0.0));

        let motion = t.motion;
        let shown = motion::transition(
            ElementId::from((self.id.clone(), "unfold")),
            if is_open { 1.0 } else { 0.0 },
            Transition::new(motion.duration.medium).ease(move |p| motion.ease.standard.ease(p)),
            window,
            cx,
        );
        let height =
            window.use_keyed_state(ElementId::from((self.id.clone(), "height")), cx, |_, _| {
                px(0.0)
            });
        let ids: Vec<_> = self
            .calls
            .iter()
            .enumerate()
            .map(|(ix, call)| row_id(call, ix))
            .collect();
        let rows: Vec<_> = self
            .calls
            .into_iter()
            .zip(ids)
            .map(|(call, id)| call_row(call, id, true, window, cx))
            .collect();
        let list = div()
            .flex()
            .flex_col()
            .flex_none()
            .px(px(t.space.s1))
            .children(rows)
            .into_any_element();
        root.child(header)
            .child(div().flex().flex_col().mx(px(-t.space.s1)).child(Unfold {
                shown,
                height,
                child: list,
            }))
            .into_any_element()
    }
}

/// Shows the top `shown` share of its child, as Astryx's grid row growing
/// from `0fr` to `1fr`. A closed child still takes its width, as there, but
/// is out of reach of the pointer, Tab and assistive technology.
struct Unfold {
    shown: f32,
    /// The child's height in the last frame.
    height: Entity<Pixels>,
    child: AnyElement,
}

impl Unfold {
    fn closed(&self) -> bool {
        self.shown <= 0.0
    }
}

impl Element for Unfold {
    type RequestLayoutState = LayoutId;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, LayoutId) {
        let child = self.child.request_layout(window, cx);
        let mut style = Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            flex_shrink: 0.0,
            overflow: point(Overflow::Hidden, Overflow::Hidden),
            ..Style::default()
        };
        if self.shown < 1.0 {
            style.size.height = (*self.height.read(cx) * self.shown.max(0.0)).into();
        }
        (window.request_layout(style, [child], cx), child)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        child: &mut LayoutId,
        window: &mut Window,
        cx: &mut App,
    ) {
        let height = window.layout_bounds(*child).size.height;
        self.height.update(cx, |kept, _| *kept = height);
        if !self.closed() {
            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                self.child.prepaint(window, cx);
            });
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut LayoutId,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        if !self.closed() {
            window.with_content_mask(Some(ContentMask { bounds }), |window| {
                self.child.paint(window, cx);
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builders_set_each_option() {
        let call = ChatToolCall::new("edit")
            .key("k")
            .status(ChatToolCallStatus::Error)
            .target("Button.tsx")
            .duration("1.2s")
            .node("navi")
            .additions(12)
            .deletions(3)
            .stats("2 files")
            .error_message("No such file")
            .result_detail("diff");
        assert_eq!(call.key.as_deref(), Some("k"));
        assert_eq!(call.name.as_ref(), "edit");
        assert_eq!(call.target.as_deref(), Some("Button.tsx"));
        assert_eq!(call.node.as_deref(), Some("navi"));
        assert_eq!((call.additions, call.deletions), (Some(12), Some(3)));
        assert!(call.stats.is_some() && call.result_detail.is_some());
        assert_eq!(call.error_message.as_deref(), Some("No such file"));
        assert_eq!(call.shown_duration(), None, "only a completed call's");
        assert_eq!(
            call.status(ChatToolCallStatus::Complete)
                .shown_duration()
                .as_deref(),
            Some("1.2s")
        );

        let calls = ChatToolCalls::new("calls", [ChatToolCall::new("a"), ChatToolCall::new("b")])
            .label("Two edits")
            .open(true)
            .default_open(true)
            .on_open_change(|_, _, _| {});
        assert_eq!(calls.calls.len(), 2);
        assert_eq!(calls.label.as_deref(), Some("Two edits"));
        assert_eq!(calls.open, Some(true));
        assert!(calls.default_open);
        assert!(calls.on_open_change.is_some());
    }
}
