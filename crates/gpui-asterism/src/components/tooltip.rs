use std::{cell::Cell, rc::Rc, sync::Arc, time::Duration};

use asterism_tokens::Component;
use gpui::{
    AnyElement, App, Bounds, Context, Deferred, ElementId, FocusHandle, HoverListenerMode, Hsla,
    InteractiveElement as _, IntoElement, ParentElement as _, Pixels, Refineable as _, RenderOnce,
    Role, SharedString, Stateful, StatefulInteractiveElement as _, StyleRefinement, Styled as _,
    Subscription, Task, TextStyle, Window,
    base::{
        Align, LayoutDirection, POPUP_PRIORITY, Placement, Positioner, TOP_PRIORITY,
        TestSupportExt as _, layer_priority,
        motion::{self, Transition},
    },
    canvas, deferred, point,
    prelude::FluentBuilder as _,
    px,
};

use crate::mirror::{Div, div};

use super::{
    PopoverAlignment, PopoverPlacement, astryx_values,
    chrome_line::ChromeLine,
    dashed::dashes,
    drop_shadows,
    focus::is_focus_visible,
    focus_within::focus_within,
    padding_box,
    popover::ExactPlace,
    search_list::plain_text,
    skip_ink::Outlines,
    wrapped_text::{shown_lines, wrapped_content, wrapped_text},
};
use crate::{
    aria::read_as,
    scope::{scope, scoped_tokens},
    styled::LayerText as _,
    theme::{ActiveTheme as _, ColorExt as _, shadows},
};

/// Paints over every other layer, as GPUI Kit's own tooltips do: a tooltip
/// on a control inside a popover, dialog or toast shows above it.
const TOOLTIP_PRIORITY: usize = TOP_PRIORITY + 1;

/// Astryx's `maxWidth: 300` on the tooltip content (Tooltip/useTooltip.tsx).
pub(super) const MAX_WIDTH: f32 = 300.0;

/// Room for a long word: a tooltip has no other least width to go by.
const LEAST_BESIDE: f32 = 96.0;

/// Without a hide delay, the pointer has this long to cross from the trigger
/// onto the tooltip before it hides (`HOVER_BRIDGE_DELAY` in Astryx's
/// Tooltip/useTooltip.tsx).
pub(super) const HOVER_BRIDGE_DELAY: Duration = Duration::from_millis(100);

/// How long the pointer rests on the trigger before a tooltip shows.
pub(super) const HOVER_DELAY: Duration = Duration::from_millis(200);

type OpenChange = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// Which of Astryx's hover layers a [`Tooltip`] draws.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum LayerKind {
    /// A short hint on an inverted surface; only keyboard focus opens it.
    #[default]
    Tooltip,
    /// A card of richer content on the surface; any focus opens it, a
    /// press leaves it, and its hide delay is all the pointer gets to reach
    /// it.
    HoverCard,
}

enum Trigger {
    Element(AnyElement),
    Text(SharedString),
}

/// Which focus opens a [`Tooltip`], as Astryx's `focusTrigger`. Only
/// keyboard (focus-visible) focus ever does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TooltipFocusTrigger {
    /// Focus on the trigger. Astryx leaves out focus on an element inside a
    /// trigger that is not focusable itself; a wrapper cannot read the
    /// trigger's focus handle to tell the two apart, so here it is
    /// [`Always`](Self::Always).
    #[default]
    Auto,
    /// Focus on the trigger or anything inside it.
    Always,
    /// No focus: for a composite widget, whose items show their own hints.
    Never,
}

astryx_values!(TooltipFocusTrigger { Auto => "auto", Always => "always", Never => "never" });

/// A short hint that opens next to its trigger on hover or keyboard focus,
/// as Astryx's `Tooltip`: an inverted surface (the inverted background, the
/// surface color for text, the container radius) in body type, at most 300
/// pixels wide.
///
/// Resting the pointer on the trigger for the [`delay`](Self::delay) shows
/// it, and keyboard focus on or inside the trigger shows it at once. It
/// stays while the pointer is over the trigger or the tooltip, and hides
/// when both are left, when focus leaves, when the trigger is pressed and on
/// Escape, which it consumes. With [`open`](Self::open) it is controlled.
///
/// [`Tooltip::text`] makes a run of text the trigger: it takes Tab focus,
/// shows the focus outline and, by default, a dashed underline.
///
/// ```no_run
/// # use gpui_asterism::*;
/// Tooltip::new("save-tip", Button::new("save", "Save")).content("Saves to the cloud");
/// ```
#[derive(IntoElement)]
pub struct Tooltip {
    id: ElementId,
    trigger: Trigger,
    content: Option<AnyElement>,
    /// What the content says, when it is plain text.
    said: Option<SharedString>,
    placement: PopoverPlacement,
    alignment: PopoverAlignment,
    delay: Duration,
    hide_delay: Duration,
    enabled: bool,
    open: Option<bool>,
    default_open: bool,
    on_open_change: Option<OpenChange>,
    hover_indication: bool,
    focus_trigger: TooltipFocusTrigger,
    trigger_style: StyleRefinement,
    press_hides: bool,
    dismissals: u64,
    kind: LayerKind,
    /// The trigger is one line of inline text: the layer places itself
    /// from the text's content area, as from an inline element's box.
    inline_trigger: bool,
    /// The trigger gets narrower than its content in a tight row.
    trigger_shrinks: bool,
}

impl Tooltip {
    /// A tooltip on `trigger`, typically a control. The trigger keeps its own
    /// focus behavior; the tooltip opens when focus is on or inside it.
    pub fn new(id: impl Into<ElementId>, trigger: impl IntoElement) -> Self {
        Self::with_trigger(id.into(), Trigger::Element(trigger.into_any_element()))
    }

    /// A tooltip on a run of text in the surrounding font, as Astryx's
    /// tooltip on text children: the text takes Tab focus and is underlined
    /// with a dash (see [`hover_indication`](Self::hover_indication)).
    pub fn text(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
        Self::with_trigger(id.into(), Trigger::Text(text.into()))
    }

    fn with_trigger(id: ElementId, trigger: Trigger) -> Self {
        Self {
            id,
            trigger,
            content: None,
            said: None,
            placement: PopoverPlacement::Above,
            alignment: PopoverAlignment::Center,
            delay: Duration::from_millis(200),
            hide_delay: Duration::ZERO,
            enabled: true,
            open: None,
            default_open: false,
            on_open_change: None,
            hover_indication: true,
            focus_trigger: TooltipFocusTrigger::Auto,
            trigger_style: StyleRefinement::default(),
            press_hides: true,
            dismissals: 0,
            kind: LayerKind::Tooltip,
            inline_trigger: false,
            trigger_shrinks: false,
        }
    }

    /// Lets a tight row squeeze the trigger, which cuts its own content.
    #[must_use]
    pub(crate) fn trigger_shrinks(mut self, shrinks: bool) -> Self {
        self.trigger_shrinks = shrinks;
        self
    }

    /// Places the layer from the content area of a one-line trigger of
    /// inline text in the surrounding style (its font's ascent and
    /// descent), as Chrome measures an inline element, rather than from its
    /// line box.
    #[must_use]
    pub(crate) fn inline_trigger(mut self, inline: bool) -> Self {
        self.inline_trigger = inline;
        self
    }

    /// What the tooltip shows: short, non-interactive text. A string takes
    /// the tooltip's text color.
    #[must_use]
    pub fn content(mut self, content: impl IntoElement) -> Self {
        let mut content = content.into_any_element();
        self.said = plain_text(&mut content);
        self.content = Some(wrapped_content(content));
        self
    }

    /// Which side of the trigger it opens on: above by default. It flips to
    /// the other side when it does not fit.
    #[must_use]
    pub fn placement(mut self, placement: PopoverPlacement) -> Self {
        self.placement = placement;
        self
    }

    /// Where it lines up along the trigger's side: centered by default.
    #[must_use]
    pub fn alignment(mut self, alignment: PopoverAlignment) -> Self {
        self.alignment = alignment;
        self
    }

    /// How long the pointer rests on the trigger before it shows (200 ms by
    /// default).
    #[must_use]
    pub fn delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    /// How long it stays after the pointer and focus leave. Without one, the
    /// pointer gets 100 ms to move onto the tooltip.
    #[must_use]
    pub fn hide_delay(mut self, delay: Duration) -> Self {
        self.hide_delay = delay;
        self
    }

    /// Whether hover and focus open it (on by default). Disabling it hides
    /// an uncontrolled tooltip.
    #[must_use]
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Shows the tooltip while `open`, whatever the user does. Focus that
    /// would show a closed one, and Escape on an open one, are reported with
    /// [`on_open_change`](Self::on_open_change).
    #[must_use]
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    /// Opens an uncontrolled tooltip when it first renders.
    #[must_use]
    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    /// Called when an uncontrolled tooltip shows or hides, and with the
    /// state a controlled one is asked for, by reference so `cx.listener`
    /// fits.
    #[must_use]
    pub fn on_open_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }

    /// Whether a [text](Self::text) trigger is underlined with a dash (on by
    /// default). Other triggers draw no underline.
    #[must_use]
    pub fn hover_indication(mut self, hover_indication: bool) -> Self {
        self.hover_indication = hover_indication;
        self
    }

    /// Which keyboard focus opens it: focus on or inside the trigger by
    /// default.
    #[must_use]
    pub fn focus_trigger(mut self, focus_trigger: TooltipFocusTrigger) -> Self {
        self.focus_trigger = focus_trigger;
        self
    }

    /// Sizes the box around the trigger, for a trigger that fills or is
    /// capped by its container.
    #[must_use]
    pub(crate) fn trigger_style(mut self, style: StyleRefinement) -> Self {
        self.trigger_style = style;
        self
    }

    /// Whether pressing the trigger hides an uncontrolled tooltip (on by
    /// default). A trigger that pins its tooltip on a press keeps the
    /// preview up so the pin does not replay the entrance.
    #[must_use]
    pub(crate) fn press_hides(mut self, press_hides: bool) -> Self {
        self.press_hides = press_hides;
        self
    }

    /// A count the owner bumps to hide an uncontrolled tooltip: each change
    /// since the last render hides it, without reporting the change.
    #[must_use]
    pub(crate) fn dismissals(mut self, dismissals: u64) -> Self {
        self.dismissals = dismissals;
        self
    }

    /// Which layer it draws: a tooltip by default.
    #[must_use]
    pub(crate) fn kind(mut self, kind: LayerKind) -> Self {
        self.kind = kind;
        self
    }
}

/// A tooltip's state across frames.
struct TooltipState {
    /// Whether an uncontrolled tooltip shows.
    shown: bool,
    /// The pending show or hide; replacing it cancels the one before.
    timer: Option<Task<()>>,
    hovering_surface: bool,
    /// The trigger's bounds in the last frame, once measured.
    trigger: Option<Bounds<Pixels>>,
    /// Contains the focus in the trigger and in the card.
    focus: FocusHandle,
    /// Contains the focus in the card.
    card: FocusHandle,
    /// What the last render said.
    controlled: Option<bool>,
    enabled: bool,
    opens_on_focus: bool,
    kind: LayerKind,
    press_hides: bool,
    /// The owner's dismissal count at the last render.
    dismissals: u64,
    delay: Duration,
    hide_delay: Duration,
    on_open_change: Option<OpenChange>,
    /// Takes Escape while the tooltip shows.
    escape: Option<Subscription>,
    _focus: [Subscription; 2],
}

impl TooltipState {
    fn new(shown: bool, window: &mut Window, cx: &mut Context<'_, Self>) -> Self {
        let focus = cx.focus_handle();
        let focus_in = cx.on_focus_in(&focus, window, |this, window, cx| {
            this.focus_in(window, cx);
        });
        let focus_out = cx.on_focus_out(&focus, window, |this, _, window, cx| {
            this.schedule_hide(window, cx);
        });
        Self {
            shown,
            timer: None,
            hovering_surface: false,
            trigger: None,
            focus,
            card: cx.focus_handle(),
            controlled: None,
            enabled: true,
            opens_on_focus: true,
            kind: LayerKind::default(),
            press_hides: true,
            dismissals: 0,
            delay: Duration::ZERO,
            hide_delay: Duration::ZERO,
            on_open_change: None,
            escape: None,
            _focus: [focus_in, focus_out],
        }
    }

    fn report(&self, open: bool, window: &mut Window, cx: &mut App) {
        if let Some(handler) = self.on_open_change.clone() {
            handler(&open, window, cx);
        }
    }

    /// Shows or hides an uncontrolled tooltip, reporting a change.
    fn set_shown(&mut self, shown: bool, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.timer = None;
        if self.controlled.is_some() || self.shown == shown {
            return;
        }
        if !shown {
            self.leave_card(window, cx);
            // Gone from under the pointer, it does not hear it leave.
            self.hovering_surface = false;
        }
        self.shown = shown;
        cx.notify();
        self.report(shown, window, cx);
    }

    /// Gives focus in the card, which is about to go, to its trigger.
    fn leave_card(&self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if !self.card.contains_focused(window, cx) {
            return;
        }
        // The trigger is a control of its own, the first stop in here. One
        // that takes no focus leaves it here, for Tab to go on from.
        window.focus(&self.focus, cx);
        window.focus_next(cx);
        if !self.focus.contains_focused(window, cx) || self.card.contains_focused(window, cx) {
            window.focus(&self.focus, cx);
        }
    }

    /// Astryx shows a tooltip on focus that matches `:focus-visible`: after
    /// keyboard input. Held closed, it reports the request instead.
    fn focus_in(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if !self.enabled
            || !self.opens_on_focus
            || (self.kind == LayerKind::Tooltip && !window.last_input_was_keyboard())
        {
            return;
        }
        match self.controlled {
            Some(false) if self.kind == LayerKind::Tooltip => self.report(true, window, cx),
            Some(_) => {}
            None => self.set_shown(true, window, cx),
        }
    }

    fn hover_trigger(&mut self, hovered: bool, window: &mut Window, cx: &mut Context<'_, Self>) {
        if hovered {
            if self.enabled && self.controlled.is_none() {
                self.schedule(self.delay, true, window, cx);
            }
        } else {
            self.schedule_hide(window, cx);
        }
    }

    fn hover_surface(&mut self, hovered: bool, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.hovering_surface = hovered;
        if hovered {
            self.timer = None;
        } else {
            self.schedule_hide(window, cx);
        }
    }

    fn schedule_hide(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.controlled.is_some() {
            return;
        }
        let delay = if self.hide_delay.is_zero() && self.kind == LayerKind::Tooltip {
            HOVER_BRIDGE_DELAY
        } else {
            self.hide_delay
        };
        self.schedule(delay, false, window, cx);
    }

    fn schedule(
        &mut self,
        delay: Duration,
        shown: bool,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        self.timer = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(delay).await;
            let _ = this.update_in(cx, |this, window, cx| {
                if shown || !this.hovering_surface {
                    this.set_shown(shown, window, cx);
                }
            });
        }));
    }

    /// Pressing the trigger hides its uncontrolled tooltip: the hint has
    /// served its purpose.
    fn press_trigger(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        if self.press_hides {
            self.set_shown(false, window, cx);
        }
    }

    /// Escape hides an uncontrolled tooltip and asks a controlled one to
    /// close.
    fn dismiss(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.timer = None;
        if self.controlled.is_some() {
            self.report(false, window, cx);
        } else {
            self.set_shown(false, window, cx);
        }
    }

    /// Takes Escape, in this window only, while the tooltip shows. Astryx's
    /// visible tooltip is the top-most layer, so it consumes the press: a
    /// popover under it stays open.
    fn take_escape(&mut self, shown: bool, window: &Window, cx: &mut Context<'_, Self>) {
        if !shown {
            self.escape = None;
            return;
        }
        if self.escape.is_some() {
            return;
        }
        let this = cx.weak_entity();
        let window_id = window.window_handle().window_id();
        self.escape = Some(cx.intercept_keystrokes(move |event, window, cx| {
            if window.window_handle().window_id() != window_id
                || event.keystroke.key != "escape"
                || event.keystroke.modifiers.modified()
            {
                return;
            }
            if let Some(this) = this.upgrade() {
                this.update(cx, |this, cx| this.dismiss(window, cx));
                cx.stop_propagation();
            }
        }));
    }
}

/// GPUI Kit's side and alignment for Astryx's logical ones.
fn position(
    placement: PopoverPlacement,
    alignment: PopoverAlignment,
    direction: LayoutDirection,
) -> (Placement, Align) {
    let placement = match (placement, direction.is_rtl()) {
        (PopoverPlacement::Above, _) => Placement::Top,
        (PopoverPlacement::Below, _) => Placement::Bottom,
        (PopoverPlacement::Start, false) | (PopoverPlacement::End, true) => Placement::Left,
        (PopoverPlacement::End, false) | (PopoverPlacement::Start, true) => Placement::Right,
    };
    let align = match alignment {
        PopoverAlignment::Start => Align::Start,
        PopoverAlignment::Center => Align::Center,
        PopoverAlignment::End => Align::End,
    };
    (placement, align)
}

/// The most a layer is wide: Astryx keeps one `margin` (`--spacing-4`) from
/// the viewport edges.
fn room(window: &Window, margin: f32) -> Pixels {
    window.viewport_size().width - px(2.0 * margin)
}

/// How wide a tooltip beside `trigger` gets: it wraps in the room on its
/// side, as Astryx's does, before it goes to the other. A side with no room
/// for a word is left for the other.
fn tooltip_width(
    trigger: Bounds<Pixels>,
    placement: PopoverPlacement,
    window: &Window,
    cx: &App,
) -> Pixels {
    let space = &cx.tokens().space;
    let taken = px(space.s1 + space.s4);
    let left = trigger.left() - taken;
    let right = window.viewport_size().width - trigger.right() - taken;
    let (asked, other) = match position(
        placement,
        PopoverAlignment::Center,
        LayoutDirection::global(cx),
    )
    .0
    {
        Placement::Left => (left, right),
        Placement::Right => (right, left),
        _ => return px(MAX_WIDTH),
    };
    let side = if asked < px(LEAST_BESIDE) {
        asked.max(other)
    } else {
        asked
    };
    side.clamp(px(LEAST_BESIDE), px(MAX_WIDTH))
}

/// `surface` with a tooltip's look around `content`.
pub(super) fn tooltip_surface(
    surface: Stateful<Div>,
    id: impl Into<ElementId>,
    content: Option<AnyElement>,
    said: Option<SharedString>,
    max_width: Pixels,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let t = cx.tokens();
    let content = match said {
        Some(said) if window.is_a11y_active() => {
            Some(read_as(div().children(content), &said, None, window, cx))
        }
        _ => content,
    };
    let tooltip = gpui::base::Tooltip::new(id)
        .flex()
        .flex_col()
        .max_w(max_width.min(room(window, t.space.s4)))
        .px(px(t.space.s2))
        .py(px(t.space.s1))
        .rounded(px(t.radius.container))
        .bg(t.color.background_inverted.hsla())
        .layer_text(&t, window, cx)
        .text_color(t.color.background_surface.hsla())
        .children(content);
    // Themes recolor what is inside the tooltip (`astryx-tooltip`).
    let scoped = scoped_tokens(&t, Component::Tooltip, &[], cx);
    scope(scoped, surface.child(tooltip)).into_any_element()
}

/// Where a hover layer is.
pub(super) struct Layer {
    pub(super) trigger: Bounds<Pixels>,
    pub(super) placement: PopoverPlacement,
    pub(super) alignment: PopoverAlignment,
    /// How far it still is from its place ([`Entrance::step`]).
    pub(super) step: f32,
}

impl Layer {
    pub(super) fn tooltip(self, surface: impl IntoElement, cx: &App) -> Deferred {
        self.place(surface, TOOLTIP_PRIORITY, cx)
    }

    fn place(self, surface: impl IntoElement, priority: usize, cx: &App) -> Deferred {
        let t = cx.tokens();
        let (placement, align) =
            position(self.placement, self.alignment, LayoutDirection::global(cx));
        let target = Rc::new(Cell::new(None));
        let placed = target.clone();
        deferred(
            Positioner::side(self.trigger)
                .on_position(move |at| placed.set(Some(at.bounds.origin)))
                .placement(placement)
                .align(align)
                .offset(px(t.space.s1 - self.step))
                .margin(px(t.space.s4))
                .occlude()
                .child(ExactPlace {
                    target,
                    surface: surface.into_any_element(),
                }),
        )
        .with_priority(priority)
    }
}

impl RenderOnce for Tooltip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let text_trigger = matches!(self.trigger, Trigger::Text(_));
        let default_open = self.default_open;
        let state = window.use_keyed_state(self.id.clone(), cx, |window, cx| {
            TooltipState::new(default_open, window, cx)
        });
        let disabled_while_shown = state.update(cx, |state, cx| {
            state.controlled = self.open;
            state.delay = self.delay;
            state.hide_delay = self.hide_delay;
            state.on_open_change = self.on_open_change;
            state.enabled = self.enabled;
            state.opens_on_focus = self.focus_trigger != TooltipFocusTrigger::Never;
            state.press_hides = self.press_hides && self.kind == LayerKind::Tooltip;
            state.kind = self.kind;
            if state.dismissals != self.dismissals {
                state.dismissals = self.dismissals;
                state.shown = false;
                state.timer = None;
            }
            let hide = !self.enabled && self.open.is_none() && state.shown;
            if hide {
                state.shown = false;
                state.timer = None;
            }
            // It takes Escape as long as it shows: its owner hides it now.
            if state.escape.is_some() && !self.open.unwrap_or(state.shown) {
                state.leave_card(window, cx);
            }
            hide
        });
        if disabled_while_shown {
            let state = state.clone();
            window.defer(cx, move |window, cx| {
                let handler = state.read(cx).on_open_change.clone();
                if let Some(handler) = handler {
                    handler(&false, window, cx);
                }
            });
        }
        let (shown, trigger_bounds, focus) = {
            let state = state.read(cx);
            (
                self.open.unwrap_or(state.shown),
                state.trigger,
                // Astryx's text trigger is a `tabIndex={0}` span; another
                // trigger keeps its own focus behavior.
                if text_trigger {
                    state.focus.clone().tab_index(0).tab_stop(true)
                } else {
                    state.focus.clone()
                },
            )
        };
        state.update(cx, |state, cx| state.take_escape(shown, window, cx));

        let t = cx.tokens();
        let words = match &self.trigger {
            Trigger::Text(text) => Some((text.clone(), self.said.clone())),
            Trigger::Element(_) => None,
        };
        let trigger = match self.trigger {
            Trigger::Element(element) => element,
            Trigger::Text(text) => text_trigger_element(
                text,
                self.hover_indication,
                match self.kind {
                    LayerKind::Tooltip => UNDERLINE_OFFSET,
                    LayerKind::HoverCard => t.space.s0_5,
                },
                is_focus_visible(&focus, window),
                cx,
            ),
        };
        let measure = state.clone();
        let inline_trigger = self.inline_trigger;
        // A key pressed over a card is not the pointer leaving it.
        let hover_mode = match self.kind {
            LayerKind::Tooltip => HoverListenerMode::InputModalityAware,
            LayerKind::HoverCard => HoverListenerMode::InputModalityIndependent,
        };
        let entering = entrance(self.id.clone(), shown, t.space.s1, window, cx);
        let t = cx.tokens();
        let surface = (shown && trigger_bounds.is_some()).then(|| {
            let layer = Layer {
                trigger: trigger_bounds.unwrap_or_default(),
                placement: self.placement,
                alignment: self.alignment,
                step: entering.step,
            };
            let surface = div()
                .id((self.id.clone(), "surface"))
                .when(entering.opacity < 1.0, |this| {
                    this.opacity(entering.opacity)
                })
                .hover_listener_mode(hover_mode)
                .on_hover(
                    window.listener_for(&state, |state, hovered: &bool, window, cx| {
                        state.hover_surface(*hovered, window, cx);
                    }),
                );
            match self.kind {
                LayerKind::Tooltip => {
                    let id = (self.id.clone(), "tooltip");
                    let width = tooltip_width(layer.trigger, layer.placement, window, cx);
                    let surface =
                        tooltip_surface(surface, id, self.content, self.said, width, window, cx);
                    layer.tooltip(surface, cx)
                }
                LayerKind::HoverCard => {
                    // Themes restate the text colors on the card
                    // (`astryx-hover-card`), its own color among them.
                    let scoped = scoped_tokens(&t, Component::HoverCard, &[], cx);
                    let t = scoped.clone().unwrap_or_else(|| t.clone());
                    let radius = t.radius.container;
                    let (inset, outset): (Vec<_>, Vec<_>) = shadows(t.shadow.med)
                        .into_iter()
                        .partition(|shadow| shadow.inset);
                    let card = div()
                        .relative()
                        .flex()
                        .flex_col()
                        .max_w(room(window, t.space.s4))
                        .p(px(t.space.s3))
                        .rounded(px(radius))
                        .bg(t.color.background_surface.hsla())
                        .layer_text(&t, window, cx)
                        .when(!outset.is_empty(), |this| {
                            this.child(drop_shadows(outset, [radius; 4], 0.0))
                        })
                        // Before the content, so the shadow paints under it.
                        .when(!inset.is_empty(), |this| {
                            this.child(padding_box(0.0, [radius; 4]).shadow(inset))
                        })
                        .children(self.content);
                    // A popover of its dialog or of the page.
                    let priority = layer_priority(POPUP_PRIORITY);
                    let card = focus_within(&state.read(cx).card, surface.child(card));
                    layer.place(scope(scoped, card), priority, cx)
                }
            }
        });

        div()
            .id(self.id)
            .test_support()
            .relative()
            .flex()
            .when(self.trigger_shrinks, |this| this.min_w_0().max_w_full())
            .when_some(words, |this, (text, said)| {
                this.role(Role::Label)
                    .aria_label(text)
                    .when_some(said, |this, said| this.aria_description(said))
            })
            .track_focus(&focus)
            .hover_listener_mode(hover_mode)
            .on_hover(
                window.listener_for(&state, |state, hovered: &bool, window, cx| {
                    state.hover_trigger(*hovered, window, cx);
                }),
            )
            .capture_any_mouse_down(window.listener_for(&state, |state, _, window, cx| {
                state.press_trigger(window, cx);
            }))
            .child(trigger)
            .child(
                canvas(
                    move |bounds, window, cx| {
                        let bounds = if inline_trigger {
                            content_area(bounds, window)
                        } else {
                            bounds
                        };
                        let moved = measure.update(cx, |state, _| {
                            let moved = state.trigger != Some(bounds);
                            state.trigger = Some(bounds);
                            moved
                        });
                        // The tooltip places itself from the last frame's
                        // bounds, so it draws again where they changed.
                        if moved && shown {
                            window.request_animation_frame();
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
            .children(surface)
            .map(|mut this| {
                this.style().refine(&self.trigger_style);
                this
            })
    }
}

/// Where a layer is in Astryx's entrance (`layerAnimations`): its opacity,
/// and how far short of its place it still is, toward its trigger.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Entrance {
    pub opacity: f32,
    pub step: f32,
}

/// Astryx's layer entrance, keyed by `id`: a shown layer fades in and slides
/// one step (`--spacing-2`, or the room to the trigger, `gap`, when less)
/// away from its trigger over `--duration-fast-max` on `--ease-standard`. It
/// also grows from 95%, which GPUI cannot do: it cannot scale an element.
/// Under reduced motion the layer appears at once; a hidden one resets, and
/// one shown from the first frame enters too, as a CSS animation plays.
pub(crate) fn entrance(
    id: ElementId,
    shown: bool,
    gap: f32,
    window: &mut Window,
    cx: &mut App,
) -> Entrance {
    let t = cx.tokens();
    let (duration, step) = (t.motion.duration.fast_max, t.space.s2.min(gap));
    entrance_over(id, shown, duration, step, window, cx)
}

/// [`entrance`] over `duration`, sliding `step` pixels.
pub(crate) fn entrance_over(
    id: ElementId,
    shown: bool,
    duration: Duration,
    step: f32,
    window: &mut Window,
    cx: &mut App,
) -> Entrance {
    let id = ElementId::NamedChild(Arc::new(id), "entrance".into());
    let seen = window.use_keyed_state(
        ElementId::NamedChild(Arc::new(id.clone()), "seen".into()),
        cx,
        |_, _| false,
    );
    if !*seen.read(cx) {
        seen.update(cx, |seen, _| *seen = true);
        motion::transition(id.clone(), 0.0, Transition::new(Duration::ZERO), window, cx);
    }
    let ease = cx.tokens().motion.ease.standard;
    let policy = if shown {
        Transition::new(duration).ease(move |p| ease.ease(p))
    } else {
        Transition::new(Duration::ZERO)
    };
    let progress = motion::transition(id, f32::from(u8::from(shown)), policy, window, cx);
    Entrance {
        opacity: progress,
        step: step * (1.0 - progress),
    }
}

/// A text trigger in the surrounding font: Astryx's `<span>` with a dashed
/// underline in the emphasized border color, `underline_offset` below the
/// baseline, and the focus outline around the line. The underline is placed from the
/// font at paint, where the inherited text style is known.
fn text_trigger_element(
    text: SharedString,
    underline: bool,
    underline_offset: f32,
    focus_visible: bool,
    cx: &mut App,
) -> AnyElement {
    let t = cx.tokens();
    let dash = t.color.border_emphasized.hsla();
    let ring = t.focus.outline_color.hsla();
    let ring_width = t.focus.outline_width;
    let outset = t.focus.outline_offset + ring_width;
    div()
        .relative()
        .child(wrapped_text(text.clone()))
        .when(underline || focus_visible, |this| {
            this.child(
                canvas(
                    |_, _, _| {},
                    move |bounds, (), window, cx| {
                        if underline {
                            paint_dashed_underline(
                                &text,
                                bounds,
                                dash,
                                underline_offset,
                                window,
                                cx,
                            );
                        }
                        if focus_visible {
                            window.paint_quad(gpui::quad(
                                bounds.dilate(px(outset)),
                                px(0.0),
                                gpui::transparent_black(),
                                px(ring_width),
                                ring,
                                gpui::BorderStyle::Solid,
                            ));
                        }
                    },
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            )
        })
        .into_any_element()
}

/// Astryx's `textUnderlineOffset: 2px` on a tooltip's text trigger (a hover
/// card's is `--spacing-0-5`).
const UNDERLINE_OFFSET: f32 = 2.0;

/// Paints `text`'s dashed underline as Chrome does (`DrawLineAsStroke` in
/// Blink's decoration_line_painter.cc): a stroke a tenth of the font size
/// thick (`text-decoration-thickness: auto`), from whole device pixels,
/// dashed by Blink's `StyledStrokeData` rules. GPUI snaps what it paints to
/// device pixels, so what the stroke partly covers is drawn faded, as Skia
/// antialiases it: rows by its four sub-scanlines, columns by their exact
/// share. Letters that reach into it break it off, as a solid one.
fn paint_dashed_underline(
    text: &SharedString,
    bounds: Bounds<Pixels>,
    color: Hsla,
    underline_offset: f32,
    window: &mut Window,
    cx: &mut App,
) {
    let style = window.text_style();
    let rem = window.rem_size();
    let font_size = style.font_size.to_pixels(rem);
    let line_height = f32::from(style.line_height.to_pixels(style.font_size, rem));
    let row_height = window.pixel_snap(px(line_height));
    let font = style.font();
    let chrome_line = ChromeLine::of(&font, font_size, line_height, window);
    // In device pixels, as Chrome paints; back to CSS pixels for GPUI.
    let scale = window.scale_factor();
    let thickness = (f32::from(font_size) * scale / 10.0).max(1.0);
    let outlines = Outlines::of(&font, window, cx);
    let lines = shown_lines(text, Some(bounds.size), window, cx);
    for (n, line) in lines.iter().enumerate() {
        let top = bounds.top() + row_height * n as f32;
        let left = bounds.left() + line.left;
        let baseline = (f32::from(top) + chrome_line.baseline) * scale;
        let y = baseline + underline_offset * scale;
        let rows = stroke_rows(y, thickness);
        // The stroke as `DecorationLinePainter::Bounds` has it.
        let middle = (y + (thickness / 2.0).max(0.5)).floor() - baseline;
        let half = thickness.round() / 2.0;
        let gaps = outlines.as_ref().map_or_else(Vec::new, |outlines| {
            let stroke = middle - half..middle + half;
            outlines.gaps(font_size, left, &line.glyphs, stroke, thickness, scale)
        });
        let start = f32::from(left) * scale;
        let end = start + f32::from(line.width) * scale;
        let columns = dashes(start, end, thickness.round())
            .into_iter()
            .flat_map(|(x, length)| dash_columns(x, length));
        for (x, length, across) in columns {
            for &(top, height, down) in &rows {
                // gpui_renderer_wgpu's shader (0.3.0) applies a straight
                // underline's alpha twice (`fs_underline`), so it gets the square root.
                let color = Hsla {
                    a: (color.a * across * down).sqrt(),
                    ..color
                };
                window.paint_underline_with_exclusions(
                    point(px(x / scale), px(top / scale)),
                    px(length / scale),
                    &gpui::UnderlineStyle {
                        thickness: px(height / scale),
                        color: Some(color),
                        wavy: false,
                    },
                    &gaps,
                );
            }
        }
    }
}

/// The box Chrome measures a one-line inline element by across `bounds`
/// (its outline, a layer's anchor): its text's content area, the font's
/// ascent and descent as Chrome rounds them, about the baseline.
pub(super) fn content_area(bounds: Bounds<Pixels>, window: &Window) -> Bounds<Pixels> {
    content_area_in(bounds, &window.text_style(), window)
}

/// [`content_area`] for text of `style`.
pub(super) fn content_area_in(
    bounds: Bounds<Pixels>,
    style: &TextStyle,
    window: &Window,
) -> Bounds<Pixels> {
    let rem = window.rem_size();
    let font_size = style.font_size.to_pixels(rem);
    // Unrounded, as Chrome lays the line out; `line_height_in_pixels` rounds
    // to a whole pixel.
    let line_height = f32::from(style.line_height.to_pixels(style.font_size, rem));
    let line = ChromeLine::of(&style.font(), font_size, line_height, window);
    Bounds::new(
        point(
            bounds.left(),
            bounds.top() + px(line.baseline - line.ascent),
        ),
        gpui::size(bounds.size.width, px(line.ascent + line.descent)),
    )
}

/// The columns, `(x, width, coverage)`, that Skia paints for a dash `length`
/// long from `x`, in device pixels: whole ones, and at each end the part of
/// one the dash reaches into.
fn dash_columns(x: f32, length: f32) -> impl Iterator<Item = (f32, f32, f32)> {
    let end = x + length;
    let (first, last) = (x.ceil(), end.floor());
    let columns = if first > last {
        // Within one pixel.
        [(last, 1.0, length), (0.0, 0.0, 0.0), (0.0, 0.0, 0.0)]
    } else {
        [
            (first - 1.0, 1.0, first - x),
            (first, last - first, 1.0),
            (last, 1.0, end - last),
        ]
    };
    // Fainter than an 8-bit channel step paints nothing.
    columns
        .into_iter()
        .filter(|&(_, width, coverage)| width > 0.0 && coverage > 1.0 / 255.0)
}

/// The rows, `(top, height, coverage)`, that Skia paints for a horizontal
/// stroke `thickness` thick whose snapped line lies `y` down, all in device
/// pixels (`DrawLineAsStroke`: the line on a whole pixel, half a pixel lower
/// for an odd rounded thickness). A row's coverage counts its four
/// sub-scanlines inside the stroke.
fn stroke_rows(y: f32, thickness: f32) -> Vec<(f32, f32, f32)> {
    let line = (y + (thickness / 2.0).max(0.5)).floor();
    let center = if thickness.round() % 2.0 == 1.0 {
        line + 0.5
    } else {
        line
    };
    let (top, bottom) = (center - thickness / 2.0, center + thickness / 2.0);
    let mut rows: Vec<(f32, f32, f32)> = Vec::new();
    let mut row = top.floor();
    while row < bottom {
        let covered = (0..4)
            .filter(|k| {
                let sample = row + (*k as f32 + 0.5) / 4.0;
                sample >= top && sample < bottom
            })
            .count();
        if covered > 0 {
            let coverage = covered as f32 / 4.0;
            match rows.last_mut() {
                Some(last) if last.2 == coverage && last.0 + last.1 == row => last.1 += 1.0,
                _ => rows.push((row, 1.0, coverage)),
            }
        }
        row += 1.0;
    }
    rows
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dashes_fade_into_the_pixels_they_end_in() {
        let columns = |x, length| dash_columns(x, length).collect::<Vec<_>>();
        assert_eq!(columns(4.0, 6.0), [(4.0, 6.0, 1.0)]);
        assert_eq!(
            columns(4.25, 6.0),
            [(4.0, 1.0, 0.75), (5.0, 5.0, 1.0), (10.0, 1.0, 0.25)]
        );
        assert_eq!(columns(4.25, 0.5), [(4.0, 1.0, 0.5)]);
    }

    #[test]
    fn stroke_rows_fade_as_chrome_antialiases_them() {
        // 3.4px, three when rounded: centred on the middle of a pixel.
        assert_eq!(
            stroke_rows(34.0, 3.4),
            vec![(33.0, 1.0, 0.25), (34.0, 3.0, 1.0), (37.0, 1.0, 0.25)]
        );
        // 3.6px, four when rounded: centred on the edge between two.
        assert_eq!(
            stroke_rows(36.0, 3.6),
            vec![(35.0, 1.0, 0.75), (36.0, 2.0, 1.0), (38.0, 1.0, 0.75)]
        );
    }

    #[test]
    fn tooltip_builder() {
        let tooltip = Tooltip::new("save", "Save")
            .content("Saves the draft")
            .placement(PopoverPlacement::Below)
            .alignment(PopoverAlignment::End)
            .delay(Duration::from_millis(50))
            .hide_delay(Duration::from_millis(300))
            .enabled(false)
            .open(true)
            .default_open(true)
            .on_open_change(|_, _, _| {})
            .hover_indication(false);
        assert!(tooltip.content.is_some());
        assert_eq!(tooltip.placement, PopoverPlacement::Below);
        assert_eq!(tooltip.alignment, PopoverAlignment::End);
        assert_eq!(tooltip.delay, Duration::from_millis(50));
        assert_eq!(tooltip.hide_delay, Duration::from_millis(300));
        assert!(!tooltip.enabled);
        assert_eq!(tooltip.open, Some(true));
        assert!(tooltip.default_open);
        assert!(tooltip.on_open_change.is_some());
        assert!(!tooltip.hover_indication);
    }

    #[test]
    fn defaults_follow_astryx() {
        let tooltip = Tooltip::text("term", "Term");
        assert!(matches!(tooltip.trigger, Trigger::Text(_)));
        assert_eq!(tooltip.placement, PopoverPlacement::Above);
        assert_eq!(tooltip.alignment, PopoverAlignment::Center);
        assert_eq!(tooltip.delay, Duration::from_millis(200));
        assert_eq!(tooltip.hide_delay, Duration::ZERO);
        assert!(tooltip.enabled && tooltip.hover_indication);
        assert_eq!(tooltip.open, None);
    }

    #[test]
    fn hover_card_builder_and_defaults_follow_astryx() {
        use super::super::HoverCard;
        let card = HoverCard::text("term", "Term").inner;
        assert!(matches!(card.kind, LayerKind::HoverCard));
        assert!(matches!(card.trigger, Trigger::Text(_)));
        assert_eq!(card.placement, PopoverPlacement::Above);
        assert_eq!(card.delay, Duration::from_millis(300));
        assert_eq!(card.hide_delay, Duration::from_millis(200));
        assert!(card.enabled && card.hover_indication);

        let card = HoverCard::new("profile", "Ada")
            .content("Wrote the first program")
            .placement(PopoverPlacement::End)
            .alignment(PopoverAlignment::Start)
            .delay(Duration::from_millis(100))
            .hide_delay(Duration::from_millis(400))
            .enabled(false)
            .open(true)
            .default_open(true)
            .on_open_change(|_, _, _| {})
            .hover_indication(false)
            .focus_trigger(TooltipFocusTrigger::Never)
            .inner;
        assert!(card.content.is_some());
        assert_eq!(card.placement, PopoverPlacement::End);
        assert_eq!(card.alignment, PopoverAlignment::Start);
        assert_eq!(card.delay, Duration::from_millis(100));
        assert_eq!(card.hide_delay, Duration::from_millis(400));
        assert!(!card.enabled && !card.hover_indication && card.default_open);
        assert_eq!(card.open, Some(true));
        assert!(card.on_open_change.is_some());
        assert!(matches!(card.focus_trigger, TooltipFocusTrigger::Never));
    }

    #[test]
    fn logical_sides_mirror_in_right_to_left_layouts() {
        use LayoutDirection::{Ltr, Rtl};
        use PopoverPlacement as P;
        let side =
            |placement, direction| position(placement, PopoverAlignment::Center, direction).0;
        assert_eq!(side(P::Above, Rtl), Placement::Top);
        assert_eq!(side(P::Below, Ltr), Placement::Bottom);
        assert_eq!(side(P::Start, Ltr), Placement::Left);
        assert_eq!(side(P::End, Ltr), Placement::Right);
        assert_eq!(side(P::Start, Rtl), Placement::Right);
        assert_eq!(side(P::End, Rtl), Placement::Left);
    }
}
