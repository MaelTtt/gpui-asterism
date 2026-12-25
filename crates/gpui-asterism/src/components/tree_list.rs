//! Astryx's `TreeList`: nested rows that expand and collapse, with guide
//! lines from parents to children.
//!
//! `gpui-base`'s `Tree` virtualizes rows of one height behind a single focus
//! handle and wraps around at its ends. Astryx's rows wrap their labels, hold
//! controls and take focus themselves, so the tree moves focus between its
//! rows on its own, as `DropdownMenu` does.

use std::{
    cell::Cell,
    collections::{HashMap, HashSet},
    rc::Rc,
};

use asterism_tokens::{Color, Component, Tokens};
use gpui::{
    AnyElement, App, BorderStyle, Bounds, ClickEvent, ElementId, FocusHandle, FontWeight,
    InteractiveElement as _, IntoElement, KeyBinding, MouseButton, ParentElement as _, Pixels,
    Refineable as _, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Window,
    base::{
        LayoutDirection, TestSupportExt as _,
        actions::{SelectDown, SelectFirst, SelectLast, SelectLeft, SelectRight, SelectUp},
        motion::{self, Transition, TransitionState},
    },
    canvas,
    prelude::FluentBuilder as _,
    px, quad,
};

use crate::{
    aria::Aria,
    mirror::{Div, div},
};

use super::{
    AstryxValue as _, astryx_values,
    citation::is_safe_url,
    icon::disclosure_chevron,
    selection::selected_text,
    text::plain_text,
    type_to_select::{TypeToSelect, printable_char},
    unfold::{Unfold, layout_transition},
    wrapped_text::wrapped_text,
};
use crate::{
    AsterismStyled as _,
    fade::{Fade, shown},
    i18n::translate,
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _},
};

const CONTEXT: &str = "TreeList";

/// A disabled row's opacity (`styles.disabled` in `TreeListItem.tsx`).
const DISABLED_OPACITY: f32 = 0.5;

/// A guide line's width and corner radius (`TreeListBranches.tsx`).
const GUIDE_WIDTH: f32 = 1.0;

/// How far a guide reaches into the row below, so the two lines join
/// (`styles.verticalFull` in `TreeListBranches.tsx`).
const GUIDE_BRIDGE: f32 = 1.0;

pub(crate) fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("up", SelectUp, Some(CONTEXT)),
        KeyBinding::new("down", SelectDown, Some(CONTEXT)),
        KeyBinding::new("home", SelectFirst, Some(CONTEXT)),
        KeyBinding::new("end", SelectLast, Some(CONTEXT)),
        KeyBinding::new("left", SelectLeft, Some(CONTEXT)),
        KeyBinding::new("right", SelectRight, Some(CONTEXT)),
    ]);
}

/// How much room a [`TreeList`]'s rows get.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TreeListDensity {
    Compact,
    #[default]
    Balanced,
    Spacious,
}

astryx_values!(TreeListDensity {
    Compact => "compact",
    Balanced => "balanced",
    Spacious => "spacious",
});

/// Whether a [`TreeList`] draws lines from parents to their children.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TreeListVariant {
    #[default]
    LineGuides,
    /// Indentation alone shows the nesting.
    NoGuides,
}

astryx_values!(TreeListVariant { LineGuides => "lineGuides", NoGuides => "noGuides" });

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type Toggle = Rc<dyn Fn(&mut Window, &mut App)>;

/// One row of a [`TreeList`] and the rows nested under it.
///
/// A row with children expands and collapses when clicked, unless it has an
/// [`on_click`](Self::on_click) of its own: then only its chevron does.
pub struct TreeListItem {
    id: SharedString,
    label: SharedString,
    content: Option<AnyElement>,
    description: Option<SharedString>,
    start_content: Option<AnyElement>,
    end_content: Option<AnyElement>,
    children: Vec<TreeListItem>,
    on_click: Option<ClickHandler>,
    href: Option<SharedString>,
    disabled: bool,
    selected: bool,
    expanded: bool,
}

impl TreeListItem {
    /// A row; `id` is unique in the whole tree, and `label` is its text and
    /// accessible name.
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            content: None,
            description: None,
            start_content: None,
            end_content: None,
            children: Vec::new(),
            on_click: None,
            href: None,
            disabled: false,
            selected: false,
            expanded: false,
        }
    }

    /// Draws `content` where the label's text goes; the label still names
    /// the row.
    #[must_use]
    pub(super) fn content(mut self, content: impl IntoElement) -> Self {
        self.content = Some(content.into_any_element());
        self
    }

    /// Supporting text under the label.
    #[must_use]
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Content before the label, such as an icon.
    #[must_use]
    pub fn start_content(mut self, content: impl IntoElement) -> Self {
        self.start_content = Some(content.into_any_element());
        self
    }

    /// Content at the row's end, such as a badge.
    #[must_use]
    pub fn end_content(mut self, content: impl IntoElement) -> Self {
        self.end_content = Some(content.into_any_element());
        self
    }

    /// Nests a row under this one.
    #[must_use]
    pub fn item(mut self, item: TreeListItem) -> Self {
        self.children.push(item);
        self
    }

    /// Nests rows under this one.
    #[must_use]
    pub fn items(mut self, items: impl IntoIterator<Item = TreeListItem>) -> Self {
        self.children.extend(items);
        self
    }

    /// Makes the row a button: pointer, Enter and Space call `handler`.
    #[must_use]
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    /// Makes the label a link that opens `href` with the platform. The whole
    /// row opens it when a click on the row does nothing else.
    #[must_use]
    pub fn href(mut self, href: impl Into<SharedString>) -> Self {
        self.href = Some(href.into());
        self
    }

    /// A dimmed row that takes no clicks and that the keyboard skips. Its
    /// children keep working.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    #[must_use]
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    /// Whether the row's children show until the user expands or collapses
    /// it, which then wins. Collapsed by default.
    #[must_use]
    pub fn expanded(mut self, expanded: bool) -> Self {
        self.expanded = expanded;
        self
    }

    /// The props Astryx's `TreeListItem` passes its theme.
    fn theme_props(&self, density: TreeListDensity) -> Vec<(&'static str, &'static str)> {
        let mut props = vec![("density", density.astryx_name())];
        if self.selected {
            props.push(("selected", "selected"));
        }
        if self.disabled {
            props.push(("disabled", "disabled"));
        }
        props
    }
}

/// Nested rows that expand and collapse, as Astryx's `TreeList`.
///
/// The tree is one tab stop: the arrow keys, Home, End and typed letters
/// move between its rows, Right and Left expand and collapse them, and Enter
/// or Space runs a row's action, or toggles a row without one.
///
/// ```no_run
/// # use gpui_asterism::*;
/// TreeList::new("files")
///     .header("Files")
///     .item(
///         TreeListItem::new("src", "src")
///             .expanded(true)
///             .item(TreeListItem::new("main", "main.rs").selected(true)),
///     )
///     .item(TreeListItem::new("readme", "README.md"));
/// ```
#[derive(IntoElement)]
pub struct TreeList {
    id: ElementId,
    items: Vec<TreeListItem>,
    density: TreeListDensity,
    variant: TreeListVariant,
    header: Option<AnyElement>,
    header_text: Option<SharedString>,
    label: Option<SharedString>,
    animated_layout: bool,
    style: StyleRefinement,
}

impl TreeList {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            items: Vec::new(),
            density: TreeListDensity::default(),
            variant: TreeListVariant::default(),
            header: None,
            header_text: None,
            label: None,
            animated_layout: false,
            style: StyleRefinement::default(),
        }
    }

    #[must_use]
    pub fn item(mut self, item: TreeListItem) -> Self {
        self.items.push(item);
        self
    }

    #[must_use]
    pub fn items(mut self, items: impl IntoIterator<Item = TreeListItem>) -> Self {
        self.items.extend(items);
        self
    }

    #[must_use]
    pub fn density(mut self, density: TreeListDensity) -> Self {
        self.density = density;
        self
    }

    #[must_use]
    pub fn variant(mut self, variant: TreeListVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Content above the rows, such as a heading. A string, [`Text`] or
    /// [`Heading`] header also names the tree for assistive technology.
    ///
    /// [`Text`]: super::Text
    /// [`Heading`]: super::Heading
    #[must_use]
    pub fn header(mut self, header: impl IntoElement + 'static) -> Self {
        self.header_text = plain_text(&header);
        self.header = Some(header.into_any_element());
        self
    }

    /// The tree's accessible name, when its [`header`](Self::header) has no
    /// text to name it.
    #[must_use]
    pub fn aria_label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Unfolds and folds a row's children, moving what comes after them
    /// along, instead of showing and hiding them at once.
    #[must_use]
    pub fn animated_layout(mut self, animated: bool) -> Self {
        self.animated_layout = animated;
        self
    }
}

impl Styled for TreeList {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// What a tree keeps between frames.
#[derive(Default)]
struct TreeState {
    /// Rows the user expanded or collapsed, over the data's own state.
    toggled: HashMap<SharedString, bool>,
    /// The shown rows' focus.
    focus: HashMap<SharedString, FocusHandle>,
    /// The row Tab lands on, while it is shown and enabled.
    tab_stop: Option<SharedString>,
    /// The row the data last chose as the tab stop.
    seed: Option<SharedString>,
    typed: Rc<TypeToSelect>,
    /// Where the row whose focus ring shows was laid out this frame.
    ring: Rc<Cell<Option<Bounds<Pixels>>>>,
    /// How far each row's children are unfolded, in an animated tree.
    folds: HashMap<SharedString, TransitionState<f32>>,
}

/// A shown row and its place in the tree.
struct Row {
    item: TreeListItem,
    level: usize,
    parent: Option<usize>,
    /// Its place among its siblings, from 1, and how many there are.
    position: usize,
    siblings: usize,
    has_children: bool,
    expanded: bool,
    /// The share of its children that shows while they fold or unfold.
    folding: Option<f32>,
    /// Whether it only shows until an ancestor has folded.
    leaving: bool,
    /// The guide columns with a line that runs on past this row: those whose
    /// ancestor, one level deeper, has a sibling below.
    continuing: Vec<usize>,
}

impl Row {
    fn is_last(&self) -> bool {
        self.position == self.siblings
    }
}

/// The rows that show, in order. `fold` gives the share of a row's children
/// that shows, from whether it is expanded.
fn shown_rows(
    items: Vec<TreeListItem>,
    toggled: &HashMap<SharedString, bool>,
    fold: &mut dyn FnMut(&SharedString, bool) -> f32,
) -> Vec<Row> {
    fn walk(
        items: Vec<TreeListItem>,
        parent: Option<usize>,
        ancestors_last: &[bool],
        toggled: &HashMap<SharedString, bool>,
        fold: &mut dyn FnMut(&SharedString, bool) -> f32,
        rows: &mut Vec<Row>,
    ) {
        let leaving = parent.is_some_and(|parent| rows[parent].leaving || !rows[parent].expanded);
        let siblings = items.len();
        let level = ancestors_last.len();
        for (i, mut item) in items.into_iter().enumerate() {
            let children = std::mem::take(&mut item.children);
            let has_children = !children.is_empty();
            let expanded = has_children && toggled.get(&item.id).copied().unwrap_or(item.expanded);
            let position = i + 1;
            let index = rows.len();
            let target = if expanded { 1.0 } else { 0.0 };
            let open = if has_children {
                fold(&item.id, expanded)
            } else {
                target
            };
            let folding = ((open - target).abs() > f32::EPSILON).then_some(open);
            rows.push(Row {
                folding,
                leaving,
                item,
                level,
                parent,
                position,
                siblings,
                has_children,
                expanded,
                continuing: (1..level)
                    .filter(|&ancestor| !ancestors_last[ancestor])
                    .map(|ancestor| ancestor - 1)
                    .collect(),
            });
            if expanded || folding.is_some() {
                let ancestors_last = [ancestors_last, &[position == siblings]].concat();
                walk(children, Some(index), &ancestors_last, toggled, fold, rows);
            }
        }
    }
    let mut rows = Vec::new();
    walk(items, None, &[], toggled, fold, &mut rows);
    rows
}

/// A row's descendants, which fold or unfold together.
struct Folding {
    id: ElementId,
    level: usize,
    shown: f32,
    rows: Vec<AnyElement>,
}

/// The rows as the tree's children: those under a folding row in one element.
fn folded(
    rows: impl IntoIterator<Item = (AnyElement, ElementId, usize, Option<f32>)>,
    window: &mut Window,
    cx: &mut App,
) -> Vec<AnyElement> {
    let mut top: Vec<AnyElement> = Vec::new();
    let mut open: Vec<Folding> = Vec::new();
    let mut close = |open: &mut Vec<Folding>, top: &mut Vec<AnyElement>, level: usize| {
        while let Some(folding) = open.pop_if(|folding| folding.level >= level) {
            let rows = div().flex().flex_col().children(folding.rows);
            let unfold = Unfold::faded(&folding.id, folding.shown, rows, window, cx);
            let into = open.last_mut().map_or(&mut *top, |outer| &mut outer.rows);
            into.push(unfold.into_any_element());
        }
    };
    for (row, id, level, shown) in rows {
        close(&mut open, &mut top, level);
        let into = open.last_mut().map_or(&mut top, |outer| &mut outer.rows);
        into.push(row);
        open.extend(shown.map(|shown| Folding {
            id: (id, "children").into(),
            level,
            shown,
            rows: Vec::new(),
        }));
    }
    close(&mut open, &mut top, 0);
    top
}

/// The ids from a root row down to the row `id`.
fn path_to(items: &[TreeListItem], id: &SharedString) -> Option<Vec<SharedString>> {
    items.iter().find_map(|item| {
        if item.id == *id {
            return Some(vec![item.id.clone()]);
        }
        let mut path = path_to(&item.children, id)?;
        path.insert(0, item.id.clone());
        Some(path)
    })
}

/// The row the data makes the tab stop: the first selected one, shown or
/// not, else the first; disabled rows never are.
fn seed(items: &[TreeListItem]) -> Option<SharedString> {
    fn first(items: &[TreeListItem], test: &dyn Fn(&TreeListItem) -> bool) -> Option<SharedString> {
        items.iter().find_map(|item| {
            (!item.disabled && test(item))
                .then(|| item.id.clone())
                .or_else(|| first(&item.children, test))
        })
    }
    first(items, &|item| item.selected).or_else(|| first(items, &|_| true))
}

/// A shown row, as the keyboard moves through them.
struct Stop {
    focus: FocusHandle,
    label: String,
    disabled: bool,
    parent: Option<usize>,
    has_children: bool,
    expanded: bool,
    toggle: Toggle,
}

/// Where a key moves focus.
#[derive(Clone, Copy)]
enum Motion {
    Next,
    Previous,
    First,
    Last,
}

/// The row holding focus, itself or in a control inside it.
fn current(stops: &[Stop], window: &Window, cx: &App) -> Option<usize> {
    stops
        .iter()
        .position(|stop| stop.focus.contains_focused(window, cx))
}

/// Moves focus to the nearest enabled row that way. The ends do not wrap.
fn step(stops: &[Stop], motion: Motion, window: &mut Window, cx: &mut App) {
    let current = current(stops, window, cx);
    let enabled = |&i: &usize| !stops[i].disabled;
    let count = stops.len();
    let target = match motion {
        Motion::Next => (current.map_or(0, |i| i + 1)..count).find(enabled),
        Motion::Previous => (0..current.unwrap_or(count)).rev().find(enabled),
        Motion::First => (0..count).find(enabled),
        Motion::Last => (0..count).rev().find(enabled),
    };
    if let Some(target) = target {
        window.focus(&stops[target].focus, cx);
    }
}

/// Expands the row with focus, or moves into an expanded one.
fn step_in(stops: &[Stop], window: &mut Window, cx: &mut App) {
    let Some(index) = current(stops, window, cx) else {
        return;
    };
    let stop = &stops[index];
    if stop.expanded {
        window.focus(&stops[index + 1].focus, cx);
    } else if stop.has_children {
        (stop.toggle)(window, cx);
    }
}

/// Collapses the row with focus, or moves out to its parent.
fn step_out(stops: &[Stop], window: &mut Window, cx: &mut App) {
    let Some(index) = current(stops, window, cx) else {
        return;
    };
    let stop = &stops[index];
    if stop.expanded {
        (stop.toggle)(window, cx);
    } else if let Some(parent) = stop.parent {
        window.focus(&stops[parent].focus, cx);
    }
}

fn open(href: &str, cx: &App) {
    if is_safe_url(href) {
        cx.open_url(href);
    }
}

/// What every row of a tree shares.
struct RowStyle<'a> {
    base: Rc<Tokens>,
    density: TreeListDensity,
    guides: bool,
    /// Whether leaves leave room for the chevron of the rows beside them.
    chevron_column: bool,
    toggle_label: SharedString,
    ring: &'a Rc<Cell<Option<Bounds<Pixels>>>>,
}

impl RowStyle<'_> {
    fn guides(&self, row: &Row) -> Vec<Div> {
        let t = &self.base;
        // Centers the column on the chevron (`GUIDE_COLUMN_START`).
        let start = t.space.s2 + t.space.s4 / 2.0 - t.space.s5 / 2.0;
        let line = |column: usize, bottom: f32| {
            let offset = px(start + column as f32 * t.space.s4 + (t.space.s5 - GUIDE_WIDTH) / 2.0);
            div()
                .absolute()
                .top_0()
                .bottom(px(bottom))
                .left(offset)
                .w(px(GUIDE_WIDTH))
                .rounded(px(GUIDE_WIDTH))
                .bg(t.color.border_emphasized.hsla())
        };
        let own = row.level.checked_sub(1).map(|column| {
            let bottom = if row.is_last() {
                t.space.s0_5 / 2.0
            } else {
                -GUIDE_BRIDGE
            };
            line(column, bottom)
        });
        row.continuing
            .iter()
            .map(|&column| line(column, -GUIDE_BRIDGE))
            .chain(own)
            .collect()
    }

    fn render(
        &self,
        id: ElementId,
        row: Row,
        focus: &FocusHandle,
        toggle: Toggle,
        window: &mut Window,
        cx: &mut App,
    ) -> AnyElement {
        let guides = if self.guides {
            self.guides(&row)
        } else {
            Vec::new()
        };
        let Row {
            item,
            level,
            position,
            siblings,
            has_children,
            expanded,
            ..
        } = row;
        // A theme's rules for a selected row restate tokens for its content.
        let scoped = scoped_tokens(
            &self.base,
            Component::TreeListItem,
            &item.theme_props(self.density),
            cx,
        );
        let t = scoped.clone().unwrap_or_else(|| self.base.clone());
        let c = &t.color;
        let disabled = item.disabled;
        let fill = if item.selected {
            c.accent_muted
        } else {
            Color::rgba(0)
        };
        let fade = disabled.then(|| Fade::new(DISABLED_OPACITY, cx));
        let interactive = has_children || item.on_click.is_some() || item.href.is_some();
        // Whether a click on the row's surface follows its link, having
        // nothing else to do.
        let surface_link = item
            .href
            .clone()
            .filter(|_| item.on_click.is_none() && !has_children);
        let ring_shows = window.last_input_was_keyboard()
            && if interactive {
                focus.contains_focused(window, cx)
            } else {
                focus.is_focused(window)
            };

        // Whether the press a click ends began on a control in the row,
        // which keeps that click (see `ClickableCard`).
        let nested = window
            .use_keyed_state((id.clone(), "nested-press"), cx, |_, _| {
                Rc::new(Cell::new(false))
            })
            .read(cx)
            .clone();
        // Whether the chevron or the label's link took the click that is on
        // its way to the row.
        let taken = Rc::new(Cell::new(false));

        let chevron = has_children.then(|| {
            let ease = t.motion.ease.standard;
            let turn = motion::transition(
                (id.clone(), "chevron-turn"),
                if expanded { 90.0 } else { 0.0 },
                Transition::new(t.motion.duration.fast).ease(move |p| ease.ease(p)),
                window,
                cx,
            );
            let (toggle, taken) = (toggle.clone(), taken.clone());
            let own_press = item.on_click.is_some().then(|| focus.clone());
            div()
                .id((id.clone(), "chevron"))
                .role(Role::Button)
                .aria_label(self.toggle_label.clone())
                .aria_expanded(expanded)
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(t.space.s4))
                .text_color(shown(fade, c.icon_secondary, fill).hsla())
                .child(disclosure_chevron(
                    cx.theme().astryx().icons,
                    t.space.s4,
                    turn,
                ))
                .when(!disabled, |this| {
                    this.on_click(move |_, window, cx| {
                        taken.set(true);
                        toggle(window, cx);
                    })
                    // The row shows no press for a chevron that does
                    // something else than the row; it still takes focus.
                    .when_some(own_press, |this, row| {
                        this.on_mouse_down(MouseButton::Left, move |_, window, cx| {
                            window.focus(&row, cx);
                            window.prevent_default();
                        })
                    })
                })
        });
        let slot = |content: AnyElement| {
            div()
                .flex()
                .flex_none()
                .items_center()
                .when(disabled, |this| this.opacity(DISABLED_OPACITY))
                .child(scope(scoped.clone(), content))
        };
        let label = div()
            .id((id.clone(), "label"))
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .child(
                div()
                    .text_color(shown(fade, c.text_primary, fill).hsla())
                    .child(match item.content {
                        Some(content) => scope(scoped.clone(), content),
                        None => wrapped_text(item.label.clone()).into_any_element(),
                    }),
            )
            .when_some(item.description.clone(), |this, description| {
                this.child(
                    div()
                        .type_style(&t.text.supporting)
                        .font_weight(FontWeight(t.font.weight.normal))
                        .text_color(shown(fade, c.text_secondary, fill).hsla())
                        .child(wrapped_text(description)),
                )
            })
            .when_some(item.href.clone().filter(|_| !disabled), |this, href| {
                let (aux, taken) = (href.clone(), taken.clone());
                this.on_click(move |_, _, cx| {
                    taken.set(true);
                    open(&href, cx);
                })
                // The row opens it itself where its surface is the link.
                .when(surface_link.is_none(), |this| {
                    this.on_aux_click(move |event, _, cx| {
                        if event.is_middle_click() {
                            open(&aux, cx);
                        }
                    })
                })
            });

        let mut indent = level as f32 * t.space.s4;
        if !has_children && self.chevron_column {
            indent += t.space.s4 + t.space.s2;
        }
        let content = div()
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(px(t.space.s2))
            .pl(px(indent))
            .children(chevron)
            .children(item.start_content.map(&slot))
            .child(label)
            .children(item.end_content.map(slot));

        let hover = c.overlay_hover.over(fill).hsla();
        let pressed = c.overlay_pressed.over(fill).hsla();
        let block = match self.density {
            TreeListDensity::Compact => t.space.s1,
            TreeListDensity::Balanced => t.space.s2,
            TreeListDensity::Spacious => t.space.s3,
        };
        let on_click = item.on_click;
        let href = item.href;
        let surface = div()
            .id(id)
            .test_support()
            .track_focus(focus)
            .role(Role::TreeItem)
            .aria_label(item.label)
            .when_some(item.description, |this, text| this.aria_description(text))
            .when(has_children, |this| this.aria_expanded(expanded))
            .when(item.selected, |this| this.aria_selected(true))
            .when(disabled, Aria::aria_disabled)
            .aria_level(level + 1)
            .aria_position_in_set(position)
            .aria_size_of_set(siblings)
            .relative()
            .flex()
            .items_center()
            .w_full()
            .overflow_hidden()
            .px(px(t.space.s2))
            .py(px(block))
            .rounded(px(t.radius.element))
            .font_stack(cx.theme().body_font())
            .type_style(&t.text.body)
            .font_weight(FontWeight(t.font.weight.normal))
            .text_color(shown(fade, c.text_primary, fill).hsla())
            .when(item.selected, |this| {
                this.bg(fade.map_or(fill, |fade| fade.color(fill)).hsla())
            })
            .child(content)
            .when(ring_shows, |this| {
                let ring = self.ring.clone();
                this.child(
                    canvas(move |bounds, _, _| ring.set(Some(bounds)), |_, (), _, _| {})
                        .absolute()
                        .inset_0(),
                )
            })
            .when(interactive && !disabled, |this| {
                let claimed = nested.clone();
                this.cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .active(move |s| s.bg(pressed))
                    .on_mouse_down(MouseButton::Left, move |_, window, _| {
                        claimed.set(window.default_prevented());
                    })
                    .on_click(move |event, window, cx| {
                        // Enter and Space run the row's link or button first,
                        // as Astryx's `activateItem` does.
                        if matches!(event, ClickEvent::Keyboard(_)) {
                            match (&href, &on_click) {
                                (Some(href), _) => open(href, cx),
                                (None, Some(on_click)) => on_click(event, window, cx),
                                (None, None) => toggle(window, cx),
                            }
                            return;
                        }
                        if taken.take() || nested.get() || selected_text(event, window, cx) {
                            return;
                        }
                        match (&on_click, &href) {
                            (Some(on_click), _) => on_click(event, window, cx),
                            (None, Some(href)) if !has_children => open(href, cx),
                            _ => toggle(window, cx),
                        }
                    })
                    .when_some(surface_link, |this, href| {
                        this.on_aux_click(move |event, _, cx| {
                            if event.is_middle_click() {
                                open(&href, cx);
                            }
                        })
                    })
            })
            // `pointer-events: none`: the pointer reaches neither the row nor
            // the controls in it.
            .when(disabled, |this| {
                this.child(div().absolute().inset_0().block_mouse_except_scroll())
            });

        // Guides show over the rows' fills, but under the row with the focus
        // ring.
        let (under, over) = if ring_shows {
            (guides, Vec::new())
        } else {
            (Vec::new(), guides)
        };
        div()
            .relative()
            .w_full()
            .py(px(t.space.s0_5 / 2.0))
            .children(under)
            .child(surface)
            .children(over)
            .into_any_element()
    }
}

impl RenderOnce for TreeList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| TreeState::default());
        let focused = state
            .read(cx)
            .focus
            .iter()
            .find(|(_, focus)| focus.contains_focused(window, cx))
            .map(|(id, _)| id.clone());
        let focused_path = focused.and_then(|id| path_to(&self.items, &id));
        let seed = seed(&self.items);
        let (toggled, mut folds) = state.update(cx, |state, _| {
            (state.toggled.clone(), std::mem::take(&mut state.folds))
        });
        let mut kept = HashMap::new();
        let animated = self.animated_layout;
        let rows = shown_rows(self.items, &toggled, &mut |id, expanded| {
            let target = if expanded { 1.0 } else { 0.0 };
            if !animated {
                return target;
            }
            let fold = folds.remove(id).unwrap_or_default();
            let timing = layout_transition(cx);
            let shown = fold.sample(target, timing, window, cx).value;
            kept.insert(id.clone(), fold);
            shown
        });
        state.update(cx, |state, _| state.folds = kept);

        let shown: HashSet<&SharedString> = rows
            .iter()
            .filter(|row| !row.leaving)
            .map(|row| &row.item.id)
            .collect();
        // The row with focus, or the collapsed one that now hides it.
        let active = focused_path
            .as_ref()
            .and_then(|path| path.iter().rev().find(|id| shown.contains(id)));
        let hidden = active.is_some() && active != focused_path.as_ref().and_then(|p| p.last());
        let (focus, typed, ring) = state.update(cx, |state, cx| {
            state.focus.retain(|id, _| shown.contains(id));
            if state.seed != seed {
                state.tab_stop.clone_from(&seed);
                state.seed = seed;
            }
            if let Some(active) = active {
                state.tab_stop = Some(active.clone());
            }
            let enabled = |row: &&Row| !row.item.disabled && !row.leaving;
            let stop = rows
                .iter()
                .filter(enabled)
                .find(|row| Some(&row.item.id) == state.tab_stop.as_ref())
                .or_else(|| rows.iter().find(enabled))
                .map(|row| row.item.id.clone());
            let focus: Vec<FocusHandle> = rows
                .iter()
                .map(|row| {
                    let id = &row.item.id;
                    state
                        .focus
                        .entry(id.clone())
                        .or_insert_with(|| cx.focus_handle())
                        .clone()
                        .tab_stop(Some(id) == stop.as_ref())
                })
                .collect();
            (focus, state.typed.clone(), state.ring.clone())
        });
        if hidden && let Some(index) = rows.iter().position(|row| Some(&row.item.id) == active) {
            window.focus(&focus[index], cx);
        }

        let stops: Rc<Vec<Stop>> = Rc::new(
            rows.iter()
                .zip(&focus)
                .map(|(row, focus)| {
                    let (state, id, expanded) = (state.clone(), row.item.id.clone(), row.expanded);
                    Stop {
                        focus: focus.clone(),
                        label: row.item.label.to_lowercase(),
                        disabled: row.item.disabled || row.leaving,
                        parent: row.parent,
                        has_children: row.has_children,
                        expanded,
                        toggle: Rc::new(move |_, cx| {
                            state.update(cx, |state, cx| {
                                state.toggled.insert(id.clone(), !expanded);
                                cx.notify();
                            });
                        }),
                    }
                })
                .collect(),
        );

        ring.set(None);
        let rtl = LayoutDirection::global(cx).is_rtl();
        let style = RowStyle {
            base: cx.tokens(),
            density: self.density,
            guides: self.variant == TreeListVariant::LineGuides,
            chevron_column: rows.iter().any(|row| row.has_children),
            toggle_label: translate(cx, "@astryx.treeList.toggleChildren", &[]),
            ring: &ring,
        };
        let children: Vec<_> = rows
            .into_iter()
            .zip(stops.iter())
            .map(|(row, stop)| {
                let id = ElementId::from((self.id.clone(), row.item.id.clone()));
                let (level, folding) = (row.level, row.folding);
                let toggle = stop.toggle.clone();
                let element = style.render(id.clone(), row, &stop.focus, toggle, window, cx);
                (element, id, level, folding)
            })
            .collect();
        let children = folded(children, window, cx);

        let t = cx.tokens();
        let outline = t.focus.outline_width;
        let reach = t.focus.outline_offset + outline;
        let radius = if t.radius.element > 0.0 {
            t.radius.element + reach
        } else {
            0.0
        };
        let ring_color = t.focus.outline_color.hsla();
        // Drawn last, over the guides of the rows around it, as Astryx lifts
        // the row with the ring.
        let ring = canvas(
            |_, _, _| {},
            move |_, (), window, _| {
                if let Some(bounds) = ring.get() {
                    window.paint_quad(quad(
                        bounds.dilate(px(reach)),
                        px(radius),
                        gpui::transparent_black(),
                        px(outline),
                        ring_color,
                        BorderStyle::Solid,
                    ));
                }
            },
        )
        .absolute()
        .inset_0();

        let motion = |motion: Motion| {
            let stops = stops.clone();
            move |window: &mut Window, cx: &mut App| step(&stops, motion, window, cx)
        };
        let next = motion(Motion::Next);
        let previous = motion(Motion::Previous);
        let first = motion(Motion::First);
        let last = motion(Motion::Last);
        let horizontal = |inward: bool| {
            let stops = stops.clone();
            move |window: &mut Window, cx: &mut App| {
                if inward {
                    step_in(&stops, window, cx);
                } else {
                    step_out(&stops, window, cx);
                }
            }
        };
        let right = horizontal(!rtl);
        let left = horizontal(rtl);
        let list = div()
            .id(self.id)
            .key_context(CONTEXT)
            .role(Role::Tree)
            .when_some(self.header_text.or(self.label), |this, name| {
                this.aria_label(name)
            })
            .relative()
            .flex()
            .flex_col()
            .on_action(move |_: &SelectDown, window, cx| next(window, cx))
            .on_action(move |_: &SelectUp, window, cx| previous(window, cx))
            .on_action(move |_: &SelectFirst, window, cx| first(window, cx))
            .on_action(move |_: &SelectLast, window, cx| last(window, cx))
            .on_action(move |_: &SelectRight, window, cx| right(window, cx))
            .on_action(move |_: &SelectLeft, window, cx| left(window, cx))
            .on_key_down(move |event, window, cx| {
                // Letters typed in a control inside a row are its own.
                let Some(current) = stops.iter().position(|stop| stop.focus.is_focused(window))
                else {
                    return;
                };
                let Some(typed_char) = printable_char(event) else {
                    return;
                };
                let found = typed.find(typed_char, stops.len(), Some(current), |i| {
                    (!stops[i].disabled).then_some(stops[i].label.as_str())
                });
                if let Some(target) = found {
                    window.focus(&stops[target].focus, cx);
                    cx.stop_propagation();
                }
            })
            .children(children)
            .child(ring);

        let refinement = self.style;
        div()
            .flex()
            .flex_col()
            .when_some(self.header, |this, header| {
                this.child(div().mb(px(t.space.s2)).child(header))
            })
            .child(list)
            .map(|mut this| {
                this.style().refine(&refinement);
                this
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree() -> Vec<TreeListItem> {
        vec![
            TreeListItem::new("a", "A").expanded(true).items([
                TreeListItem::new("a1", "A1")
                    .expanded(true)
                    .item(TreeListItem::new("a1x", "A1x")),
                TreeListItem::new("a2", "A2").item(TreeListItem::new("a2x", "A2x")),
            ]),
            TreeListItem::new("b", "B"),
        ]
    }

    #[test]
    fn tree_list_builder() {
        let list = TreeList::new("files")
            .density(TreeListDensity::Compact)
            .variant(TreeListVariant::NoGuides)
            .header("Files")
            .aria_label("Project files")
            .item(
                TreeListItem::new("a", "A")
                    .description("The first")
                    .start_content(div())
                    .end_content(div())
                    .on_click(|_, _, _| {})
                    .href("https://example.com")
                    .disabled(true)
                    .selected(true)
                    .expanded(true)
                    .item(TreeListItem::new("b", "B")),
            )
            .items(tree());
        assert_eq!(list.density, TreeListDensity::Compact);
        assert_eq!(list.variant, TreeListVariant::NoGuides);
        assert_eq!(list.header_text.as_deref(), Some("Files"));
        assert_eq!(list.label.as_deref(), Some("Project files"));
        assert_eq!(list.items.len(), 3);
        let item = &list.items[0];
        assert!(item.disabled && item.selected && item.expanded);
        assert!(item.start_content.is_some() && item.end_content.is_some());
        assert!(item.on_click.is_some() && item.href.is_some());
        assert_eq!(item.children.len(), 1);
        assert_eq!(
            item.theme_props(list.density),
            [
                ("density", "compact"),
                ("selected", "selected"),
                ("disabled", "disabled"),
            ]
        );
    }

    #[test]
    fn rows_show_under_expanded_rows_only() {
        let at_once = &mut |_: &SharedString, expanded| if expanded { 1.0 } else { 0.0 };
        let rows = shown_rows(tree(), &HashMap::new(), at_once);
        let ids: Vec<&str> = rows.iter().map(|row| row.item.id.as_ref()).collect();
        assert_eq!(ids, ["a", "a1", "a1x", "a2", "b"]);
        let places: Vec<_> = rows
            .iter()
            .map(|row| (row.level, row.parent, row.position, row.siblings))
            .collect();
        assert_eq!(
            places,
            [
                (0, None, 1, 2),
                (1, Some(0), 1, 2),
                (2, Some(1), 1, 1),
                (1, Some(0), 2, 2),
                (0, None, 2, 2),
            ]
        );
        // `a1` has a sibling below, so its column runs on past `a1x`.
        assert_eq!(rows[2].continuing, [0]);
        assert!(rows[1].continuing.is_empty() && rows[3].continuing.is_empty());

        let toggled = HashMap::from([("a1".into(), false), ("a2".into(), true)]);
        let rows = shown_rows(tree(), &toggled, at_once);
        let ids: Vec<&str> = rows.iter().map(|row| row.item.id.as_ref()).collect();
        assert_eq!(ids, ["a", "a1", "a2", "a2x", "b"]);
        assert!(rows[3].continuing.is_empty());

        // While `a1` folds, its child still shows, on its way out.
        let rows = shown_rows(tree(), &toggled, &mut |id, expanded| match &**id {
            "a1" => 0.4,
            _ if expanded => 1.0,
            _ => 0.0,
        });
        let leaving: Vec<_> = rows.iter().map(|row| row.leaving).collect();
        assert_eq!(leaving, [false, false, true, false, false, false]);
        assert_eq!(rows[1].folding, Some(0.4));
    }

    #[test]
    fn the_tab_stop_starts_on_the_selected_row() {
        let mut items = tree();
        assert_eq!(seed(&items).as_deref(), Some("a"));
        items[0].disabled = true;
        assert_eq!(seed(&items).as_deref(), Some("a1"));
        items[0].children[1].children[0].selected = true;
        assert_eq!(seed(&items).as_deref(), Some("a2x"));
    }
}
