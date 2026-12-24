//! Astryx's `ToggleButton` and `ToggleButtonGroup`: buttons that stay
//! pressed, alone or as a single or multiple choice.

use std::{rc::Rc, sync::Arc};

use gpui::{
    AnyElement, App, Axis, ElementId, InteractiveElement as _, IntoElement, ParentElement,
    Refineable as _, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Task, Window, prelude::FluentBuilder as _, px,
};

use crate::mirror::div;

use super::{Button, ButtonVariant, ElementSize, Elevation, astryx_values};
use crate::{
    container::{ToggleGroupLink, current_toggle_group, publish_toggle_group},
    theme::ActiveTheme as _,
};

type PressedHandler = Rc<dyn Fn(&bool, &mut Window, &mut App)>;
type PressedAction = Rc<dyn Fn(bool, &mut Window, &mut App) -> Task<()>>;
type ValuesHandler = Rc<dyn Fn(&[SharedString], &mut Window, &mut App)>;

/// The pressed state a toggle shows while its
/// [`pressed_change_action`](ToggleButton::pressed_change_action) runs
/// (Astryx's `useOptimistic`).
#[derive(Default)]
struct Optimistic {
    actions: usize,
    pressed: bool,
}

/// An Astryx toggle button: a ghost [`Button`] that stays pressed, for
/// toolbar actions, view modes and formatting. For an on/off setting, use a
/// [`Switch`](super::Switch).
///
/// It is controlled: clicks report the next state through
/// [`on_change`](Self::on_change). Pressed, it takes the pressed overlay and
/// a semibold label, its width held so that it does not move. With a
/// [`value`](Self::value) inside a [`ToggleButtonGroup`], the group decides
/// whether it is pressed and handles its clicks.
///
/// ```no_run
/// # use gpui_asterism::*;
/// ToggleButton::new("bold", "Bold")
///     .icon("B")
///     .icon_only(true)
///     .pressed(true)
///     .on_change(|pressed, _, _| println!("bold: {pressed}"));
/// ```
#[derive(IntoElement)]
pub struct ToggleButton {
    id: ElementId,
    label: SharedString,
    pressed: bool,
    on_change: Option<PressedHandler>,
    pressed_change_action: Option<PressedAction>,
    size: Option<ElementSize>,
    elevation: Elevation,
    disabled: bool,
    loading: bool,
    icon: Option<AnyElement>,
    pressed_icon: Option<AnyElement>,
    icon_only: bool,
    tooltip: Option<SharedString>,
    value: Option<SharedString>,
    style: StyleRefinement,
}

impl ToggleButton {
    /// A toggle that shows and announces `label`.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            pressed: false,
            on_change: None,
            pressed_change_action: None,
            size: None,
            elevation: Elevation::None,
            disabled: false,
            loading: false,
            icon: None,
            pressed_icon: None,
            icon_only: false,
            tooltip: None,
            value: None,
            style: StyleRefinement::default(),
        }
    }

    /// Whether the toggle is pressed; ignored for a group member with a
    /// [`value`](Self::value).
    #[must_use]
    pub fn pressed(mut self, pressed: bool) -> Self {
        self.pressed = pressed;
        self
    }

    /// Called with the next pressed state when the toggle is clicked;
    /// ignored for a group member with a [`value`](Self::value).
    #[must_use]
    pub fn on_change(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Work a click starts, after [`on_change`](Self::on_change), such as
    /// saving the state: the toggle shows the next state until the returned
    /// task finishes, with a spinner once it takes a while. A new click
    /// reverses it and starts the action again. Ignored for a group member
    /// with a [`value`](Self::value).
    #[must_use]
    pub fn pressed_change_action(
        mut self,
        action: impl Fn(bool, &mut Window, &mut App) -> Task<()> + 'static,
    ) -> Self {
        self.pressed_change_action = Some(Rc::new(action));
        self
    }

    /// Defaults to the group's size, else `Md`.
    #[must_use]
    pub fn size(mut self, size: ElementSize) -> Self {
        self.size = Some(size);
        self
    }

    /// A resting shadow, for a floating toggle; kept inside a group.
    #[must_use]
    pub fn elevation(mut self, elevation: Elevation) -> Self {
        self.elevation = elevation;
        self
    }

    /// A disabled group disables the toggle too, but an enabled group does
    /// not enable a toggle disabled here.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// See [`Button::loading`].
    #[must_use]
    pub fn loading(mut self, loading: bool) -> Self {
        self.loading = loading;
        self
    }

    /// Drawn before the label; see [`Button::icon`].
    #[must_use]
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }

    /// Drawn in place of the [`icon`](Self::icon) while pressed, such as a
    /// filled version of an outlined icon.
    #[must_use]
    pub fn pressed_icon(mut self, icon: impl IntoElement) -> Self {
        self.pressed_icon = Some(icon.into_any_element());
        self
    }

    /// See [`Button::icon_only`].
    #[must_use]
    pub fn icon_only(mut self, icon_only: bool) -> Self {
        self.icon_only = icon_only;
        self
    }

    /// See [`Button::tooltip`].
    #[must_use]
    pub fn tooltip(mut self, tooltip: impl Into<SharedString>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    /// What the toggle stands for in a [`ToggleButtonGroup`], which then
    /// controls it.
    #[must_use]
    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = Some(value.into());
        self
    }
}

impl Styled for ToggleButton {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for ToggleButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let group = current_toggle_group(cx);
        let member = group.clone().zip(self.value);
        let committed = match &member {
            Some((group, value)) => group.selected.contains(value),
            None => self.pressed,
        };
        let state = window.use_keyed_state(
            ElementId::NamedChild(Arc::new(self.id.clone()), "optimistic".into()),
            cx,
            |_, _| Optimistic::default(),
        );
        let pressed = {
            let s = state.read(cx);
            if s.actions > 0 { s.pressed } else { committed }
        };
        let next = !pressed;
        let size = self
            .size
            .or_else(|| group.as_ref().and_then(|g| g.size))
            .unwrap_or_default();
        let disabled = self.disabled || group.as_ref().is_some_and(|g| g.disabled);
        let icon = match self.pressed_icon {
            Some(icon) if pressed => Some(icon),
            _ => self.icon,
        };
        let action = self.pressed_change_action.filter(|_| member.is_none());
        let on_change = self.on_change;
        let overlay_pressed = cx.tokens().color.overlay_pressed;
        let style = self.style;

        Button::new(self.id, self.label)
            .variant(ButtonVariant::Ghost)
            .size(size)
            .elevation(self.elevation)
            .disabled(disabled)
            .loading(self.loading)
            .interruptible(true)
            .icon_only(self.icon_only)
            .toggled(pressed)
            // Astryx paints the pressed overlay as the toggle's fill, so the
            // hover and press overlays still layer over it.
            .when(pressed, |this| this.fill(overlay_pressed))
            .when_some(icon, Button::icon)
            .when_some(self.tooltip, Button::tooltip)
            .on_click(move |_, window, cx| match &member {
                Some((group, value)) => (group.toggle)(value, window, cx),
                None => {
                    if let Some(on_change) = &on_change {
                        on_change(&next, window, cx);
                    }
                }
            })
            .when_some(action, |this, action| {
                this.click_action(move |_, window, cx| {
                    state.update(cx, |s, _| {
                        s.actions += 1;
                        s.pressed = next;
                    });
                    let task = action(next, window, cx);
                    let state = state.clone();
                    window.spawn(cx, async move |cx| {
                        task.await;
                        cx.update(|_, cx| state.update(cx, |s, _| s.actions -= 1))
                            .ok();
                    })
                })
            })
            .map(|mut this| {
                this.style().refine(&style);
                this
            })
    }
}

/// How many toggles of a [`ToggleButtonGroup`] can be pressed at once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ToggleButtonGroupType {
    /// One at most: pressing one releases the other, pressing the pressed
    /// one releases it.
    #[default]
    Single,
    /// Each toggles on its own.
    Multiple,
}

astryx_values!(ToggleButtonGroupType { Single => "single", Multiple => "multiple" });

/// An Astryx toggle button group: [`ToggleButton`]s, each with a
/// [`value`](ToggleButton::value), as an exclusive or multiple choice. The
/// toggles keep their own surfaces, a small gap apart, and wrap onto more
/// rows when the row is too narrow.
///
/// It is controlled: clicks report the next pressed values through
/// [`on_change`](Self::on_change). Its size is the default size of its
/// toggles, and disabling it disables them all.
///
/// ```no_run
/// # use gpui_asterism::*;
/// ToggleButtonGroup::new("view", "View mode")
///     .value(["grid"])
///     .on_change(|values, _, _| println!("{values:?}"))
///     .child(ToggleButton::new("list", "List").value("list"))
///     .child(ToggleButton::new("grid", "Grid").value("grid"));
/// ```
#[derive(IntoElement)]
pub struct ToggleButtonGroup {
    id: ElementId,
    label: SharedString,
    kind: ToggleButtonGroupType,
    value: Vec<SharedString>,
    on_change: Option<ValuesHandler>,
    orientation: Axis,
    size: Option<ElementSize>,
    disabled: bool,
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl ToggleButtonGroup {
    /// A group that assistive technology names `label`.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            kind: ToggleButtonGroupType::Single,
            value: Vec::new(),
            on_change: None,
            orientation: Axis::Horizontal,
            size: None,
            disabled: false,
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// One toggle pressed at most (the default) or several.
    #[must_use]
    pub fn kind(mut self, kind: ToggleButtonGroupType) -> Self {
        self.kind = kind;
        self
    }

    /// The values of the pressed toggles: none or one for a single group.
    #[must_use]
    pub fn value(mut self, value: impl IntoIterator<Item = impl Into<SharedString>>) -> Self {
        self.value = value.into_iter().map(Into::into).collect();
        self
    }

    /// Called with the next pressed values when a toggle is clicked.
    #[must_use]
    pub fn on_change(
        mut self,
        handler: impl Fn(&[SharedString], &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Vertical stacks the toggles, as wide as the widest.
    #[must_use]
    pub fn orientation(mut self, orientation: Axis) -> Self {
        self.orientation = orientation;
        self
    }

    /// The default size of the toggles; a toggle's own size wins.
    #[must_use]
    pub fn size(mut self, size: ElementSize) -> Self {
        self.size = Some(size);
        self
    }

    /// Disables every toggle in the group.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// The values pressed after `value` is toggled.
fn toggled_values(
    kind: ToggleButtonGroupType,
    current: &[SharedString],
    value: &SharedString,
) -> Vec<SharedString> {
    let pressed = current.contains(value);
    match kind {
        ToggleButtonGroupType::Single if pressed => Vec::new(),
        ToggleButtonGroupType::Single => vec![value.clone()],
        ToggleButtonGroupType::Multiple if pressed => {
            current.iter().filter(|v| *v != value).cloned().collect()
        }
        ToggleButtonGroupType::Multiple => current.iter().chain([value]).cloned().collect(),
    }
}

impl Styled for ToggleButtonGroup {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for ToggleButtonGroup {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for ToggleButtonGroup {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        let (kind, on_change) = (self.kind, self.on_change);
        let current = self.value.clone();
        let link = Rc::new(ToggleGroupLink {
            selected: self.value,
            size: self.size,
            disabled: self.disabled,
            toggle: Rc::new(move |value, window, cx| {
                if let Some(on_change) = &on_change {
                    on_change(&toggled_values(kind, &current, value), window, cx);
                }
            }),
        });
        let mut group = div()
            .id(self.id)
            .role(Role::Group)
            .aria_label(self.label)
            .flex()
            .flex_none()
            .max_w_full()
            .gap(px(t.space.s1))
            .map(|this| match self.orientation {
                Axis::Horizontal => this.flex_wrap().items_center(),
                Axis::Vertical => this.flex_col().items_stretch(),
            })
            .children(self.children);
        group.style().refine(&self.style);
        publish_toggle_group(link, group)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_button_builder() {
        let toggle = ToggleButton::new("bold", "Bold")
            .pressed(true)
            .on_change(|_, _, _| {})
            .pressed_change_action(|_, _, _| Task::ready(()))
            .size(ElementSize::Sm)
            .elevation(Elevation::Low)
            .disabled(true)
            .loading(true)
            .icon("B")
            .pressed_icon("b")
            .icon_only(true)
            .tooltip("Bold")
            .value("bold");
        assert_eq!(toggle.label.as_ref(), "Bold");
        assert!(toggle.pressed && toggle.disabled && toggle.loading && toggle.icon_only);
        assert!(toggle.on_change.is_some() && toggle.pressed_change_action.is_some());
        assert!(toggle.icon.is_some() && toggle.pressed_icon.is_some());
        assert_eq!(toggle.size, Some(ElementSize::Sm));
        assert_eq!(toggle.elevation, Elevation::Low);
        assert_eq!(toggle.tooltip.as_deref(), Some("Bold"));
        assert_eq!(toggle.value.as_deref(), Some("bold"));
    }

    #[test]
    fn toggle_button_group_builder() {
        let group = ToggleButtonGroup::new("view", "View mode")
            .kind(ToggleButtonGroupType::Multiple)
            .value(["grid"])
            .on_change(|_, _, _| {})
            .orientation(Axis::Vertical)
            .size(ElementSize::Lg)
            .disabled(true)
            .child(ToggleButton::new("grid", "Grid").value("grid"));
        assert_eq!(group.label.as_ref(), "View mode");
        assert_eq!(group.kind, ToggleButtonGroupType::Multiple);
        assert_eq!(group.value, vec![SharedString::from("grid")]);
        assert!(group.on_change.is_some() && group.disabled);
        assert_eq!(group.orientation, Axis::Vertical);
        assert_eq!(group.size, Some(ElementSize::Lg));
        assert_eq!(group.children.len(), 1);
    }

    #[test]
    fn toggling_values() {
        use ToggleButtonGroupType::{Multiple, Single};
        let v = |values: &[&'static str]| -> Vec<SharedString> {
            values.iter().copied().map(SharedString::from).collect()
        };
        let a = SharedString::from("a");
        assert_eq!(toggled_values(Single, &v(&[]), &a), v(&["a"]));
        assert_eq!(toggled_values(Single, &v(&["b"]), &a), v(&["a"]));
        assert_eq!(toggled_values(Single, &v(&["a"]), &a), v(&[]));
        assert_eq!(toggled_values(Multiple, &v(&["b"]), &a), v(&["b", "a"]));
        assert_eq!(toggled_values(Multiple, &v(&["a", "b"]), &a), v(&["b"]));
    }
}
