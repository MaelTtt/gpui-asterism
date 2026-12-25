//! The padding and corners a container shares with its children.
//!
//! Astryx's padded containers (Card, Section, Dialog) publish their padding
//! as `--container-padding-*` custom properties, and their corners to a
//! first or last child that reads them as `--container-corner-*`, so a List
//! or Table can reach into the padding (`edge="outset"`, `"bleed"`). GPUI
//! has no custom properties: a container wraps each child in [`publish`],
//! and a component reads [`current`] while it renders.

use std::{cell::RefCell, rc::Rc};

use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, Pixels, SharedString, Window,
};

/// What a container shares with one child, in pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Container {
    /// The container's padding: top, right, bottom, left.
    pub padding: [f32; 4],
    /// The container's corners as a full-bleed child takes them: top-left,
    /// top-right, bottom-right, bottom-left. The top corners go only to the
    /// container's first child and the bottom ones to its last.
    pub corners: [f32; 4],
    /// The container's own border width, inside which CSS `overflow: clip`
    /// clips full-bleed children (and reduces their inner corner radius).
    pub border_width: f32,
    /// Whether this child is the container's first child (may bleed to the top edge).
    pub first: bool,
    /// Whether this child is the container's last child (may bleed to the bottom edge).
    pub last: bool,
    /// What a `Layout` and its regions read, which descendants inherit as
    /// CSS custom properties and contexts are.
    pub layout: LayoutVars,
}

impl Container {
    /// This, for the child at `index` of `count`: only the first reaches the
    /// top edge and its corners, and only the last the bottom ones.
    pub(crate) fn at(self, index: usize, count: usize) -> Self {
        let (first, last) = (index == 0, index + 1 == count);
        let [tl, tr, br, bl] = self.corners;
        let kept = |corner: f32, reaches: bool| if reaches { corner } else { 0.0 };
        Self {
            corners: [
                kept(tl, first),
                kept(tr, first),
                kept(br, last),
                kept(bl, last),
            ],
            first,
            last,
            ..self
        }
    }
}

/// Astryx's `--layout-padding-*`, `--container-max-height` and
/// `--layout-content-width` properties, and its Layout contexts.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct LayoutVars {
    /// `--layout-padding-outer-x` and `-y`: a region's inset on the edges
    /// it shares with the container.
    pub outer: Option<[f32; 2]>,
    /// `--layout-padding-inner-x` and `-y`: its inset on the edges it
    /// shares with another region.
    pub inner: Option<[f32; 2]>,
    /// `--layout-padding-own-outer-x` and `-y`: a Layout's own `padding`,
    /// read before the container's.
    pub own_outer: Option<[f32; 2]>,
    /// `--container-max-height`: the most a filling Layout grows to.
    pub max_height: Option<Pixels>,
    /// `--layout-content-width`.
    pub content_width: Option<Pixels>,
    /// `LayoutDividerContext`.
    pub default_has_dividers: Option<bool>,
    /// `LayoutContainerContext`: the container's name, a theme prop.
    pub kind: Option<&'static str>,
    /// The Layout slot a region renders in, for the region itself.
    pub slot: Option<LayoutSlot>,
    /// `--_section-padding-propagated`: the padding an enclosing Section
    /// was given, which a Section inside reads before the theme's.
    pub section_padding: Option<f32>,
}

impl LayoutVars {
    /// The inset on the container's edges, `x` and `y`: the Layout's own,
    /// else the container's, else the spacing scale's step 4 (`fallback`).
    pub(crate) fn outer(&self, fallback: f32) -> [f32; 2] {
        self.own_outer.or(self.outer).unwrap_or([fallback; 2])
    }

    /// The inset between regions, `x` and `y`.
    pub(crate) fn inner(&self, fallback: f32) -> [f32; 2] {
        self.inner.unwrap_or([fallback; 2])
    }

    /// What the content of a region inherits: everything but the slot.
    pub(crate) fn inherited(self) -> Self {
        Self {
            slot: None,
            max_height: None,
            ..self
        }
    }
}

/// A Layout area, as Astryx's `LayoutAreaContext`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LayoutArea {
    Header,
    Start,
    Content,
    End,
    Footer,
}

/// Which slots a Layout fills (Astryx's `LayoutSlotsContext`), the area a
/// region renders in, and whether the content's block padding collapses
/// against a header or footer without a divider.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LayoutSlot {
    pub area: LayoutArea,
    pub has_header: bool,
    pub has_footer: bool,
    pub has_start: bool,
    pub has_end: bool,
    pub flush_start: bool,
    pub flush_end: bool,
}

use crate::components::ElementSize;

#[derive(Default)]
struct ContainerScope {
    stack: RefCell<Vec<Container>>,
}

impl gpui::Global for ContainerScope {}

#[derive(Default)]
struct SizeScope {
    stack: RefCell<Vec<ElementSize>>,
}

impl gpui::Global for SizeScope {}

/// The innermost cascaded element size (Astryx's `SizeContext`), if any.
pub(crate) fn current_size(cx: &App) -> Option<ElementSize> {
    cx.try_global::<SizeScope>()
        .and_then(|scope| scope.stack.borrow().last().copied())
}

/// Wraps `child` so controls inside it inherit `size` when they do not set
/// their own size (Astryx's `SizeProvider`). Adds no layout node.
pub(crate) fn publish_size(size: ElementSize, child: impl IntoElement) -> AnyElement {
    PublishedSize {
        size,
        child: child.into_any_element(),
    }
    .into_any_element()
}

struct PublishedSize {
    size: ElementSize,
    child: AnyElement,
}

impl Element for PublishedSize {
    type RequestLayoutState = ();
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
    ) -> (LayoutId, ()) {
        cx.default_global::<SizeScope>()
            .stack
            .borrow_mut()
            .push(self.size);
        let layout_id = self.child.request_layout(window, cx);
        cx.global::<SizeScope>().stack.borrow_mut().pop();
        (layout_id, ())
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
        self.child.prepaint(window, cx);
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
        self.child.paint(window, cx);
    }
}

/// What the component rendering now inherits, for one that builds its
/// children only once GPUI has placed it, when nothing is published anymore.
#[derive(Clone, Copy)]
pub(crate) struct Inherited {
    container: Option<Container>,
    size: Option<ElementSize>,
}

impl Inherited {
    pub(crate) fn current(cx: &App) -> Self {
        Self {
            container: current(cx),
            size: current_size(cx),
        }
    }

    /// Runs `f`, which lays children out, with these published again.
    pub(crate) fn within<R>(self, cx: &mut App, f: impl FnOnce(&mut App) -> R) -> R {
        if let Some(container) = self.container {
            let scope = cx.default_global::<ContainerScope>();
            scope.stack.borrow_mut().push(container);
        }
        if let Some(size) = self.size {
            let scope = cx.default_global::<SizeScope>();
            scope.stack.borrow_mut().push(size);
        }
        let out = f(cx);
        if self.size.is_some() {
            cx.global::<SizeScope>().stack.borrow_mut().pop();
        }
        if self.container.is_some() {
            cx.global::<ContainerScope>().stack.borrow_mut().pop();
        }
        out
    }
}

/// The innermost container around the component rendering now.
pub(crate) fn current(cx: &App) -> Option<Container> {
    cx.try_global::<ContainerScope>()
        .and_then(|scope| scope.stack.borrow().last().copied())
}

/// Wraps `child` so the components in it read `container` while they
/// render. It adds no layout node.
pub(crate) fn publish(container: Container, child: impl IntoElement) -> AnyElement {
    Published {
        container,
        child: child.into_any_element(),
    }
    .into_any_element()
}

struct Published {
    container: Container,
    child: AnyElement,
}

impl Element for Published {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    // GPUI renders a component while laying out its element, so the
    // container needs to be current only then.
    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        cx.default_global::<ContainerScope>()
            .stack
            .borrow_mut()
            .push(self.container);
        let layout_id = self.child.request_layout(window, cx);
        cx.global::<ContainerScope>().stack.borrow_mut().pop();
        (layout_id, ())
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
        self.child.prepaint(window, cx);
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
        self.child.paint(window, cx);
    }
}

/// Where a button sits in a `ButtonGroup`, which the group hands to the
/// first button each of its children renders (Astryx's
/// `ButtonGroupContext`, with the member's place that CSS reads from
/// `:first-child` and the last-member selector).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ButtonGroupMember {
    pub vertical: bool,
    pub disabled: bool,
    pub first: bool,
    pub last: bool,
}

impl ButtonGroupMember {
    /// The member's corners, top-left, top-right, bottom-right and
    /// bottom-left: `radius` on the group's outer corners, square inside.
    pub(crate) fn corners(self, radius: f32) -> [f32; 4] {
        let (first, last) = (
            if self.first { radius } else { 0.0 },
            if self.last { radius } else { 0.0 },
        );
        if self.vertical {
            [first, first, last, last]
        } else {
            [first, last, last, first]
        }
    }

    /// The member's border widths, top, right, bottom and left: `width`
    /// on the edge it shares with the member before it, as a divider.
    pub(crate) fn dividers(self, width: f32) -> [f32; 4] {
        match (self.first, self.vertical) {
            (true, _) => [0.0; 4],
            (false, true) => [width, 0.0, 0.0, 0.0],
            (false, false) => [0.0, 0.0, 0.0, width],
        }
    }
}

#[derive(Default)]
struct ButtonGroupScope {
    stack: RefCell<Vec<Option<ButtonGroupMember>>>,
}

impl gpui::Global for ButtonGroupScope {}

/// The place of the button rendering now in the group around it, taken so
/// that buttons rendered after it in the same member (in a popover the
/// member opens, say) are not grouped too.
pub(crate) fn take_button_group_member(cx: &App) -> Option<ButtonGroupMember> {
    cx.try_global::<ButtonGroupScope>()
        .and_then(|scope| scope.stack.borrow_mut().last_mut().and_then(Option::take))
}

/// Wraps one child of a `ButtonGroup` so the first button in it takes
/// `member`. Adds no layout node.
pub(crate) fn publish_button_group_member(
    member: ButtonGroupMember,
    child: impl IntoElement,
) -> AnyElement {
    PublishedMember {
        member,
        child: child.into_any_element(),
    }
    .into_any_element()
}

struct PublishedMember {
    member: ButtonGroupMember,
    child: AnyElement,
}

impl Element for PublishedMember {
    type RequestLayoutState = ();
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
    ) -> (LayoutId, ()) {
        cx.default_global::<ButtonGroupScope>()
            .stack
            .borrow_mut()
            .push(Some(self.member));
        let layout_id = self.child.request_layout(window, cx);
        cx.global::<ButtonGroupScope>().stack.borrow_mut().pop();
        (layout_id, ())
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
        self.child.prepaint(window, cx);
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
        self.child.paint(window, cx);
    }
}

/// What a `ToggleButtonGroup` hands the toggle buttons in it (Astryx's
/// `ToggleButtonGroupContext`).
pub(crate) struct ToggleGroupLink {
    pub selected: Vec<SharedString>,
    pub size: Option<ElementSize>,
    pub disabled: bool,
    /// Turns a member's value on or off, reporting the group's next value.
    pub toggle: Rc<dyn Fn(&SharedString, &mut Window, &mut App)>,
}

#[derive(Default)]
struct ToggleGroupScope {
    stack: RefCell<Vec<Rc<ToggleGroupLink>>>,
}

impl gpui::Global for ToggleGroupScope {}

/// The innermost `ToggleButtonGroup` around the toggle rendering now.
pub(crate) fn current_toggle_group(cx: &App) -> Option<Rc<ToggleGroupLink>> {
    cx.try_global::<ToggleGroupScope>()
        .and_then(|scope| scope.stack.borrow().last().cloned())
}

/// Wraps a `ToggleButtonGroup` so the toggles in it read `link`. Adds no
/// layout node.
pub(crate) fn publish_toggle_group(
    link: Rc<ToggleGroupLink>,
    child: impl IntoElement,
) -> AnyElement {
    PublishedToggleGroup {
        link,
        child: child.into_any_element(),
    }
    .into_any_element()
}

struct PublishedToggleGroup {
    link: Rc<ToggleGroupLink>,
    child: AnyElement,
}

impl Element for PublishedToggleGroup {
    type RequestLayoutState = ();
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
    ) -> (LayoutId, ()) {
        cx.default_global::<ToggleGroupScope>()
            .stack
            .borrow_mut()
            .push(self.link.clone());
        let layout_id = self.child.request_layout(window, cx);
        cx.global::<ToggleGroupScope>().stack.borrow_mut().pop();
        (layout_id, ())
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
        self.child.prepaint(window, cx);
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
        self.child.paint(window, cx);
    }
}

/// Whether a toolbar or a banner's header around the component rendering now aligns
/// its own edge items, so that a `TabList` in it moves nothing itself. A
/// dialog, drawer or popover inside one is a container of its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct AlignsEdges(pub bool);

/// The corner radius a container gives the buttons in it, in place of
/// `--radius-element` (Astryx's `--_button-radius`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ButtonRadius(pub f32);

/// A stack of `T` values, for [`publish_scoped`].
struct Scoped<T>(RefCell<Vec<T>>);

impl<T: 'static> gpui::Global for Scoped<T> {}

/// The innermost `T` published around the component rendering now.
pub(crate) fn current_scoped<T: Clone + 'static>(cx: &App) -> Option<T> {
    cx.try_global::<Scoped<T>>()
        .and_then(|scope| scope.0.borrow().last().cloned())
}

/// The innermost `T` published as `Some` with [`publish_scoped`], taken so
/// that the components rendered inside the taker (a field's own clear
/// button) do not take it too.
pub(crate) fn take_scoped<T: 'static>(cx: &App) -> Option<T> {
    cx.try_global::<Scoped<Option<T>>>()
        .and_then(|scope| scope.0.borrow_mut().last_mut().and_then(Option::take))
}

/// Wraps `child` so the components in it read `value` through
/// [`current_scoped`] while they render (a React context). It adds no
/// layout node.
pub(crate) fn publish_scoped<T: Clone + 'static>(value: T, child: impl IntoElement) -> AnyElement {
    PublishedScoped {
        value,
        child: child.into_any_element(),
    }
    .into_any_element()
}

struct PublishedScoped<T> {
    value: T,
    child: AnyElement,
}

impl<T: Clone + 'static> Element for PublishedScoped<T> {
    type RequestLayoutState = ();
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
    ) -> (LayoutId, ()) {
        if !cx.has_global::<Scoped<T>>() {
            cx.set_global(Scoped::<T>(RefCell::new(Vec::new())));
        }
        cx.global::<Scoped<T>>()
            .0
            .borrow_mut()
            .push(self.value.clone());
        let layout_id = self.child.request_layout(window, cx);
        cx.global::<Scoped<T>>().0.borrow_mut().pop();
        (layout_id, ())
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
        self.child.prepaint(window, cx);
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
        self.child.paint(window, cx);
    }
}
