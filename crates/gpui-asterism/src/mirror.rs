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
    AnyElement, App, Axis, Bounds, ClickEvent, Corners, Element, ElementId, FocusHandle,
    GlobalElementId, InspectorElementId, InteractiveElement, Interactivity, IntoElement, LayoutId,
    ParentElement, Pixels, SharedString, StatefulInteractiveElement, StyleRefinement, Styled,
    TextAlign, TextStyleRefinement, Window, accesskit,
    base::{
        self, LayoutDirection,
        actions::{SelectLeft, SelectRight},
    },
    point, px,
};

use crate::components::wrapped_text::wrapped_content;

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
    /// Whether what is being built or drawn runs right to left, where it has
    /// a direction of its own. See [`in_direction`].
    static OWN: Cell<Option<bool>> = const { Cell::new(None) };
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
    RTL.set(direction(cx));
}

fn direction(cx: &App) -> bool {
    OWN.get()
        .unwrap_or_else(|| LayoutDirection::global(cx).is_rtl())
}

/// The direction at layout. What was built before the change is drawn again.
fn direction_at_layout(window: &mut Window, cx: &App) -> bool {
    let rtl = direction(cx);
    if RTL.replace(rtl) != rtl {
        window.on_next_frame(|window, _| window.refresh());
    }
    rtl
}

/// Whether what is being laid out runs right to left.
pub(crate) fn is_rtl() -> bool {
    RTL.get()
}

/// Whether an `E` being built places its children right to left, so that its
/// horizontal scroll offset counts from its right edge. An app's own plain
/// `div()` does not.
pub(crate) fn turns<E>() -> bool {
    RTL.get() && std::any::type_name::<E>().contains(module_path!())
}

/// Adds `elements` to `parent`, each to be [`Placed`] if they are to turn.
fn extend(parent: &mut impl ParentElement, elements: impl IntoIterator<Item = AnyElement>) {
    if RTL.get() {
        // GPUI draws plain text in the order of its first letter's script,
        // whichever way the page runs.
        let placed = |child| Placed(wrapped_content(child)).into_any();
        parent.extend(elements.into_iter().map(placed));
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

/// Where `bounds`, laid out left to right inside `within`, goes in the app's
/// direction: for an element that places its own children.
pub(crate) fn turned(mut bounds: Bounds<Pixels>, within: Bounds<Pixels>) -> Bounds<Pixels> {
    if RTL.get() {
        bounds.origin.x = within.left() + within.right() - bounds.right();
    }
    bounds
}

/// A child of an element that lays its children out itself, which prepaints
/// them [`inside`] its bounds.
pub(crate) fn child(element: AnyElement) -> AnyElement {
    if RTL.get() {
        Placed(element).into_any()
    } else {
        element
    }
}

/// Prepaints each [`child`] of an element with `bounds`, in `f`, at its place
/// in the app's direction.
pub(crate) fn inside<R>(bounds: Bounds<Pixels>, f: impl FnOnce() -> R) -> R {
    with(&PARENT, Some(bounds), f)
}

/// `corners` in the app's direction. See [`turned`].
pub(crate) fn turned_corners(corners: Corners<Pixels>) -> Corners<Pixels> {
    if RTL.get() {
        Corners {
            top_left: corners.top_right,
            top_right: corners.top_left,
            bottom_right: corners.bottom_left,
            bottom_left: corners.bottom_right,
        }
    } else {
        corners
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

/// Turns side borders ahead of layout, and returns the widths they then have
/// on the left and the right. The children turn inside them.
fn mirror_borders(style: &mut StyleRefinement, rem: Pixels) -> [Pixels; 2] {
    let borders = &mut style.border_widths;
    std::mem::swap(&mut borders.left, &mut borders.right);
    [borders.left, borders.right]
        .map(|border| border.map_or(Pixels::ZERO, |border| border.to_pixels(rem)))
}

/// `bounds` inside borders of these widths on the left and the right.
fn inside_borders(mut bounds: Bounds<Pixels>, [left, right]: [Pixels; 2]) -> Bounds<Pixels> {
    bounds.origin.x += left;
    bounds.size.width -= left + right;
    bounds
}

fn mirror_text_align(style: &mut StyleRefinement) {
    style.text.text_align = match style.text.text_align {
        Some(TextAlign::Left) => Some(TextAlign::Right),
        Some(TextAlign::Right) => Some(TextAlign::Left),
        None if !ALIGNED.get() => Some(TextAlign::Right),
        align => align,
    };
}

/// The side the text of an element rendered now is aligned to: that of the
/// style around it, which nothing has turned yet outside a mirrored [`Div`].
pub(crate) fn text_align(window: &Window) -> TextAlign {
    match window.text_style().text_align {
        TextAlign::Left if RTL.get() && !ALIGNED.get() => TextAlign::Right,
        TextAlign::Right if RTL.get() && !ALIGNED.get() => TextAlign::Left,
        align => align,
    }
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

/// What `build` returns, left to right whatever the app's direction, as a
/// `dir="ltr"` element.
pub(crate) fn left_to_right<E: IntoElement>(build: impl FnOnce() -> E) -> AnyElement {
    in_direction(false, build)
}

/// What `build` returns, laid out right to left if `rtl` and left to right if
/// not, as an element with a `dir` of its own.
pub(crate) fn in_direction<E: IntoElement>(rtl: bool, build: impl FnOnce() -> E) -> AnyElement {
    if RTL.get() == rtl {
        build().into_any_element()
    } else {
        InDirection {
            rtl,
            child: as_direction(rtl, || build().into_any_element()),
        }
        .into_any()
    }
}

/// Runs `f`, which builds part of what [`in_direction`] returns.
pub(crate) fn as_direction<R>(rtl: bool, f: impl FnOnce() -> R) -> R {
    with(&OWN, Some(rtl), || with(&RTL, rtl, f))
}

/// Runs `listener` for the arrow key that points back along the line: left,
/// or right where lines run right to left.
pub(crate) fn on_start_arrow<E: InteractiveElement>(
    element: E,
    listener: impl Fn(&mut Window, &mut App) + 'static,
) -> E {
    if RTL.get() {
        element.on_action(move |_: &SelectRight, window, cx| listener(window, cx))
    } else {
        element.on_action(move |_: &SelectLeft, window, cx| listener(window, cx))
    }
}

/// Runs `listener` for the arrow key that points on along the line. See
/// [`on_start_arrow`].
pub(crate) fn on_end_arrow<E: InteractiveElement>(
    element: E,
    listener: impl Fn(&mut Window, &mut App) + 'static,
) -> E {
    if RTL.get() {
        element.on_action(move |_: &SelectLeft, window, cx| listener(window, cx))
    } else {
        element.on_action(move |_: &SelectRight, window, cx| listener(window, cx))
    }
}

struct InDirection {
    rtl: bool,
    child: AnyElement,
}

impl InDirection {
    /// Runs `f` in the direction, its text from that side.
    fn draw<R>(
        &mut self,
        window: &mut Window,
        f: impl FnOnce(&mut AnyElement, &mut Window) -> R,
    ) -> R {
        let style = TextStyleRefinement {
            text_align: Some(if self.rtl {
                TextAlign::Right
            } else {
                TextAlign::Left
            }),
            ..TextStyleRefinement::default()
        };
        window.with_text_style(Some(style), |window| {
            as_direction(self.rtl, || f(&mut self.child, window))
        })
    }
}

impl Element for InDirection {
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
        let layout = self.draw(window, |child, window| child.request_layout(window, cx));
        (layout, ())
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
        self.draw(window, |child, window| child.prepaint(window, cx));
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
        self.draw(window, |child, window| child.paint(window, cx));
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
        // horizontal offset counts from where the content starts. A parent
        // drawn left to right, in a page that is not, sets no bounds.
        let parent = PARENT.get().filter(|_| RTL.get());
        let shift = parent.map_or(px(0.0), |parent| {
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

/// `primitive`, one built from more than an id, as a [`Mirrored`] one. Its own
/// methods are called before.
pub(crate) fn mirrored<P>(primitive: P) -> Mirrored<P> {
    Mirrored(primitive)
}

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
    // A radio group keeps this one to run with its own.
    fn a11y_synthetic_children(
        self,
        f: impl FnOnce(&mut gpui::A11ySubtreeBuilder<'_>) + 'static,
    ) -> Self {
        self.with(|primitive| primitive.a11y_synthetic_children(f))
    }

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
    /// The primitive, and the widths of its side borders once turned.
    type RequestLayoutState = (AnyElement, [Pixels; 2]);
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
            let layout = element.request_layout(window, cx);
            return (layout, (element, [Pixels::ZERO; 2]));
        }
        let style = primitive.style();
        mirror_corners(style);
        let borders = mirror_borders(style, window.rem_size());
        mirror_margins(style);
        mirror_text_align(style);
        let mut element = primitive.into_any_element();
        let layout = with(&ALIGNED, true, || element.request_layout(window, cx));
        (layout, (element, borders))
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (element, borders): &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) {
        if RTL.get() {
            inside(inside_borders(bounds, *borders), || {
                element.prepaint(window, cx);
            });
        } else {
            element.prepaint(window, cx);
        }
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (element, _): &mut Self::RequestLayoutState,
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

impl Mirrored<base::TableRow> {
    pub(crate) fn new(id: impl Into<ElementId>, row_index: usize) -> Self {
        Self(base::TableRow::new(id, row_index))
    }
}

impl Mirrored<base::TableHead> {
    pub(crate) fn new(id: impl Into<ElementId>, column_index: usize) -> Self {
        Self(base::TableHead::new(id, column_index))
    }
}

impl Mirrored<base::TableCell> {
    pub(crate) fn new(id: impl Into<ElementId>, column_index: usize) -> Self {
        Self(base::TableCell::new(id, column_index))
    }
}

pub(crate) type TableRow = Mirrored<base::TableRow>;
pub(crate) type TableHead = Mirrored<base::TableHead>;
pub(crate) type TableCell = Mirrored<base::TableCell>;

mirrored!(Toolbar {
    axis(axis: Axis);
    disabled(disabled: bool);
});

#[cfg(test)]
mod tests {
    use super::*;

    const REM: Pixels = px(16.0);

    #[test]
    fn borders_turn_and_the_content_stays_where_it_was_written() {
        let at =
            |x: f32, width: f32| Bounds::new(point(px(x), px(0.0)), gpui::size(px(width), REM));
        let mut style = StyleRefinement::default().border_r(px(1.0));
        let borders = mirror_borders(&mut style, REM);
        assert_eq!(borders, [px(1.0), px(0.0)]);
        // A child written 12px from the start of a 100px box, whose border is
        // at its end: layout puts it past the border, now on the left.
        let within = inside_borders(at(0.0, 100.0), borders);
        let placed = with(&RTL, true, || turned(at(13.0, 20.0), within));
        assert_eq!(placed, at(68.0, 20.0), "12px from the right");
        // One that fills it keeps clear of the border.
        let placed = with(&RTL, true, || turned(at(1.0, 99.0), within));
        assert_eq!(placed, at(1.0, 99.0));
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
