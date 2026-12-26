//! Astryx's `SelectableCard`, a card that toggles between selected and
//! not, and `SelectableCardGroup`, a set of them as one choice or several.

use std::{cell::Cell, rc::Rc};

use asterism_tokens::{Component, Property};
use gpui::{
    AccessibleAction, AnyElement, App, Axis, CursorStyle, ElementId, InteractiveElement as _,
    IntoElement, MouseButton, ParentElement, Refineable as _, RenderOnce, Role, SharedString,
    StatefulInteractiveElement as _, StyleRefinement, Styled, Window, prelude::FluentBuilder as _,
    px,
};

use crate::mirror::{self, div};

use super::{
    AstryxValue as _, Card, CardVariant, Elevation, SpacingStep, astryx_values,
    card::Pressable,
    field::Field,
    focus::{ControlFocus, hover_group},
    selection::selected_text,
};
use crate::{
    aria::Aria,
    container::{current_scoped, publish_scoped},
    theme::ActiveTheme as _,
};

/// A selection change handler: the next selection, by reference.
type ChangeHandler = Rc<dyn Fn(&bool, &mut Window, &mut App)>;
/// A group's change handler: the next chosen values, by reference.
type ValuesHandler = Rc<dyn Fn(&[SharedString], &mut Window, &mut App)>;
/// A request to change a card's selection.
type Request = Rc<dyn Fn(&mut Window, &mut App)>;

/// What a [`SelectableCardGroup`] hands the member cards in it (Astryx's
/// `SelectableCardInputContext`).
#[derive(Clone)]
struct GroupLink {
    /// A single choice: each card is a radio, which only selects unless
    /// the choice is `clearable`.
    radio: bool,
    /// Activating the chosen radio clears the choice.
    clearable: bool,
    selected: Rc<[SharedString]>,
    disabled: bool,
    /// Turns a member's value on or off, reporting the group's next value.
    change: Rc<dyn Fn(&SharedString, bool, &mut Window, &mut App)>,
    /// How many members have rendered so far this frame, which gives each
    /// radio its position in the set.
    rendered: Rc<Cell<usize>>,
    /// How many members rendered in the frame before (the set's size).
    count: usize,
}

/// A card that toggles between selected and unselected, as Astryx's
/// `SelectableCard`: a click on its surface, or Space or Enter while it has
/// focus, reports the opposite of `selected`. A selected card shows a 2px
/// inset ring, and the default variant's border, in the accent color (a hue
/// variant's border color for a hue). A click on a control inside it keeps
/// to that control. Assistive technology announces it as a checkbox.
///
/// ```no_run
/// # use gpui_asterism::{ParentElement as _, SelectableCard};
/// SelectableCard::new("plan-pro", "Pro plan")
///     .selected(true)
///     .on_change(|selected, _, _| println!("{selected}"))
///     .child("Pro plan");
/// ```
#[derive(IntoElement)]
pub struct SelectableCard {
    id: ElementId,
    label: SharedString,
    selected: bool,
    on_change: Option<ChangeHandler>,
    disabled: bool,
    variant: CardVariant,
    elevation: Elevation,
    padding: Option<SpacingStep>,
    value: Option<SharedString>,
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl SelectableCard {
    /// A card named `label` for assistive technology.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            selected: false,
            on_change: None,
            disabled: false,
            variant: CardVariant::Default,
            elevation: Elevation::None,
            padding: None,
            value: None,
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// Whether the card is selected (controlled).
    #[must_use]
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Reports the next selection when the card is toggled.
    #[must_use]
    pub fn on_change(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// A disabled card dims and ignores toggles but keeps its tab stop.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    #[must_use]
    pub fn variant(mut self, variant: CardVariant) -> Self {
        self.variant = variant;
        self
    }

    /// The resting shadow depth; the selection ring composes over it.
    #[must_use]
    pub fn elevation(mut self, elevation: Elevation) -> Self {
        self.elevation = elevation;
        self
    }

    /// Padding on every edge. Defaults to the theme's card padding.
    #[must_use]
    pub fn padding(mut self, padding: SpacingStep) -> Self {
        self.padding = Some(padding);
        self
    }

    /// What the card stands for in the [`SelectableCardGroup`] around it.
    /// A card with a value and no [`on_change`](Self::on_change) is a
    /// member: the group decides whether it is selected and handles its
    /// toggles, and in a single choice it is a radio. Outside a group such a
    /// card is unselected and disabled. With an `on_change`, the value is
    /// ignored and the card stands alone.
    #[must_use]
    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = Some(value.into());
        self
    }
}

impl Styled for SelectableCard {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for SelectableCard {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

/// Astryx's disabled card opacity.
const DISABLED_OPACITY: f32 = 0.5;

impl RenderOnce for SelectableCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        let c = &t.color;
        // A member: a value with no handler of its own (Astryx's
        // `memberValue`), which takes its selection from the group.
        let member = self.value.filter(|_| self.on_change.is_none());
        let group = member
            .as_ref()
            .and_then(|_| current_scoped::<Option<GroupLink>>(cx).flatten());
        let stray = member.is_some() && group.is_none();
        let selected = match (&member, &group) {
            (Some(value), Some(group)) => group.selected.contains(value),
            (Some(_), None) => false,
            (None, _) => self.selected,
        };
        // The group or the card disabling it is enough.
        let disabled = stray || group.as_ref().is_some_and(|g| g.disabled) || self.disabled;
        let radio = group.as_ref().is_some_and(|g| g.radio);
        let position = group.as_ref().map(|g| {
            let position = g.rendered.get() + 1;
            g.rendered.set(position);
            (position, g.count.max(position))
        });
        let request: Option<Request> = match (member, group) {
            (None, _) => self.on_change.map(|on_change| {
                let next = !selected;
                Rc::new(move |window: &mut Window, cx: &mut App| on_change(&next, window, cx))
                    as Request
            }),
            (Some(_), None) => None,
            // A radio only selects: a selected one stays selected, unless
            // the group lets it clear.
            (Some(_), Some(group)) if group.radio && selected && !group.clearable => None,
            (Some(value), Some(group)) => {
                Some(Rc::new(move |window: &mut Window, cx: &mut App| {
                    (group.change)(&value, !selected, window, cx);
                }))
            }
        };
        let card_props = [
            ("variant", self.variant.astryx_name()),
            ("elevation", self.elevation.astryx_name()),
        ];
        let corners = t
            .component(Component::Card, &card_props)
            .edges(Property::BorderRadius)
            .unwrap_or([t.radius.container; 4]);
        let ring = selected.then_some(match self.variant {
            CardVariant::Default | CardVariant::Transparent | CardVariant::Muted => c.accent,
            CardVariant::Blue => c.border_blue,
            CardVariant::Cyan => c.border_cyan,
            CardVariant::Gray => c.border_gray,
            CardVariant::Green => c.border_green,
            CardVariant::Orange => c.border_orange,
            CardVariant::Pink => c.border_pink,
            CardVariant::Purple => c.border_purple,
            CardVariant::Red => c.border_red,
            CardVariant::Teal => c.border_teal,
            CardVariant::Yellow => c.border_yellow,
        });
        // A disabled card keeps its tab stop and its outline.
        let focus = ControlFocus::new(&self.id, false, window, cx);
        // Whether the press a click ends began on a focusable control inside
        // the card (see `ClickableCard`).
        let nested = window
            .use_keyed_state((self.id.clone(), "nested-press"), cx, |_, _| {
                Rc::new(Cell::new(false))
            })
            .read(cx)
            .clone();
        let hover = hover_group("selectable-card", &self.id);
        let enabled = !disabled;
        let change = request.filter(|_| enabled);
        // The card's tab stop, announced as a checkbox (or, in a single
        // choice, a radio) with the card's selection (Astryx's visually
        // hidden `<input>`). A disabled member radio stays enabled for the
        // group, so arrow keys still reach it, as Astryx's `aria-disabled`.
        let input_id = ElementId::from((self.id.clone(), "input"));
        let input = if radio {
            mirror::Radio::new(input_id)
                .checked(selected)
                .track_focus(&focus.handle)
                .accessibility_label(self.label.clone())
                .when(disabled, Aria::aria_disabled)
                .when_some(position, |this, (position, count)| {
                    this.set_position(position, count)
                })
                .when_some(change.clone(), |this, change| {
                    if !selected {
                        return this.on_change(move |_, _, window, cx| change(window, cx));
                    }
                    // A checked radio reports nothing itself: Space, or
                    // assistive technology, clears it here. Enter never
                    // clears.
                    let clear = change.clone();
                    this.on_a11y_action(AccessibleAction::Click, move |_, window, cx| {
                        clear(window, cx);
                    })
                    .on_key_down(move |event, window, cx| {
                        let stroke = &event.keystroke;
                        if stroke.key == "space" && !stroke.modifiers.modified() {
                            window.prevent_default();
                            cx.stop_propagation();
                            change(window, cx);
                        }
                    })
                })
                .absolute()
                .top_0()
                .left_0()
                .size(px(1.0))
                .overflow_hidden()
                .into_any_element()
        } else {
            mirror::Checkbox::new(input_id)
                .checked(selected)
                .track_focus(&focus.handle)
                .accessibility_label(self.label.clone())
                .when(disabled, Aria::aria_disabled)
                .when_some(change.clone(), |this, change| {
                    this.on_change(move |_, _, window, cx| change(window, cx))
                })
                .absolute()
                .top_0()
                .left_0()
                .size(px(1.0))
                .overflow_hidden()
                .into_any_element()
        };
        let selected = if selected { "true" } else { "false" };
        let card = Card::new()
            .variant(self.variant)
            .elevation(self.elevation)
            .when_some(self.padding, Card::padding)
            .selected(ring)
            .flex_grow(1.0)
            .pressable(Pressable {
                group: hover.clone(),
                tinted: enabled,
                target: (
                    Component::SelectableCard,
                    [
                        ("variant", self.variant.astryx_name()),
                        ("selected", selected),
                    ]
                    .into_iter()
                    .chain(disabled.then_some(("disabled", "disabled")))
                    .collect(),
                ),
                emphasize_border: false,
                inherit_radius: true,
            })
            .children(self.children);
        div()
            .id(self.id.clone())
            .group(hover)
            .relative()
            .flex()
            .flex_col()
            .when(enabled, |this| this.cursor(CursorStyle::PointingHand))
            .when_some(change, |this, change| {
                let pressed = nested.clone();
                this.on_mouse_down(MouseButton::Left, move |_, window, _| {
                    pressed.set(window.default_prevented());
                })
                .on_click(move |event, window, cx| {
                    if !nested.get() && !selected_text(event, window, cx) {
                        change(window, cx);
                    }
                })
            })
            .when(disabled, |this| this.opacity(DISABLED_OPACITY))
            // First, so it is the card's tab stop ahead of any control inside.
            .child(input)
            .child(card)
            .children(focus.ring_edges(&t, t.focus.outline_color, corners, [0.0; 4]))
            .map(|mut this| {
                this.style().refine(&self.style);
                this
            })
    }
}

/// How many cards of a [`SelectableCardGroup`] can be chosen at once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SelectableCardGroupType {
    /// One, as a radio group: one tab stop, arrow keys that move and select.
    #[default]
    Single,
    /// One or none: as [`Self::Single`], and a click or Space on the chosen
    /// card clears the choice. Enter and the arrow keys never clear it.
    SingleClearable,
    /// Any number, as a group of checkboxes.
    Multiple,
}

astryx_values!(SelectableCardGroupType {
    Single => "single",
    SingleClearable => "singleClearable",
    Multiple => "multiple",
});

/// Astryx's `SelectableCardGroup`: [`SelectableCard`]s, each with a
/// [`value`](SelectableCard::value), under a group label, as one choice or
/// several. One choice is a radio group: the cards are one tab stop, the
/// arrow keys move between them and select, and each announces its place
/// in the set. Several are a group of checkboxes. The cards wrap in rows
/// [`spacing 3`] apart, or stack.
///
/// It is controlled: a choice reports the next chosen values through
/// [`on_change`](Self::on_change), the newest last; pass them back
/// through [`value`](Self::value). Disabling it disables every card; they
/// keep their tab stops.
///
/// ```no_run
/// # use gpui_asterism::*;
/// SelectableCardGroup::new("plan", "Plan")
///     .value(["pro"])
///     .on_change(|values, _, _| println!("{values:?}"))
///     .child(SelectableCard::new("basic", "Basic").value("basic").child("Basic"))
///     .child(SelectableCard::new("pro", "Pro").value("pro").child("Pro"));
/// ```
#[derive(IntoElement)]
pub struct SelectableCardGroup {
    id: ElementId,
    label: SharedString,
    kind: SelectableCardGroupType,
    value: Vec<SharedString>,
    on_change: Option<ValuesHandler>,
    label_hidden: bool,
    description: Option<SharedString>,
    disabled: bool,
    orientation: Axis,
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl SelectableCardGroup {
    /// A group shown under `label`, which also names it.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            kind: SelectableCardGroupType::Single,
            value: Vec::new(),
            on_change: None,
            label_hidden: false,
            description: None,
            disabled: false,
            orientation: Axis::Horizontal,
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// One choice (the default), one that can be cleared, or several.
    #[must_use]
    pub fn kind(mut self, kind: SelectableCardGroupType) -> Self {
        self.kind = kind;
        self
    }

    /// The chosen cards' values: none or one for a single choice.
    #[must_use]
    pub fn value(mut self, value: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.value = value.into_iter().map(Into::into).collect();
        self
    }

    /// Called with the next chosen values: the one chosen for a single
    /// choice, none when a clearable one is cleared, the new list for
    /// several (the newest last).
    #[must_use]
    pub fn on_change(
        mut self,
        handler: impl Fn(&[SharedString], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Keep the label as the group's accessible name without drawing it (or
    /// the description).
    #[must_use]
    pub fn label_hidden(mut self, hidden: bool) -> Self {
        self.label_hidden = hidden;
        self
    }

    /// Supporting text under the label.
    #[must_use]
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Disables every card; they stay focusable.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Horizontal (the default) wraps the cards in rows; vertical stacks
    /// them, as wide as the group.
    #[must_use]
    pub fn orientation(mut self, orientation: Axis) -> Self {
        self.orientation = orientation;
        self
    }
}

/// The values chosen after `value` is turned on or off (Astryx's
/// `onMemberChange`).
fn chosen_values(
    kind: SelectableCardGroupType,
    current: &[SharedString],
    value: &SharedString,
    on: bool,
) -> Option<Vec<SharedString>> {
    let others = current.iter().filter(|v| *v != value).cloned();
    match kind {
        SelectableCardGroupType::Single => on.then(|| vec![value.clone()]),
        SelectableCardGroupType::SingleClearable if on => Some(vec![value.clone()]),
        SelectableCardGroupType::SingleClearable => current.contains(value).then(Vec::new),
        SelectableCardGroupType::Multiple if on => Some(others.chain([value.clone()]).collect()),
        SelectableCardGroupType::Multiple => Some(others.collect()),
    }
}

impl Styled for SelectableCardGroup {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for SelectableCardGroup {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for SelectableCardGroup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        let radio = self.kind != SelectableCardGroupType::Multiple;
        // The members counted in the frame before give the set its size;
        // before the first frame, the children do.
        let rendered = window
            .use_keyed_state((self.id.clone(), "members"), cx, |_, _| {
                Rc::new(Cell::new(0))
            })
            .read(cx)
            .clone();
        let count = match rendered.replace(0) {
            0 => self.children.len(),
            count => count,
        };
        let (kind, on_change) = (self.kind, self.on_change);
        let current: Rc<[SharedString]> = self.value.into();
        let link = GroupLink {
            radio,
            clearable: self.kind == SelectableCardGroupType::SingleClearable,
            selected: current.clone(),
            disabled: self.disabled,
            change: Rc::new(move |value, on, window, cx| {
                if let (Some(on_change), Some(next)) =
                    (&on_change, chosen_values(kind, &current, value, on))
                {
                    on_change(&next, window, cx);
                }
            }),
            rendered,
            count,
        };
        // Astryx's group element: a wrapping row of cards `spacing 3` apart,
        // or a column.
        let mut layout = StyleRefinement::default().flex().gap(px(t.space.s3));
        layout = match self.orientation {
            Axis::Horizontal => layout.flex_row().flex_wrap(),
            Axis::Vertical => layout.flex_col(),
        };
        layout.refine(&self.style);
        let control = if radio {
            let mut group = mirror::RadioGroup::new(self.id.clone())
                .axis(self.orientation)
                .aria_label(self.label.clone())
                .when_some(self.description.clone(), |this, description| {
                    this.aria_description(description)
                })
                .children(self.children);
            group.style().refine(&layout);
            group.into_any_element()
        } else {
            let mut group = div()
                .id(self.id.clone())
                .role(Role::Group)
                .aria_label(self.label.clone())
                .when_some(self.description.clone(), |this, description| {
                    this.aria_description(description)
                })
                .children(self.children);
            group.style().refine(&layout);
            group.into_any_element()
        };
        Field {
            description: self.description,
            label_hidden: self.label_hidden,
            disabled: self.disabled,
            ..Field::new(self.label)
        }
        .render(&self.id, publish_scoped(Some(link), control), window, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selectable_card_builder() {
        let card = SelectableCard::new("c", "Pro plan")
            .selected(true)
            .on_change(|_, _, _| {})
            .disabled(true)
            .variant(CardVariant::Blue)
            .elevation(Elevation::Low)
            .padding(SpacingStep::S2)
            .child("content");
        assert_eq!(card.label.as_ref(), "Pro plan");
        assert!(card.selected);
        assert!(card.on_change.is_some());
        assert!(card.disabled);
        assert_eq!(card.variant, CardVariant::Blue);
        assert_eq!(card.elevation, Elevation::Low);
        assert_eq!(card.padding, Some(SpacingStep::S2));
        assert_eq!(card.children.len(), 1);
    }
    #[test]
    fn selectable_card_member_builder() {
        let card = SelectableCard::new("c", "Pro plan").value("pro");
        assert_eq!(card.value.as_deref(), Some("pro"));
        assert!(card.on_change.is_none());
    }

    #[test]
    fn selectable_card_group_builder() {
        let group = SelectableCardGroup::new("plan", "Plan")
            .kind(SelectableCardGroupType::Multiple)
            .value(["pro"])
            .on_change(|_, _, _| {})
            .label_hidden(true)
            .description("Billed monthly")
            .disabled(true)
            .orientation(Axis::Vertical)
            .child(SelectableCard::new("pro", "Pro").value("pro"));
        assert_eq!(group.label.as_ref(), "Plan");
        assert_eq!(group.kind, SelectableCardGroupType::Multiple);
        assert_eq!(group.value, vec![SharedString::from("pro")]);
        assert!(group.on_change.is_some() && group.label_hidden && group.disabled);
        assert_eq!(group.description.as_deref(), Some("Billed monthly"));
        assert_eq!(group.orientation, Axis::Vertical);
        assert_eq!(group.children.len(), 1);
    }

    #[test]
    fn choosing_values() {
        use SelectableCardGroupType::{Multiple, Single, SingleClearable};
        let v = |values: &[&'static str]| -> Vec<SharedString> {
            values.iter().copied().map(SharedString::from).collect()
        };
        let a = SharedString::from("a");
        assert_eq!(chosen_values(Single, &v(&["b"]), &a, true), Some(v(&["a"])));
        assert_eq!(chosen_values(Single, &v(&["a"]), &a, false), None);
        assert_eq!(
            chosen_values(SingleClearable, &v(&["b"]), &a, true),
            Some(v(&["a"]))
        );
        assert_eq!(
            chosen_values(SingleClearable, &v(&["a"]), &a, false),
            Some(v(&[]))
        );
        assert_eq!(chosen_values(SingleClearable, &v(&["b"]), &a, false), None);
        assert_eq!(
            chosen_values(Multiple, &v(&["a", "b"]), &a, true),
            Some(v(&["b", "a"]))
        );
        assert_eq!(
            chosen_values(Multiple, &v(&["a", "b"]), &a, false),
            Some(v(&["b"]))
        );
    }
}
