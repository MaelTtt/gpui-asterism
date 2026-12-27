//! The menus of a `TopNav`: Astryx's `TopNavMenu`, a list of destinations
//! under its button, and `TopNavMegaMenu`, a panel under the whole bar.
//!
//! Both open on hover or a press. In a narrow shell's bar they draw
//! nothing, and in its drawer they fold their items under their label.

use std::{cell::Cell, rc::Rc, time::Duration};

use asterism_tokens::{Color, Component, Property, Tokens, TypeStyle};
use gpui::{
    AnyElement, App, AvailableSpace, Bounds, ClickEvent, CursorStyle, Element, ElementId, Entity,
    FocusHandle, FontWeight, GlobalElementId, HighlightStyle, ImageSource, InspectorElementId,
    InteractiveElement, IntoElement, KeyBinding, KeyDownEvent, LayoutId, ObjectFit, ParentElement,
    Pixels, Point, Refineable as _, RenderOnce, Role, SharedString, Size,
    StatefulInteractiveElement as _, Style, StyleRefinement, Styled, StyledImage as _, StyledText,
    Window,
    base::{
        self, LayoutDirection,
        actions::{Cancel, Confirm, SelectDown, SelectFirst, SelectLast, SelectUp},
    },
    img,
    prelude::FluentBuilder as _,
    px,
};

use crate::mirror::{self, Div, div};

use super::{
    ElementSize, PopoverAlignment, PopoverPlacement, ThemedBox, drop_shadows,
    dropdown_menu::{Motion, RowStop, step},
    focus::ControlFocus,
    href::{MiddleClick as _, open_href},
    icon::{Glyph, current_color_icon, turned},
    menu_hover::MenuHover,
    padding_box,
    popover::{
        FOCUS_IN_FRAMES, Layer, Placed, anchor, capped, focused_close_button, place, resolve,
        toward,
    },
    side_nav::close_drawer_after,
    tooltip::{Entrance, entrance, entrance_over},
    top_nav::{Dress, NavSlot, PinnedLayer, TopNavMode, focus_menu},
    type_to_select::{TypeToSelect, printable_char},
    unfold::Unfold,
    wrapped_text::{exact_text, wrapped_text},
};
use crate::{
    AsterismStyled as _,
    aria::Aria as _,
    container::{AlignsEdges, current_scoped, publish_scoped},
    fade,
    i18n::translate,
    scope::{scope, scoped_tokens},
    styled::LayerText as _,
    theme::{ActiveTheme as _, ColorExt as _, shadows},
};

/// How long the pointer waits before a menu opens (`delay`).
const DELAY: Duration = Duration::from_millis(150);
/// How long the pointer may be away before each closes (`hideDelay`).
const MENU_HIDE_DELAY: Duration = Duration::from_millis(200);
const PANEL_HIDE_DELAY: Duration = Duration::from_millis(250);

// The sizes Astryx hard-codes in TopNavMenu.tsx, TopNavMegaMenu.tsx,
// TopNavMegaMenuItem.tsx and TopNavMegaMenuFeaturedCard.tsx.
const MENU_MIN_WIDTH: f32 = 280.0;
const ICON_BOX: f32 = 40.0;
const DRAWER_ICON: f32 = 20.0;
const DRAWER_ICON_BOX: f32 = 32.0;
const PANEL_MAX_WIDTH: f32 = 960.0;
/// How far a panel slides down as it opens.
const PANEL_STEP: f32 = 4.0;
const ITEMS_BASIS: f32 = 300.0;
const FEATURED_BASIS: f32 = 200.0;
const IMAGE_HEIGHT: f32 = 140.0;
/// Astryx's default `Icon` size (`md`), in rem.
const ICON_SIZE: f32 = 1.25;

/// The key context of an open menu, under `gpui-base`'s `PopoverContent`.
pub(super) const CONTEXT: &str = "TopNavMenu";

pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("up", SelectUp, Some(CONTEXT)),
        KeyBinding::new("down", SelectDown, Some(CONTEXT)),
        KeyBinding::new("home", SelectFirst, Some(CONTEXT)),
        KeyBinding::new("end", SelectLast, Some(CONTEXT)),
    ]);
}

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type OpenChange = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// Closes the panel around the item or card rendering now, as Astryx's
/// `TopNavMegaMenuCloseContext`.
#[derive(Clone)]
struct ClosePanel(Rc<dyn Fn(&mut Window, &mut App)>);

/// The corner radius of the box that clips a featured card, whose image GPUI
/// clips to the box's rectangle only.
#[derive(Clone, Copy)]
struct FeaturedRadius(f32);

/// An icon given as an element, or one of the theme's own by name.
enum NavMenuIcon {
    Element(AnyElement),
    Glyph(Glyph),
}

impl NavMenuIcon {
    fn draw(self, window: &Window, cx: &App) -> AnyElement {
        match self {
            Self::Element(icon) => icon,
            Self::Glyph(glyph) => current_color_icon(
                glyph.of(cx.theme().astryx().icons),
                ICON_SIZE * f32::from(window.rem_size()),
                0.0,
            )
            .into_any_element(),
        }
    }
}

/// Whether the pick that just happened ends the menu: one with the keyboard
/// or a finger does, where a mouse leaves it open for the next one.
fn pick_closes(window: &Window) -> bool {
    window.last_input_was_keyboard() || window.last_input_was_touch()
}

/// Runs an item's action, then opens its URL.
fn activate(
    on_click: Option<ClickHandler>,
    href: Option<SharedString>,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    move |event, window, cx| {
        if let Some(on_click) = &on_click {
            on_click(event, window, cx);
        }
        if let Some(href) = &href {
            open_href(href, cx);
        }
    }
}

/// An item's text as one name for assistive technology.
pub(super) fn item_name(title: &SharedString, description: Option<&SharedString>) -> SharedString {
    match description {
        Some(description) => format!("{title} {description}").into(),
        None => title.clone(),
    }
}

/// How a theme draws a menu's trigger, header or item.
pub(super) struct Look {
    pub(super) scoped: Option<Rc<Tokens>>,
    pub(super) t: Rc<Tokens>,
    pub(super) ink: Color,
    pub(super) fill: Option<Color>,
    pub(super) hover: Color,
    pressed: Color,
    pub(super) frame: ThemedBox,
}

impl Look {
    pub(super) fn of(
        component: Option<(Component, &[(&str, &str)])>,
        ink: impl FnOnce(&Tokens) -> Color,
        window: &Window,
        cx: &App,
    ) -> Self {
        let base = cx.tokens();
        let Some((component, props)) = component else {
            return Self {
                ink: ink(&base),
                fill: None,
                hover: base.color.overlay_hover,
                pressed: base.color.overlay_pressed,
                frame: ThemedBox {
                    corners: [base.radius.element; 4],
                    border: (0.0, base.color.border),
                },
                scoped: None,
                t: base,
            };
        };
        let scoped = scoped_tokens(&base, component, props, cx);
        let t = scoped.clone().unwrap_or_else(|| base.clone());
        let themed = base.component(component, props);
        let ink = ink(&t);
        let ink = themed.color(Property::Color, ink).unwrap_or(ink);
        Self {
            ink,
            fill: themed.color(Property::BackgroundColor, ink),
            hover: themed
                .state(":hover")
                .color(Property::BackgroundColor, ink)
                .unwrap_or(t.color.overlay_hover),
            pressed: themed
                .state(":hover")
                .state(":active")
                .color(Property::BackgroundColor, ink)
                .unwrap_or(t.color.overlay_pressed),
            frame: ThemedBox::new(&themed, t.radius.element, ink, window),
            scoped,
            t,
        }
    }

    fn ring(&self, focus: &ControlFocus) -> Option<Div> {
        let t = &self.t;
        focus.ring_edges(
            t,
            t.focus.outline_color,
            self.frame.corners,
            [self.frame.border.0; 4],
        )
    }
}

/// The down arrow of a trigger, 1em of its label, turned up while open.
fn chevron(id: &ElementId, open: bool, size: f32, window: &mut Window, cx: &mut App) -> Div {
    let turn = turned(
        (id.clone(), "chevron"),
        if open { 180.0 } else { 0.0 },
        window,
        cx,
    );
    div().flex().flex_none().child(current_color_icon(
        Glyph::ChevronDown.of(cx.theme().astryx().icons),
        size,
        turn,
    ))
}

fn supporting(t: &Tokens) -> TypeStyle {
    TypeStyle {
        weight: t.font.weight.normal,
        ..t.text.supporting
    }
}

fn strong_label(t: &Tokens) -> TypeStyle {
    TypeStyle {
        weight: t.font.weight.semibold,
        ..t.text.label
    }
}

/// An item's title over its description, in an open menu.
fn titled(title: SharedString, description: Option<SharedString>, t: &Tokens) -> Div {
    div()
        .flex()
        .flex_col()
        .min_w_0()
        .gap(px(t.space.s1))
        .child(
            div()
                .type_style(&strong_label(t))
                .text_color(t.color.text_primary.hsla())
                .child(exact_text(title)),
        )
        .children(description.map(|description| {
            div()
                .type_style(&supporting(t))
                .text_color(t.color.text_secondary.hsla())
                .child(exact_text(description))
        }))
}

/// A link's label in the body font at `weight`, then its arrow, which a font
/// without one leaves to a fallback at a weight that has it.
fn link_text(label: &str, arrow: &str, weight: f32, cx: &App) -> AnyElement {
    let text = format!("{label} {arrow}");
    let arrow_weight = cx.theme().body_font().weight_for(arrow, weight, cx);
    #[expect(clippy::float_cmp, reason = "the same value where the font has it")]
    if arrow_weight == weight {
        // The link's name is the label, without the arrow.
        return wrapped_text(text).said_elsewhere().into_any_element();
    }
    let at = text.len() - arrow.len()..text.len();
    let style = HighlightStyle {
        font_weight: Some(FontWeight(arrow_weight)),
        ..HighlightStyle::default()
    };
    StyledText::new(text)
        .with_highlights([(at, style)])
        .into_any_element()
}

fn icon_box(side: f32, t: &Tokens) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(px(side))
        .rounded(px(t.radius.element))
        .bg(t.color.neutral.hsla())
}

// =============================================================================
// The desktop menus
// =============================================================================

/// The button a menu opens from.
struct Trigger {
    id: ElementId,
    label: SharedString,
    component: Component,
    style: StyleRefinement,
}

/// Where a menu opens.
struct Place {
    alignment: PopoverAlignment,
    gap: f32,
    /// What it opens under in place of its trigger.
    under: Option<Bounds<Pixels>>,
    /// The width it does not go below.
    min_width: f32,
}

/// What an open menu is drawn from.
struct Opened {
    id: ElementId,
    label: SharedString,
    hover: Entity<MenuHover>,
    placed: Placed,
    bounds: Option<Bounds<Pixels>>,
    /// The room left for it beside the window's edges, at its alignment and
    /// below what it opens under.
    room: Size<Pixels>,
}

/// The width between the edge a layer lines up with and the window's far
/// edge, `gutter` left on both sides.
fn room_beside(
    trigger: Bounds<Pixels>,
    alignment: PopoverAlignment,
    viewport: Pixels,
    gutter: Pixels,
    rtl: bool,
) -> Pixels {
    match (alignment, rtl) {
        (PopoverAlignment::Center, _) => viewport - gutter * 2.0,
        (PopoverAlignment::Start, false) | (PopoverAlignment::End, true) => {
            viewport - trigger.left().max(gutter) - gutter
        }
        (PopoverAlignment::Start, true) | (PopoverAlignment::End, false) => {
            trigger.right().min(viewport - gutter) - gutter
        }
    }
}

impl Trigger {
    /// The button, and under it while open what `menu` draws.
    fn opening(
        self,
        hover: Entity<MenuHover>,
        place_at: Place,
        menu: impl FnOnce(Opened, &mut Window, &mut App) -> AnyElement + 'static,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let Self {
            id,
            label,
            component,
            style,
        } = self;
        let is_open = hover.read(cx).is_open();
        let keeps_focus = hover.read(cx).keeps_focus(window, cx);
        let look = Look::of(
            Some((component, &[])),
            |t| {
                if is_open {
                    t.color.text_primary
                } else {
                    t.color.text_secondary
                }
            },
            window,
            cx,
        );
        let t = look.t.clone();
        let focus = ControlFocus::with_handle(hover.read(cx).trigger_focus(), false, window);
        let label_style = TypeStyle {
            weight: t.font.weight.medium,
            ..t.text.label
        };
        let arrow = chevron(&id, is_open, label_style.size, window, cx);
        let over = look.hover.hsla();
        let fill = look.fill.or(is_open.then_some(t.color.overlay_hover));
        let mut button = look
            .frame
            .apply(mirror::Button::new((id.clone(), "button")))
            .accessibility_label(label.clone())
            .aria_expanded(is_open)
            .aria_clickable()
            .track_focus(&focus.handle)
            .relative()
            .flex_row()
            .items_center()
            .justify_start()
            .gap(px(t.space.s2))
            .py(px(t.space.s1_5))
            .px(px(t.space.s3))
            .type_style(&label_style)
            .text_color(look.ink.hsla())
            .cursor(CursorStyle::PointingHand)
            .when_some(fill, |this, fill| this.bg(fill.hsla()))
            .hover(move |s| s.bg(over))
            // A browser centers the lines of a button's text.
            .child(
                div()
                    .min_w_0()
                    .text_center()
                    .child(wrapped_text(label.clone())),
            )
            .child(arrow)
            .children(look.ring(&focus));
        button.style().refine(&style);
        let button = scope(look.scoped, button);

        let Place {
            mut alignment,
            gap,
            under,
            min_width,
        } = place_at;
        let placed = place(&id, PopoverPlacement::Below, alignment, gap, window, cx);
        let geometry = *placed.geometry.read(cx);
        let gutter = px(cx.tokens().space.s4);
        let viewport = window.viewport_size();
        let rtl = LayoutDirection::global(cx).is_rtl();
        let mut room = viewport - Size::new(gutter * 2.0, gutter * 2.0);
        let mut bounds = None;
        let mut side = PopoverPlacement::Below;
        if let Some(trigger) = under.or(geometry.trigger) {
            let beside = |alignment| room_beside(trigger, alignment, viewport.width, gutter, rtl);
            // Lines up with the other edge where the menu would not fit.
            let other = match alignment {
                PopoverAlignment::Start => PopoverAlignment::End,
                PopoverAlignment::End => PopoverAlignment::Start,
                PopoverAlignment::Center => PopoverAlignment::Center,
            };
            let least = px(min_width);
            if beside(alignment) < least && beside(other) >= least {
                alignment = other;
            }
            room.width = beside(alignment);
            if under.is_some() {
                room.height = viewport.height - trigger.bottom() - px(gap) - gutter;
            }
            (bounds, side) = match geometry.size {
                Some(size) => {
                    let layer = Layer {
                        trigger,
                        size,
                        viewport,
                        gap: px(gap),
                        gutter,
                        rtl,
                    };
                    let (bounds, side) = resolve(layer, PopoverPlacement::Below, alignment);
                    (Some(bounds), side)
                }
                None => (None, side),
            };
        }
        hover.update(cx, |hover, _| hover.drawn_at(bounds));
        let opened = Opened {
            id: id.clone(),
            label,
            hover: hover.clone(),
            placed: Placed {
                side,
                ..placed.clone()
            },
            bounds,
            room,
        };
        base::Popover::new(id.clone())
            .anchor(anchor(PopoverPlacement::Below, alignment))
            .offset(px(gap))
            .when_some(bounds, base::Popover::boundary)
            .open(is_open)
            .when_some(keeps_focus, |this, handle| this.track_focus(&handle))
            .on_open_change({
                let hover = hover.clone();
                move |open, window, cx| {
                    hover.update(cx, |hover, cx| hover.changed(*open, window, cx));
                }
            })
            .trigger_with(move |open, _, _| {
                let keys = hover.clone();
                div()
                    .id((id, "trigger"))
                    .relative()
                    .flex()
                    .on_hover(move |&over, window, cx| {
                        hover.update(cx, |hover, cx| hover.trigger_hovered(over, window, cx));
                    })
                    // Before the popover's own, which would close an open menu.
                    .on_action(move |_: &Confirm, window, cx| {
                        keys.update(cx, |hover, cx| hover.key_pressed(window, cx));
                    })
                    .child(button)
                    .child(placed.measure_trigger(open))
                    .into_any_element()
            })
            .content(move |_, window, cx| menu(opened, window, cx))
            .into_any_element()
    }
}

impl Opened {
    fn part(&self, name: &'static str) -> ElementId {
        (self.id.clone(), name).into()
    }

    /// The layer around `content`: its shadow, its entrance, and the button
    /// after it that closes it for keyboard and screen reader users. `edge`
    /// is the width of the border along the content's top.
    fn layer(
        &self,
        content: Div,
        edge: f32,
        entering: Entrance,
        close_focus: &FocusHandle,
        window: &Window,
        cx: &App,
    ) -> AnyElement {
        let t = cx.tokens();
        let radius = t.radius.container;
        let toward = toward(self.placed.side, cx);
        let (inset, outset): (Vec<_>, Vec<_>) = shadows(t.shadow.low)
            .into_iter()
            .partition(|shadow| shadow.inset);
        let (over, escape, close) = (self.hover.clone(), self.hover.clone(), self.hover.clone());
        let surface = div()
            .id(self.part("surface"))
            .track_focus(&self.hover.read(cx).menu_focus())
            .key_context(CONTEXT)
            .on_hover(move |&hovered, window, cx| {
                over.update(cx, |hover, cx| hover.menu_hovered(hovered, window, cx));
            })
            .on_action(move |_: &Cancel, window, cx| {
                escape.update(cx, |hover, cx| hover.close_to_trigger(window, cx));
            })
            .relative()
            .left(px(toward.0 * entering.step))
            .top(px(toward.1 * entering.step))
            .when(entering.opacity < 1.0, |this| {
                this.opacity(entering.opacity)
            })
            .flex()
            .flex_col()
            .layer_text(&t, window, cx)
            .when(!outset.is_empty(), |this| {
                this.child(drop_shadows(outset, [radius; 4], 0.0))
            })
            .child(
                content
                    .relative()
                    .flex()
                    .flex_col()
                    .min_h_0()
                    .rounded(px(radius))
                    .bg(t.color.background_popover.hsla())
                    .when(!inset.is_empty(), |this| {
                        let top = (radius - edge).max(0.0);
                        this.child(padding_box(0.0, [top, top, radius, radius]).shadow(inset))
                    }),
            )
            .child(self.placed.measure_layer())
            .child(focused_close_button(
                self.part("close"),
                translate(cx, "@astryx.popover.close", &[]),
                close_focus,
                move |window, cx| {
                    close.update(cx, |hover, cx| hover.close_to_trigger(window, cx));
                },
                window,
                cx,
            ));
        PinnedLayer {
            origin: self.bounds.map(|bounds| bounds.origin),
            surface: publish_scoped(
                AlignsEdges(false),
                fade::publish_backdrop(t.color.background_popover, surface, cx),
            ),
        }
        .into_any_element()
    }
}

/// The focus handle kept under `id`.
pub(super) fn kept_focus(id: ElementId, window: &mut Window, cx: &mut App) -> FocusHandle {
    window
        .use_keyed_state(id, cx, |_, cx| cx.focus_handle())
        .read(cx)
        .clone()
}

// =============================================================================
// The drawer
// =============================================================================

/// A menu in a narrow shell's drawer: its label over its items, which it
/// folds away.
fn drawer_section(
    id: ElementId,
    label: SharedString,
    component: Option<Component>,
    style: &StyleRefinement,
    items: Div,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let expanded = window.use_keyed_state((id.clone(), "expanded"), cx, |_, _| false);
    let is_open = *expanded.read(cx);
    let focus = ControlFocus::new(&(id.clone(), "focus").into(), false, window, cx);
    let look = Look::of(
        component.map(|component| (component, &[("mode", "drawer")][..])),
        |t| t.color.text_primary,
        window,
        cx,
    );
    let arrow = chevron(&id, is_open, look.t.text.label.size, window, cx);
    let mut header = drawer_row(&look, mirror::Button::new((id.clone(), "header")))
        .justify_between()
        .accessibility_label(label.clone())
        .aria_expanded(is_open)
        .track_focus(&focus.handle)
        .on_click(move |_, _, cx| {
            expanded.update(cx, |expanded, cx| {
                *expanded = !*expanded;
                cx.notify();
            });
        })
        .child(div().min_w_0().child(wrapped_text(label)))
        .child(arrow)
        .children(look.ring(&focus));
    header.style().refine(style);
    div()
        .flex()
        .flex_col()
        .child(scope(look.scoped, header))
        .child(Unfold::new(&id, is_open, items, window, cx).spills_open())
        .into_any_element()
}

/// A row of the drawer, as a `TopNavItem` there.
fn drawer_row(look: &Look, row: mirror::Button) -> mirror::Button {
    let t = &look.t;
    let (hover, pressed) = (look.hover.hsla(), look.pressed.hsla());
    Dress {
        in_drawer: true,
        icon_only: false,
        size: ElementSize::Md,
        label_style: TypeStyle {
            weight: t.font.weight.normal,
            ..t.text.label
        },
        ink: look.ink.hsla(),
        fill: look.fill.map(|fill| fill.hsla()),
        frame: ThemedBox {
            corners: look.frame.corners,
            border: look.frame.border,
        },
        style: StyleRefinement::default(),
        t,
    }
    .put_on(row)
    .cursor(CursorStyle::PointingHand)
    .hover(move |s| s.bg(hover))
    .active(move |s| s.bg(pressed))
}

/// An item under a menu's label in the drawer, which a pick closes.
struct DrawerItem {
    id: ElementId,
    title: SharedString,
    description: Option<SharedString>,
    icon: Option<Div>,
    href: Option<SharedString>,
    on_click: Option<ClickHandler>,
    /// Without an action or a URL it is still a button, not a link.
    button: bool,
}

impl DrawerItem {
    fn draw(self, look: &Look, window: &mut Window, cx: &mut App) -> mirror::Button {
        let t = look.t.clone();
        let focus = ControlFocus::new(&(self.id.clone(), "focus").into(), false, window, cx);
        let is_link = self.href.is_some() || !self.button;
        let acts = self.href.is_some() || self.button;
        let on_click = close_drawer_after(
            Some(self.on_click.unwrap_or_else(|| Rc::new(|_, _, _| {}))),
            is_link,
            cx,
        );
        drawer_row(look, mirror::Button::new(self.id))
            .pl(px(t.space.s6))
            .when(is_link, |this| this.role(Role::Link))
            .accessibility_label(item_name(&self.title, self.description.as_ref()))
            .track_focus(&focus.handle)
            .tab_stop(acts)
            .middle_click_opens(self.href.clone())
            .on_click(activate(on_click, self.href))
            .children(self.icon)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .gap(px(t.space.s0_5))
                    .child(wrapped_text(self.title))
                    .children(self.description.map(|description| {
                        div()
                            .type_style(&supporting(&t))
                            .text_color(t.color.text_secondary.hsla())
                            .child(wrapped_text(description))
                    })),
            )
            .children(look.ring(&focus))
    }
}

// =============================================================================
// TopNavMenu
// =============================================================================

/// A destination or action in a [`TopNavMenu`]: a title beside an icon,
/// over an optional description.
pub struct TopNavMenuItem {
    title: SharedString,
    description: Option<SharedString>,
    icon: Option<NavMenuIcon>,
    href: Option<SharedString>,
    on_click: Option<ClickHandler>,
    close_on_select: bool,
}

impl TopNavMenuItem {
    pub fn new(title: impl Into<SharedString>) -> Self {
        Self {
            title: title.into(),
            description: None,
            icon: None,
            href: None,
            on_click: None,
            close_on_select: true,
        }
    }

    /// Smaller text below the title.
    #[must_use]
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// An icon before the text, in a box that stays empty without one.
    #[must_use]
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(NavMenuIcon::Element(icon.into_any_element()));
        self
    }

    #[doc(hidden)]
    #[must_use]
    pub fn icon_named(mut self, name: &str) -> Self {
        self.icon = Glyph::by_name(name).map(NavMenuIcon::Glyph);
        self
    }

    /// The URL it opens when picked.
    #[must_use]
    pub fn href(mut self, href: impl Into<SharedString>) -> Self {
        self.href = Some(href.into());
        self
    }

    /// Runs when it is picked, before an [`href`](Self::href) opens.
    #[must_use]
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// Whether picking it with the keyboard or a finger closes the menu (on
    /// by default). A pick with a mouse leaves the menu open.
    #[must_use]
    pub fn close_on_select(mut self, close: bool) -> Self {
        self.close_on_select = close;
        self
    }
}

// For `when` and `when_some` in a builder chain.
impl gpui::prelude::FluentBuilder for TopNavMenuItem {}

/// A [`TopNav`](super::TopNav) button that opens a list of destinations, as
/// Astryx's `TopNavMenu`.
///
/// It opens when the pointer rests on it, and closes once the pointer has
/// left both. A press, Enter or Space opens it for good and moves focus to
/// its first item, which the arrow keys, Home, End and typing move on from.
///
/// In a narrow [`AppShell`](super::AppShell) it is in the drawer alone,
/// folding its items under its label.
///
/// ```no_run
/// # use gpui_asterism::*;
/// TopNav::new("nav").child(
///     TopNavMenu::new("products", "Products")
///         .item(
///             TopNavMenuItem::new("Analytics")
///                 .description("Track and analyze traffic")
///                 .href("https://example.com/analytics"),
///         )
///         .item(TopNavMenuItem::new("Messaging").on_click(|_, _, _| println!("messaging"))),
/// );
/// ```
#[derive(IntoElement)]
pub struct TopNavMenu {
    id: ElementId,
    label: SharedString,
    items: Vec<TopNavMenuItem>,
    delay: Duration,
    hide_delay: Duration,
    style: StyleRefinement,
}

impl TopNavMenu {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            items: Vec::new(),
            delay: DELAY,
            hide_delay: MENU_HIDE_DELAY,
            style: StyleRefinement::default(),
        }
    }

    #[must_use]
    pub fn item(mut self, item: TopNavMenuItem) -> Self {
        self.items.push(item);
        self
    }

    #[must_use]
    pub fn items(mut self, items: impl IntoIterator<Item = TopNavMenuItem>) -> Self {
        self.items.extend(items);
        self
    }

    /// How long a hovering pointer waits before the menu opens (150ms by
    /// default). A press and keys never wait.
    #[must_use]
    pub fn delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    /// How long the menu stays open after the pointer leaves (200ms by
    /// default).
    #[must_use]
    pub fn hide_delay(mut self, delay: Duration) -> Self {
        self.hide_delay = delay;
        self
    }

    fn drawer(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let look = Look::of(None, |t| t.color.text_primary, window, cx);
        let mut rows = div().flex().flex_col();
        for (i, item) in self.items.into_iter().enumerate() {
            let icon = item.icon.map(|icon| {
                div()
                    .flex_none()
                    .size(px(DRAWER_ICON))
                    .child(icon.draw(window, cx))
            });
            let row = DrawerItem {
                id: ElementId::Name(format!("{}-item-{i}", self.id).into()),
                title: item.title,
                description: item.description,
                icon,
                button: item.href.is_none() && item.on_click.is_some(),
                href: item.href,
                on_click: item.on_click,
            };
            rows = rows.child(row.draw(&look, window, cx));
        }
        drawer_section(self.id, self.label, None, &self.style, rows, window, cx)
    }
}

/// Styles the button, or its label's row in a narrow shell's drawer.
impl Styled for TopNavMenu {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for TopNavMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        match current_scoped::<TopNavMode>(cx) {
            Some(TopNavMode::Bar { .. }) => return div().into_any_element(),
            Some(TopNavMode::Drawer) => return self.drawer(window, cx),
            None => {}
        }
        let Self {
            id,
            label,
            items,
            delay,
            hide_delay,
            style,
        } = self;
        let hover = MenuHover::of(&id, window, cx);
        hover.update(cx, |hover, _| hover.configure(delay, hide_delay, None));
        let gap = cx.tokens().space.s1;
        if !hover.read(cx).is_open() {
            entrance(id.clone(), false, gap, window, cx);
        }
        let place_at = Place {
            alignment: current_scoped::<NavSlot>(cx)
                .map_or(PopoverAlignment::Start, |slot| slot.alignment),
            gap,
            under: None,
            min_width: MENU_MIN_WIDTH,
        };
        Trigger {
            id,
            label,
            component: Component::TopNavMenu,
            style,
        }
        .opening(
            hover,
            place_at,
            move |opened, window, cx| menu(opened, items, gap, window, cx),
            window,
            cx,
        )
    }
}

/// Moves focus through `stops` with the arrow keys, Home, End and typing.
/// The arrow keys, Home and End need [`CONTEXT`] on `list` or around it.
pub(super) fn walked_by_keys<E: InteractiveElement>(
    list: E,
    stops: Vec<RowStop>,
    typed: Rc<TypeToSelect>,
) -> E {
    let stops = Rc::new(stops);
    let step = |motion: Motion| {
        let stops = stops.clone();
        move |window: &mut Window, cx: &mut App| step(&stops, motion, window, cx)
    };
    let (next, previous, first, last) = (
        step(Motion::Next),
        step(Motion::Previous),
        step(Motion::First),
        step(Motion::Last),
    );
    list.on_action(move |_: &SelectDown, window, cx| next(window, cx))
        .on_action(move |_: &SelectUp, window, cx| previous(window, cx))
        .on_action(move |_: &SelectFirst, window, cx| first(window, cx))
        .on_action(move |_: &SelectLast, window, cx| last(window, cx))
        .on_key_down(move |event: &KeyDownEvent, window, cx| {
            let Some(typed_char) = printable_char(event) else {
                return;
            };
            // A field between the rows keeps what is typed in it.
            let Some(current) = stops.iter().position(|stop| stop.focus.is_focused(window)) else {
                return;
            };
            let found = typed.find(typed_char, stops.len(), Some(current), |i| {
                Some(stops[i].label.as_ref())
            });
            if let Some(found) = found {
                window.focus(&stops[found].focus, cx);
                cx.stop_propagation();
            }
        })
}

/// The list a [`TopNavMenu`] opens.
fn menu(
    opened: Opened,
    items: Vec<TopNavMenuItem>,
    gap: f32,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let entering = entrance(opened.id.clone(), true, gap, window, cx);
    let close_focus = kept_focus(opened.part("close-focus"), window, cx);
    let typed = window
        .use_keyed_state(opened.part("typeahead"), cx, |_, _| {
            Rc::new(TypeToSelect::default())
        })
        .read(cx)
        .clone();
    // Tab reaches one item, the last to have had focus.
    let current = window
        .use_keyed_state(opened.part("current"), cx, |_, _| Rc::new(Cell::new(0)))
        .read(cx)
        .clone();
    let stops: Vec<RowStop> = items
        .iter()
        .enumerate()
        .map(|(i, item)| {
            RowStop::new(
                kept_focus(
                    ElementId::Name(format!("{}-item-{i}-focus", opened.id).into()),
                    window,
                    cx,
                ),
                item_name(&item.title, item.description.as_ref()),
            )
        })
        .collect();
    if let Some(focused) = stops.iter().position(|stop| stop.focus.is_focused(window)) {
        current.set(focused);
    }
    let tab_stop = current.get().min(stops.len().saturating_sub(1));
    let focus_in = opened.hover.read(cx).focus_in();
    if focus_in.replace(FOCUS_IN_FRAMES) < FOCUS_IN_FRAMES {
        let target = stops.first().map_or_else(
            || opened.hover.read(cx).menu_focus(),
            |stop| stop.focus.clone(),
        );
        window.defer(cx, move |window, cx| window.focus(&target, cx));
    }

    let t = cx.tokens();
    let (hover_fill, corner) = (t.color.overlay_hover.hsla(), t.radius.element);
    let rows: Vec<AnyElement> = items
        .into_iter()
        .enumerate()
        .map(|(i, item)| {
            let focus = ControlFocus::with_handle(stops[i].focus.clone(), false, window);
            let closes = item.close_on_select;
            let hover = opened.hover.clone();
            let href = item.href.clone();
            let run = activate(item.on_click, item.href);
            mirror::Button::new(ElementId::Name(format!("{}-item-{i}", opened.id).into()))
                .role(Role::MenuItem)
                .accessibility_label(item_name(&item.title, item.description.as_ref()))
                .track_focus(&focus.handle)
                .tab_stop(i == tab_stop)
                .relative()
                .w_full()
                .flex_row()
                .items_center()
                .justify_start()
                .gap(px(t.space.s3))
                .p(px(t.space.s3))
                .rounded(px(corner))
                .cursor(CursorStyle::PointingHand)
                .hover(move |s| s.bg(hover_fill))
                .middle_click_opens(href)
                .on_click(move |event, window, cx| {
                    run(event, window, cx);
                    if closes && pick_closes(window) {
                        hover.update(cx, |hover, cx| hover.close_to_trigger(window, cx));
                    }
                })
                .child(icon_box(ICON_BOX, &t).children(item.icon.map(|icon| icon.draw(window, cx))))
                .child(titled(item.title, item.description, &t))
                .children(focus.ring(&t, t.focus.outline_color, corner, 0.0))
                .into_any_element()
        })
        .collect();
    let rows = div()
        .id("menu")
        .role(Role::Menu)
        .aria_label(opened.label.clone())
        .flex()
        .flex_col()
        .gap(px(t.space.s1))
        .children(rows);
    let rows = walked_by_keys(rows, stops, typed);
    let cap = window.viewport_size().height - px(2.0 * t.space.s4);
    let list = capped(
        opened.part("scroll"),
        Some(rows.into_any_element()),
        cap,
        px(t.space.s1),
        window,
        cx,
    );
    let least = px(MENU_MIN_WIDTH).min(window.viewport_size().width - px(2.0 * t.space.s4));
    let content = div()
        .min_w(least)
        .max_w(opened.room.width.max(least))
        .child(list);
    opened.layer(content, 0.0, entering, &close_focus, window, cx)
}

// =============================================================================
// TopNavMegaMenu
// =============================================================================

/// A [`TopNav`](super::TopNav) button that opens a panel under the whole
/// bar, as Astryx's `TopNavMegaMenu`: a grid of
/// [`TopNavMegaMenuItem`]s, and beside it something to feature.
///
/// It opens and closes as a [`TopNavMenu`](super::TopNavMenu) does. In a
/// narrow [`AppShell`](super::AppShell) it is in the drawer alone, folding
/// its items under its label.
///
/// ```no_run
/// # use gpui_asterism::*;
/// TopNav::new("nav").child(
///     TopNavMegaMenu::new("products", "Products")
///         .child(TopNavMegaMenuItem::new("analytics", "Analytics").href("https://example.com"))
///         .child(TopNavMegaMenuItem::new("reports", "Reports").on_click(|_, _, _| {}))
///         .featured(TopNavMegaMenuFeaturedCard::new("new", "New this season")),
/// );
/// ```
#[derive(IntoElement)]
pub struct TopNavMegaMenu {
    id: ElementId,
    label: SharedString,
    items: Vec<AnyElement>,
    featured: Option<AnyElement>,
    delay: Duration,
    hide_delay: Duration,
    on_open_change: Option<OpenChange>,
    style: StyleRefinement,
}

impl TopNavMegaMenu {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            items: Vec::new(),
            featured: None,
            delay: DELAY,
            hide_delay: PANEL_HIDE_DELAY,
            on_open_change: None,
            style: StyleRefinement::default(),
        }
    }

    /// Content after the items, on a muted ground: typically a
    /// [`TopNavMegaMenuFeaturedCard`]. It wraps below them where the panel
    /// is too narrow for both.
    #[must_use]
    pub fn featured(mut self, featured: impl IntoElement) -> Self {
        self.featured = Some(featured.into_any_element());
        self
    }

    /// How long a hovering pointer waits before the panel opens (150ms by
    /// default). A press and keys never wait.
    #[must_use]
    pub fn delay(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    /// How long the panel stays open after the pointer leaves (250ms by
    /// default).
    #[must_use]
    pub fn hide_delay(mut self, delay: Duration) -> Self {
        self.hide_delay = delay;
        self
    }

    /// Called when the panel opens or closes, by reference so `cx.listener`
    /// fits. Folding the items in a narrow shell's drawer does not call it.
    #[must_use]
    pub fn on_open_change(
        mut self,
        handler: impl Fn(&bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_open_change = Some(Rc::new(handler));
        self
    }

    fn drawer(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let t = cx.tokens();
        let featured = self.featured.map(|featured| {
            featured_box(featured, &t)
                .mt(px(t.space.s2))
                .ml(px(t.space.s6))
        });
        let items = div()
            .flex()
            .flex_col()
            .children(self.items)
            .children(featured);
        drawer_section(
            self.id,
            self.label,
            Some(Component::TopNavMegaMenu),
            &self.style,
            items,
            window,
            cx,
        )
    }
}

/// The items, laid out in two columns.
impl ParentElement for TopNavMegaMenu {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.items.extend(elements);
    }
}

/// Styles the button, or its label's row in a narrow shell's drawer.
impl Styled for TopNavMegaMenu {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// The muted ground under a menu's featured content.
fn featured_box(featured: AnyElement, t: &Tokens) -> Div {
    let radius = t.radius.container;
    div()
        .flex()
        .flex_col()
        .rounded(px(radius))
        .bg(t.color.background_muted.hsla())
        .overflow_hidden()
        .child(publish_scoped(FeaturedRadius(radius), featured))
}

impl RenderOnce for TopNavMegaMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        match current_scoped::<TopNavMode>(cx) {
            Some(TopNavMode::Bar { .. }) => return div().into_any_element(),
            Some(TopNavMode::Drawer) => return self.drawer(window, cx),
            None => {}
        }
        let Self {
            id,
            label,
            items,
            featured,
            delay,
            hide_delay,
            on_open_change,
            style,
        } = self;
        let hover = MenuHover::of(&id, window, cx);
        hover.update(cx, |hover, _| {
            hover.configure(delay, hide_delay, on_open_change);
        });
        if !hover.read(cx).is_open() {
            panel_entrance(&id, false, window, cx);
        }
        let slot = current_scoped::<NavSlot>(cx);
        let place_at = Place {
            alignment: slot
                .as_ref()
                .map_or(PopoverAlignment::Start, |slot| slot.alignment),
            gap: 0.0,
            under: slot.and_then(|slot| slot.bar.get()),
            min_width: 0.0,
        };
        Trigger {
            id,
            label,
            component: Component::TopNavMegaMenu,
            style,
        }
        .opening(
            hover,
            place_at,
            move |opened, window, cx| panel(opened, items, featured, window, cx),
            window,
            cx,
        )
    }
}

/// A panel fades in and slides down on Astryx's own duration
/// (`panelAnimation`), not a popover's.
fn panel_entrance(id: &ElementId, shown: bool, window: &mut Window, cx: &mut App) -> Entrance {
    let duration = cx.tokens().motion.duration.medium_min;
    entrance_over(id.clone(), shown, duration, PANEL_STEP, window, cx)
}

/// The panel a [`TopNavMegaMenu`] opens.
fn panel(
    opened: Opened,
    items: Vec<AnyElement>,
    featured: Option<AnyElement>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let entering = panel_entrance(&opened.id, true, window, cx);
    let close_focus = kept_focus(opened.part("close-focus"), window, cx);
    let region = opened.hover.read(cx).menu_focus();
    focus_menu(
        &region,
        Some(close_focus.clone()),
        &opened.hover,
        window,
        cx,
    );
    let t = cx.tokens();
    let most = px(PANEL_MAX_WIDTH).min(opened.room.width);
    let mut items = items;
    // A column is at least as wide as its longest word. Not with an app's own
    // elements, as the least width of a GPUI text is its whole line.
    let own_items = items.iter_mut().all(|item| {
        item.downcast_mut::<<TopNavMegaMenuItem as IntoElement>::Element>()
            .is_some()
    });
    let items = (!items.is_empty()).then(|| {
        div()
            .grid()
            .map(|this| {
                if own_items {
                    this.grid_cols_min_content(2)
                } else {
                    this.grid_cols(2)
                }
            })
            .gap(px(t.space.s2))
            .size_full()
            .children(items)
            .into_any_element()
    });
    let featured =
        featured.map(|featured| featured_box(featured, &t).size_full().into_any_element());
    let content = PanelColumns {
        items,
        featured,
        gap: px(t.space.s6),
        most: most - px(2.0 * t.space.s3),
        size: window.use_keyed_state(opened.part("columns"), cx, |_, _| Size::default()),
    };
    let close = {
        let hover = opened.hover.clone();
        ClosePanel(Rc::new(move |window, cx| {
            hover.update(cx, |hover, cx| hover.close_to_trigger(window, cx));
        }))
    };
    let edge = t.size.border_width;
    let list = capped(
        opened.part("scroll"),
        Some(publish_scoped(close, content)),
        opened.room.height - px(edge),
        px(t.space.s3),
        window,
        cx,
    );
    let walk = |motion: Motion| {
        let (region, close) = (region.clone(), close_focus.clone());
        move |window: &mut Window, cx: &mut App| {
            let stops = panel_stops(&region, &close, window, cx);
            step(&stops, motion, window, cx);
        }
    };
    let (next, previous, first, last) = (
        walk(Motion::Next),
        walk(Motion::Previous),
        walk(Motion::First),
        walk(Motion::Last),
    );
    let group = div()
        .id("panel")
        .role(Role::Group)
        .aria_label(opened.label.clone())
        .on_action(move |_: &SelectDown, window, cx| next(window, cx))
        .on_action(move |_: &SelectUp, window, cx| previous(window, cx))
        .on_action(move |_: &SelectFirst, window, cx| first(window, cx))
        .on_action(move |_: &SelectLast, window, cx| last(window, cx))
        .flex()
        .flex_col()
        .min_h_0()
        .child(list);
    let content = div()
        .max_w(most)
        .border_t(px(edge))
        .border_color(t.color.border.hsla())
        .overflow_hidden()
        .child(group);
    opened.layer(content, edge, entering, &close_focus, window, cx)
}

/// A panel's items with its featured content beside them, or below them
/// where both do not fit: Astryx's wrapping row of `2 1 300px` and
/// `1 1 200px`.
///
/// A browser makes the panel as wide as the two parts' own content and
/// divides that width from their bases. Taffy counts the bases in the
/// panel's width too, so this lays the parts out itself.
struct PanelColumns {
    items: Option<AnyElement>,
    featured: Option<AnyElement>,
    gap: Pixels,
    /// The width it does not go over.
    most: Pixels,
    /// Its size in the last frame.
    size: Entity<Size<Pixels>>,
}

/// The widths of a panel's two parts in `width`, and whether they share one
/// row.
fn divide(width: Pixels, gap: Pixels) -> (Pixels, Pixels, bool) {
    let (items, featured) = (px(ITEMS_BASIS), px(FEATURED_BASIS));
    let left = width - items - gap - featured;
    if left < px(0.0) {
        (width, width, false)
    } else {
        (items + left * 2.0 / 3.0, featured + left / 3.0, true)
    }
}

impl PanelColumns {
    /// Lays the parts out and gives each one's place, and the size of the
    /// whole.
    fn arrange(&mut self, window: &mut Window, cx: &mut App) -> (Vec<Point<Pixels>>, Size<Pixels>) {
        let natural = Size::new(AvailableSpace::MaxContent, AvailableSpace::MaxContent);
        // A root's size comes rounded to a device pixel. With the half it may
        // have lost, its text still fits.
        let lost = px(0.5 / window.scale_factor());
        let at = move |width: Pixels| Size::new((width + lost).into(), AvailableSpace::MinContent);
        let zero = px(0.0);
        let mut parts: Vec<&mut AnyElement> = self
            .items
            .iter_mut()
            .chain(self.featured.iter_mut())
            .collect();
        match parts.as_mut_slice() {
            [] => (Vec::new(), Size::default()),
            [part] => {
                let width = part
                    .layout_as_root(natural, window, cx)
                    .width
                    .min(self.most);
                let height = part.layout_as_root(at(width), window, cx).height;
                (vec![Point::default()], Size::new(width, height))
            }
            [items, featured, ..] => {
                let own = items.layout_as_root(natural, window, cx).width
                    + self.gap
                    + featured.layout_as_root(natural, window, cx).width;
                let width = own.min(self.most);
                let (first, second, one_row) = divide(width, self.gap);
                let above = items.layout_as_root(at(first), window, cx).height;
                let below = featured.layout_as_root(at(second), window, cx).height;
                if !one_row {
                    let top = above + self.gap;
                    return (
                        vec![Point::default(), Point::new(zero, top)],
                        Size::new(width, top + below),
                    );
                }
                let height = above.max(below);
                items.layout_as_root(Size::new(first.into(), height.into()), window, cx);
                featured.layout_as_root(Size::new(second.into(), height.into()), window, cx);
                let places = if LayoutDirection::global(cx).is_rtl() {
                    [second + self.gap, zero]
                } else {
                    [zero, first + self.gap]
                };
                (
                    places.map(|left| Point::new(left, zero)).to_vec(),
                    Size::new(width, height),
                )
            }
        }
    }
}

impl Element for PanelColumns {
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
        // Here rather than as they are measured, for what the elements around
        // the panel publish to the components in it.
        for part in self.items.iter_mut().chain(self.featured.iter_mut()) {
            part.request_layout(window, cx);
        }
        let style = Style {
            size: self.size.read(cx).map(Into::into),
            flex_shrink: 0.0,
            ..Style::default()
        };
        (window.request_layout(style, [], cx), ())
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
        let (places, size) = self.arrange(window, cx);
        if *self.size.read(cx) != size {
            self.size.update(cx, |kept, _| *kept = size);
            window.request_animation_frame();
        }
        let parts = self.items.iter_mut().chain(self.featured.iter_mut());
        for (part, place) in parts.zip(places) {
            part.prepaint_at(bounds.origin + place, window, cx);
        }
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
        for part in self.items.iter_mut().chain(self.featured.iter_mut()) {
            part.paint(window, cx);
        }
    }
}

/// The controls of a panel in Tab's order, without its close button: what
/// the arrow keys move between.
fn panel_stops(
    region: &FocusHandle,
    close: &FocusHandle,
    window: &mut Window,
    cx: &mut App,
) -> Vec<RowStop> {
    let focused = window.focused(cx);
    let mut stops: Vec<RowStop> = Vec::new();
    window.focus(region, cx);
    loop {
        window.focus_next(cx);
        let Some(stop) = window.focused(cx) else {
            break;
        };
        // The Tab order wraps around to the first stop.
        if stop == *region
            || !region.contains(&stop, window)
            || close.contains(&stop, window)
            || stops.iter().any(|seen| seen.focus == stop)
        {
            break;
        }
        stops.push(RowStop::new(stop, SharedString::default()));
    }
    if let Some(focused) = focused {
        window.focus(&focused, cx);
    }
    stops
}

/// A destination or action in a [`TopNavMegaMenu`], as Astryx's
/// `TopNavMegaMenuItem`: a title beside an icon, over an optional
/// description.
///
/// With an [`href`](Self::href) it is a link, with an
/// [`on_click`](Self::on_click) action a button, and with neither plain
/// text.
#[derive(IntoElement)]
pub struct TopNavMegaMenuItem {
    id: ElementId,
    title: SharedString,
    description: Option<SharedString>,
    icon: Option<NavMenuIcon>,
    href: Option<SharedString>,
    on_click: Option<ClickHandler>,
    close_on_select: bool,
    style: StyleRefinement,
}

impl TopNavMegaMenuItem {
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            description: None,
            icon: None,
            href: None,
            on_click: None,
            close_on_select: true,
            style: StyleRefinement::default(),
        }
    }

    /// Smaller text below the title.
    #[must_use]
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// An icon before the text, in a box.
    #[must_use]
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(NavMenuIcon::Element(icon.into_any_element()));
        self
    }

    #[doc(hidden)]
    #[must_use]
    pub fn icon_named(mut self, name: &str) -> Self {
        self.icon = Glyph::by_name(name).map(NavMenuIcon::Glyph);
        self
    }

    /// The URL it opens when picked.
    #[must_use]
    pub fn href(mut self, href: impl Into<SharedString>) -> Self {
        self.href = Some(href.into());
        self
    }

    /// Runs when it is picked, before an [`href`](Self::href) opens.
    #[must_use]
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// Whether picking it with the keyboard or a finger closes the panel (on
    /// by default). A pick with a mouse leaves the panel open.
    #[must_use]
    pub fn close_on_select(mut self, close: bool) -> Self {
        self.close_on_select = close;
        self
    }

    fn drawer(self, window: &mut Window, cx: &mut App) -> AnyElement {
        let look = Look::of(
            Some((Component::TopNavMegaMenuItem, &[("mode", "drawer")])),
            |t| t.color.text_primary,
            window,
            cx,
        );
        let t = look.t.clone();
        let icon = self.icon.map(|icon| {
            icon_box(DRAWER_ICON_BOX, &t)
                .mt(px(t.space.s0_5))
                .text_color(t.color.icon_secondary.hsla())
                .child(icon.draw(window, cx))
        });
        let mut row = DrawerItem {
            id: self.id,
            title: self.title,
            description: self.description,
            icon,
            button: self.href.is_none(),
            href: self.href,
            on_click: self.on_click,
        }
        .draw(&look, window, cx)
        .items_start();
        row.style().refine(&self.style);
        scope(look.scoped, row)
    }
}

impl Styled for TopNavMegaMenuItem {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for TopNavMegaMenuItem {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        if current_scoped::<TopNavMode>(cx) == Some(TopNavMode::Drawer) {
            return self.drawer(window, cx);
        }
        let look = Look::of(
            Some((Component::TopNavMegaMenuItem, &[])),
            |t| t.color.text_primary,
            window,
            cx,
        );
        let t = look.t.clone();
        let is_link = self.href.is_some();
        let acts = is_link || self.on_click.is_some();
        let icon = self.icon.map(|icon| {
            icon_box(ICON_BOX, &t)
                .text_color(t.color.icon_secondary.hsla())
                .child(icon.draw(window, cx))
        });
        let name = item_name(&self.title, self.description.as_ref());
        let text = titled(self.title, self.description, &t);
        if !acts {
            let mut item = panel_row(&look, div().id(self.id))
                .role(Role::Label)
                .aria_label(name)
                .children(icon)
                .child(text);
            item.style().refine(&self.style);
            return scope(look.scoped, item);
        }
        let focus = ControlFocus::new(&(self.id.clone(), "focus").into(), false, window, cx);
        let close = current_scoped::<ClosePanel>(cx).filter(|_| self.close_on_select);
        let href = self.href.clone();
        let run = activate(self.on_click, self.href);
        let mut item = panel_row(&look, mirror::Button::new(self.id))
            .accessibility_label(name)
            .when(is_link, |this| this.role(Role::Link))
            .track_focus(&focus.handle)
            .middle_click_opens(href)
            .on_click(move |event, window, cx| {
                run(event, window, cx);
                if let Some(ClosePanel(close)) = &close
                    && pick_closes(window)
                {
                    close(window, cx);
                }
            })
            .children(icon)
            .child(text)
            .children(look.ring(&focus));
        item.style().refine(&self.style);
        scope(look.scoped, item)
    }
}

/// The box of a panel's item, which shows the pointer even without an
/// action, as Astryx's does.
fn panel_row<E>(look: &Look, row: E) -> E
where
    E: Styled + gpui::StatefulInteractiveElement + gpui::prelude::FluentBuilder,
{
    let t = &look.t;
    let (hover, pressed) = (look.hover.hsla(), look.pressed.hsla());
    look.frame
        .apply(row)
        .relative()
        .flex()
        .flex_row()
        .items_start()
        .justify_start()
        .w_full()
        .gap(px(t.space.s3))
        .p(px(t.space.s3))
        .cursor(CursorStyle::PointingHand)
        .text_color(look.ink.hsla())
        .when_some(look.fill, |this, fill| this.bg(fill.hsla()))
        .hover(move |s| s.bg(hover))
        .active(move |s| s.bg(pressed))
}

/// Something to feature beside a [`TopNavMegaMenu`]'s items, as Astryx's
/// `TopNavMegaMenuFeaturedCard`: an image over a title, a description and a
/// link.
#[derive(IntoElement)]
pub struct TopNavMegaMenuFeaturedCard {
    id: ElementId,
    title: SharedString,
    description: Option<SharedString>,
    image: Option<ImageSource>,
    image_alt: Option<SharedString>,
    link: Option<(SharedString, SharedString)>,
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl TopNavMegaMenuFeaturedCard {
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            description: None,
            image: None,
            image_alt: None,
            link: None,
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// Smaller text below the title.
    #[must_use]
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// An image across the top, cut to fill its box.
    #[must_use]
    pub fn image(mut self, image: impl Into<ImageSource>) -> Self {
        self.image = Some(image.into());
        self
    }

    /// What the image shows, for assistive technology. Without it the image
    /// is decoration.
    #[must_use]
    pub fn image_alt(mut self, alt: impl Into<SharedString>) -> Self {
        self.image_alt = Some(alt.into());
        self
    }

    /// A link below the text that opens `href`.
    #[must_use]
    pub fn link(mut self, label: impl Into<SharedString>, href: impl Into<SharedString>) -> Self {
        self.link = Some((label.into(), href.into()));
        self
    }
}

/// Content of your own below the link.
impl ParentElement for TopNavMegaMenuFeaturedCard {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for TopNavMegaMenuFeaturedCard {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for TopNavMegaMenuFeaturedCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let base = cx.tokens();
        let scoped = scoped_tokens(&base, Component::TopNavMegaMenuFeaturedCard, &[], cx);
        let t = scoped.clone().unwrap_or(base);
        let radius = current_scoped::<FeaturedRadius>(cx).map_or(0.0, |radius| radius.0);
        let image_alt = self.image_alt;
        let image = self.image.map(|image| {
            div()
                .id((self.id.clone(), "image"))
                .flex_none()
                .w_full()
                .h(px(IMAGE_HEIGHT))
                .when_some(image_alt, |this, alt| {
                    this.role(Role::Image).aria_label(alt)
                })
                .child(
                    img(image)
                        .size_full()
                        .rounded_t(px(radius))
                        .object_fit(ObjectFit::Cover),
                )
        });
        let link = self.link.map(|(label, href)| {
            let id = ElementId::from((self.id.clone(), "link"));
            let focus = ControlFocus::new(&(id.clone(), "focus").into(), false, window, cx);
            let close = current_scoped::<ClosePanel>(cx);
            let run = activate(None, Some(href.clone()));
            // Toward the end of the line, which GPUI cannot mirror.
            let arrow = if LayoutDirection::global(cx).is_rtl() {
                "←"
            } else {
                "→"
            };
            mirror::Button::new(id)
                .role(Role::Link)
                .accessibility_label(label.clone())
                .track_focus(&focus.handle)
                .relative()
                .justify_start()
                .type_style(&TypeStyle {
                    weight: t.font.weight.semibold,
                    ..t.text.supporting
                })
                .text_color(t.color.text_accent.hsla())
                .cursor(CursorStyle::PointingHand)
                .middle_click_opens(href)
                .on_click(move |event, window, cx| {
                    run(event, window, cx);
                    if let Some(ClosePanel(close)) = &close
                        && pick_closes(window)
                    {
                        close(window, cx);
                    }
                })
                .child(
                    div()
                        .min_w_0()
                        .child(link_text(&label, arrow, t.font.weight.semibold, cx)),
                )
                .children(focus.ring(&t, t.focus.outline_color, 0.0, 0.0))
        });
        let mut card = div().flex().flex_col().min_w_0().children(image).child(
            div()
                .flex()
                .flex_col()
                .gap(px(t.space.s2))
                .p(px(t.space.s4))
                .child(
                    div()
                        .type_style(&strong_label(&t))
                        .text_color(t.color.text_primary.hsla())
                        .child(wrapped_text(self.title).read(window, cx)),
                )
                .children(self.description.map(|description| {
                    div()
                        .type_style(&t.text.supporting)
                        .text_color(t.color.text_secondary.hsla())
                        .child(wrapped_text(description).read(window, cx))
                }))
                .children(link)
                .children(self.children),
        );
        card.style().refine(&self.style);
        scope(scoped, card)
    }
}

#[cfg(test)]
mod tests {
    use gpui::{point, size};

    use super::*;

    #[test]
    fn menu_builder_sets_each_option() {
        let menu = TopNavMenu::new("products", "Products")
            .item(
                TopNavMenuItem::new("Analytics")
                    .description("Traffic")
                    .icon("A")
                    .href("https://example.com")
                    .on_click(|_, _, _| {})
                    .close_on_select(false),
            )
            .items([TopNavMenuItem::new("Messaging").icon_named("search")])
            .delay(Duration::ZERO)
            .hide_delay(Duration::from_secs(1));
        assert_eq!(menu.label.as_ref(), "Products");
        assert_eq!(menu.items.len(), 2);
        let item = &menu.items[0];
        assert_eq!(item.description.as_deref(), Some("Traffic"));
        assert_eq!(item.href.as_deref(), Some("https://example.com"));
        assert!(matches!(item.icon, Some(NavMenuIcon::Element(_))));
        assert!(item.on_click.is_some() && !item.close_on_select);
        assert!(matches!(menu.items[1].icon, Some(NavMenuIcon::Glyph(_))));
        assert!(menu.items[1].close_on_select);
        assert_eq!(menu.delay, Duration::ZERO);
        assert_eq!(menu.hide_delay, Duration::from_secs(1));
    }

    #[test]
    fn mega_menu_builder_sets_each_option() {
        let menu = TopNavMegaMenu::new("products", "Products")
            .child(TopNavMegaMenuItem::new("analytics", "Analytics"))
            .featured("New")
            .on_open_change(|_, _, _| {});
        assert_eq!((menu.delay, menu.hide_delay), (DELAY, PANEL_HIDE_DELAY));
        assert_eq!(menu.items.len(), 1);
        assert!(menu.featured.is_some() && menu.on_open_change.is_some());

        let item = TopNavMegaMenuItem::new("analytics", "Analytics")
            .description("Traffic")
            .icon("A")
            .href("/analytics")
            .on_click(|_, _, _| {})
            .close_on_select(false);
        assert_eq!(item.title.as_ref(), "Analytics");
        assert_eq!(item.description.as_deref(), Some("Traffic"));
        assert!(item.icon.is_some() && item.href.is_some() && item.on_click.is_some());
        assert!(!item.close_on_select);

        let card = TopNavMegaMenuFeaturedCard::new("new", "New")
            .description("This season")
            .image("https://example.com/new.png")
            .image_alt("A ship")
            .link("Read on", "https://example.com/new")
            .child("More");
        assert_eq!(card.description.as_deref(), Some("This season"));
        assert_eq!(card.image_alt.as_deref(), Some("A ship"));
        assert!(card.image.is_some() && card.link.is_some());
        assert_eq!(card.children.len(), 1);
    }

    #[test]
    fn a_panel_divides_its_width_from_astryx_bases() {
        let widths = |width: f32| {
            let (items, featured, one_row) = divide(px(width), px(24.0));
            (f32::from(items), f32::from(featured), one_row)
        };
        assert_eq!(widths(524.0), (300.0, 200.0, true));
        assert_eq!(widths(554.0), (320.0, 210.0, true));
        assert_eq!(widths(523.0), (523.0, 523.0, false));
    }

    #[test]
    fn a_menu_has_the_room_up_to_the_far_edge() {
        use PopoverAlignment as A;
        let trigger = Bounds::new(point(px(700.0), px(8.0)), size(px(100.0), px(32.0)));
        let room =
            |alignment, rtl| f32::from(room_beside(trigger, alignment, px(1000.0), px(16.0), rtl));
        assert_eq!(room(A::Start, false), 284.0);
        assert_eq!(room(A::End, false), 784.0);
        assert_eq!(room(A::Center, false), 968.0);
        assert_eq!(room(A::Start, true), 784.0);
        assert_eq!(room(A::End, true), 284.0);
    }
}
