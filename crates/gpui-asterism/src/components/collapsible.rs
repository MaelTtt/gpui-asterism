//! Astryx's `Collapsible` and `CollapsibleGroup`: a disclosure row that
//! shows and hides the content below it, and a set of them that opens one
//! or several at a time.

use std::rc::Rc;

use gpui::{
    AnyElement, App, CursorStyle, ElementId, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement, RenderOnce, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
    base::motion::{self, Transition},
    font,
    prelude::FluentBuilder as _,
    px,
};

use crate::mirror::{self, div};

use super::{
    astryx_values,
    chrome_line::ChromeLine,
    focus::ControlFocus,
    focus_within::focus_within,
    icon::{Glyph, current_color_icon, disclosure_chevron},
    unfold::{Unfold, layout_transition},
    wrapped_text::wrapped_text,
};
use crate::{
    AsterismStyled as _,
    theme::{ActiveTheme as _, ColorExt as _},
};

type OpenHandler = Rc<dyn Fn(&bool, &mut Window, &mut App)>;
type ValueHandler = Rc<dyn Fn(&[SharedString], &mut Window, &mut App)>;
type Toggle = Rc<dyn Fn(&mut Window, &mut App)>;

/// A disabled trigger's opacity (`styles.triggerDisabled` in Astryx's
/// `Collapsible.tsx`).
const DISABLED_OPACITY: f32 = 0.5;

/// Which side of a [`Collapsible`]'s trigger its chevron is on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CollapsibleChevronPosition {
    /// Before the label, pointing into the row and turning down when open.
    Start,
    /// After the label, pointing down and turning up when open.
    #[default]
    End,
}

astryx_values!(CollapsibleChevronPosition { Start => "start", End => "end" });

/// The padding a [`CollapsibleGroup`] gives its rows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CollapsibleDensity {
    Compact,
    #[default]
    Balanced,
    Spacious,
}

astryx_values!(CollapsibleDensity {
    Compact => "compact",
    Balanced => "balanced",
    Spacious => "spacious",
});

/// Whether a [`CollapsibleGroup`] keeps one item open or several.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CollapsibleGroupType {
    /// Opening an item closes the one open before it.
    #[default]
    Single,
    Multiple,
}

astryx_values!(CollapsibleGroupType { Single => "single", Multiple => "multiple" });

/// What a [`CollapsibleGroup`] hands each of its items.
struct GroupLink {
    animated_layout: bool,
    divided: bool,
    first: bool,
    density: Option<CollapsibleDensity>,
    chevron_position: Option<CollapsibleChevronPosition>,
    /// The open state and toggle of an item with a [`value`](Collapsible::value).
    control: Option<(bool, Toggle)>,
}

/// A trigger row that shows and hides its children, as Astryx's
/// `Collapsible`: the label reads as a section header, a chevron shows the
/// state. Open by default (see [`default_open`](Self::default_open)), or as
/// [`open`](Self::open) says when set; [`on_open_change`](Self::on_open_change)
/// reports the next state.
///
/// ```no_run
/// # use gpui_asterism::*;
/// Collapsible::new("details", "Shipping details")
///     .default_open(false)
///     .child("Ships in two business days.");
/// ```
#[derive(IntoElement)]
pub struct Collapsible {
    id: ElementId,
    label: SharedString,
    trigger: Option<AnyElement>,
    open: Option<bool>,
    default_open: bool,
    disabled: bool,
    chevron_position: Option<CollapsibleChevronPosition>,
    on_open_change: Option<OpenHandler>,
    animated_layout: bool,
    value: Option<SharedString>,
    group: Option<GroupLink>,
    children: Vec<AnyElement>,
}

impl Collapsible {
    /// A collapsible titled `label`, which also names its trigger.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            trigger: None,
            open: None,
            default_open: true,
            disabled: false,
            chevron_position: None,
            on_open_change: None,
            animated_layout: false,
            value: None,
            group: None,
            children: Vec::new(),
        }
    }

    /// Composed trigger content in place of the label's text, which still
    /// names the trigger.
    #[must_use]
    pub fn trigger(mut self, trigger: impl IntoElement) -> Self {
        self.trigger = Some(trigger.into_any_element());
        self
    }

    /// Shows the children when `true`, whatever the trigger does; report
    /// clicks back through [`on_open_change`](Self::on_open_change).
    #[must_use]
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    /// Whether a collapsible without [`open`](Self::open) starts with its
    /// children shown. Open by default.
    #[must_use]
    pub fn default_open(mut self, open: bool) -> Self {
        self.default_open = open;
        self
    }

    /// A dimmed trigger that does not toggle and is skipped by Tab.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Which side of the trigger the chevron is on, over the group's.
    #[must_use]
    pub fn chevron_position(mut self, position: CollapsibleChevronPosition) -> Self {
        self.chevron_position = Some(position);
        self
    }

    /// Called with the next open state when the trigger is clicked, by
    /// reference so `cx.listener` fits.
    #[must_use]
    pub fn on_open_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }

    /// Unfolds and folds the content, moving what comes after it along,
    /// instead of showing and hiding it at once.
    #[must_use]
    pub fn animated_layout(mut self, animated: bool) -> Self {
        self.animated_layout = animated;
        self
    }

    /// The item's name in a [`CollapsibleGroup`], which then opens and
    /// closes it.
    #[must_use]
    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = Some(value.into());
        self
    }
}

impl ParentElement for Collapsible {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

/// How far Chrome's `text-box-trim: trim-both` with `text-box-edge: cap
/// alphabetic` cuts a line box at its top and bottom: down to the cap
/// height above the baseline, and up to the baseline.
fn cap_trim(line_height: f32, baseline: f32, cap_height: f32) -> (f32, f32) {
    (baseline - cap_height, line_height - baseline)
}

impl RenderOnce for Collapsible {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let default_open = self.default_open;
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| default_open);
        let group = self.group;
        let control = group.as_ref().and_then(|g| g.control.clone());
        let is_open = match &control {
            Some((open, _)) => *open,
            None => self.open.unwrap_or(*state.read(cx)),
        };
        let position = self
            .chevron_position
            .or(group.as_ref().and_then(|g| g.chevron_position))
            .unwrap_or_default();
        let density = group.as_ref().and_then(|g| g.density);
        let divided = group.as_ref().is_some_and(|g| g.divided && !g.first);
        let at_start = position == CollapsibleChevronPosition::Start;

        let animated = self.animated_layout || group.as_ref().is_some_and(|g| g.animated_layout);
        let target = if is_open { 1.0 } else { 0.0 };
        let shown = if animated {
            let id = ElementId::from((self.id.clone(), "shown"));
            motion::transition(id, target, layout_transition(cx), window, cx)
        } else {
            target
        };
        // The frame that opens it shows none of it yet, but measures it.
        let moving = (shown - target).abs() > f32::EPSILON;

        let focus = ControlFocus::new(&self.id, self.disabled, window, cx);
        let inside = window
            .use_keyed_state((self.id.clone(), "content-focus"), cx, |_, cx| {
                cx.focus_handle().tab_stop(false)
            })
            .read(cx)
            .clone();
        if !is_open && !self.disabled && inside.contains_focused(window, cx) {
            focus.handle.focus(window, cx);
        }
        // The chevron turns on Astryx's `--duration-fast` and
        // `--ease-standard`, or along with animated content; under reduced
        // motion it turns at once.
        let turn = {
            let motion = &cx.tokens().motion;
            let (duration, ease) = (motion.duration.fast, motion.ease.standard);
            let open_turn = if at_start { 90.0 } else { 180.0 };
            motion::transition(
                ElementId::Name(format!("{}-chevron", self.id).into()),
                if is_open { open_turn } else { 0.0 },
                if animated {
                    layout_transition(cx)
                } else {
                    Transition::new(duration).ease(move |p| ease.ease(p))
                },
                window,
                cx,
            )
        };
        let theme = cx.theme();
        let t = cx.tokens();
        let body = theme.body_font();
        let large = t.text.large;
        let icons = theme.astryx().icons;
        // The box and glyph take the trigger's type size (`styles.chevron`).
        let chevron = || {
            div()
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(large.size))
                .text_color(t.color.icon_secondary.hsla())
                .when(at_start, |this| this.mr(px(t.space.s2)))
                .child(if at_start {
                    disclosure_chevron(icons, large.size, turn).into_any_element()
                } else {
                    let chevron = Glyph::ChevronDown.of(icons);
                    current_color_icon(chevron, large.size, turn).into_any_element()
                })
        };

        let label = match self.trigger {
            Some(trigger) => div().flex_1().min_w_0().child(trigger),
            None => {
                let mut face = font(body.family.clone());
                face.fallbacks = Some(body.fallbacks.clone());
                face.weight = FontWeight(t.font.weight.semibold);
                let size = px(large.size);
                let line_height = large.line_height();
                let line = ChromeLine::of(&face, size, line_height, window);
                let text_system = window.text_system();
                let font_id = text_system.resolve_font(&face);
                let cap_height = f32::from(text_system.cap_height(font_id, size));
                let (top, bottom) = cap_trim(line_height, line.baseline, cap_height);
                div().flex_1().min_w_0().child(
                    div()
                        .mt(px(-top))
                        .mb(px(-bottom))
                        .child(wrapped_text(self.label.clone())),
                )
            }
        };

        let toggle: Toggle = match control {
            Some((_, toggle)) => toggle,
            None => {
                let uncontrolled = self.open.is_none();
                let on_open_change = self.on_open_change.clone();
                Rc::new(move |window, cx| {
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
            }
        };
        let enabled = !self.disabled;
        let pressed = t.color.overlay_pressed.hsla();
        let trigger_padding = density.map(|density| match density {
            CollapsibleDensity::Compact => t.space.s1,
            CollapsibleDensity::Balanced => t.space.s2,
            CollapsibleDensity::Spacious => t.space.s3,
        });
        let trigger = mirror::Button::new((self.id.clone(), "trigger"))
            .track_focus(&focus.handle)
            .disabled(self.disabled)
            .relative()
            .flex()
            .items_center()
            .justify_between()
            .w_full()
            .font_stack(body)
            .type_style(&asterism_tokens::TypeStyle {
                weight: t.font.weight.semibold,
                ..large
            })
            .text_color(t.color.text_primary.hsla())
            .when_some(trigger_padding, |this, p| this.py(px(p)))
            .when(self.disabled, |this| this.opacity(DISABLED_OPACITY))
            .when(enabled, |this| {
                this.cursor(CursorStyle::PointingHand)
                    .active(move |s| s.bg(pressed))
                    .on_click(move |_, window, cx| toggle(window, cx))
            })
            .aria_expanded(is_open)
            .accessibility_label(self.label)
            .when(at_start, |this| this.child(chevron()))
            .child(label)
            .when(!at_start, |this| this.child(chevron()))
            .children(focus.ring(&t, t.focus.outline_color, 0.0, 0.0));

        let content_padding = density.map(|density| match density {
            CollapsibleDensity::Compact => t.space.s1,
            CollapsibleDensity::Balanced => t.space.s2,
            CollapsibleDensity::Spacious => t.space.s3,
        });
        let content = div()
            .when(!is_open && !moving, |this| this.hidden())
            .pt(px(t.space.s1))
            .when_some(content_padding, |this, p| this.pb(px(p)))
            .font_stack(body)
            .type_style(&t.text.body)
            .text_color(t.color.text_primary.hsla())
            .child(focus_within(&inside, div().children(self.children)));
        let content = if moving {
            let id = ElementId::from((self.id.clone(), "content"));
            Unfold::faded(&id, shown, content, window, cx).into_any_element()
        } else {
            content.into_any_element()
        };

        div()
            .id(self.id)
            .w_full()
            .when(divided, |this| {
                this.border_t(px(t.size.border_width))
                    .border_color(t.color.border.hsla())
            })
            .child(trigger)
            .child(content)
    }
}

/// A set of [`Collapsible`]s opened by value, as Astryx's
/// `CollapsibleGroup`: one at a time by default, or several with
/// [`CollapsibleGroupType::Multiple`]. Items without a
/// [`value`](Collapsible::value) open on their own. With
/// [`dividers`](Self::dividers) a hairline separates the items, which then
/// take balanced padding unless [`density`](Self::density) says otherwise.
///
/// ```no_run
/// # use gpui_asterism::*;
/// CollapsibleGroup::new("faq")
///     .default_value(["shipping"])
///     .dividers(true)
///     .child(Collapsible::new("shipping", "Shipping").value("shipping").child("Two days."))
///     .child(Collapsible::new("returns", "Returns").value("returns").child("Thirty days."));
/// ```
#[derive(IntoElement)]
pub struct CollapsibleGroup {
    id: ElementId,
    kind: CollapsibleGroupType,
    value: Option<Vec<SharedString>>,
    default_value: Vec<SharedString>,
    on_change: Option<ValueHandler>,
    dividers: bool,
    density: Option<CollapsibleDensity>,
    chevron_position: Option<CollapsibleChevronPosition>,
    animated_layout: bool,
    items: Vec<Collapsible>,
}

impl CollapsibleGroup {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            kind: CollapsibleGroupType::Single,
            value: None,
            default_value: Vec::new(),
            on_change: None,
            dividers: false,
            density: None,
            chevron_position: None,
            animated_layout: false,
            items: Vec::new(),
        }
    }

    /// One item open at a time (the default) or several.
    #[must_use]
    pub fn kind(mut self, kind: CollapsibleGroupType) -> Self {
        self.kind = kind;
        self
    }

    /// The values of the open items, whatever the triggers do; report
    /// clicks back through [`on_change`](Self::on_change).
    #[must_use]
    pub fn value(mut self, value: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.value = Some(value.into_iter().map(Into::into).collect());
        self
    }

    /// The values of the items open at first, without [`value`](Self::value).
    #[must_use]
    pub fn default_value(
        mut self,
        value: impl IntoIterator<Item = impl Into<SharedString>>,
    ) -> Self {
        self.default_value = value.into_iter().map(Into::into).collect();
        self
    }

    /// Called with the next open values when a trigger is clicked: none or
    /// one for a single group.
    #[must_use]
    pub fn on_change(
        mut self,
        handler: impl Fn(&[SharedString], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// A hairline between the items.
    #[must_use]
    pub fn dividers(mut self, dividers: bool) -> Self {
        self.dividers = dividers;
        self
    }

    /// The items' padding; balanced by default with dividers, none without.
    #[must_use]
    pub fn density(mut self, density: CollapsibleDensity) -> Self {
        self.density = Some(density);
        self
    }

    /// Which side of each trigger the chevron is on, unless an item says.
    #[must_use]
    pub fn chevron_position(mut self, position: CollapsibleChevronPosition) -> Self {
        self.chevron_position = Some(position);
        self
    }

    /// [`Collapsible::animated_layout`] for every item.
    #[must_use]
    pub fn animated_layout(mut self, animated: bool) -> Self {
        self.animated_layout = animated;
        self
    }

    /// Adds an item.
    #[must_use]
    pub fn child(mut self, item: Collapsible) -> Self {
        self.items.push(item);
        self
    }

    /// Adds items.
    #[must_use]
    pub fn children(mut self, items: impl IntoIterator<Item = Collapsible>) -> Self {
        self.items.extend(items);
        self
    }
}

/// The open values after toggling `value`.
fn toggled(
    kind: CollapsibleGroupType,
    open: &[SharedString],
    value: &SharedString,
) -> Vec<SharedString> {
    let was_open = open.contains(value);
    match kind {
        CollapsibleGroupType::Single if was_open => Vec::new(),
        CollapsibleGroupType::Single => vec![value.clone()],
        CollapsibleGroupType::Multiple if was_open => {
            open.iter().filter(|v| *v != value).cloned().collect()
        }
        CollapsibleGroupType::Multiple => {
            let mut next = open.to_vec();
            next.push(value.clone());
            next
        }
    }
}

impl RenderOnce for CollapsibleGroup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let default_value = self.default_value;
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| default_value);
        let controlled = self.value.is_some();
        let open: Rc<[SharedString]> = self.value.unwrap_or_else(|| state.read(cx).clone()).into();
        let density = self
            .density
            .or(self.dividers.then_some(CollapsibleDensity::Balanced));
        let (kind, on_change) = (self.kind, self.on_change);
        let items = self.items.into_iter().enumerate().map(|(i, mut item)| {
            let control = item.value.clone().map(|value| {
                let (open, state, on_change) = (open.clone(), state.clone(), on_change.clone());
                let is_open = open.contains(&value);
                let toggle: Toggle = Rc::new(move |window, cx| {
                    let next = toggled(kind, &open, &value);
                    if !controlled {
                        state.update(cx, |open, cx| {
                            open.clone_from(&next);
                            cx.notify();
                        });
                    }
                    if let Some(handler) = &on_change {
                        handler(&next, window, cx);
                    }
                });
                (is_open, toggle)
            });
            item.group = Some(GroupLink {
                animated_layout: self.animated_layout,
                divided: self.dividers,
                first: i == 0,
                density,
                chevron_position: self.chevron_position,
                control,
            });
            item
        });
        // Without dividers Astryx renders no element of its own, so each
        // full-width item spans the parent; a full-width root stands in.
        div()
            .id(self.id)
            .map(|this| {
                if self.dividers {
                    this.flex().flex_col()
                } else {
                    this.w_full()
                }
            })
            .children(items)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builders_set_each_option() {
        let item = Collapsible::new("a", "A")
            .open(false)
            .default_open(false)
            .disabled(true)
            .chevron_position(CollapsibleChevronPosition::Start)
            .value("a")
            .on_open_change(|_, _, _| {})
            .child("content");
        assert_eq!(item.open, Some(false));
        assert!(!item.default_open && item.disabled);
        assert_eq!(
            item.chevron_position,
            Some(CollapsibleChevronPosition::Start)
        );
        assert_eq!(item.value.as_deref(), Some("a"));
        assert!(item.on_open_change.is_some());
        assert_eq!(item.children.len(), 1);
        assert!(Collapsible::new("b", "B").default_open, "open by default");

        let group = CollapsibleGroup::new("g")
            .kind(CollapsibleGroupType::Multiple)
            .default_value(["a"])
            .value(["a", "b"])
            .dividers(true)
            .density(CollapsibleDensity::Compact)
            .chevron_position(CollapsibleChevronPosition::Start)
            .child(item);
        assert_eq!(group.kind, CollapsibleGroupType::Multiple);
        assert_eq!(group.value.as_ref().map(Vec::len), Some(2));
        assert_eq!(group.default_value.len(), 1);
        assert!(group.dividers);
        assert_eq!(group.items.len(), 1);
    }

    #[test]
    fn a_single_group_keeps_one_open_and_a_multiple_group_several() {
        let (a, b): (SharedString, SharedString) = ("a".into(), "b".into());
        let single = CollapsibleGroupType::Single;
        assert_eq!(
            toggled(single, std::slice::from_ref(&a), &b),
            vec![b.clone()]
        );
        assert!(toggled(single, std::slice::from_ref(&a), &a).is_empty());
        let multiple = CollapsibleGroupType::Multiple;
        assert_eq!(
            toggled(multiple, std::slice::from_ref(&a), &b),
            vec![a.clone(), b.clone()]
        );
        assert_eq!(toggled(multiple, &[a.clone(), b.clone()], &a), vec![b]);
    }

    #[test]
    fn the_trim_cuts_to_the_cap_height_and_the_baseline() {
        // Liberation Sans at 14px on a 20px line: the baseline sits 15px
        // down, so a 10px cap height leaves 5px above and 5px below.
        assert_eq!(cap_trim(20.0, 15.0, 10.0), (5.0, 5.0));
    }
}
