use std::{rc::Rc, sync::Arc, time::Instant};

use asterism_tokens::{Color, Component, Property, TypeStyle};
use gpui::{
    AnyElement, App, ClickEvent, CursorStyle, ElementId, FocusHandle, InteractiveElement as _,
    IntoElement, MouseButton, ParentElement, Refineable as _, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Task, Toggled, Window,
    prelude::FluentBuilder as _, px,
};

use crate::{
    aria::{Aria as _, ControlStates},
    mirror::{self, div},
};
use gpui::accesskit::{Action, AriaCurrent, HasPopup};

use super::{
    ElementSize, Elevation, GROUP_DISABLED_OPACITY, GroupMember, RowLayer, Spinner, SpinnerShade,
    SpinnerSize, ThemedBox, Tooltip, drop_shadows,
    focus::{ControlFocus, INERT},
    href::{MiddleClick as _, open_href},
    padding_box, themed_padding_inline,
    truncate::truncated_line,
};
use crate::{
    AsterismStyled as _,
    components::{AstryxValue as _, astryx_values},
    container::{ButtonRadius, current_scoped},
    fade::Fade,
    theme::{ActiveTheme as _, ColorExt as _, shadows},
};

/// Visual emphasis of a [`Button`], as in Astryx.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ButtonVariant {
    /// The one main action of a view: accent fill.
    Primary,
    /// Most actions: neutral fill.
    #[default]
    Secondary,
    /// Low emphasis: no fill until hovered.
    Ghost,
    /// Irreversible actions such as delete: error fill.
    Destructive,
}

astryx_values!(ButtonVariant { Primary => "primary", Secondary => "secondary", Ghost => "ghost", Destructive => "destructive" });

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type ClickAction = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App) -> Task<()>>;

/// A button's loading across frames: its click actions under way, and
/// since when it has been loading.
#[derive(Default)]
struct LoadingState {
    actions: usize,
    since: Option<Instant>,
}

/// An Astryx button.
///
/// The label is also its accessible name. Pointer, Enter and Space activate
/// it; focus and disabled behavior come from `gpui-base`. With an
/// [`href`](Self::href) it is a link that opens with the platform.
///
/// ```no_run
/// # use gpui_asterism::*;
/// Button::new("save", "Save")
///     .variant(ButtonVariant::Primary)
///     .on_click(|_, _, _| println!("saved"));
/// ```
#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    label: SharedString,
    variant: ButtonVariant,
    size: Option<ElementSize>,
    elevation: Elevation,
    disabled: bool,
    selected: bool,
    loading: bool,
    interruptible: bool,
    icon_only: bool,
    icon: Option<AnyElement>,
    tooltip: Option<SharedString>,
    description: Option<SharedString>,
    href: Option<SharedString>,
    text_primary: Option<Color>,
    fill: Option<Color>,
    shown_label: Option<SharedString>,
    toggled: Option<bool>,
    expanded: Option<bool>,
    popup: Option<HasPopup>,
    on_click: Option<ClickHandler>,
    click_action: Option<ClickAction>,
    children: Vec<AnyElement>,
    style: StyleRefinement,
    focus_handle: Option<FocusHandle>,
    radius: Option<f32>,
    padding_inline: Option<[f32; 2]>,
    outline_hidden: bool,
    inert: bool,
    states: ControlStates,
    /// Whether what holds the button dims it already.
    undimmed: bool,
    current: Option<AriaCurrent>,
    press_keeps_focus: bool,
}

impl Button {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            variant: ButtonVariant::default(),
            size: None,
            elevation: Elevation::None,
            disabled: false,
            selected: false,
            loading: false,
            interruptible: false,
            icon_only: false,
            icon: None,
            tooltip: None,
            description: None,
            href: None,
            text_primary: None,
            fill: None,
            shown_label: None,
            toggled: None,
            expanded: None,
            popup: None,
            on_click: None,
            click_action: None,
            children: Vec::new(),
            style: StyleRefinement::default(),
            focus_handle: None,
            radius: None,
            padding_inline: None,
            outline_hidden: false,
            inert: false,
            states: ControlStates::default(),
            undimmed: false,
            current: None,
            press_keeps_focus: false,
        }
    }

    /// Leaves focus where it is on a press, as a web button whose
    /// `mousedown` is prevented.
    #[must_use]
    pub(crate) fn press_keeps_focus(mut self) -> Self {
        self.press_keeps_focus = true;
        self
    }

    /// Keeps a disabled button's full colors, in a row that dims all it
    /// holds.
    #[must_use]
    pub(crate) fn undimmed(mut self, undimmed: bool) -> Self {
        self.undimmed = undimmed;
        self
    }

    /// The current one among its siblings, to assistive technology
    /// (Pagination's page).
    #[must_use]
    pub(crate) fn current(mut self, current: AriaCurrent) -> Self {
        self.current = Some(current);
        self
    }

    /// Tracks focus with `handle`, so the button's owner can focus it.
    #[must_use]
    pub(crate) fn focus_handle(mut self, handle: FocusHandle) -> Self {
        self.focus_handle = Some(handle);
        self
    }

    #[must_use]
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    #[must_use]
    pub fn size(mut self, size: ElementSize) -> Self {
        self.size = Some(size);
        self
    }

    /// A resting shadow, for floating buttons.
    #[must_use]
    pub fn elevation(mut self, elevation: Elevation) -> Self {
        self.elevation = elevation;
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Persistent selected presentation, such as an open menu's trigger.
    #[must_use]
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Show a spinner in place of the content, for an action under way.
    /// A loading button does not activate, but keeps its focus and is not
    /// dimmed, as Astryx's busy state.
    #[must_use]
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// Keeps a loading button interactive, for an action a new press may
    /// interrupt (a toggle), not a fire-once one (save, pay): presses land
    /// and start a fresh [`click_action`](Self::click_action) while one is
    /// under way. The spinner shows after `--duration-medium-min`, so quick
    /// presses settle before it does.
    #[must_use]
    pub fn interruptible(mut self, interruptible: bool) -> Self {
        self.interruptible = interruptible;
        self
    }

    /// Draw only the [`icon`](Self::icon) in a square button, leaving out
    /// the children; the label stays the accessible name. Without an icon,
    /// the children are drawn instead.
    #[must_use]
    pub fn icon_only(mut self, icon_only: bool) -> Self {
        self.icon_only = icon_only;
        self
    }

    /// Drawn before the label, centered in a box of Astryx's icon size for
    /// the button's size (16px, 20px for `Lg`). It takes the label's color.
    #[must_use]
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }

    /// A hint shown above the button on hover and keyboard focus, as a
    /// [`Tooltip`] around it would show it.
    #[must_use]
    pub fn tooltip(mut self, tooltip: impl Into<SharedString>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    /// What screen readers say after the button's name, in place of its
    /// tooltip.
    pub(crate) fn description(mut self, description: Option<SharedString>) -> Self {
        self.description = description;
        self
    }

    /// Makes an enabled button a link: activating it opens `href` with the
    /// platform, after [`on_click`](Self::on_click). A disabled one stays a
    /// button, as on Astryx web.
    #[must_use]
    pub fn href(mut self, href: impl Into<SharedString>) -> Self {
        self.href = Some(href.into());
        self
    }

    pub(crate) fn element_size(&self) -> ElementSize {
        self.size.unwrap_or_default()
    }

    pub(crate) fn label(&self) -> &SharedString {
        &self.label
    }

    pub(crate) fn is_icon_only(&self) -> bool {
        self.icon_only && self.icon.is_some()
    }

    pub(crate) fn is_ghost(&self) -> bool {
        self.variant == ButtonVariant::Ghost
    }

    /// The primary text color this button alone sees, as a container that
    /// sets `--color-text-primary` on it (Banner's built-in controls).
    #[must_use]
    pub(crate) fn text_primary(mut self, color: Color) -> Self {
        self.text_primary = Some(color);
        self
    }

    /// The resting fill under the hover and pressed overlays, in place of
    /// the variant's (Pagination's current page on a ghost button).
    #[must_use]
    pub(crate) fn fill(mut self, color: Color) -> Self {
        self.fill = Some(color);
        self
    }

    /// The corner radius when the theme sets none, in place of
    /// `--radius-element` (Astryx's `--_button-radius`).
    #[must_use]
    pub(crate) fn radius(mut self, radius: f32) -> Self {
        self.radius = Some(radius);
        self
    }

    /// The start and end padding around a shown label when the theme sets
    /// none.
    #[must_use]
    pub(crate) fn padding_inline(mut self, padding: [f32; 2]) -> Self {
        self.padding_inline = Some(padding);
        self
    }

    /// Draws no focus outline, for a button that fills a rounded container
    /// Astryx clips: nothing of the outline shows there, and GPUI, which
    /// clips to a rectangle, would leave its corners.
    #[must_use]
    pub(crate) fn outline_hidden(mut self) -> Self {
        self.outline_hidden = true;
        self
    }

    /// Looks disabled and takes no press, but keeps its tab stop and focus
    /// outline: a control Astryx marks `aria-disabled` inside a container
    /// that fades as a whole, which is what the disabled look paints.
    #[must_use]
    pub(crate) fn inert(mut self, inert: bool) -> Self {
        self.inert = inert;
        self
    }

    /// Text drawn in place of the label, which stays the accessible name,
    /// as Astryx's `children` replace a button's visible label.
    #[must_use]
    pub(crate) fn shown_label(mut self, text: impl Into<SharedString>) -> Self {
        self.shown_label = Some(text.into());
        self
    }

    /// Makes the button a toggle, announced as pressed or not, with
    /// ToggleButton's label: semibold while pressed, its room always the
    /// semibold width so that pressing does not resize the button.
    #[must_use]
    pub(crate) fn toggled(mut self, pressed: bool) -> Self {
        self.toggled = Some(pressed);
        self
    }

    /// Announces whether the layer this button opens is open, as a
    /// disclosure trigger's `aria-expanded`.
    #[must_use]
    pub(crate) fn expanded(mut self, open: bool) -> Self {
        self.expanded = Some(open);
        self
    }

    /// Whether the button takes no press: disabled, inert, or loading and not
    /// interruptible.
    pub(super) fn refuses_press(&self) -> bool {
        self.disabled || self.inert || (self.loading && !self.interruptible)
    }

    /// Announces the `popup` this button opens, and whether it is open.
    #[must_use]
    pub(crate) fn opens(mut self, popup: HasPopup, open: bool) -> Self {
        self.popup = Some(popup);
        self.expanded(open)
    }

    #[must_use]
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// An action the button loads around, after [`on_click`](Self::on_click):
    /// it shows its loading state until the returned task finishes, with the
    /// spinner held back for `--duration-medium-min` so a quick action does
    /// not flash one. Presses while it runs are ignored, unless the button is
    /// [`interruptible`](Self::interruptible).
    #[must_use]
    pub fn click_action(
        mut self,
        action: impl Fn(&ClickEvent, &mut Window, &mut App) -> Task<()> + 'static,
    ) -> Self {
        self.click_action = Some(Rc::new(action));
        self
    }
}

impl Styled for Button {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// Extra content after the label, such as a badge or an icon.
impl ParentElement for Button {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Button {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let member = crate::container::take_button_group_member(cx);
        // An addon of an input group, unless it is in a button group there.
        let addon = member.is_none().then(|| GroupMember::take(cx)).flatten();
        let disabled = self.disabled
            || member.is_some_and(|m| m.disabled)
            || addon.is_some_and(|a| a.disabled);
        let focus = match self.focus_handle.clone() {
            Some(handle) => ControlFocus::with_handle(handle, disabled, window),
            None => ControlFocus::new(&self.id, disabled, window, cx),
        };
        let state = window.use_keyed_state(
            ElementId::NamedChild(Arc::new(self.id.clone()), "loading".into()),
            cx,
            |_, _| LoadingState::default(),
        );
        let now = cx.background_executor().now();
        let (pending, since) = state.update(cx, |s, _| {
            let pending = s.actions > 0;
            if self.loading || pending {
                s.since.get_or_insert(now);
            } else {
                s.since = None;
            }
            (pending, s.since)
        });
        let theme = cx.theme();
        let t = cx.tokens();
        let c = &t.color;
        let text_primary = self.text_primary.unwrap_or(c.text_primary);
        let (fill, on_fill) = match self.variant {
            ButtonVariant::Primary => (c.accent, c.on_accent),
            ButtonVariant::Secondary => (c.neutral, text_primary),
            ButtonVariant::Ghost => (Color::rgba(0), text_primary),
            ButtonVariant::Destructive => (c.error, c.on_error),
        };
        let fill = self.fill.unwrap_or(fill);
        let size = self
            .size
            .or_else(|| crate::container::current_size(cx))
            .unwrap_or_default();
        let props = [
            ("variant", self.variant.astryx_name()),
            ("size", size.astryx_name()),
        ];
        let themed = t.component(Component::Button, &props);
        let on_fill = themed.color(Property::Color, on_fill).unwrap_or(on_fill);
        let fill_in = |states: &[&'static str]| {
            states
                .iter()
                .fold(themed, |style, s| style.state(s))
                .color(Property::BackgroundColor, on_fill)
                .unwrap_or(fill)
        };
        let fill = fill_in(&[]);
        // Astryx layers its hover and pressed overlays over the fill. A
        // pressed button is hovered too, so a theme's hover fill shows under
        // the pressed overlay; a selected one need not be hovered.
        let hover = c.overlay_hover.over(fill_in(&[":hover"])).hsla();
        let pressed = c
            .overlay_pressed
            .over(fill_in(&[":hover", ":active"]))
            .hsla();
        let selected = c.overlay_pressed.over(fill_in(&[":active"])).hsla();
        let radius = self
            .radius
            .or_else(|| current_scoped::<ButtonRadius>(cx).map(|radius| radius.0))
            .unwrap_or(t.radius.element);
        let frame = ThemedBox::new(&themed, radius, on_fill, window);
        let themed_pad = themed_padding_inline(&themed);
        let [pad_start, pad_end] = themed_pad
            .or(self.padding_inline)
            .unwrap_or([t.space.s3; 2]);
        let height = px(size.element(&t));
        let label_style = TypeStyle {
            weight: t.font.weight.medium,
            ..t.text.label
        };
        let ring_color = if self.variant == ButtonVariant::Destructive {
            c.error
        } else {
            t.focus.outline_color
        };
        // Astryx fades the whole button with `opacity: 0.5`; GPUI paints what
        // that shows for the fill, border and label. Extra children fade on
        // their own, as GPUI fades any element.
        // A disabled input group fades its addon once more.
        let group_fade = if addon.is_some_and(|a| a.disabled) {
            GROUP_DISABLED_OPACITY
        } else {
            1.0
        };
        let fade =
            ((disabled || self.inert) && !self.undimmed).then(|| Fade::new(0.5 * group_fade, cx));
        // A spinner's translucent track over the fill: what the faded group
        // shows there, worked out before the fill and label are faded.
        let spinner_paint = fade.map(|fade| {
            let track = on_fill.with_alpha_factor(SpinnerShade::Inherit.track_opacity());
            (
                fade.over(on_fill, fill).hsla(),
                fade.over(track, fill).hsla(),
            )
        });
        let (fill, on_fill, selected) = match fade {
            Some(fade) => {
                let selected = c.overlay_pressed.over(fill_in(&[":active"]));
                (
                    fade.color(fill),
                    fade.over(on_fill, fill),
                    fade.color(selected).hsla(),
                )
            }
            None => (fill, on_fill, selected),
        };
        let mut frame = frame;
        // In a group, the button rounds only the group's outer corners and
        // draws a divider on the edge it shares with the member before it,
        // unless the theme sets its radius or border: theme rules sit in a
        // layer above Astryx's own styles, so they win on every member.
        let mut borders = [frame.border.0; 4];
        if let Some(member) = member {
            if themed.edges(Property::BorderRadius).is_none() {
                frame.corners = member.corners(radius);
            }
            // A theme's `border-width` or `border-style` shorthand covers the
            // divider's edge too; a `border-color` alone only recolors it.
            if themed.length(Property::BorderWidth).is_none()
                && themed.keyword(Property::BorderStyle).is_none()
            {
                borders = member.dividers(t.size.border_width);
                let divider = match self.variant {
                    ButtonVariant::Primary | ButtonVariant::Destructive => c.on_accent,
                    ButtonVariant::Secondary | ButtonVariant::Ghost => c.border,
                };
                frame.border.1 = themed
                    .color(Property::BorderColor, on_fill)
                    .unwrap_or(divider);
            }
        }
        // An input group's addon squares the corners it shares with its
        // neighbors (Astryx's `groupStyles.buttonAddon`).
        if let Some(addon) = addon
            && themed.edges(Property::BorderRadius).is_none()
        {
            let [tl, tr, br, bl] = &mut frame.corners;
            if !addon.first {
                (*tl, *bl) = (0.0, 0.0);
            }
            if !addon.last {
                (*tr, *br) = (0.0, 0.0);
            }
        }
        if let Some(fade) = fade {
            frame.border.1 = fade.over(frame.border.1, fill_in(&[]));
        }
        // A group owns its members' elevation, lifting them as one surface.
        let elevation = if member.is_some() {
            Elevation::None
        } else {
            self.elevation
        };
        let (inset, outset): (Vec<_>, Vec<_>) = shadows(elevation.layers(&t))
            .into_iter()
            .map(|mut shadow| {
                if let Some(fade) = fade {
                    shadow.color.a *= fade.opacity;
                }
                shadow
            })
            .partition(|shadow| shadow.inset);
        let style = self.style;
        // Astryx's `iconSizeByButtonSize`: `sm` (1rem) up to `md`, `md`
        // (1.25rem) for `lg`.
        let icon_box = window.rem_size()
            * match size {
                ElementSize::Lg => 1.25,
                _ => 1.0,
            };
        let link = self.href.filter(|_| !disabled);
        let tooltip = self.tooltip.map(|tooltip| {
            (
                ElementId::NamedChild(Arc::new(self.id.clone()), "tooltip".into()),
                tooltip,
            )
        });
        let draw_children = !self.icon_only || self.icon.is_none();
        let loading = self.loading || pending;
        // Astryx holds back the spinner of an action's loading, and of an
        // interruptible button's, then fades it in; the content hides as it
        // starts. Explicit loading shows it at once, as does reduced motion.
        let (delay, fade_in) = (t.motion.duration.medium_min, t.motion.duration.fast);
        let reveal = match since {
            Some(since) if (pending || self.interruptible) && !cx.reduce_motion() => {
                let after = now.saturating_duration_since(since).checked_sub(delay);
                let opacity = after.map_or(0.0, |after| {
                    if fade_in.is_zero() {
                        1.0
                    } else {
                        (after.as_secs_f32() / fade_in.as_secs_f32()).min(1.0)
                    }
                });
                if opacity < 1.0 {
                    window.request_animation_frame();
                }
                after.map(|_| opacity)
            }
            _ => loading.then_some(1.0),
        };
        // A busy button takes no press, unless it is interruptible; an inert
        // one takes none either.
        let busy = (loading && !self.interruptible) || self.inert;
        let hides_content = reveal.is_some();
        let spinner_id = self.id.clone();

        let button = mirror::Button::new(self.id)
            // A tight row cuts a label, but keeps an icon square.
            .map(|this| {
                if self.icon_only {
                    this.flex_none()
                } else {
                    this.min_w_0().max_w_full()
                }
            })
            .h(height)
            .when(addon.is_some(), |this| this.h_full())
            // Astryx's icon-only button drops its padding, but a theme's
            // `padding-inline` outranks that and can widen a small one past
            // square: the border box never gets narrower than its padding.
            .when(self.icon_only, |this| {
                let [start, end] = themed_pad.unwrap_or([0.0; 2]);
                this.w(height)
                    .min_w(px(start + end + borders[1] + borders[3]))
                    .pl(px(start))
                    .pr(px(end))
            })
            .when(!self.icon_only, |this| {
                this.pl(px(pad_start)).pr(px(pad_end))
            })
            .gap(px(t.space.s2))
            .map(|this| frame.apply(this))
            .when(member.is_some() && borders != [frame.border.0; 4], |this| {
                let [top, right, bottom, left] = borders.map(px);
                this.border_t(top)
                    .border_r(right)
                    .border_b(bottom)
                    .border_l(left)
                    .border_color(frame.border.1.hsla())
            })
            .bg(fill.hsla())
            .text_color(on_fill.hsla())
            .font_stack(theme.body_font())
            .type_style(&label_style)
            .map(|this| {
                if disabled || busy {
                    // Not what is around it has, such as a composer's text
                    // cursor.
                    return this.cursor(CursorStyle::Arrow);
                }
                this.cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .active(move |s| s.bg(pressed))
            })
            .track_focus(&focus.handle)
            .when(self.inert, |this| this.key_context(INERT))
            .when(self.press_keeps_focus, |this| {
                this.on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            })
            .disabled(disabled)
            .selected(self.selected)
            .styles(move |s| s.selected(move |s| s.bg(selected)))
            .when(!outset.is_empty(), |this| {
                this.child(drop_shadows(outset, frame.corners, frame.border.0))
            })
            .when(!inset.is_empty(), |this| {
                this.child(padding_box(frame.border.0, frame.corners).shadow(inset))
            })
            .accessibility_label(self.label.clone())
            // A tooltip that repeats the name adds nothing to it.
            .when_some(
                self.description.or_else(|| {
                    tooltip
                        .as_ref()
                        .map(|(_, tooltip)| tooltip.clone())
                        .filter(|tooltip| tooltip.trim() != self.label.trim())
                }),
                |this, description| this.aria_description(description),
            )
            .when_some(self.toggled, |this, pressed| {
                this.aria_toggled(if pressed {
                    Toggled::True
                } else {
                    Toggled::False
                })
            })
            .when_some(self.expanded, |this, open| this.aria_expanded(open))
            .when(link.is_some(), |this| this.role(Role::Link))
            .map(|this| {
                let states = ControlStates {
                    disabled: self.inert || self.states.disabled,
                    busy: loading || self.states.busy,
                    ..self.states
                };
                let (current, popup) = (self.current, self.popup);
                if states == ControlStates::default() && current.is_none() && popup.is_none() {
                    return this;
                }
                this.aria(move |node| {
                    states.write(node);
                    if let Some(popup) = popup {
                        node.set_has_popup(popup);
                        // GPUI says so only of an element with a click
                        // listener; the popup around this one has it.
                        if !(disabled || busy) {
                            node.add_action(Action::Click);
                        }
                    }
                    if let Some(current) = current {
                        node.set_aria_current(current);
                    }
                })
            })
            // Also while busy, which blocks only the button's own action.
            .middle_click_opens(link.clone())
            .when(
                !busy && (self.on_click.is_some() || self.click_action.is_some() || link.is_some()),
                |this| {
                    let on_click = self.on_click;
                    let click_action = self.click_action;
                    this.on_click(move |event, window, cx| {
                        if let Some(on_click) = &on_click {
                            on_click(event, window, cx);
                        }
                        if let Some(action) = &click_action {
                            let task = action(event, window, cx);
                            state.update(cx, |s, _| s.actions += 1);
                            window.refresh();
                            let state = state.clone();
                            window
                                .spawn(cx, async move |cx| {
                                    task.await;
                                    cx.update(|window, cx| {
                                        state.update(cx, |s, _| s.actions -= 1);
                                        window.refresh();
                                    })
                                    .ok();
                                })
                                .detach();
                        }
                        if let Some(href) = &link {
                            open_href(href, cx);
                        }
                    })
                },
            )
            // The icon takes the label's color, faded with it when disabled.
            // A loading button hides both (Astryx's `color: transparent`)
            // and keeps their room.
            .when_some(self.icon, |this, icon| {
                this.child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size(icon_box)
                        .text_size(icon_box)
                        .when(hides_content, |this| {
                            this.text_color(gpui::transparent_black())
                        })
                        .child(icon),
                )
            })
            .when(!self.icon_only, |this| {
                let shown = self.shown_label.unwrap_or(self.label);
                // One line that ends in an ellipsis when the button is
                // narrower than its label (Astryx's `labelText`).
                let label = div().min_w_0().overflow_hidden();
                let label = match self.toggled {
                    None => label.child(truncated_line(shown).own_direction()),
                    // A zero-height semibold copy under the label holds its
                    // room (ToggleButton's `widthReservation`).
                    Some(pressed) => {
                        let semibold = gpui::FontWeight(t.font.weight.semibold);
                        label.child(
                            div()
                                .flex()
                                .flex_col()
                                .items_center()
                                .max_w_full()
                                .child(
                                    div()
                                        .max_w_full()
                                        .when(pressed, |this| this.font_weight(semibold))
                                        .child(truncated_line(shown.clone()).own_direction()),
                                )
                                .child(
                                    div()
                                        .h_0()
                                        .max_w_full()
                                        .overflow_hidden()
                                        .font_weight(semibold)
                                        .child(truncated_line(shown).own_direction()),
                                ),
                        )
                    }
                };
                if hides_content {
                    this.child(label.text_color(gpui::transparent_black()))
                } else {
                    this.child(label)
                }
            })
            .when(draw_children, |this| {
                if disabled || self.inert {
                    this.children(
                        self.children
                            .into_iter()
                            .map(|child| div().flex_none().opacity(0.5).child(child)),
                    )
                } else {
                    this.children(self.children)
                }
            })
            // Over the content, in the button's text color.
            .when_some(reveal, |this, opacity| {
                this.child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .when(opacity < 1.0, |this| this.opacity(opacity))
                        .child(
                            Spinner::new(ElementId::NamedChild(
                                Arc::new(spinner_id),
                                "spinner".into(),
                            ))
                            .size(SpinnerSize::Sm)
                            .shade(SpinnerShade::Inherit)
                            .decorative()
                            .map(|this| match spinner_paint {
                                Some((arc, track)) => this.paint(arc, track),
                                None => this,
                            }),
                        ),
                )
            })
            .when(!self.outline_hidden, |this| {
                this.children(
                    focus
                        .ring_edges(
                            &t,
                            // An inert button takes focus, and its outline fades with it.
                            fade.map_or(ring_color, |fade| {
                                ring_color.with_alpha_factor(fade.opacity)
                            }),
                            frame.corners,
                            borders,
                        )
                        .map(|ring| match addon.and_then(|addon| addon.layers(cx)) {
                            Some(layers) => layers.raise(RowLayer::Focused, ring),
                            None => ring.into_any_element(),
                        }),
                )
            })
            .children(focus.locator(window))
            .map(|mut this| {
                this.style().refine(&style);
                this
            });
        match tooltip {
            Some((id, tooltip)) => Tooltip::new(id, button)
                .trigger_shrinks(!self.icon_only)
                .content(tooltip)
                .into_any_element(),
            None => button.into_any_element(),
        }
    }
}

/// An Astryx icon button: a square [`Button`] that shows only its icon, the
/// label naming it for assistive technology. A [`tooltip`](Self::tooltip)
/// shows the name to sighted users too.
///
/// ```no_run
/// # use gpui_asterism::*;
/// IconButton::new("settings", "Settings", "⚙")
///     .variant(ButtonVariant::Ghost)
///     .tooltip("Settings");
/// ```
#[derive(IntoElement)]
pub struct IconButton {
    button: Button,
}

impl IconButton {
    /// See [`Button::refuses_press`].
    pub(super) fn refuses_press(&self) -> bool {
        self.button.refuses_press()
    }

    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        icon: impl IntoElement,
    ) -> Self {
        Self {
            button: Button::new(id, label).icon(icon).icon_only(true),
        }
    }

    #[must_use]
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.button = self.button.variant(variant);
        self
    }

    #[must_use]
    pub fn size(mut self, size: ElementSize) -> Self {
        self.button = self.button.size(size);
        self
    }

    /// A resting shadow, for a floating action button.
    #[must_use]
    pub fn elevation(mut self, elevation: Elevation) -> Self {
        self.button = self.button.elevation(elevation);
        self
    }

    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.button = self.button.disabled(disabled);
        self
    }

    /// See [`Button::fill`].
    #[must_use]
    pub(crate) fn fill(mut self, color: Color) -> Self {
        self.button = self.button.fill(color);
        self
    }

    /// See [`Button::radius`].
    #[must_use]
    pub(crate) fn radius(mut self, radius: f32) -> Self {
        self.button = self.button.radius(radius);
        self
    }

    /// See [`Button::inert`].
    #[must_use]
    pub(crate) fn inert(mut self, inert: bool) -> Self {
        self.button = self.button.inert(inert);
        self
    }

    /// Announces `states` and looks the same.
    #[must_use]
    pub(super) fn announces(mut self, states: ControlStates) -> Self {
        self.button.states = states;
        self
    }

    /// See [`Button::opens`].
    #[must_use]
    pub(crate) fn opens(mut self, popup: HasPopup, open: bool) -> Self {
        self.button = self.button.opens(popup, open);
        self
    }

    /// See [`Button::undimmed`].
    #[must_use]
    pub(crate) fn undimmed(mut self, undimmed: bool) -> Self {
        self.button = self.button.undimmed(undimmed);
        self
    }

    /// See [`Button::focus_handle`].
    #[must_use]
    pub(crate) fn focus_handle(mut self, handle: FocusHandle) -> Self {
        self.button = self.button.focus_handle(handle);
        self
    }

    pub(crate) fn is_ghost(&self) -> bool {
        self.button.is_ghost()
    }

    /// See [`Button::text_primary`].
    #[must_use]
    pub(crate) fn text_primary(mut self, color: Color) -> Self {
        self.button = self.button.text_primary(color);
        self
    }

    /// See [`Button::loading`].
    #[must_use]
    pub fn loading(mut self, loading: bool) -> Self {
        self.button = self.button.loading(loading);
        self
    }

    /// See [`Button::interruptible`].
    #[must_use]
    pub fn interruptible(mut self, interruptible: bool) -> Self {
        self.button = self.button.interruptible(interruptible);
        self
    }

    /// See [`Button::selected`].
    #[must_use]
    pub fn selected(mut self, selected: bool) -> Self {
        self.button = self.button.selected(selected);
        self
    }

    /// See [`Button::tooltip`].
    #[must_use]
    pub fn tooltip(mut self, tooltip: impl Into<SharedString>) -> Self {
        self.button = self.button.tooltip(tooltip);
        self
    }

    /// See [`Button::href`].
    #[must_use]
    pub fn href(mut self, href: impl Into<SharedString>) -> Self {
        self.button = self.button.href(href);
        self
    }

    #[must_use]
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.button = self.button.on_click(handler);
        self
    }

    /// See [`Button::click_action`].
    #[must_use]
    pub fn click_action(
        mut self,
        action: impl Fn(&ClickEvent, &mut Window, &mut App) -> Task<()> + 'static,
    ) -> Self {
        self.button = self.button.click_action(action);
        self
    }
}

impl Styled for IconButton {
    fn style(&mut self) -> &mut StyleRefinement {
        self.button.style()
    }
}

impl RenderOnce for IconButton {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.button
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_button_builder() {
        let button = IconButton::new("settings", "Settings", "⚙")
            .variant(ButtonVariant::Ghost)
            .size(ElementSize::Sm)
            .elevation(Elevation::Low)
            .disabled(true)
            .loading(true)
            .selected(true)
            .tooltip("Settings")
            .href("https://example.com")
            .on_click(|_, _, _| {})
            .button;
        assert_eq!(button.label.as_ref(), "Settings");
        assert!(button.icon_only && button.icon.is_some());
        assert_eq!(button.variant, ButtonVariant::Ghost);
        assert_eq!(button.size, Some(ElementSize::Sm));
        assert_eq!(button.elevation, Elevation::Low);
        assert!(button.disabled && button.loading && button.selected);
        assert_eq!(button.tooltip.as_deref(), Some("Settings"));
        assert!(button.href.is_some() && button.on_click.is_some());
    }
    #[test]
    fn button_builder() {
        let button = Button::new("save", "Save")
            .variant(ButtonVariant::Primary)
            .size(ElementSize::Lg)
            .elevation(Elevation::Med)
            .disabled(true)
            .selected(true)
            .loading(true)
            .icon_only(true)
            .icon("+")
            .tooltip("Saves the draft")
            .href("https://example.com")
            .interruptible(true)
            .on_click(|_, _, _| {})
            .click_action(|_, _, _| Task::ready(()));
        assert_eq!(button.label.as_ref(), "Save");
        assert!(button.interruptible && button.click_action.is_some());
        assert_eq!(button.variant, ButtonVariant::Primary);
        assert_eq!(button.size, Some(ElementSize::Lg));
        assert_eq!(button.elevation, Elevation::Med);
        assert!(button.disabled && button.selected && button.loading && button.icon_only);
        assert!(button.on_click.is_some() && button.icon.is_some());
        assert_eq!(button.tooltip.as_deref(), Some("Saves the draft"));
        assert_eq!(button.href.as_deref(), Some("https://example.com"));
    }
}
