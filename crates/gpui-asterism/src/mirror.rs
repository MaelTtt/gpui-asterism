//! Right-to-left layout.
//!
//! GPUI lays everything out left to right. The [`Div`] here stands in for
//! GPUI's in the components: under a right-to-left
//! [`LayoutDirection`](gpui::base::LayoutDirection) it lays its content out as
//! usual, then moves each child to the mirrored place inside itself. Rows,
//! columns, wrapped lines, margins, insets and overflow all end up where a
//! browser puts them under `dir="rtl"`, so components are written left to
//! right and their "left" reads as CSS's "inline start".
//!
//! Text, images and a shadow's offset are not flipped, only placed. What holds a
//! position in the window (a pointer, measured bounds) stays physical.

use std::cell::Cell;

use gpui::{
    AbsoluteLength, AnyElement, App, Axis, Bounds, ClickEvent, DefiniteLength, Element, ElementId,
    FocusHandle, GlobalElementId, InspectorElementId, InteractiveElement, Interactivity,
    IntoElement, LayoutId, ParentElement, Pixels, SharedString, StatefulInteractiveElement,
    StyleRefinement, Styled, TextAlign, Window, accesskit,
    base::{self, LayoutDirection},
    point, px,
};

thread_local! {
    /// Whether the app lays out right to left, for a [`Div`] being built,
    /// which has no context to read it from. Kept outside the elements, as
    /// their size shows in the time a long list takes. See [`sync`].
    static RTL: Cell<bool> = const { Cell::new(false) };
    /// The bounds of the mirrored [`Div`] whose children are being placed.
    static PARENT: Cell<Option<Bounds<Pixels>>> = const { Cell::new(None) };
    /// Whether a mirrored [`Div`] around the one being laid out has already
    /// turned the inherited text alignment.
    static ALIGNED: Cell<bool> = const { Cell::new(false) };
}

/// Runs `f` with `cell` set to `value`, then restores it.
fn with<T: Copy, R>(
    key: &'static std::thread::LocalKey<Cell<T>>,
    value: T,
    f: impl FnOnce() -> R,
) -> R {
    let before = key.replace(value);
    let result = f();
    key.set(before);
    result
}

/// Reads the app's direction for the elements about to be built. GPUI Base
/// does not say when it changes, so [`ActiveTheme::tokens`] calls this:
/// components read their tokens before they build anything.
///
/// [`ActiveTheme::tokens`]: crate::ActiveTheme::tokens
pub(crate) fn sync(cx: &App) {
    RTL.set(LayoutDirection::global(cx).is_rtl());
}

/// The direction at layout. What was built before the change is drawn again.
fn direction_at_layout(window: &mut Window, cx: &App) -> bool {
    let rtl = LayoutDirection::global(cx).is_rtl();
    if RTL.replace(rtl) != rtl {
        window.on_next_frame(|window, _| window.refresh());
    }
    rtl
}

/// Whether what is being laid out runs right to left.
pub(crate) fn is_rtl() -> bool {
    RTL.get()
}

/// Adds `elements` to `parent`, each to be [`Placed`] if they are to turn.
fn extend(parent: &mut impl ParentElement, elements: impl IntoIterator<Item = AnyElement>) {
    if RTL.get() {
        parent.extend(elements.into_iter().map(|child| Placed(child).into_any()));
    } else {
        parent.extend(elements);
    }
}

/// GPUI's `div`, laid out in the app's direction.
#[track_caller]
pub(crate) fn div() -> Div {
    Div(gpui::div())
}

/// See [`div`].
pub(crate) struct Div(gpui::Div);

impl Div {
    pub(crate) fn on_children_prepainted(
        self,
        listener: impl Fn(Vec<Bounds<Pixels>>, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self(self.0.on_children_prepainted(listener))
    }
}

impl Styled for Div {
    fn style(&mut self) -> &mut StyleRefinement {
        self.0.style()
    }
}

impl InteractiveElement for Div {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.0.interactivity()
    }
}

impl ParentElement for Div {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        extend(&mut self.0, elements);
    }
}

impl Element for Div {
    type RequestLayoutState = <gpui::Div as Element>::RequestLayoutState;
    type PrepaintState = <gpui::Div as Element>::PrepaintState;

    fn id(&self) -> Option<ElementId> {
        Element::id(&self.0)
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        self.0.source_location()
    }

    fn a11y_role(&self) -> Option<accesskit::Role> {
        self.0.a11y_role()
    }

    fn write_a11y_info(&self, node: &mut accesskit::Node) {
        self.0.write_a11y_info(node);
    }

    fn a11y_synthetic_children(
        &mut self,
        prepaint: &mut Self::PrepaintState,
        builder: &mut gpui::A11ySubtreeBuilder<'_>,
    ) {
        self.0.a11y_synthetic_children(prepaint, builder);
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        if !direction_at_layout(window, cx) {
            return self.0.request_layout(id, inspector_id, window, cx);
        }
        let style = self.0.style();
        // Rounding takes no part in layout, so it can turn before it.
        mirror_corners(style);
        mirror_margins(style);
        mirror_text_align(style);
        with(&ALIGNED, true, || {
            self.0.request_layout(id, inspector_id, window, cx)
        })
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        state: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        if !RTL.get() {
            return self.0.prepaint(id, inspector_id, bounds, state, window, cx);
        }
        // Layout saw the borders on the sides they were written on, and the
        // children turn within them.
        let borders = &mut self.0.style().border_widths;
        std::mem::swap(&mut borders.left, &mut borders.right);
        with(&PARENT, Some(bounds), || {
            self.0.prepaint(id, inspector_id, bounds, state, window, cx)
        })
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        state: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.0
            .paint(id, inspector_id, bounds, state, prepaint, window, cx);
    }
}

pub(crate) fn mirror_corners(style: &mut StyleRefinement) {
    let corners = &mut style.corner_radii;
    std::mem::swap(&mut corners.top_left, &mut corners.top_right);
    std::mem::swap(&mut corners.bottom_left, &mut corners.bottom_right);
}

/// Turns the margins of the outermost element, whose parent is the app's own.
/// One inside a mirrored [`Div`] turns with its place there.
fn mirror_margins(style: &mut StyleRefinement) {
    if !ALIGNED.get() {
        let margin = &mut style.margin;
        std::mem::swap(&mut margin.left, &mut margin.right);
    }
}

/// Turns side borders ahead of layout. The children are laid out from the
/// left and then turned, so the padding makes up for the difference: they
/// stay as far from each edge as they were written.
fn mirror_borders(style: &mut StyleRefinement, rem: Pixels) {
    let borders = &mut style.border_widths;
    let width = |border: Option<AbsoluteLength>| {
        border.map_or(Pixels::ZERO, |border| border.to_pixels(rem))
    };
    let (left, right) = (width(borders.left), width(borders.right));
    if left == right {
        return;
    }
    std::mem::swap(&mut borders.left, &mut borders.right);
    let padding = &mut style.padding;
    for (side, more) in [
        (&mut padding.left, left - right),
        (&mut padding.right, right - left),
    ] {
        match side {
            None => *side = Some(more.max(Pixels::ZERO).into()),
            Some(DefiniteLength::Absolute(length)) => {
                *side = Some((length.to_pixels(rem) + more).max(Pixels::ZERO).into());
            }
            Some(DefiniteLength::Fraction(_)) => {}
        }
    }
}

fn mirror_text_align(style: &mut StyleRefinement) {
    style.text.text_align = match style.text.text_align {
        Some(TextAlign::Left) => Some(TextAlign::Right),
        Some(TextAlign::Right) => Some(TextAlign::Left),
        None if !ALIGNED.get() => Some(TextAlign::Right),
        align => align,
    };
}

/// Lays out what is painted on a layer over the page with `f`. GPUI paints a
/// deferred element without the text style around it, the alignment a [`Div`]
/// there has turned included, so the layer turns its own.
pub(crate) fn on_layer<R>(f: impl FnOnce() -> R) -> R {
    with(&ALIGNED, false, f)
}

/// `element` as what a layer holds. See [`on_layer`].
pub(crate) fn layered(element: impl IntoElement) -> AnyElement {
    if RTL.get() {
        Layered(element.into_any_element()).into_any()
    } else {
        element.into_any_element()
    }
}

struct Layered(AnyElement);

impl Element for Layered {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (on_layer(|| self.0.request_layout(window, cx)), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.0.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.0.paint(window, cx);
    }
}

/// A child of a mirrored [`Div`].
struct Placed(AnyElement);

impl Element for Placed {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.0.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        // `bounds` has the parent's scroll offset in it, which turns too: a
        // horizontal offset counts from where the content starts.
        let shift = PARENT.get().map_or(px(0.0), |parent| {
            parent.left() + parent.right() - bounds.left() - bounds.right()
        });
        window.with_element_offset(point(shift, px(0.0)), |window| {
            self.0.prepaint(window, cx);
        });
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.0.paint(window, cx);
    }
}

/// A GPUI Base primitive that lays its children out in the app's direction,
/// as [`Div`] does.
pub(crate) struct Mirrored<P>(P);

impl<P> Mirrored<P> {
    #[inline]
    fn with(self, f: impl FnOnce(P) -> P) -> Self {
        Self(f(self.0))
    }
}

impl<P: Styled> Styled for Mirrored<P> {
    fn style(&mut self) -> &mut StyleRefinement {
        self.0.style()
    }
}

// Each method a primitive has a version of its own of goes through to it.
impl<P: InteractiveElement> InteractiveElement for Mirrored<P> {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.0.interactivity()
    }

    fn hover(self, f: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.with(|primitive| primitive.hover(f))
    }

    fn group_hover(
        self,
        group_name: impl Into<SharedString>,
        f: impl FnOnce(StyleRefinement) -> StyleRefinement,
    ) -> Self {
        self.with(|primitive| primitive.group_hover(group_name, f))
    }
}

impl<P: StatefulInteractiveElement> StatefulInteractiveElement for Mirrored<P> {
    fn active(self, f: impl FnOnce(StyleRefinement) -> StyleRefinement) -> Self {
        self.with(|primitive| primitive.active(f))
    }

    fn group_active(
        self,
        group_name: impl Into<SharedString>,
        f: impl FnOnce(StyleRefinement) -> StyleRefinement,
    ) -> Self {
        self.with(|primitive| primitive.group_active(group_name, f))
    }
}

impl<P: ParentElement> ParentElement for Mirrored<P> {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        extend(&mut self.0, elements);
    }
}

impl<P: IntoElement + Styled + 'static> IntoElement for Mirrored<P> {
    type Element = AnyElement;

    #[inline]
    fn into_element(self) -> AnyElement {
        if RTL.get() {
            Turned(Some(self.0)).into_any()
        } else {
            self.0.into_any_element()
        }
    }
}

/// A primitive whose children are [`Placed`]. `None` once laid out.
struct Turned<P>(Option<P>);

impl<P: IntoElement + Styled + 'static> Element for Turned<P> {
    type RequestLayoutState = AnyElement;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        let mut primitive = self.0.take().expect("an element is laid out once");
        if !direction_at_layout(window, cx) {
            let mut element = primitive.into_any_element();
            return (element.request_layout(window, cx), element);
        }
        let style = primitive.style();
        mirror_corners(style);
        mirror_borders(style, window.rem_size());
        mirror_margins(style);
        mirror_text_align(style);
        let mut element = primitive.into_any_element();
        let layout = with(&ALIGNED, true, || element.request_layout(window, cx));
        (layout, element)
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        element: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) {
        if RTL.get() {
            with(&PARENT, Some(bounds), || element.prepaint(window, cx));
        } else {
            element.prepaint(window, cx);
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        element: &mut Self::RequestLayoutState,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        element.paint(window, cx);
    }
}

macro_rules! mirrored {
    ($name:ident { $($method:ident($($arg:ident: $type:ty),*);)* }) => {
        pub(crate) type $name = Mirrored<base::$name>;

        #[allow(
            dead_code,
            reason = "without one, a call would reach the method GPUI has of the same name, \
                      which the primitive ignores"
        )]
        impl Mirrored<base::$name> {
            pub(crate) fn new(id: impl Into<ElementId>) -> Self {
                Self(base::$name::new(id))
            }

            $(pub(crate) fn $method(self, $($arg: $type),*) -> Self {
                self.with(|primitive| primitive.$method($($arg),*))
            })*
        }
    };
}

mirrored!(Button {
    accessibility_label(label: impl Into<SharedString>);
    disabled(disabled: bool);
    focusable(focusable: bool);
    on_click(handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static);
    role(role: impl Into<base::RoleOverride>);
    selected(selected: bool);
    styles(build: impl FnOnce(base::ButtonStyles) -> base::ButtonStyles);
    tab_index(index: isize);
    tab_stop(stop: bool);
    track_focus(handle: &FocusHandle);
});

/// What GPUI Base asks of a popover's trigger.
impl base::Selectable for Button {
    fn selected(self, selected: bool) -> Self {
        self.with(|button| button.selected(selected))
    }

    fn is_selected(&self) -> bool {
        self.0.is_selected()
    }
}

mirrored!(Checkbox {
    accessibility_label(label: impl Into<SharedString>);
    disabled(disabled: bool);
    on_change(handler: impl Fn(base::CheckboxState, &ClickEvent, &mut Window, &mut App) + 'static);
    role(role: impl Into<base::RoleOverride>);
    state(state: base::CheckboxState);
    checked(checked: bool);
    tab_index(index: isize);
    tab_stop(stop: bool);
    track_focus(handle: &FocusHandle);
});

mirrored!(Radio {
    accessibility_label(label: impl Into<SharedString>);
    checked(checked: bool);
    disabled(disabled: bool);
    on_change(handler: impl Fn(bool, &ClickEvent, &mut Window, &mut App) + 'static);
    set_position(position: usize, size: usize);
    tab_index(index: isize);
    tab_stop(stop: bool);
    track_focus(handle: &FocusHandle);
});

mirrored!(RadioGroup {
    axis(axis: Axis);
});

mirrored!(Switch {
    accessibility_label(label: impl Into<SharedString>);
    checked(checked: bool);
    disabled(disabled: bool);
    on_change(handler: impl Fn(bool, &ClickEvent, &mut Window, &mut App) + 'static);
    tab_index(index: isize);
    tab_stop(stop: bool);
    track_focus(handle: &FocusHandle);
});

mirrored!(Tab {
    accessibility_label(label: impl Into<SharedString>);
    disabled(disabled: bool);
    on_click(handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static);
    selected(selected: bool);
    set_position(position: usize, size: usize);
});

mirrored!(Tabs {
    axis(axis: Axis);
    tab_stop(stop: bool);
});

mirrored!(Toolbar {
    axis(axis: Axis);
    disabled(disabled: bool);
});

#[cfg(test)]
mod tests {
    use super::*;

    const REM: Pixels = px(16.0);

    /// A style's left and right borders and paddings, in pixels.
    fn sides(style: &StyleRefinement) -> [Pixels; 4] {
        let border = |v: Option<AbsoluteLength>| v.map_or(px(0.0), |v| v.to_pixels(REM));
        let padding =
            |v: Option<DefiniteLength>| v.map_or(px(0.0), |v| v.to_pixels(REM.into(), REM));
        [
            border(style.border_widths.left),
            border(style.border_widths.right),
            padding(style.padding.left),
            padding(style.padding.right),
        ]
    }

    #[test]
    fn borders_turn_and_the_content_stays_where_it_was_written() {
        let mut style = StyleRefinement::default()
            .border_l(px(0.0))
            .border_r(px(1.0))
            .pl(px(12.0))
            .pr(px(8.0));
        mirror_borders(&mut style, REM);
        // The children, laid out 12px from the left and then turned, end up
        // 12px from the right as they were written, the border on the left.
        assert_eq!(sides(&style), [px(1.0), px(0.0), px(11.0), px(9.0)]);

        let mut even = StyleRefinement::default().border_1().px(px(4.0));
        let before = sides(&even);
        mirror_borders(&mut even, REM);
        assert_eq!(sides(&even), before);
    }

    #[test]
    fn only_the_outermost_margins_turn() {
        let margins = |style: &StyleRefinement| [style.margin.left, style.margin.right];
        let written = StyleRefinement::default().ml(px(2.0));
        let [left, right] = margins(&written);
        let mut outermost = written.clone();
        mirror_margins(&mut outermost);
        assert_eq!(margins(&outermost), [right, left]);
        let mut inside = written;
        with(&ALIGNED, true, || mirror_margins(&mut inside));
        assert_eq!(margins(&inside), [left, right]);
    }

    #[test]
    fn a_layer_turns_its_own_text() {
        let align = || {
            let mut style = StyleRefinement::default();
            mirror_text_align(&mut style);
            style.text.text_align
        };
        assert_eq!(align(), Some(TextAlign::Right));
        with(&ALIGNED, true, || {
            assert_eq!(align(), None, "inherited");
            assert_eq!(on_layer(align), Some(TextAlign::Right));
            assert_eq!(align(), None);
        });
    }
}
