//! Astryx's `TabList` and `Tab`: a strip of tabs with an underline under the
//! selected one.

use std::{
    any::type_name,
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
    time::Instant,
};

use asterism_tokens::{Color, TypeStyle};
use gpui::{
    AnyElement, App, Bounds, ClickEvent, ContentMask, Element, ElementId, Entity, FocusHandle,
    Font, FontFeatures, FontStyle, FontWeight, GlobalElementId, InspectorElementId,
    InteractiveElement as _, IntoElement, KeyBinding, KeyDownEvent, LayoutId, MouseButton,
    MouseDownEvent, MouseUpEvent, NoAction, ParentElement as _, Pixels, Refineable as _,
    RenderOnce, Role, ScrollHandle, SharedString, StatefulInteractiveElement as _, StyleRefinement,
    Styled, TextRun, Window,
    accesskit::HasPopup,
    base::{
        DeferredPopover, GlobalState, Popup,
        actions::{Cancel, SelectDown, SelectFirst, SelectLast, SelectUp},
    },
    canvas, fill, linear_color_stop, linear_gradient, point,
    prelude::FluentBuilder as _,
    px, size,
};

use crate::mirror::{self, Div, div};

use super::{
    ElementSize, PopoverAlignment, PopoverPlacement, astryx_values,
    chrome_line::ChromeLine,
    drop_shadows,
    focus::{ControlFocus, hover_group, is_focus_visible},
    icon::{Glyph, current_color_icon, turned},
    keyboard_hint::KeyboardHint,
    one_stop::OWN_ARROWS,
    padding_box,
    popover::{Placed, anchor, place, toward},
    scroll_chain::ContainScroll as _,
    smooth_scroll::{EDGE_TOLERANCE, SmoothScroll, scroll_position},
    tooltip::entrance,
    wrapped_text::wrapped_text,
};
use crate::{
    AsterismStyled as _,
    aria::Aria as _,
    container::{self, AlignsEdges, Container},
    fade::{self, current_backdrop},
    i18n::translate,
    styled::LayerText as _,
    theme::{ActiveTheme as _, ColorExt as _, FontStack, shadows},
};

type ChangeHandler = Rc<dyn Fn(&SharedString, &mut Window, &mut App)>;

/// The selected indicator's thickness, hard-coded in Astryx's `Tab.tsx`.
const INDICATOR_HEIGHT: f32 = 2.0;
/// How far the indicator hangs below its tab without a divider, Astryx's
/// fallback for `--_tab-indicator-bottom` in `Tab.tsx`.
const INDICATOR_DROP: f32 = 1.0;

/// How a [`TabList`] sizes its tabs, as in Astryx.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TabListLayout {
    /// Each tab hugs its label.
    #[default]
    Hug,
    /// The tabs share the list's width equally.
    Fill,
}

astryx_values!(TabListLayout { Hug => "hug", Fill => "fill" });

/// What a [`TabList`] narrower than its tabs does, as in Astryx.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TabListOverflow {
    /// Astryx picks the strategy; today that is always [`Self::Scroll`].
    #[default]
    Auto,
    /// The tabs scroll sideways, with faded edges and arrows that scroll by
    /// a page. The selected tab, and a tab taking focus, scroll into view.
    Scroll,
    /// No overflow handling: the tabs keep their widths and spill out.
    Visible,
}

astryx_values!(TabListOverflow {
    Auto => "auto",
    Scroll => "scroll",
    Visible => "visible",
});

/// Where a [`TabList`]'s first and last tab sit relative to the content
/// line of the container around it (a [`Card`](crate::Card), say), as in
/// Astryx.
///
/// The labels move by a tab's own padding, or by the container's where that
/// is smaller. Outside a container every value places the tabs as
/// [`Self::Padded`] does, and so do the outset ones in a
/// [`TabListLayout::Fill`] list, a [`Toolbar`](crate::Toolbar) or a
/// [`Banner`](crate::Banner)'s end content, which align their own items.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TabListEdge {
    /// Each tab keeps its own padding inside the list.
    #[default]
    Padded,
    /// The first label moves to the content line, and the last one when the
    /// tabs reach the end of the row; their hover and focus paint reaches
    /// into the container's padding. The divider stays on the content line.
    Outset,
    /// As [`Self::Outset`] at the start only, for content after the tabs.
    OutsetStart,
    /// As [`Self::Outset`] at the end only, for content before the tabs.
    OutsetEnd,
    /// The labels move as for [`Self::Outset`], and the list and its divider
    /// reach the container's edges.
    Bleed,
}

astryx_values!(TabListEdge {
    Padded => "padded",
    Outset => "outset",
    OutsetStart => "outsetStart",
    OutsetEnd => "outsetEnd",
    Bleed => "bleed",
});

/// How much of the visible strip an arrow press scrolls, Astryx's
/// `SCROLL_PAGE_RATIO` in `TabList.tsx`.
const SCROLL_PAGE_RATIO: f32 = 0.8;

/// One tab of a [`TabList`]: a value, its label, and optional icons and
/// trailing content.
pub struct Tab {
    value: SharedString,
    label: SharedString,
    label_hidden: bool,
    icon: Option<AnyElement>,
    selected_icon: Option<AnyElement>,
    end_content: Option<AnyElement>,
    disabled: bool,
}

impl Tab {
    /// A tab; `value` is what [`TabList::on_change`] reports, `label` is
    /// shown on the tab and is its accessible name.
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            label_hidden: false,
            icon: None,
            selected_icon: None,
            end_content: None,
            disabled: false,
        }
    }

    /// Drawn before the label in a box of the list's icon size (14, 16 or
    /// 18 pixels for `sm`, `md`, `lg`), centered.
    #[must_use]
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }

    /// Drawn instead of [`Tab::icon`] while the tab is selected.
    #[must_use]
    pub fn selected_icon(mut self, icon: impl IntoElement) -> Self {
        self.selected_icon = Some(icon.into_any_element());
        self
    }

    /// Drawn after the label, such as a [`Badge`](crate::Badge) count.
    #[must_use]
    pub fn end_content(mut self, content: impl IntoElement) -> Self {
        self.end_content = Some(content.into_any_element());
        self
    }

    /// Draw only the icon and end content; the label stays the accessible
    /// name.
    #[must_use]
    pub fn label_hidden(mut self, hidden: bool) -> Self {
        self.label_hidden = hidden;
        self
    }

    /// A disabled tab cannot be picked, takes no keyboard focus and shows
    /// no hover; it looks like an unselected tab, as in Astryx.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// One option of a [`TabMenu`].
pub struct TabMenuOption {
    value: SharedString,
    label: SharedString,
    icon: Option<AnyElement>,
    glyph: Option<Glyph>,
}

impl TabMenuOption {
    /// An option; `value` is what [`TabList::on_change`] reports when it is
    /// picked, `label` shows in the menu, and on the menu's trigger while
    /// the option is selected.
    pub fn new(value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            icon: None,
            glyph: None,
        }
    }

    /// Drawn before the label in a 1rem box, in the secondary icon color.
    #[must_use]
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self.glyph = None;
        self
    }

    #[doc(hidden)]
    #[must_use]
    pub fn icon_named(mut self, name: &str) -> Self {
        self.glyph = Glyph::by_name(name);
        self.icon = None;
        self
    }
}

/// Astryx's `TabMenu`: a trigger among a [`TabList`]'s tabs that opens a
/// menu of more of them, for a curated group of extra options rather than a
/// strip that scrolls.
///
/// The trigger shows the menu's label, or the selected option's label in
/// the selected tab's weight and color, with the underline, while one of its
/// options is selected. It is one of the list's stops: the arrow keys reach
/// it, and a click, Enter or Space opens the menu with focus on its first
/// option. In the menu the arrow keys, Home and End move between options,
/// Enter, Space or a click picks one (reported through
/// [`TabList::on_change`], as a tab's value), and Escape, Tab or a click
/// outside close it; focus then goes back to the trigger.
pub struct TabMenu {
    label: SharedString,
    options: Vec<TabMenuOption>,
}

impl TabMenu {
    /// A menu; `label` is the trigger's text while none of its options is
    /// selected, the menu's heading and its accessible name.
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            options: Vec::new(),
        }
    }

    #[must_use]
    pub fn option(mut self, option: TabMenuOption) -> Self {
        self.options.push(option);
        self
    }

    #[must_use]
    pub fn options(mut self, options: impl IntoIterator<Item = TabMenuOption>) -> Self {
        self.options.extend(options);
        self
    }

    fn selected(&self, value: Option<&SharedString>) -> Option<&TabMenuOption> {
        value.and_then(|value| self.options.iter().find(|option| &option.value == value))
    }
}

/// A stop of a [`TabList`], in order.
enum Entry {
    Tab(Tab),
    Menu(TabMenu),
}

impl Entry {
    /// Whether the entry holds the selection when `value` is selected: its
    /// tab, or a menu with that option.
    fn holds(&self, value: &SharedString) -> bool {
        match self {
            Entry::Tab(tab) => &tab.value == value,
            Entry::Menu(menu) => menu.options.iter().any(|option| &option.value == value),
        }
    }

    fn disabled(&self) -> bool {
        matches!(self, Entry::Tab(tab) if tab.disabled)
    }

    /// The label the entry shows, if any.
    fn text(&self, value: Option<&SharedString>) -> Option<SharedString> {
        match self {
            Entry::Tab(tab) => {
                (!tab.label_hidden && !tab.label.is_empty()).then(|| tab.label.clone())
            }
            Entry::Menu(menu) => Some(
                menu.selected(value)
                    .map_or_else(|| menu.label.clone(), |option| option.label.clone()),
            ),
        }
    }
}
/// An Astryx tab list: a row of tabs, one selected and underlined, for
/// switching between views. It is one Tab stop; the arrow keys, Home and End
/// move between its tabs, and Enter or Space picks the focused one.
///
/// Controlled: `on_change` reports the value of the tab picked; store it and
/// pass it back through [`TabList::value`] on the next render. The underline
/// and label color then fade to the new tab over the theme's fast duration.
///
/// ```no_run
/// # use gpui_asterism::*;
/// TabList::new("sections")
///     .value("home")
///     .tab(Tab::new("home", "Home"))
///     .tab(Tab::new("settings", "Settings"))
///     .on_change(|value, _, _| println!("{value}"));
/// ```
#[derive(IntoElement)]
pub struct TabList {
    id: ElementId,
    label: Option<SharedString>,
    value: Option<SharedString>,
    entries: Vec<Entry>,
    size: Option<ElementSize>,
    layout: TabListLayout,
    divider: bool,
    overflow: TabListOverflow,
    edge: Option<TabListEdge>,
    full_bleed: bool,
    on_change: Option<ChangeHandler>,
    style: StyleRefinement,
}

impl TabList {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: None,
            value: None,
            entries: Vec::new(),
            size: None,
            layout: TabListLayout::default(),
            divider: false,
            overflow: TabListOverflow::default(),
            edge: None,
            full_bleed: false,
            on_change: None,
            style: StyleRefinement::default(),
        }
    }

    /// Names the list for assistive technology; Astryx's
    /// `@astryx.tabList.label`, "Tabs", by default (see [`crate::i18n`]).
    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// The selected tab's or menu option's value. With none, or a value no
    /// tab or option has, nothing is selected.
    #[must_use]
    pub fn value(mut self, value: impl Into<SharedString>) -> Self {
        self.value = Some(value.into());
        self
    }

    #[must_use]
    pub fn tab(mut self, tab: Tab) -> Self {
        self.entries.push(Entry::Tab(tab));
        self
    }

    #[must_use]
    pub fn tabs(mut self, tabs: impl IntoIterator<Item = Tab>) -> Self {
        self.entries.extend(tabs.into_iter().map(Entry::Tab));
        self
    }

    /// A [`TabMenu`] after the tabs and menus added so far.
    #[must_use]
    pub fn menu(mut self, menu: TabMenu) -> Self {
        self.entries.push(Entry::Menu(menu));
        self
    }

    /// The tabs' height: the theme's element size.
    #[must_use]
    pub fn size(mut self, size: ElementSize) -> Self {
        self.size = Some(size);
        self
    }

    #[must_use]
    pub fn layout(mut self, layout: TabListLayout) -> Self {
        self.layout = layout;
        self
    }

    /// Draw a border under the list, with the indicator sitting on it.
    #[must_use]
    pub fn divider(mut self, divider: bool) -> Self {
        self.divider = divider;
        self
    }

    /// What happens when the tabs are wider than the list; they scroll by
    /// default.
    #[must_use]
    pub fn overflow(mut self, overflow: TabListOverflow) -> Self {
        self.overflow = overflow;
        self
    }

    /// Where the first and last tab sit relative to the content line of the
    /// container around the list; [`TabListEdge::Padded`] by default.
    #[must_use]
    pub fn edge(mut self, edge: TabListEdge) -> Self {
        self.edge = Some(edge);
        self
    }

    /// Astryx's deprecated spelling of [`TabListEdge::Bleed`]; an
    /// [`edge`](Self::edge) set too wins.
    #[deprecated(note = "use `edge(TabListEdge::Bleed)`")]
    #[must_use]
    pub fn full_bleed(mut self, full_bleed: bool) -> Self {
        self.full_bleed = full_bleed;
        self
    }

    /// Called with the value of the tab picked, by reference so
    /// `cx.listener` fits. As in Astryx, picking the selected tab calls it
    /// too.
    #[must_use]
    pub fn on_change(
        mut self,
        handler: impl Fn(&SharedString, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }
}

impl Styled for TabList {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// What a list keeps across frames to fade its selection.
#[derive(Default)]
struct SelectionFade {
    /// The value it last drew selected, once it has drawn.
    shown: Option<Option<SharedString>>,
    fade: Option<Fade>,
}

struct Fade {
    /// The value selected before, whose underline fades out.
    previous: Option<SharedString>,
    started: Instant,
}

/// What a scrolling list keeps across frames.
struct StripScroll {
    handle: ScrollHandle,
    /// The selected value it last scrolled into view, once it has drawn.
    revealed: Option<Option<SharedString>>,
    /// The stop that had focus when it last drew; a stop taking focus is
    /// scrolled into view.
    focused: Option<ElementId>,
    /// The strip's width when it last drew: a list that narrows scrolls its
    /// selected tab back into view.
    width: Option<Pixels>,
    /// How far the strip scrolls, as Chrome rounds it.
    furthest: f32,
    glide: Option<SmoothScroll>,
}

impl RenderOnce for TabList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let label = self
            .label
            .unwrap_or_else(|| translate(cx, "@astryx.tabList.label", &[]));
        let backdrop = current_backdrop(cx);
        let edge = self.edge.unwrap_or(if self.full_bleed {
            TabListEdge::Bleed
        } else {
            TabListEdge::Padded
        });
        let bleeds = edge == TabListEdge::Bleed;
        let around = container::current(cx).unwrap_or_default();
        let reach = if bleeds { around } else { Container::default() };
        // Astryx's `--_tab-reach-*`: how far the strip reaches past the
        // list, by a tab's own padding or the container's if smaller.
        let outsets = self.layout != TabListLayout::Fill
            && !container::current_scoped::<AlignsEdges>(cx)
                .unwrap_or_default()
                .0;
        let outset = |applies: bool, padding: f32| {
            if outsets && applies {
                padding.min(cx.tokens().space.s3).max(0.0)
            } else {
                0.0
            }
        };
        let [_, around_end, _, around_start] = around.padding;
        let outset_start = outset(
            matches!(edge, TabListEdge::Outset | TabListEdge::OutsetStart),
            around_start,
        );
        let outset_end = outset(
            matches!(edge, TabListEdge::Outset | TabListEdge::OutsetEnd),
            around_end,
        );
        let icons = cx.theme().astryx().icons;
        let t = cx.tokens();
        let font = cx.theme().body_font().clone();
        let c = &t.color;
        let size = self.size.or_else(|| container::current_size(cx));
        let (element, icon_size) = match size.unwrap_or_default() {
            ElementSize::Sm => (t.size.element_sm, 14.0),
            ElementSize::Md => (t.size.element_md, 16.0),
            ElementSize::Lg => (t.size.element_lg, 18.0),
        };
        let radius = t.radius.element;
        let label_style = t.text.label;
        // A divider reserves a gap under the tabs; the indicator drops
        // through it onto the border, as Astryx's `--_tab-indicator-bottom`.
        let drop = if self.divider {
            t.space.s1 + t.size.border_width
        } else {
            INDICATOR_DROP
        };

        // Astryx fades the underline (its opacity and color together) and
        // the label color over the fast duration, under reduced motion too.
        let fade_id = ElementId::Name(format!("{}-fade", self.id).into());
        let fade = window.use_keyed_state(fade_id, cx, |_, _| SelectionFade::default());
        let now = cx.background_executor().now();
        let duration = t.motion.duration.fast.as_secs_f32();
        let ease = t.motion.ease.standard;
        let value = self.value.clone();
        let fading = fade.update(cx, |f, _| {
            if f.shown.as_ref() != Some(&value) {
                let old = f.shown.replace(value.clone());
                f.fade = old.map(|previous| Fade {
                    previous,
                    started: now,
                });
            }
            let progress = f.fade.as_ref().map(|fade| {
                if duration > 0.0 {
                    ((now - fade.started).as_secs_f32() / duration).min(1.0)
                } else {
                    1.0
                }
            });
            if progress.is_some_and(|p| p >= 1.0) {
                f.fade = None;
            }
            f.fade
                .as_ref()
                .zip(progress)
                .map(|(fade, p)| (fade.previous.clone(), ease.ease(p)))
        });
        if fading.is_some() {
            window.request_animation_frame();
        }

        let entries = self.entries;
        let ids: Vec<ElementId> = entries
            .iter()
            .enumerate()
            .map(|(i, entry)| match entry {
                Entry::Tab(tab) => ElementId::Name(format!("{}-{}", self.id, tab.value).into()),
                Entry::Menu(_) => ElementId::Name(format!("{}-menu-{i}", self.id).into()),
            })
            .collect();
        let handles: Vec<FocusHandle> = ids
            .iter()
            .map(|id| tab_focus(&self.id, id, window, cx))
            .collect();
        let held = self
            .value
            .as_ref()
            .and_then(|value| entries.iter().position(|entry| entry.holds(value)));
        // Astryx scrolls a selected tab into view, not a menu holding the
        // selection (`TabList.tsx` reveals `[data-tab-value]` stops).
        let selected = held.filter(|&i| matches!(entries[i], Entry::Tab(_)));
        let focused = handles.iter().position(|handle| handle.is_focused(window));
        let hint = KeyboardHint::new(
            &self.id,
            true,
            focused.is_some(),
            focused.is_some_and(|i| is_focus_visible(&handles[i], window)),
            window,
            cx,
        );

        // A scrolling strip clips at its padding box, and the indicator
        // paints below a tab. As in Astryx, the strip pads by that much and
        // takes the padding back with a negative margin, so the tabs stay
        // put. A tab's focus ring draws inside the tab, so it needs no room.
        let scrolls = self.overflow != TabListOverflow::Visible;
        let end_bleed = drop;
        // A full-bleed strip pads back in by what the container's padding
        // exceeds a tab's own, so the end labels stay on its content edge.
        let [_, reach_end, _, reach_start] = reach.padding;
        let pad_start = (reach_start - t.space.s3).max(0.0);
        let pad_end = (reach_end - t.space.s3).max(0.0);
        let strip = scrolls.then(|| {
            let id = ElementId::Name(format!("{}-strip", self.id).into());
            let state = window.use_keyed_state(id, cx, |_, _| StripScroll {
                handle: ScrollHandle::new(),
                revealed: None,
                focused: None,
                width: None,
                furthest: 0.0,
                glide: None,
            });
            let focused_id = focused.map(|i| ids[i].clone());
            let value = self.value.clone();
            let (reveal, gliding) = state.update(cx, |s, _| {
                let mut reveal = None;
                if s.focused != focused_id {
                    s.focused = focused_id;
                    reveal = focused;
                }
                if s.revealed.as_ref() != Some(&value) {
                    s.revealed = Some(value);
                    reveal = selected.or(reveal);
                }
                let gliding = s.glide.is_some_and(|glide| {
                    let (scrolled, arrived) = glide.at(now);
                    s.handle
                        .set_offset(point(px(-scrolled), s.handle.offset().y));
                    if arrived {
                        s.glide = None;
                    }
                    !arrived
                });
                (reveal, gliding)
            });
            if gliding {
                window.request_animation_frame();
            }
            (state, reveal)
        });
        let slots: Slots = Rc::new(RefCell::new(vec![None; entries.len()]));
        let edges = Rc::new(Cell::new([false; 2]));

        let texts: Vec<Option<SharedString>> = entries
            .iter()
            .map(|entry| entry.text(self.value.as_ref()))
            .collect();
        let cells: Vec<Option<f32>> = texts
            .iter()
            .map(|text| {
                text.as_ref().map(|text| {
                    let width_at = |w| advance(text, &font, label_style, w, window);
                    let width =
                        width_at(t.font.weight.normal).max(width_at(t.font.weight.semibold));
                    // Chrome sizes inline content in layout units (1/64px),
                    // rounding a text's advance up to one.
                    (width * 64.0 - 1e-3).ceil() / 64.0
                })
            })
            .collect(); // Chrome lays each label out at its exact advance and snaps edges to
        // device pixels where they fall along the row. A label cell here
        // takes the width between its edges so snapped, so the rounding does
        // not add up along the row, unless the tabs fill the list and are
        // placed by their share of it. `snapping` is how far each tab's
        // edges then sit past Chrome's.
        let fill = self.layout == TabListLayout::Fill;
        let scale = window.scale_factor();
        let (mut along, mut laid) = (0.0, 0.0);
        let (cells, snapping): (Vec<Option<(f32, f32, f32)>>, Vec<[f32; 2]>) = cells
            .into_iter()
            .map(|cell| {
                let (start, laid_start) = (along, laid);
                along += cell.unwrap_or(0.0);
                let shift = if fill { 0.0 } else { laid_start - start };
                let cell = cell.map(|cell| {
                    let width = if fill {
                        device_pixels(cell, scale)
                    } else {
                        // Chrome snaps an edge on a half device pixel forward.
                        let snap = |edge: f32| (edge * scale).round() / scale;
                        snap(along) - snap(start)
                    };
                    (cell, width, shift)
                });
                laid += cell.map_or(0.0, |(_, width, _)| width);
                (cell, [laid_start - start, laid - along])
            })
            .unzip();

        let count = entries.len();
        let tabs: Vec<AnyElement> = entries
            .into_iter()
            .zip(ids.into_iter().zip(handles))
            .zip(cells.into_iter().zip(texts))
            .enumerate()
            .map(|(i, ((entry, (id, handle)), (cell, text)))| {
                let is_selected = held == Some(i);
                // How selected the entry looks, 0 to 1, while the fade runs.
                let shown = match &fading {
                    // A menu moving between its own options stays selected.
                    Some((Some(previous), _)) if is_selected && entry.holds(previous) => 1.0,
                    Some((_, p)) if is_selected => *p,
                    Some((Some(previous), p)) if entry.holds(previous) => 1.0 - p,
                    _ => f32::from(u8::from(is_selected)),
                };
                let focus = ControlFocus {
                    visible: !entry.disabled() && is_focus_visible(&handle, window),
                    handle,
                };
                let weight = if is_selected {
                    t.font.weight.semibold
                } else {
                    t.font.weight.normal
                };
                let label = cell
                    .zip(text.clone())
                    .map(|((cell, snapped, shift), text)| {
                        // Astryx sizes the label by a hidden semibold copy, so
                        // selecting a tab does not change its width, and centers
                        // the text in it. The cell takes the wider weight's exact
                        // advance; the text is offset by exact advances too, as
                        // GPUI rounds a text element's width up to a pixel.
                        let shown = advance(&text, &font, label_style, weight, window);
                        div()
                            .w(px(snapped))
                            .pl(px(((cell - shown) / 2.0 - shift).max(0.0)))
                            .child(wrapped_text(text))
                    });
                let measure_hint = (focused == Some(i)).then(|| hint.measure().into_any_element());
                let element = match entry {
                    Entry::Tab(tab) => {
                        let on_change = self.on_change.clone();
                        let group = hover_group("tab", &id);
                        let icon = if is_selected {
                            tab.selected_icon.or(tab.icon)
                        } else {
                            tab.icon
                        };
                        let value = tab.value;
                        mirror::Tab::new(id.clone())
                            .selected(is_selected)
                            .disabled(tab.disabled)
                            .accessibility_label(tab.label)
                            .set_position(i + 1, count)
                            .relative()
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap(px(t.space.s1))
                            .px(px(t.space.s3))
                            .min_h(px(element))
                            .rounded(px(radius))
                            .whitespace_nowrap()
                            .type_style(&TypeStyle {
                                weight,
                                ..label_style
                            })
                            .text_color(c.text_secondary.mix(c.text_primary, shown).hsla())
                            .map(|this| {
                                if fill {
                                    this.flex_1()
                                } else {
                                    this.flex_shrink_0()
                                }
                            })
                            .when(!tab.disabled, |this| {
                                this.group(group.clone()).cursor_pointer()
                            })
                            .when_some(on_change, |this, on_change| {
                                this.on_click(move |_, window, cx| on_change(&value, window, cx))
                            })
                            .when_some(icon, |this, icon| {
                                this.child(
                                    div()
                                        .flex()
                                        .flex_none()
                                        .items_center()
                                        .justify_center()
                                        .size(px(icon_size))
                                        .child(icon),
                                )
                            })
                            .children(label)
                            .when_some(tab.end_content, |this, end| {
                                this.child(div().flex().flex_none().items_center().child(end))
                            })
                            // The hover and pressed overlays sit over the label,
                            // as Astryx's positioned layer paints over it.
                            .when(!tab.disabled, |this| {
                                let (hover, pressed) = (c.overlay_hover, c.overlay_pressed);
                                this.child(
                                    div()
                                        .id(ElementId::Name(format!("{id}-overlay").into()))
                                        .absolute()
                                        .inset_0()
                                        .rounded(px(radius))
                                        .group_hover(group.clone(), move |s| s.bg(hover.hsla()))
                                        .group_active(group, move |s| s.bg(pressed.hsla())),
                                )
                            })
                            .when(shown > 0.0, |this| {
                                this.child(indicator(
                                    c.accent,
                                    shown,
                                    drop,
                                    t.space.s3,
                                    t.radius.full,
                                ))
                            })
                            .children(focus.ring_at(
                                &t,
                                t.focus.outline_color,
                                radius,
                                tab_ring_offset(&t),
                            ))
                            .children(measure_hint)
                            .into_any_element()
                    }
                    Entry::Menu(menu) => menu_trigger(
                        MenuTrigger {
                            id,
                            name: text.unwrap_or_default(),
                            menu,
                            focus,
                            label,
                            value: self.value.clone(),
                            on_change: self.on_change.clone(),
                            selected: is_selected,
                            shown,
                            weight,
                            position: (i + 1, count),
                            element,
                            drop,
                            hint: measure_hint,
                        },
                        window,
                        cx,
                    ),
                };
                if scrolls {
                    Measured {
                        child: element,
                        slots: slots.clone(),
                        index: i,
                    }
                    .into_any_element()
                } else {
                    element
                }
            })
            .collect();
        let tab_strip = mirror::Tabs::new(self.id.clone())
            .aria_label(label)
            .key_context(OWN_ARROWS)
            .capture_key_down(hint.on_key_down())
            .flex()
            .items_stretch()
            .self_start()
            .gap(px(t.space.s0_5))
            .flex_grow(1.0)
            .flex_shrink(1.0)
            .min_w_0()
            .pl(px(pad_start))
            .pr(px(pad_end))
            .ml(px(-outset_start))
            .mr(px(-outset_end))
            .when_some(strip.as_ref(), |this, (state, _)| {
                this.overflow_x_scroll()
                    .track_scroll(&state.read(cx).handle)
                    .contain_scroll(&state.read(cx).handle)
                    .pb(px(end_bleed))
                    .mb(px(-end_bleed))
            })
            .children(tabs);
        let tab_strip = match &strip {
            Some((state, reveal)) => Strip {
                child: tab_strip.into_any_element(),
                state: state.clone(),
                slots,
                reveal: *reveal,
                selected,
                inset: t.space.s8,
                end_padding: pad_end,
                snapping,
                edges: edges.clone(),
            }
            .into_any_element(),
            None => tab_strip.into_any_element(),
        };

        // Astryx masks the strip's faded edges; GPUI has no masks, so the
        // edges are painted over in what is behind the list, and the
        // divider's color where the strip crosses the divider.
        let wrapper_pb = if self.divider { drop } else { 0.0 };
        let fades = strip.as_ref().map(|_| {
            let geometry = EdgeFade {
                width: t.space.s8,
                below: end_bleed - wrapper_pb,
                divider: self
                    .divider
                    .then(|| (t.size.border_width, c.border.over(backdrop))),
                backdrop,
            };
            [Side::Start, Side::End].map(|side| Shown {
                child: geometry.element(
                    side,
                    match side {
                        Side::Start => outset_start,
                        Side::End => outset_end,
                    },
                ),
                edges: edges.clone(),
                side,
            })
        });
        let arrows = strip.as_ref().map(|(state, _)| {
            [Side::Start, Side::End].map(|side| {
                let state = state.clone();
                let (name, glyph, direction) = match side {
                    Side::Start => ("start", Glyph::ChevronLeft, -1.0),
                    Side::End => ("end", Glyph::ChevronRight, 1.0),
                };
                let text_primary = c.text_primary.hsla();
                Shown {
                    // Astryx hides the arrows from assistive technology and
                    // keeps them out of the tab order: the arrow keys reach
                    // every tab and scroll it into view.
                    child: div()
                        .id(ElementId::Name(format!("{}-scroll-{name}", self.id).into()))
                        .absolute()
                        .top_0()
                        .map(|this| match side {
                            Side::Start => this.left(px(-outset_start)),
                            Side::End => this.right(px(-outset_end)),
                        })
                        .size(px(element))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(t.radius.full))
                        .bg(c.background_popover.hsla())
                        .shadow(shadows(t.shadow.low))
                        .text_color(c.text_secondary.hsla())
                        .hover(move |s| s.text_color(text_primary))
                        .cursor_pointer()
                        .block_mouse_except_scroll()
                        .child(current_color_icon(
                            glyph.directional().of(icons),
                            f32::from(window.rem_size()),
                            0.0,
                        ))
                        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                        .on_click(move |_, window, cx| {
                            scroll_by_page(&state, direction, window, cx)
                        })
                        .into_any_element(),
                    edges: edges.clone(),
                    side,
                }
            })
        });

        let style = self.style;
        // A container clips what reaches into its padding inside its border
        // (CSS `overflow: clip`): a full-bleed list draws out to the
        // container's edges, and shows inside its border.
        let clip = if bleeds { reach.border_width } else { 0.0 };
        let list = div()
            .relative()
            .flex()
            .items_stretch()
            .min_w_0()
            .font_stack(&font)
            .map(|this| {
                if bleeds {
                    // Out through the container's inline padding; Astryx
                    // lifts the list's 100% width cap for it.
                    this.ml(px(-reach_start)).mr(px(-reach_end))
                } else {
                    this.max_w_full().when(fill, |this| this.w_full())
                }
            })
            // CSS paints a box's border under its content and GPUI over it,
            // so the divider is a layer of its own under the tabs, where the
            // selected tab's indicator covers it. The padding makes room for
            // the gap above the border and the border itself.
            .when(self.divider, |this| {
                this.pb(px(drop)).child(
                    div()
                        .absolute()
                        .inset_0()
                        .border_b(px(t.size.border_width))
                        .border_color(c.border.hsla()),
                )
            })
            .child(tab_strip)
            .children(fades.into_iter().flatten())
            .children(arrows.into_iter().flatten())
            .children(hint.element(gpui::Axis::Horizontal, window, cx))
            .map(|mut this| {
                this.style().refine(&style);
                this
            });
        if clip > 0.0 {
            div()
                .flex()
                .flex_col()
                .ml(px(clip - reach_start))
                .mr(px(clip - reach_end))
                .overflow_x_hidden()
                .child(list.ml(px(-clip)).mr(px(-clip)))
                .into_any_element()
        } else {
            list.into_any_element()
        }
    }
}

/// The key context of an open [`TabMenu`]'s options.
const MENU_CONTEXT: &str = "TabMenu";

pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("up", SelectUp, Some(MENU_CONTEXT)),
        KeyBinding::new("down", SelectDown, Some(MENU_CONTEXT)),
        KeyBinding::new("home", SelectFirst, Some(MENU_CONTEXT)),
        KeyBinding::new("end", SelectLast, Some(MENU_CONTEXT)),
        KeyBinding::new("escape", Cancel, Some(MENU_CONTEXT)),
        // Tab closes the menu (APG menu button): it reaches the key handler.
        KeyBinding::new("tab", NoAction, Some(MENU_CONTEXT)),
        KeyBinding::new("shift-tab", NoAction, Some(MENU_CONTEXT)),
    ]);
}

/// What a [`TabMenu`] keeps across frames.
#[derive(Default)]
struct MenuOpen {
    open: bool,
    /// Whether the first option takes focus once the menu renders.
    focus_first: bool,
    /// Registers the menu as a popup opened from inside any popover the list
    /// sits in, so a press in it is not a press outside that popover.
    layer: Option<DeferredPopover>,
    press: Rc<MenuPress>,
}

/// The press held in an open menu, which picks the option it is let go on
/// (Astryx's `useMenuPress`).
#[derive(Default)]
struct MenuPress {
    held: Cell<bool>,
    /// The option it began on.
    began: Cell<Option<usize>>,
}

fn set_open(state: &Entity<MenuOpen>, open: bool, window: &mut Window, cx: &mut App) {
    state.update(cx, |menu, cx| {
        menu.open = open;
        menu.focus_first = open;
        menu.layer = open.then(|| GlobalState::register_deferred_popover(cx));
    });
    window.refresh();
}

/// Closes the menu and gives focus back to its trigger, however it closes
/// (Astryx's `onHide`).
fn close_menu(state: &Entity<MenuOpen>, trigger: &FocusHandle, window: &mut Window, cx: &mut App) {
    set_open(state, false, window, cx);
    window.focus(trigger, cx);
}

/// What a [`TabMenu`]'s trigger is drawn from.
struct MenuTrigger {
    id: ElementId,
    /// Its accessible name: the label it shows.
    name: SharedString,
    menu: TabMenu,
    focus: ControlFocus,
    label: Option<Div>,
    /// The list's selected value.
    value: Option<SharedString>,
    on_change: Option<ChangeHandler>,
    selected: bool,
    /// How selected it looks, 0 to 1, while the list's fade runs.
    shown: f32,
    weight: f32,
    position: (usize, usize),
    element: f32,
    drop: f32,
    hint: Option<AnyElement>,
}

/// A [`TabMenu`]'s trigger (`TabMenu.tsx`), with its menu below it while
/// open. Unlike a tab it shows no pressed overlay, its underline is in the
/// primary icon color, and under reduced motion only that underline fades:
/// the label's color changes at once.
fn menu_trigger(parts: MenuTrigger, window: &mut Window, cx: &mut App) -> AnyElement {
    let MenuTrigger {
        id,
        name,
        menu,
        focus,
        label,
        value,
        on_change,
        selected,
        shown,
        weight,
        position,
        element,
        drop,
        hint,
    } = parts;
    let layer = ElementId::NamedChild(Arc::new(id.clone()), "layer".into());
    let state = window.use_keyed_state(layer.clone(), cx, |_, _| MenuOpen::default());
    let open = state.read(cx).open;
    // Astryx renders the menu without an `offset`: flush with the trigger.
    let gap = 0.0;
    let placed = place(
        &layer,
        PopoverPlacement::Below,
        PopoverAlignment::Start,
        gap,
        window,
        cx,
    );
    if !open {
        entrance(layer.clone(), false, gap, window, cx);
    }
    let trigger_focus = focus.handle.clone();
    let content = open.then(|| {
        dropdown(
            Dropdown {
                id: layer.clone(),
                menu,
                value,
                on_change,
                state: state.clone(),
                trigger: trigger_focus,
                placed: placed.clone(),
                gap,
            },
            window,
            cx,
        )
    });

    let turn = turned(
        (id.clone(), "chevron"),
        if open { 180.0 } else { 0.0 },
        window,
        cx,
    );
    let reduce_motion = cx.reduce_motion();
    let icons = &cx.theme().astryx().icons;
    let t = cx.tokens();
    let c = &t.color;
    let radius = t.radius.element;
    let rem = f32::from(window.rem_size());
    let label_type = TypeStyle {
        weight,
        ..t.text.label
    };
    let chevron_drop = (ChromeLine::inherited(&label_type, window).baseline - rem).max(0.0);
    let group = hover_group("tab", &id);
    let hover = c.overlay_hover;
    let colored = if reduce_motion {
        f32::from(u8::from(selected))
    } else {
        shown
    };
    // The popup sits inside the tab, over it, rather than around it: the
    // tab's focus handle stays keyed where `tab_focus` finds it.
    let popup = Popup::new(
        layer,
        div()
            .relative()
            .size_full()
            .child(placed.measure_trigger(open)),
    )
    .anchor(anchor(PopoverPlacement::Below, PopoverAlignment::Start))
    .offset(px(gap))
    .absolute()
    .inset_0()
    .when_some(placed.boundary, Popup::boundary)
    .when_some(content, Popup::content);
    mirror::Tab::new(id.clone())
        .selected(selected)
        .accessibility_label(name)
        .set_position(position.0, position.1)
        .aria_expanded(open)
        .aria(|node| node.set_has_popup(HasPopup::Menu))
        .relative()
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .gap(px(t.space.s1))
        .px(px(t.space.s3))
        .min_h(px(element))
        .rounded(px(radius))
        .whitespace_nowrap()
        .type_style(&label_type)
        .text_color(c.text_secondary.mix(c.text_primary, colored).hsla())
        .group(group.clone())
        .cursor_pointer()
        .on_click(move |_: &ClickEvent, window, cx| {
            let open = state.read(cx).open;
            set_open(&state, !open, window, cx);
        })
        .children(label)
        .child(
            // The icon is inline in Astryx: centered across its box as a
            // button centers its inline content, and standing on the line's
            // baseline, or at the box's top where that is too high for it.
            div()
                .flex()
                .flex_none()
                .justify_center()
                .size(px(t.space.s4))
                .pt(px(chevron_drop))
                .child(current_color_icon(Glyph::ChevronDown.of(icons), rem, turn)),
        )
        .child(
            div()
                .id(ElementId::Name(format!("{id}-overlay").into()))
                .absolute()
                .inset_0()
                .rounded(px(radius))
                .group_hover(group, move |s| s.bg(hover.hsla())),
        )
        .when(shown > 0.0, |this| {
            this.child(indicator(
                c.icon_primary,
                shown,
                drop,
                t.space.s3,
                t.radius.full,
            ))
        })
        .children(focus.ring_at(&t, t.focus.outline_color, radius, tab_ring_offset(&t)))
        .children(hint)
        .child(popup)
        .into_any_element()
}

/// What an open [`TabMenu`]'s menu is drawn from.
struct Dropdown {
    id: ElementId,
    menu: TabMenu,
    value: Option<SharedString>,
    on_change: Option<ChangeHandler>,
    state: Entity<MenuOpen>,
    trigger: FocusHandle,
    placed: Placed,
    gap: f32,
}

/// An open [`TabMenu`]'s menu: a popover surface below the trigger with the
/// menu's label as a heading over its options.
fn dropdown(parts: Dropdown, window: &mut Window, cx: &mut App) -> AnyElement {
    let Dropdown {
        id,
        menu,
        value,
        on_change,
        state,
        trigger,
        placed,
        gap,
    } = parts;
    let named = |name: String| ElementId::NamedChild(Arc::new(id.clone()), name.into());
    let keyed = |id: ElementId, window: &mut Window, cx: &mut App| {
        window
            .use_keyed_state(id, cx, |_, cx| cx.focus_handle().tab_stop(false))
            .read(cx)
            .clone()
    };
    let list_focus = keyed(named("list".into()), window, cx);
    let options: Rc<Vec<FocusHandle>> = Rc::new(
        (0..menu.options.len())
            .map(|k| keyed(named(format!("option-{k}")), window, cx))
            .collect(),
    );
    if state.read(cx).focus_first {
        state.update(cx, |menu, _| menu.focus_first = false);
        let first = options.first().unwrap_or(&list_focus).clone();
        window.defer(cx, move |window, cx| window.focus(&first, cx));
    }
    let close: Rc<dyn Fn(&mut Window, &mut App)> = {
        let state = state.clone();
        Rc::new(move |window, cx| close_menu(&state, &trigger, window, cx))
    };
    // Astryx's `useListFocus`: the arrows wrap, Home and End go to the ends.
    let go = |pick: fn(Option<usize>, usize) -> usize| {
        let options = options.clone();
        move |window: &mut Window, cx: &mut App| {
            let count = options.len();
            if count > 0 {
                let current = options.iter().position(|focus| focus.is_focused(window));
                window.focus(&options[pick(current, count)], cx);
            }
        }
    };
    let next = go(|current, count| current.map_or(0, |i| (i + 1) % count));
    let previous = go(|current, count| current.map_or(count - 1, |i| (i + count - 1) % count));
    let first = go(|_, _| 0);
    let last = go(|_, count| count - 1);
    let (escape, tab) = (close.clone(), close.clone());
    // A press on the trigger toggles the menu itself.
    let press_out = {
        let (close, placed) = (close.clone(), placed.clone());
        move |event: &MouseDownEvent, window: &mut Window, cx: &mut App| {
            if !placed.over_trigger(event.position, cx) {
                close(window, cx);
            }
        }
    };
    let press = state.read(cx).press.clone();
    let let_go_out = {
        let (close, placed, press) = (close.clone(), placed.clone(), press.clone());
        move |event: &MouseUpEvent, window: &mut Window, cx: &mut App| {
            if press.held.take() && !placed.over_trigger(event.position, cx) {
                close(window, cx);
            }
        }
    };

    let entering = entrance(id.clone(), true, gap, window, cx);
    let toward = toward(placed.side, cx);
    let font = cx.theme().body_font().clone();
    let icons = &cx.theme().astryx().icons;
    let t = cx.tokens();
    let c = &t.color;
    let rem = f32::from(window.rem_size());
    let radius = t.radius.container;
    let room = window.viewport_size().width - px(2.0 * t.space.s4);
    let (inset, outset): (Vec<_>, Vec<_>) = shadows(t.shadow.low)
        .into_iter()
        .partition(|shadow| shadow.inset);
    let hover = c.overlay_hover;
    let rows: Vec<AnyElement> = menu
        .options
        .into_iter()
        .zip(options.iter().cloned())
        .enumerate()
        .map(|(k, (option, handle))| {
            let is_selected = value.as_ref() == Some(&option.value);
            let focus = ControlFocus {
                visible: is_focus_visible(&handle, window),
                handle,
            };
            let pick = {
                let (on_change, close, value) = (on_change.clone(), close.clone(), option.value);
                Rc::new(move |window: &mut Window, cx: &mut App| {
                    if let Some(on_change) = &on_change {
                        on_change(&value, window, cx);
                    }
                    close(window, cx);
                })
            };
            mirror::Button::new(named(format!("option-{k}-row")))
                .role(Role::MenuItemRadio)
                .track_focus(&focus.handle)
                // Options are reached with the arrow keys, never Tab.
                .tab_stop(false)
                .accessibility_label(option.label.clone())
                .aria_toggled(is_selected.into())
                .on_mouse_down(MouseButton::Left, {
                    let press = press.clone();
                    move |_, _, _| press.began.set(Some(k))
                })
                .on_mouse_move({
                    let (press, handle) = (press.clone(), focus.handle.clone());
                    move |_, window, cx| {
                        if press.held.get() && !handle.is_focused(window) {
                            window.focus(&handle, cx);
                        }
                    }
                })
                // A press that ends where it began is a click.
                .on_mouse_up(MouseButton::Left, {
                    let (press, pick) = (press.clone(), pick.clone());
                    move |_, window, cx| {
                        if press.held.take() && press.began.get() != Some(k) {
                            pick(window, cx);
                        }
                    }
                })
                .relative()
                .w_full()
                .flex_row()
                .items_center()
                .justify_between()
                .gap(px(t.space.s2))
                .py(px(t.space.s2))
                .px(px(t.space.s3))
                .rounded(px(t.radius.element))
                .type_style(&TypeStyle {
                    weight: if is_selected {
                        t.font.weight.medium
                    } else {
                        t.font.weight.normal
                    },
                    ..t.text.label
                })
                .text_color(c.text_primary.hsla())
                .cursor_pointer()
                .hover(move |s| s.bg(hover.hsla()))
                .on_click(move |_: &ClickEvent, window, cx| pick(window, cx))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(t.space.s2))
                        .when_some(
                            option.icon.or_else(|| {
                                option.glyph.map(|g| {
                                    current_color_icon(g.of(icons), rem, 0.0).into_any_element()
                                })
                            }),
                            |this, icon| {
                                this.child(
                                    div()
                                        .flex()
                                        .flex_none()
                                        .items_center()
                                        .justify_center()
                                        .size(px(rem))
                                        .text_color(c.icon_secondary.hsla())
                                        .child(icon),
                                )
                            },
                        )
                        .child(wrapped_text(option.label)),
                )
                .when(is_selected, |this| {
                    this.child(
                        div()
                            .flex()
                            .flex_none()
                            .text_color(c.accent.hsla())
                            .child(current_color_icon(Glyph::Check.of(icons), rem, 0.0)),
                    )
                })
                .children(focus.ring(&t, t.focus.outline_color, t.radius.element, 0.0))
                .into_any_element()
        })
        .collect();
    let list = div()
        .id(named("list".into()))
        .track_focus(&list_focus)
        .role(Role::Menu)
        .aria_label(menu.label.clone())
        .key_context(MENU_CONTEXT)
        .on_action(move |_: &SelectDown, window, cx| next(window, cx))
        .on_action(move |_: &SelectUp, window, cx| previous(window, cx))
        .on_action(move |_: &SelectFirst, window, cx| first(window, cx))
        .on_action(move |_: &SelectLast, window, cx| last(window, cx))
        .on_action(move |_: &Cancel, window, cx| escape(window, cx))
        .on_key_down(move |event: &KeyDownEvent, window, cx| {
            let keystroke = &event.keystroke;
            let modifiers = &keystroke.modifiers;
            if keystroke.key == "tab" && !(modifiers.control || modifiers.alt || modifiers.platform)
            {
                tab(window, cx);
                cx.stop_propagation();
            }
        })
        .flex()
        .flex_col()
        .gap(px(t.space.s0_5))
        .p(px(t.space.s1))
        .child(
            div()
                .py(px(t.space.s1))
                .px(px(t.space.s3))
                .type_style(&TypeStyle {
                    weight: t.font.weight.semibold,
                    ..t.text.supporting
                })
                .text_color(c.text_secondary.hsla())
                .child(wrapped_text(menu.label)),
        )
        .children(rows);
    let step = (toward.0 * entering.step, toward.1 * entering.step);
    let surface = div()
        .id(named("surface".into()))
        .relative()
        .left(px(toward.0 * entering.step))
        .top(px(toward.1 * entering.step))
        .when(entering.opacity < 1.0, |this| {
            this.opacity(entering.opacity)
        })
        .flex()
        .flex_col()
        .rounded(px(radius))
        .bg(c.background_popover.hsla())
        .layer_text(&t, window, cx)
        .max_w(room)
        .font_stack(&font)
        .on_mouse_down_out(press_out)
        .capture_any_mouse_down({
            let press = press.clone();
            move |event, _, _| {
                press.held.set(event.button == MouseButton::Left);
                press.began.set(None);
            }
        })
        .on_mouse_up(MouseButton::Left, move |_, _, _| press.held.set(false))
        .on_mouse_up_out(MouseButton::Left, let_go_out)
        .when(!outset.is_empty(), |this| {
            this.child(drop_shadows(outset, [radius; 4], 0.0))
        })
        // Before the options, so the shadow paints under them.
        .when(!inset.is_empty(), |this| {
            this.child(padding_box(0.0, [radius; 4]).shadow(inset))
        })
        .child(fade::publish_backdrop(c.background_popover, list, cx))
        .child(placed.measure_layer());
    placed.exactly(surface, step).into_any_element()
}

/// Scrolls the strip by most of its width toward `direction` (-1 to the
/// start, 1 to the end): smoothly, as Chrome runs a smooth `scrollBy`,
/// or at once under reduced motion. A press while one runs extends it.
fn scroll_by_page(state: &Entity<StripScroll>, direction: f32, window: &mut Window, cx: &mut App) {
    let now = cx.background_executor().now();
    let reduce_motion = cx.reduce_motion();
    let scale = window.scale_factor();
    state.update(cx, |s, _| {
        let width = f32::from(s.handle.bounds().size.width);
        let from = -f32::from(s.handle.offset().x);
        let base = s.glide.map_or(from, |glide| glide.to());
        let to = scroll_position(base + direction * width * SCROLL_PAGE_RATIO, scale)
            .clamp(0.0, s.furthest);
        if reduce_motion {
            s.glide = None;
            s.handle.set_offset(point(px(-to), s.handle.offset().y));
        } else {
            s.glide = Some(SmoothScroll::new(from, to, now));
        }
    });
    window.refresh();
}

/// A length as GPUI lays it out: on device pixels, a half rounded toward
/// zero.
fn device_pixels(length: f32, scale: f32) -> f32 {
    let scaled = length * scale;
    (scaled.abs() - 0.5).ceil().copysign(scaled) / scale
}

/// How far to scroll so the tab at `tab` (laid out, before scrolling) shows
/// in `strip` scrolled by `offset`, `inset` clear of either edge: Astryx's
/// `revealStop`. A tab too wide for that shows its start.
fn reveal_delta(
    strip: Bounds<Pixels>,
    tab: Bounds<Pixels>,
    offset: Pixels,
    inset: Pixels,
) -> Pixels {
    let past_end = tab.right() + offset - (strip.right() - inset);
    let past_start = tab.left() + offset - (strip.left() + inset);
    if tab.size.width > strip.size.width - inset * 2.0 {
        past_start
    } else if past_end > px(0.) {
        past_end
    } else if past_start < px(0.) {
        past_start
    } else {
        px(0.)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Start,
    End,
}

/// The tabs' layout nodes, by index, for [`Strip`] to measure.
type Slots = Rc<RefCell<Vec<Option<LayoutId>>>>;

/// A tab in a scrolling strip, which notes its layout node in `slots`.
struct Measured {
    child: AnyElement,
    slots: Slots,
    index: usize,
}

impl Element for Measured {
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
        let layout_id = self.child.request_layout(window, cx);
        if let Some(slot) = self.slots.borrow_mut().get_mut(self.index) {
            *slot = Some(layout_id);
        }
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

/// The scrolling strip. Once this frame's layout is known, and before the
/// strip places its tabs, it scrolls the tab to reveal into view; after,
/// it notes which edges are scrolled past for the fades and arrows drawn
/// over it later in the frame.
struct Strip {
    child: AnyElement,
    state: Entity<StripScroll>,
    slots: Slots,
    /// The tab that took focus or selection since the last frame.
    reveal: Option<usize>,
    /// The selected tab, revealed again when the strip changes width.
    selected: Option<usize>,
    /// How far from an edge a revealed tab is kept: past the fade.
    inset: f32,
    /// The strip's padding after its last tab.
    end_padding: f32,
    /// How far each tab's start and end edges sit past Chrome's: GPUI lays
    /// labels out on device pixels, where Chrome keeps them fractional.
    snapping: Vec<[f32; 2]>,
    edges: Rc<Cell<[bool; 2]>>,
}

impl Element for Strip {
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
        (self.child.request_layout(window, cx), ())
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
        let (handle, last_width) = {
            let state = self.state.read(cx);
            (state.handle.clone(), state.width)
        };
        let scale = window.scale_factor();
        // Where Chrome lays the tabs out, which is where its scroll offset,
        // on a device pixel, is rounded from: GPUI's own bounds can sit
        // across half a one from them.
        let tabs: Vec<Option<Bounds<Pixels>>> = self
            .slots
            .borrow()
            .iter()
            .zip(&self.snapping)
            .map(|(slot, [start, end])| {
                slot.map(|layout_id| {
                    let laid = window.layout_bounds(layout_id);
                    Bounds::from_corners(
                        point(laid.left() - px(*start), laid.top()),
                        point(laid.right() - px(*end), laid.bottom()),
                    )
                })
            })
            .collect();
        let tab_bounds = |index: usize| tabs.get(index).copied().flatten();
        // The furthest Chrome scrolls is the content's width, on a device
        // pixel too, less the strip's.
        let content = tabs
            .len()
            .checked_sub(1)
            .and_then(tab_bounds)
            .map_or(bounds.size.width, |last| {
                last.right() + px(self.end_padding) - bounds.left()
            });
        let furthest =
            (scroll_position(content.into(), scale) - f32::from(bounds.size.width)).max(0.0);
        let offset = handle.offset();
        let mut scrolled = -f32::from(offset.x);
        let resized = last_width.is_some_and(|width| width != bounds.size.width);
        let target = self.reveal.or(self.selected.filter(|_| resized));
        if let Some(tab) = target.and_then(tab_bounds) {
            let delta = f32::from(reveal_delta(bounds, tab, offset.x, px(self.inset)));
            if delta != 0.0 {
                // At once, as Astryx reveals: the strip arrives showing it.
                scrolled = scroll_position(scrolled + delta, scale);
                self.state.update(cx, |state, _| state.glide = None);
            }
        }
        scrolled = scrolled.clamp(0.0, furthest);
        if scrolled != -f32::from(offset.x) {
            handle.set_offset(point(px(-scrolled), offset.y));
        }
        self.child.prepaint(window, cx);
        let scrolled = -f32::from(handle.offset().x);
        self.edges.set([
            scrolled > EDGE_TOLERANCE,
            scrolled < furthest - EDGE_TOLERANCE,
        ]);
        self.state.update(cx, |state, _| {
            state.width = Some(bounds.size.width);
            state.furthest = furthest;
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
        self.child.paint(window, cx);
    }
}

/// An overlay drawn only while the strip is scrolled past its `side`.
struct Shown {
    child: AnyElement,
    edges: Rc<Cell<[bool; 2]>>,
    side: Side,
}

impl Element for Shown {
    type RequestLayoutState = ();
    type PrepaintState = bool;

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
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> bool {
        let shown = self.edges.get()[self.side as usize];
        if shown {
            self.child.prepaint(window, cx);
        }
        shown
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        (): &mut (),
        shown: &mut bool,
        window: &mut Window,
        cx: &mut App,
    ) {
        if *shown {
            self.child.paint(window, cx);
        }
    }
}

/// Astryx's `tabFocusRing.inside`: a tab's or menu trigger's ring draws
/// inside it, 2px clear of the edge so it clears the selected indicator, and
/// whatever the theme's outline offset.
fn tab_ring_offset(t: &asterism_tokens::Tokens) -> f32 {
    -(t.focus.outline_width + 2.0)
}

/// Where and in what colors a faded edge paints, in the list's box.
#[derive(Clone, Copy)]
struct EdgeFade {
    /// How far the fade runs in from the list's edge.
    width: f32,
    /// How far the strip reaches below the list's box.
    below: f32,
    /// The divider's width and its color over the backdrop.
    divider: Option<(f32, Color)>,
    backdrop: Color,
}

impl EdgeFade {
    /// The fade at `side`, starting `reach` past the list's box, where the
    /// divider does not go.
    fn element(self, side: Side, reach: f32) -> AnyElement {
        let Self {
            width,
            below,
            divider,
            backdrop,
        } = self;
        let starts_left = (side == Side::Start) != mirror::is_rtl();
        canvas(
            |_, _, _| {},
            move |bounds, (), window, _| {
                let angle = if starts_left { 90.0 } else { 270.0 };
                let band = |top: Pixels, bottom: Pixels, color: Color, window: &mut Window| {
                    if bottom <= top {
                        return;
                    }
                    let opaque = color.hsla();
                    window.paint_quad(fill(
                        Bounds::new(
                            point(bounds.left(), top),
                            size(bounds.size.width, bottom - top),
                        ),
                        linear_gradient(
                            angle,
                            linear_color_stop(opaque, 0.0),
                            linear_color_stop(opaque.opacity(0.0), 1.0),
                        ),
                    ));
                };
                // From the bottom: the strip below the list, the divider,
                // and the rest, over the backdrop.
                let bottom = bounds.bottom();
                let rest = bottom - px(below);
                match divider {
                    Some((line, color)) => {
                        let line_top = rest - px(line);
                        band(bounds.top(), line_top, backdrop, window);
                        band(line_top, rest, color, window);
                        if reach > 0.0 {
                            let left = if starts_left {
                                bounds.left()
                            } else {
                                bounds.right() - px(reach)
                            };
                            let past = Bounds::from_corners(
                                point(left, line_top),
                                point(left + px(reach), rest),
                            );
                            window.with_content_mask(
                                Some(ContentMask { bounds: past }),
                                |window| {
                                    band(line_top, rest, backdrop, window);
                                },
                            );
                        }
                    }
                    None => band(bounds.top(), rest, backdrop, window),
                }
                band(rest, bottom, backdrop, window);
            },
        )
        .absolute()
        .top_0()
        .bottom(px(-below))
        .w(px(width))
        .map(|this| match side {
            Side::Start => this.left(px(-reach)),
            Side::End => this.right(px(-reach)),
        })
        .into_any_element()
    }
}
/// The focus handle `gpui-base` gives the tab `tab` of the list `list`, read
/// here to draw the focus outline. The tab keys it by its id where it
/// renders: GPUI renders each component under its type name, so that is
/// inside `Tabs`, then the list's element, then `Tab`.
fn tab_focus(list: &ElementId, tab: &ElementId, window: &mut Window, cx: &mut App) -> FocusHandle {
    let scope = |name: &'static str| ElementId::from(SharedString::new_static(name));
    window
        .with_id(scope(type_name::<gpui::base::Tabs>()), |window| {
            window.with_id(list.clone(), |window| {
                window.with_id(scope(type_name::<gpui::base::Tab>()), |window| {
                    window
                        .use_keyed_state(tab.clone(), cx, |_, cx| cx.focus_handle().tab_stop(false))
                })
            })
        })
        .read(cx)
        .clone()
}

/// The underline of a selected tab, `shown` of the way faded in: Astryx
/// fades its opacity and its color from transparent together.
fn indicator(accent: Color, shown: f32, drop: f32, inset: f32, radius: f32) -> impl IntoElement {
    div()
        .absolute()
        .bottom(px(-drop))
        .left(px(inset))
        .right(px(inset))
        .h(px(INDICATOR_HEIGHT))
        .rounded(px(radius))
        .bg(accent.with_alpha_factor(shown * shown).hsla())
}

/// `text`'s advance in the body font at `style`'s size and `weight`, before
/// GPUI rounds a text element's width up to a whole pixel.
pub(super) fn advance(
    text: &SharedString,
    font: &FontStack,
    style: TypeStyle,
    weight: f32,
    window: &Window,
) -> f32 {
    let run = TextRun {
        len: text.len(),
        font: Font {
            family: font.family.clone(),
            features: FontFeatures::default(),
            fallbacks: Some(font.fallbacks.clone()),
            weight: FontWeight(weight),
            style: FontStyle::Normal,
        },
        color: gpui::black(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    f32::from(
        window
            .text_system()
            .layout_line(text.as_ref(), px(style.size), &[run], None)
            .width,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_list_builder() {
        let list = TabList::new("sections")
            .label("Sections")
            .value("b")
            .tab(Tab::new("a", "A").icon(div()).selected_icon(div()))
            .tabs([Tab::new("b", "B")
                .label_hidden(true)
                .end_content(div())
                .disabled(true)])
            .menu(
                TabMenu::new("More")
                    .option(TabMenuOption::new("c", "C").icon(div()))
                    .options([TabMenuOption::new("d", "D")]),
            )
            .size(ElementSize::Lg)
            .layout(TabListLayout::Fill)
            .divider(true)
            .edge(TabListEdge::OutsetStart)
            .on_change(|_, _, _| {});
        assert_eq!(list.edge, Some(TabListEdge::OutsetStart));
        assert_eq!(list.label.as_deref(), Some("Sections"));
        assert_eq!(list.value.as_deref(), Some("b"));
        assert_eq!(list.entries.len(), 3);
        let [Entry::Tab(a), Entry::Tab(b), Entry::Menu(menu)] = &list.entries[..] else {
            panic!("two tabs, then the menu");
        };
        assert!(a.icon.is_some() && a.selected_icon.is_some());
        assert!(b.label_hidden && b.disabled);
        assert!(b.end_content.is_some());
        assert_eq!(menu.label.as_ref(), "More");
        assert_eq!(menu.options.len(), 2);
        assert!(menu.options[0].icon.is_some());
        // The trigger shows the selected option's label, else the menu's.
        let entry = Entry::Menu(TabMenu::new("More").option(TabMenuOption::new("c", "C")));
        assert_eq!(entry.text(Some(&"c".into())).as_deref(), Some("C"));
        assert_eq!(entry.text(Some(&"b".into())).as_deref(), Some("More"));
        assert!(entry.holds(&"c".into()) && !entry.holds(&"b".into()));
        assert_eq!(list.size, Some(ElementSize::Lg));
        assert_eq!(list.layout, TabListLayout::Fill);
        assert!(list.divider);
        assert!(list.on_change.is_some());
    }
}
