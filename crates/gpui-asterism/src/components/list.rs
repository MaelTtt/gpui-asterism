//! Astryx's `List` and `ListItem`, drawn on its shared `Item` row: a label,
//! an optional description, start and end content, and list markers.

use std::{cell::Cell, rc::Rc, sync::Arc};

use asterism_tokens::{Color, Component, ComponentStyle, Tokens, TypeStyle};
use gpui::{
    AnyElement, App, Bounds, BoxShadow, ClickEvent, ContentMask, DispatchPhase, Element, ElementId,
    Font, FontFeatures, FontStyle, FontWeight, GlobalElementId, HitboxBehavior, InspectorElementId,
    InteractiveElement as _, IntoElement, LayoutId, LineLayout, MouseDownEvent, MouseUpEvent,
    ParentElement as _, Pixels, Refineable as _, RenderOnce, Role, SharedString,
    StatefulInteractiveElement, StyleRefinement, Styled, TextRun, Window, canvas, point,
    prelude::FluentBuilder as _, px,
};

use crate::mirror::{self, div};
use gpui::accesskit::AriaCurrent;

use super::{
    AstryxValue as _, Tooltip, astryx_values,
    focus::ControlFocus,
    glide::Glide,
    href::{MiddleClick as _, open_href},
    list_reorder::{MOVING_OPACITY, Reorderable, RowReorder, Session},
    nested_press::NestedPress,
    paint_outside,
    pointer_through::pointer_through,
    text::plain_text,
    themed_padding_inline,
    truncate::truncated_line,
    virtual_rows::VirtualRows,
    wrapped_text::wrapped_text,
};
use crate::{
    AsterismStyled as _,
    aria::Aria as _,
    container,
    scope::{scope, scoped_tokens},
    styled::tabular_figures,
    theme::{ActiveTheme as _, ColorExt as _, FontStack},
};

/// The side of a dot, circle or square marker, from `ListItem.tsx`.
const MARKER_DOT: f32 = 6.0;

/// How much room a [`List`]'s rows get.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ListDensity {
    Compact,
    #[default]
    Balanced,
    Spacious,
}

astryx_values!(ListDensity { Compact => "compact", Balanced => "balanced", Spacious => "spacious" });

/// Where a [`List`]'s row text, dividers and backgrounds sit, relative to
/// the list and the container around it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ListEdge {
    /// Text inside each row's padding, so backgrounds have room around it.
    #[default]
    Padded,
    /// No side padding: text starts on the list's edge.
    Flush,
    /// Text on the list's edge, backgrounds reaching into the padding of a
    /// [`Card`](super::Card) around it.
    Outset,
    /// Text on the list's edge, rows reaching the edges of a
    /// [`Card`](super::Card) around it, square except at the card's corners.
    Bleed,
}

astryx_values!(ListEdge { Padded => "padded", Flush => "flush", Outset => "outset", Bleed => "bleed" });

/// The marker before each row of a [`List`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ListStyle {
    #[default]
    None,
    /// A filled dot.
    Disc,
    /// The row's number, from [`List::start`].
    Decimal,
    /// A hollow dot.
    Circle,
}

astryx_values!(ListStyle { None => "none", Disc => "disc", Decimal => "decimal", Circle => "circle" });

/// The marker a list draws, Astryx's `ListMarker`: a [`ListStyle`]'s, or one
/// that Markdown gives a nested list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ListMarker {
    Disc,
    Circle,
    Square,
    Decimal,
    LowerAlpha,
    LowerRoman,
}

impl ListMarker {
    fn of(style: ListStyle) -> Option<Self> {
        match style {
            ListStyle::None => None,
            ListStyle::Disc => Some(Self::Disc),
            ListStyle::Decimal => Some(Self::Decimal),
            ListStyle::Circle => Some(Self::Circle),
        }
    }

    /// `number` as this marker counts, or nothing for a dot. A number out of
    /// a style's range is written in decimal, as CSS counters fall back.
    fn number(self, number: i64) -> Option<String> {
        let counted = match self {
            Self::Disc | Self::Circle | Self::Square => return None,
            Self::Decimal => None,
            Self::LowerAlpha => lower_alpha(number),
            Self::LowerRoman => lower_roman(number),
        };
        Some(counted.unwrap_or_else(|| number.to_string()))
    }
}

/// a, b, ... z, aa, ab, ...
fn lower_alpha(number: i64) -> Option<String> {
    let mut rest = u64::try_from(number).ok().filter(|&n| n > 0)?;
    let mut letters = Vec::new();
    while rest > 0 {
        rest -= 1;
        letters.push(char::from(b'a' + (rest % 26) as u8));
        rest /= 26;
    }
    Some(letters.iter().rev().collect())
}

fn lower_roman(number: i64) -> Option<String> {
    const DIGITS: [(i64, &str); 13] = [
        (1000, "m"),
        (900, "cm"),
        (500, "d"),
        (400, "cd"),
        (100, "c"),
        (90, "xc"),
        (50, "l"),
        (40, "xl"),
        (10, "x"),
        (9, "ix"),
        (5, "v"),
        (4, "iv"),
        (1, "i"),
    ];
    if !(1..=3999).contains(&number) {
        return None;
    }
    let mut rest = number;
    let mut out = String::new();
    for (value, digits) in DIGITS {
        while rest >= value {
            out.push_str(digits);
            rest -= value;
        }
    }
    Some(out)
}

/// How a [`ListItem`]'s start and end content line up with its text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ItemAlign {
    /// Centered on the label and description together.
    #[default]
    Center,
    /// At the top.
    Start,
    /// Centered on the label's first line.
    FirstLine,
}

astryx_values!(ItemAlign { Center => "center", Start => "start", FirstLine => "first-line" });

type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;
type ThemeProps = Vec<(&'static str, &'static str)>;
type BuildItem = Box<dyn Fn(usize, &mut Window, &mut App) -> ListItem>;

/// An Astryx list: a column of [`ListItem`] rows, with optional dividers,
/// markers and a header.
///
/// ```no_run
/// # use gpui_asterism::*;
/// List::new("settings")
///     .list_style(ListStyle::Decimal)
///     .item(ListItem::new("alerts", "Notifications").description("Manage your alerts"))
///     .item(ListItem::new("privacy", "Privacy").on_click(|_, _, _| {}));
/// ```
#[derive(IntoElement)]
pub struct List {
    id: ElementId,
    items: Vec<ListItem>,
    virtual_items: Option<(usize, BuildItem)>,
    density: ListDensity,
    dividers: bool,
    edge: ListEdge,
    header: Option<AnyElement>,
    /// The header's words, which name the list.
    header_text: Option<SharedString>,
    list_style: ListStyle,
    /// Markdown's marker, over `list_style`'s.
    marker: Option<ListMarker>,
    /// Whether nothing is cut at the list's sides, for a list whose rows
    /// never move aside (Astryx's `ListStaticContext`).
    unclipped: bool,
    start: i64,
    reorderable: Option<Reorderable>,
    animated_layout: bool,
    style: StyleRefinement,
}

impl List {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            items: Vec::new(),
            virtual_items: None,
            density: ListDensity::default(),
            dividers: false,
            edge: ListEdge::default(),
            header: None,
            header_text: None,
            list_style: ListStyle::default(),
            marker: None,
            unclipped: false,
            start: 1,
            reorderable: None,
            animated_layout: false,
            style: StyleRefinement::default(),
        }
    }

    #[must_use]
    pub fn item(mut self, item: ListItem) -> Self {
        self.items.push(item);
        self
    }

    #[must_use]
    pub fn items(mut self, items: impl IntoIterator<Item = ListItem>) -> Self {
        self.items.extend(items);
        self
    }

    /// `count` rows for a long list, in place of [`item`](Self::item) and
    /// [`items`](Self::items): `item` builds the row at an index, and is
    /// asked only for the rows in view, a few past them and the one holding
    /// focus. The list is as tall as all its rows, so place it in a
    /// container that scrolls.
    ///
    /// Every row takes the height of the first, so either all have a
    /// description or none does. A [`reorderable`](Self::reorderable) list
    /// still builds every row.
    ///
    /// ```no_run
    /// # use gpui_asterism::*;
    /// # let handle = ScrollHandle::new();
    /// div()
    ///     .id("people")
    ///     .size_full()
    ///     .overflow_y_scroll()
    ///     .track_scroll(&handle)
    ///     .contain_scroll(&handle)
    ///     .child(List::new("list").virtual_items(10_000, |index, _, _| {
    ///         ListItem::new(index, format!("Person {index}"))
    ///     }));
    /// ```
    #[must_use]
    pub fn virtual_items(
        mut self,
        count: usize,
        item: impl Fn(usize, &mut Window, &mut App) -> ListItem + 'static,
    ) -> Self {
        self.virtual_items = Some((count, Box::new(item)));
        self
    }

    #[must_use]
    pub fn density(mut self, density: ListDensity) -> Self {
        self.density = density;
        self
    }

    /// Draw a line between rows; rows lose their rounded corners.
    #[must_use]
    pub fn dividers(mut self, dividers: bool) -> Self {
        self.dividers = dividers;
        self
    }

    #[must_use]
    pub fn edge(mut self, edge: ListEdge) -> Self {
        self.edge = edge;
        self
    }

    /// Content above the rows, such as a heading. A string, [`Text`] or
    /// [`Heading`] header also names the list for assistive technology.
    ///
    /// [`Text`]: super::Text
    /// [`Heading`]: super::Heading
    #[must_use]
    pub fn header(mut self, header: impl IntoElement + 'static) -> Self {
        self.header_text = plain_text(&header);
        self.header = Some(header.into_any_element());
        self
    }

    /// Names the list without drawing a header, whose space under it stays,
    /// as with a `VisuallyHidden` header of Astryx's.
    #[must_use]
    pub(super) fn hidden_header(mut self, name: SharedString) -> Self {
        self.header_text = Some(name);
        self.header = Some(div().into_any_element());
        self
    }

    #[must_use]
    pub fn list_style(mut self, list_style: ListStyle) -> Self {
        self.list_style = list_style;
        self
    }

    /// A marker of Markdown's: a number too wide for its column hangs out of
    /// the list.
    #[must_use]
    pub(crate) fn marker(mut self, marker: ListMarker) -> Self {
        self.marker = Some(marker);
        self.unclipped()
    }

    #[must_use]
    pub(crate) fn unclipped(mut self) -> Self {
        self.unclipped = true;
        self
    }

    /// The first row's number with [`ListStyle::Decimal`]; 1 by default.
    #[must_use]
    pub fn start(mut self, start: i64) -> Self {
        self.start = start;
        self
    }

    /// Makes the rows reorderable: each row with an
    /// [`item_key`](ListItem::item_key) that `reorderable` lets move ends
    /// with a reorder handle.
    #[must_use]
    pub fn reorderable(mut self, reorderable: Reorderable) -> Self {
        self.reorderable = Some(reorderable);
        self
    }

    /// Glides the rows to their new places when some are added, removed or
    /// moved, and what comes after the list along with them. A row is told
    /// by its [`item_key`](ListItem::item_key): one without a key is in its
    /// place at once, as are all [`virtual_items`](Self::virtual_items).
    #[must_use]
    pub fn animated_layout(mut self, animated: bool) -> Self {
        self.animated_layout = animated;
        self
    }
}

impl Styled for List {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for List {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        let edge = self.edge;
        // 'outset' and 'bleed' reach into the padding of the container the
        // list sits in; with none they look like 'padded'.
        let container = matches!(edge, ListEdge::Outset | ListEdge::Bleed)
            .then(|| container::current(cx))
            .flatten()
            .unwrap_or_default();
        let [_, reach_end, _, reach_start] = container.padding;
        // A bleeding list's end rows take the container's corners less its
        // block padding; with a header the header sits at the top corners.
        let corners = if edge == ListEdge::Bleed {
            let [tl, tr, br, bl] = container.corners;
            let [top, _, bottom, _] = container.padding;
            let top_corner = |r: f32| {
                if self.header.is_some() {
                    0.0
                } else {
                    (r - top).max(0.0)
                }
            };
            [
                top_corner(tl),
                top_corner(tr),
                (br - bottom).max(0.0),
                (bl - bottom).max(0.0),
            ]
        } else {
            [0.0; 4]
        };

        let mut items = self.items;
        // A reorder measures and moves every row, so it needs them all.
        let virtual_items = match self.virtual_items {
            Some((count, item)) if self.reorderable.is_some() => {
                items = (0..count).map(|i| item(i, window, cx)).collect();
                None
            }
            virtual_items => virtual_items,
        };
        let count = virtual_items
            .as_ref()
            .map_or(items.len(), |(count, _)| *count);
        let session = self.reorderable.map(|reorderable| {
            let rows = items
                .iter()
                .map(|item| (item.item_key.clone(), item.label.clone()));
            Session::new(&self.id, reorderable, rows, window, cx)
        });
        let mut rows = Rows {
            count,
            density: self.density,
            dividers: self.dividers,
            edge,
            marker: self.marker.or(ListMarker::of(self.list_style)),
            start: self.start,
            column: t.space.s4,
            corners,
            reach: [reach_start, reach_end],
        };
        // Numbered rows share one marker column, as wide as the widest
        // number less the row inset it hangs into, and at least spacing-4.
        if self.marker.is_none() && self.list_style == ListStyle::Decimal && count > 0 {
            let mut widen = |i: usize, item: &ListItem| {
                let props = item.theme_props(self.density);
                let themed = t.component(Component::Item, &props);
                let [inset, _] = insets(&t, &themed, self.density, edge);
                if let Some(Marker::Number(number)) = rows.marker(i, &t, window, cx) {
                    rows.column = rows.column.max(number.advance - inset);
                }
            };
            if virtual_items.is_some() {
                // Digits are all as wide, so the first or the last is widest.
                let item = ListItem::new("", "");
                widen(0, &item);
                widen(count - 1, &item);
            } else {
                for (i, item) in items.iter().enumerate() {
                    widen(i, item);
                }
            }
        }

        let glide = (self.animated_layout && virtual_items.is_none()).then(|| {
            let keys = items.iter().map(|item| item.item_key.clone()).collect();
            Glide::new(&self.id, keys, window, cx)
        });
        let gap = if self.dividers { 0.0 } else { t.space.s0_5 };
        let children = if let Some((_, item)) = virtual_items {
            let build = move |i, window: &mut Window, cx: &mut App| {
                let mut item = item(i, window, cx);
                item.row = rows.context(i, window, cx);
                item.row.place = Some([i + 1, count]);
                item.into_any_element()
            };
            // The last row draws no divider.
            let trim = if self.dividers {
                t.size.border_width
            } else {
                0.0
            };
            let rows = VirtualRows::new("rows", count, build, cx)
                .gap(gap)
                .last_trim(trim);
            vec![rows.into_any_element()]
        } else {
            let children = items
                .into_iter()
                .enumerate()
                .map(|(i, mut item)| {
                    item.row = rows.context(i, window, cx);
                    item.row.reorder = session.as_ref().and_then(|s| s.row(i));
                    let rtl = item.rtl.unwrap_or_else(mirror::is_rtl);
                    let key = item.item_key.clone();
                    let row = mirror::in_direction(rtl, || item);
                    match &glide {
                        Some(glide) => glide.row(&key, row),
                        None => row,
                    }
                })
                .collect();
            let mut children = match &session {
                Some(session) => session.arrange(children, window, cx),
                None => children,
            };
            children.extend(glide.as_ref().map(Glide::above));
            children
        };

        let list = div()
            .when_some(session, |this, session| {
                this.relative()
                    .on_children_prepainted(move |children, _, cx| {
                        session.measure_rows(&children, count, cx);
                    })
            })
            .id(self.id)
            .role(Role::List)
            .when_some(self.header_text, |this, name| this.aria_label(name))
            .flex()
            .flex_col()
            .when(!self.dividers, |this| this.gap(px(t.space.s0_5)))
            .ml(px(-reach_start))
            .mr(px(-reach_end))
            .children(children)
            .into_any_element();
        let list = match &glide {
            Some(glide) => glide.list(list),
            None => list,
        };
        let style = self.style;
        // Astryx's numbered list is a grid whose labels take `minmax(0, 1fr)`.
        let numbered = rows.marker.is_some_and(|m| m.number(1).is_some());
        div()
            .flex()
            .flex_col()
            .when(numbered, |this| this.min_w_0())
            .when_some(self.header, |this, header| {
                this.child(div().mb(px(t.space.s2)).child(header))
            })
            // A row's focus ring would show past the list's sides, where
            // Astryx's list clips it (`overflow-inline: clip`).
            .child(if self.unclipped {
                list
            } else {
                InlineClip { child: list }.into_any_element()
            })
            .map(|mut this| {
                this.style().refine(&style);
                this
            })
    }
}

/// What a [`List`]'s rows share.
#[derive(Clone, Copy)]
struct Rows {
    count: usize,
    density: ListDensity,
    dividers: bool,
    edge: ListEdge,
    marker: Option<ListMarker>,
    start: i64,
    /// The width of the numbers' column.
    column: f32,
    /// The container corners a bleeding list takes.
    corners: [f32; 4],
    reach: [f32; 2],
}

impl Rows {
    /// Row `index`'s marker, a number with its width in tabular figures.
    fn marker(&self, index: usize, t: &Tokens, window: &Window, cx: &App) -> Option<Marker> {
        let marker = self.marker?;
        let Some(number) = marker.number(self.start + index as i64) else {
            return Some(Marker::Dot(marker));
        };
        let text: SharedString = format!("{number}.").into();
        let advance = number_advance(&text, cx.theme().body_font(), &t.text.body, t, window);
        Some(Marker::Number(Number {
            text,
            advance,
            column: self.column,
        }))
    }

    fn context(&self, index: usize, window: &Window, cx: &App) -> RowContext {
        let (first, last) = (index == 0, index + 1 == self.count);
        let [tl, tr, br, bl] = self.corners;
        let corner = |at_end: bool, corner: f32| if at_end { corner } else { 0.0 };
        RowContext {
            density: self.density,
            dividers: self.dividers,
            edge: self.edge,
            marker: self.marker(index, &cx.tokens(), window, cx),
            first,
            last,
            corners: [
                corner(first, tl),
                corner(first, tr),
                corner(last, br),
                corner(last, bl),
            ],
            reach: self.reach,
            reorder: None,
            place: None,
        }
    }
}

/// One row of a [`List`], Astryx's `ListItem`.
///
/// With [`ListItem::on_click`] or [`ListItem::href`] the row is a button or
/// link: it hovers, presses and takes keyboard focus.
#[derive(IntoElement)]
pub struct ListItem {
    id: ElementId,
    label: SharedString,
    /// What is drawn in place of the label's text.
    content: Option<AnyElement>,
    task: Option<AnyElement>,
    description: Option<SharedString>,
    start_content: Option<AnyElement>,
    end_content: Option<AnyElement>,
    on_click: Option<ClickHandler>,
    href: Option<SharedString>,
    align: ItemAlign,
    disabled: bool,
    selected: bool,
    item_key: Option<SharedString>,
    control: Option<RowControl>,
    rtl: Option<bool>,
    /// What stands in the row's place among the others: a group's heading.
    heading: Option<AnyElement>,
    padding_inline: Option<f32>,
    handle_tooltip: Option<SharedString>,
    themed_as: Option<(Component, ThemeProps)>,
    row: RowContext,
}

/// A row whose control sits in its content (a `CheckboxListItem`'s
/// checkbox): the row is a press target, not a tab stop, and a press on it
/// that a control inside does not claim runs `on_press`.
pub(crate) struct RowControl {
    /// `None` for a row that hovers and presses but changes nothing.
    pub(crate) on_press: Option<ClickHandler>,
    /// The row's hover group, which its control's press layer reads.
    pub(crate) group: SharedString,
    /// The control's focus: the row rings while it shows.
    pub(crate) focus: ControlFocus,
}

impl ListItem {
    /// A row; `label` is its text, truncated to one line, and its
    /// accessible name.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            content: None,
            task: None,
            description: None,
            start_content: None,
            end_content: None,
            on_click: None,
            href: None,
            align: ItemAlign::default(),
            disabled: false,
            selected: false,
            item_key: None,
            control: None,
            rtl: None,
            heading: None,
            padding_inline: None,
            handle_tooltip: None,
            themed_as: None,
            row: RowContext::default(),
        }
    }

    /// Takes a theme's rules for `component` too, which draws the row.
    #[must_use]
    pub(super) fn themed_as(mut self, component: Component, props: ThemeProps) -> Self {
        self.themed_as = Some((component, props));
        self
    }

    /// A heading over the rows after it, drawn alone in a row's place.
    #[must_use]
    pub(super) fn heading(id: impl Into<ElementId>, heading: impl IntoElement) -> Self {
        let mut row = Self::new(id, "");
        row.heading = Some(heading.into_any_element());
        row
    }

    /// The room at the row's sides, unless the theme sets its own.
    #[must_use]
    pub(super) fn padding_inline(mut self, padding: f32) -> Self {
        self.padding_inline = Some(padding);
        self
    }

    /// A tooltip on the row's reorder handle.
    #[must_use]
    pub(super) fn handle_tooltip(mut self, tooltip: SharedString) -> Self {
        self.handle_tooltip = Some(tooltip);
        self
    }

    /// Lays the row out right to left if `rtl` and left to right if not, in
    /// either page: its `dir`. What it holds is built in that direction.
    #[must_use]
    pub(crate) fn direction(mut self, rtl: bool) -> Self {
        self.rtl = Some(rtl);
        self
    }

    /// Draws `content`, of any height, in place of the label, which still
    /// names the row's controls.
    #[must_use]
    pub(crate) fn content(mut self, content: impl IntoElement) -> Self {
        self.content = Some(content.into_any_element());
        self
    }

    /// Draws `checkbox` in place of the list's marker.
    #[must_use]
    pub(crate) fn task(mut self, checkbox: impl IntoElement) -> Self {
        self.task = Some(checkbox.into_any_element());
        self
    }

    /// Supporting text under the label, truncated to one line.
    #[must_use]
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// Content before the label, such as an icon or avatar.
    #[must_use]
    pub fn start_content(mut self, content: impl IntoElement) -> Self {
        self.start_content = Some(content.into_any_element());
        self
    }

    /// Content at the row's end, such as a badge or chevron.
    #[must_use]
    pub fn end_content(mut self, content: impl IntoElement) -> Self {
        self.end_content = Some(content.into_any_element());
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

    /// Makes the row a link that opens `href` with the platform.
    #[must_use]
    pub fn href(mut self, href: impl Into<SharedString>) -> Self {
        self.href = Some(href.into());
        self
    }

    #[must_use]
    pub fn align(mut self, align: ItemAlign) -> Self {
        self.align = align;
        self
    }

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

    /// The row's key in a [`List::reorderable`] list: the key a move
    /// reports. A row without one has no reorder handle and keeps its place.
    #[must_use]
    pub fn item_key(mut self, key: impl Into<SharedString>) -> Self {
        self.item_key = Some(key.into());
        self
    }

    /// Makes the row a press target for the control in its content.
    #[must_use]
    pub(crate) fn control(mut self, control: RowControl) -> Self {
        self.control = Some(control);
        self
    }

    /// The props Astryx's `Item` passes its theme.
    fn theme_props(&self, density: ListDensity) -> Vec<(&'static str, &'static str)> {
        let mut props = vec![
            ("density", density.astryx_name()),
            ("align", self.align.astryx_name()),
        ];
        if self.selected {
            props.push(("selected", "selected"));
        }
        if self.disabled {
            props.push(("disabled", "disabled"));
        }
        props
    }
}

/// What a [`List`] tells each of its rows.
#[derive(Default)]
struct RowContext {
    density: ListDensity,
    dividers: bool,
    edge: ListEdge,
    marker: Option<Marker>,
    first: bool,
    last: bool,
    /// The container corners a bleeding row takes: top-left, top-right,
    /// bottom-right, bottom-left.
    corners: [f32; 4],
    /// How far the list reaches into its container's padding: start, end.
    reach: [f32; 2],
    /// The row's part in a reorderable list's reorder, when it has a handle.
    reorder: Option<RowReorder>,
    /// The row's number and how many there are, for assistive technology
    /// where not all of them are in the tree.
    place: Option<[usize; 2]>,
}

enum Marker {
    /// A disc, circle or square.
    Dot(ListMarker),
    Number(Number),
    /// A Markdown task's checkbox, in the marker's place.
    Task(AnyElement),
}

struct Number {
    text: SharedString,
    /// The number's width in tabular figures.
    advance: f32,
    /// The width of the list's shared marker column.
    column: f32,
}

impl RenderOnce for ListItem {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        pointer_through(self.disabled, self.draw(window, cx))
    }
}

impl ListItem {
    fn draw(mut self, window: &mut Window, cx: &mut App) -> AnyElement {
        if let Some(heading) = self.heading.take() {
            return heading;
        }
        let base = cx.tokens();
        let props = self.theme_props(self.row.density);
        let mut row = self.row;
        let reorder = row.reorder.take();
        let themed = base.component(Component::Item, &props);
        // A theme's item rules (a selected row's secondary text) reach the
        // row's content.
        let own = self
            .themed_as
            .take()
            .and_then(|(component, props)| scoped_tokens(&base, component, &props, cx));
        let scoped =
            scoped_tokens(own.as_ref().unwrap_or(&base), Component::Item, &props, cx).or(own);
        let t = scoped.clone().unwrap_or_else(|| base.clone());
        let c = &t.color;
        let [inset_start, inset_end] = match self.padding_inline {
            Some(padding) if themed_padding_inline(&themed).is_none() => [padding; 2],
            _ => insets(&t, &themed, row.density, row.edge),
        };
        let [reach_start, reach_end] = row.reach;
        let (margin, padding) = match row.edge {
            // The row steps back in by what its inset does not fill of the
            // container's padding.
            ListEdge::Outset => (
                [
                    (reach_start - inset_start).max(0.0),
                    (reach_end - inset_end).max(0.0),
                ],
                [inset_start, inset_end],
            ),
            ListEdge::Bleed => (
                [0.0; 2],
                [reach_start.max(inset_start), reach_end.max(inset_end)],
            ),
            ListEdge::Padded | ListEdge::Flush => ([0.0; 2], [inset_start, inset_end]),
        };
        let corners = if row.edge == ListEdge::Bleed {
            row.corners
        } else if row.dividers {
            [0.0; 4]
        } else {
            [t.radius.element; 4]
        };
        let block = match row.density {
            ListDensity::Compact => t.space.s1,
            ListDensity::Balanced => t.space.s2,
            ListDensity::Spacious => t.space.s3,
        };
        let line = t.text.body.line_height();
        let disabled = self.disabled;
        let first_line = self.align == ItemAlign::FirstLine;
        let divider = (row.dividers && !row.last).then_some(t.size.border_width);

        // With `first-line` a slot centers its content against a line of
        // label text, whose baseline the row aligns with the label's first.
        let slot = |content: AnyElement| {
            div()
                .flex()
                .flex_none()
                .when(first_line, |this| this.items_center().child(strut(line)))
                .child(content)
        };
        let description = self.description.clone();
        let content = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .when(disabled, |this| this.opacity(0.5))
            .child(
                div()
                    .type_style(&t.text.body)
                    .text_color(c.text_primary.hsla())
                    .map(|this| match self.content {
                        Some(content) => this.child(scope(scoped.clone(), content)),
                        None => this
                            .overflow_hidden()
                            .child(truncated_line(self.label.clone())),
                    }),
            )
            .when_some(self.description, |this, description| {
                this.child(
                    div()
                        .type_style(&t.text.supporting)
                        .font_weight(FontWeight(t.font.weight.normal))
                        .text_color(c.text_secondary.hsla())
                        .overflow_hidden()
                        .child(truncated_line(description)),
                )
            });
        // A reorder handle joins the end slot, or without end content ends
        // the row as the end slot would.
        let in_row = self.end_content.is_none().then_some(self.align);
        let mut handle = reorder
            .as_ref()
            .map(|r| r.handle(&self.label, disabled, in_row, inset_end, &t, window, cx))
            .map(|handle| match self.handle_tooltip {
                Some(tooltip) => Tooltip::new((self.id.clone(), "handle-tooltip"), handle)
                    .content(tooltip)
                    .into_any_element(),
                None => handle,
            });
        let dragged = reorder.as_ref().is_some_and(|r| r.is_dragged(cx));
        let handle_pressed = reorder.as_ref().is_some_and(|r| r.is_pressed(cx));
        let mut children: Vec<AnyElement> = Vec::new();
        let baseline =
            first_line.then(|| body_baseline(cx.theme().body_font(), &t.text.body, &t, window));
        let task = self.task.map(Marker::Task);
        children.extend(
            row.marker
                .map(|m| marker(task.unwrap_or(m), &t, line, baseline, cx)),
        );
        children.extend(
            self.start_content
                .map(|e| slot(scope(scoped.clone(), e)).into_any_element()),
        );
        children.push(content.into_any_element());
        children.extend(self.end_content.map(|e| {
            slot(scope(scoped, e))
                .ml_auto()
                .when(disabled, |this| this.opacity(0.5))
                .children(handle.take())
                .into_any_element()
        }));
        children.extend(handle);
        // The dragged row has a background, as Astryx's preview takes the
        // background painted behind the list: a card's inside one.
        let behind = if container::current(cx).is_some() {
            c.background_card
        } else {
            c.background_body
        };

        let mut layout = RowLayout {
            align: self.align,
            gap: t.space.s2,
            block,
            padding,
            margin,
            corners,
            divider: divider.map(|w| (w, c.border)),
            fill: self
                .selected
                .then_some(c.accent_muted)
                .or(dragged.then_some(behind)),
            place: row.place,
        };

        if let Some(control) = self.control {
            let fill = layout.fill.unwrap_or(Color::rgba(0));
            let hover = c.overlay_hover.over(fill).hsla();
            let pressed = c.overlay_pressed.over(fill).hsla();
            let tint = (row.dividers && !row.first && !disabled).then(|| {
                tint_above(
                    &self.id,
                    t.size.border_width,
                    divider,
                    [c.overlay_hover, c.overlay_pressed],
                    window,
                    cx,
                )
            });
            let nested = NestedPress::of(&self.id, window, cx);
            let ring = control
                .focus
                .ring(&t, t.focus.outline_color, corners[0], 0.0)
                .map(|ring| match divider {
                    Some(width) => ring.bottom(px(-(t.focus.outline_offset
                        + t.focus.outline_width
                        + width))),
                    None => ring,
                });
            // A filled (checked) row keeps its fill: Astryx's selected
            // background replaces the row's overlay color.
            let overlay = layout.fill.is_none();
            return layout
                .apply(div().id(self.id), &t, cx)
                .group(control.group)
                .role(Role::ListItem)
                .when(!disabled, |this| {
                    this.cursor_pointer()
                        .when(overlay, |this| {
                            this.hover(move |s| s.bg(hover))
                                .active(move |s| s.bg(pressed))
                        })
                        .on_any_mouse_down(nested.watch())
                        .when_some(control.on_press, |this, on_press| {
                            this.on_click(move |event, window, cx| {
                                if nested.is_on_surface(event, window, cx) {
                                    on_press(event, window, cx);
                                }
                            })
                        })
                })
                .children(tint)
                .children(children)
                .children(ring)
                .into_any_element();
        }

        let selected = self.selected;
        if self.on_click.is_none() && self.href.is_none() {
            return layout
                .apply(div().id(self.id), &t, cx)
                .when(dragged, |this| this.opacity(MOVING_OPACITY))
                .role(Role::ListItem)
                .aria_label(self.label)
                .when(selected || disabled, |this| {
                    this.aria(move |node| {
                        if selected {
                            node.set_aria_current(AriaCurrent::True);
                        }
                        if disabled {
                            node.set_disabled();
                        }
                    })
                })
                .when_some(description, |this, text| this.aria_description(text))
                .children(children)
                .into_any_element();
        }

        let focus = ControlFocus::new(&self.id, disabled, window, cx);
        let nested = NestedPress::of(&self.id, window, cx);
        let fill = layout.fill.unwrap_or(Color::rgba(0));
        // A row with a fill keeps it under the hover and pressed overlays.
        let hover = c.overlay_hover.over(fill).hsla();
        let pressed = c.overlay_pressed.over(fill).hsla();
        // Insets start at the padding box, which a divider ends above.
        let ring =
            focus
                .ring(&t, t.focus.outline_color, corners[0], 0.0)
                .map(|ring| match divider {
                    Some(width) => ring.bottom(px(-(t.focus.outline_offset
                        + t.focus.outline_width
                        + width))),
                    None => ring,
                });

        let tint = (row.dividers && !row.first && !disabled).then(|| {
            tint_above(
                &self.id,
                t.size.border_width,
                divider,
                [c.overlay_hover, c.overlay_pressed],
                window,
                cx,
            )
        });

        let on_click = self.on_click;
        let href = self.href;
        let is_link = href.is_some();
        // Only assistive technology notices the item around the control.
        let place = layout.place.take();
        let item = window.is_a11y_active().then(|| {
            div()
                .id((self.id.clone(), "item"))
                .role(Role::ListItem)
                .when_some(place, in_set)
                .flex()
                .flex_col()
        });
        let control = layout
            .apply(mirror::Button::new(self.id), &t, cx)
            .when(selected, |this| this.aria_current(AriaCurrent::True))
            .track_focus(&focus.handle)
            .disabled(disabled)
            .when(is_link, |this| this.role(Role::Link))
            .accessibility_label(self.label)
            .when_some(description, |this, text| this.aria_description(text))
            .when(dragged, |this| this.opacity(MOVING_OPACITY))
            .when(!disabled && !dragged, |this| {
                // A press on the row's handle is the handle's own: the row
                // keeps its hover paint (`cancelNestedPress`, which the row
                // runs in the capture phase).
                let active = if handle_pressed { hover } else { pressed };
                this.cursor_pointer()
                    .hover(move |s| s.bg(hover))
                    .active(move |s| s.bg(active))
                    .when(handle_pressed, |this| this.bg(hover))
            })
            .on_any_mouse_down(nested.watch())
            .when_some(href.clone().filter(|_| !disabled), |this, href| {
                let nested = nested.clone();
                this.on_middle_click(move |event, _, cx| {
                    if !nested.claimed(event) {
                        open_href(&href, cx);
                    }
                })
            })
            .on_click(move |event, window, cx| {
                if !nested.is_on_surface(event, window, cx) {
                    return;
                }
                if let Some(href) = &href {
                    open_href(href, cx);
                }
                if let Some(on_click) = &on_click {
                    on_click(event, window, cx);
                }
            })
            .children(tint)
            .children(children)
            .children(ring);
        match item {
            Some(item) => item.child(control).into_any_element(),
            None => control.into_any_element(),
        }
    }
}

/// The row's place among the others, for assistive technology.
fn in_set<E: StatefulInteractiveElement>(row: E, [number, count]: [usize; 2]) -> E {
    row.aria_position_in_set(number).aria_size_of_set(count)
}

/// The box of an Astryx `Item` row.
struct RowLayout {
    align: ItemAlign,
    gap: f32,
    block: f32,
    /// Inline padding: start, end.
    padding: [f32; 2],
    /// Inline margin: start, end.
    margin: [f32; 2],
    corners: [f32; 4],
    divider: Option<(f32, Color)>,
    fill: Option<Color>,
    place: Option<[usize; 2]>,
}

impl RowLayout {
    fn apply<E: Styled + StatefulInteractiveElement>(&self, row: E, t: &Tokens, cx: &App) -> E {
        let [tl, tr, br, bl] = self.corners;
        let row = match self.place {
            Some(place) => in_set(row, place),
            None => row,
        };
        let row = row
            .relative()
            .flex()
            .flex_row()
            .justify_start()
            .gap(px(self.gap))
            .pt(px(self.block))
            .pb(px(self.block))
            .pl(px(self.padding[0]))
            .pr(px(self.padding[1]))
            .ml(px(self.margin[0]))
            .mr(px(self.margin[1]))
            .rounded_tl(px(tl))
            .rounded_tr(px(tr))
            .rounded_br(px(br))
            .rounded_bl(px(bl))
            .font_stack(cx.theme().body_font())
            .type_style(&t.text.body)
            .font_weight(FontWeight(t.font.weight.normal))
            .text_color(t.color.text_primary.hsla());
        let row = match self.align {
            ItemAlign::Center => row.items_center(),
            ItemAlign::Start => row.items_start(),
            ItemAlign::FirstLine => row.items_baseline(),
        };
        let row = match self.divider {
            Some((width, color)) => row.border_b(px(width)).border_color(color.hsla()),
            None => row,
        };
        match self.fill {
            Some(fill) => row.bg(fill.hsla()),
            None => row,
        }
    }
}

/// A row's inline inset (start, end): a theme's inline padding on `item`,
/// else none for 'flush', else spacing-2 (spacing-3 when spacious).
fn insets(
    t: &Tokens,
    themed: &ComponentStyle<'_>,
    density: ListDensity,
    edge: ListEdge,
) -> [f32; 2] {
    themed_padding_inline(themed).unwrap_or(match (edge, density) {
        (ListEdge::Flush, _) => [0.0; 2],
        (_, ListDensity::Spacious) => [t.space.s3; 2],
        _ => [t.space.s2; 2],
    })
}

/// A zero-width line of label text: what a `first-line` row aligns on the
/// label's first line (Astryx's `firstLineSlot` strut). Taffy takes a box's
/// baseline from its first child, and the bottom of a box without one, so
/// the strut's bottom meets the bottom of the label's first line.
pub(super) fn strut(line: f32) -> crate::mirror::Div {
    div().flex_none().w_0().h(px(line))
}

/// A row's marker, level with the label's first line: at the top of the row,
/// or, given the label's `baseline` in its line for a `first-line` row, on
/// the label's baseline, which a tall slot moves down.
fn marker(marker: Marker, t: &Tokens, line: f32, baseline: Option<f32>, cx: &App) -> AnyElement {
    let first_line = baseline.is_some();
    let color = t.color.text_primary.hsla();
    let place = |this: crate::mirror::Div| {
        if first_line {
            this.self_baseline()
        } else {
            this.self_start()
        }
    };
    match marker {
        Marker::Task(checkbox) => div()
            .flex()
            .flex_none()
            .self_start()
            .items_center()
            .h(px(line))
            .child(checkbox)
            .into_any_element(),
        Marker::Dot(shape) => div()
            .flex()
            .flex_none()
            .map(place)
            .justify_center()
            .w(px(t.space.s4))
            .map(|this| match baseline {
                Some(_) => this.items_start().child(strut(line)),
                None => this.items_center().mt(px((line - MARKER_DOT) / 2.0)),
            })
            .child(
                div()
                    .size(px(MARKER_DOT))
                    // A box of no text sits on the baseline by its bottom
                    // edge, as the dot's does on Astryx web.
                    .when_some(baseline, |dot, baseline| dot.mt(px(baseline - MARKER_DOT)))
                    .when(shape != ListMarker::Square, |dot| {
                        dot.rounded(px(MARKER_DOT / 2.0))
                    })
                    .map(|dot| match shape {
                        ListMarker::Circle => dot.border_1().border_color(color),
                        _ => dot.bg(color),
                    }),
            )
            .into_any_element(),
        // The number ends where the column ends, so the periods line up; a
        // wide one reaches back into the row's inset.
        Marker::Number(number) => div()
            .flex()
            .flex_none()
            .map(place)
            .justify_end()
            .w(px(number.column))
            .font_stack(cx.theme().body_font())
            .type_style(&t.text.body)
            .font_weight(FontWeight(t.font.weight.normal))
            .font_features(tabular_figures())
            .text_color(color)
            .whitespace_nowrap()
            .child(
                div()
                    .flex_none()
                    .w(px(number.advance))
                    .child(wrapped_text(number.text).said_elsewhere()),
            )
            .into_any_element(),
    }
}

/// `text` laid out on one line in the body font.
fn body_line(
    text: &str,
    features: FontFeatures,
    font: &FontStack,
    style: &TypeStyle,
    t: &Tokens,
    window: &Window,
) -> Arc<LineLayout> {
    let run = TextRun {
        len: text.len(),
        font: Font {
            family: font.family.clone(),
            features,
            fallbacks: Some(font.fallbacks.clone()),
            weight: FontWeight(t.font.weight.normal),
            style: FontStyle::Normal,
        },
        color: gpui::black(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    window
        .text_system()
        .layout_line(text, px(style.size), &[run], None)
}

/// A number's width in the body font, in tabular figures.
fn number_advance(
    text: &SharedString,
    font: &FontStack,
    style: &TypeStyle,
    t: &Tokens,
    window: &Window,
) -> f32 {
    f32::from(body_line(text, tabular_figures(), font, style, t, window).width)
}

/// How far below the top of a line of body text its baseline lies, as GPUI
/// places it: half the leading, then the font's ascent.
fn body_baseline(font: &FontStack, style: &TypeStyle, t: &Tokens, window: &Window) -> f32 {
    let line = body_line("x", FontFeatures::default(), font, style, t, window);
    let (ascent, descent) = (f32::from(line.ascent), f32::from(line.descent));
    (style.line_height() - ascent - descent) / 2.0 + ascent
}

/// Astryx's `overDividers` press style: while a row after the first in a list
/// with dividers is hovered or pressed, its overlay tints the strip one
/// divider tall above it, over the divider of the row before. CSS paints it
/// as a shadow outside the row only. GPUI resolves `hover` and `active` per
/// element and paints a shadow under its box too, so this canvas follows the
/// pointer itself, as GPUI's `active` style does, and paints the shadow with
/// [`paint_outside`]. Add it as the row's first child.
fn tint_above(
    id: &ElementId,
    width: f32,
    divider: Option<f32>,
    [hover, pressed]: [Color; 2],
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement + use<> {
    let down = window
        .use_keyed_state(ElementId::from((id.clone(), "tint-above")), cx, |_, _| {
            Rc::new(Cell::new(false))
        })
        .read(cx)
        .clone();
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |bounds, hitbox, window, _| {
            let release = down.clone();
            window.on_mouse_event(move |_: &MouseUpEvent, phase, window, _| {
                if phase == DispatchPhase::Capture && release.replace(false) {
                    window.refresh();
                }
            });
            let (press, target) = (down.clone(), hitbox.clone());
            window.on_mouse_event(move |_: &MouseDownEvent, phase, window, _| {
                if phase == DispatchPhase::Bubble
                    && !window.default_prevented()
                    && target.is_hovered(window)
                {
                    press.set(true);
                    window.refresh();
                }
            });
            let tint = if down.get() {
                pressed
            } else if hitbox.is_hovered(window) {
                hover
            } else {
                return;
            };
            let shadow = BoxShadow {
                color: tint.hsla(),
                offset: point(px(0.0), px(-width)),
                blur_radius: px(0.0),
                spread_radius: px(0.0),
                inset: false,
            };
            paint_outside(bounds, [0.0; 4], &[shadow], window);
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .right_0()
    .bottom(px(-divider.unwrap_or(0.0)))
}

/// Clips its child's paint and hits to its own left and right edges only,
/// like CSS `overflow-x: clip`; GPUI's overflow clips both axes.
struct InlineClip {
    child: AnyElement,
}

impl InlineClip {
    fn mask(bounds: Bounds<Pixels>) -> ContentMask<Pixels> {
        // Far enough to never cut a row's ring above or below the list.
        let far = px(1.0e6);
        ContentMask {
            bounds: Bounds::from_corners(
                point(bounds.left(), bounds.top() - far),
                point(bounds.right(), bounds.bottom() + far),
            ),
        }
    }
}

impl Element for InlineClip {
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
        window.with_content_mask(Some(Self::mask(bounds)), |window| {
            self.child.prepaint(window, cx);
        });
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        window.with_content_mask(Some(Self::mask(bounds)), |window| {
            self.child.paint(window, cx);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markers_count_as_css_counters_do() {
        let count = |marker: ListMarker, numbers: &[i64]| {
            numbers
                .iter()
                .filter_map(|&n| marker.number(n))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            count(ListMarker::LowerAlpha, &[1, 26, 27, 52, 703, 0, -3]),
            ["a", "z", "aa", "az", "aaa", "0", "-3"]
        );
        assert_eq!(
            count(ListMarker::LowerRoman, &[1, 4, 9, 14, 1994, 3999, 4000, 0]),
            ["i", "iv", "ix", "xiv", "mcmxciv", "mmmcmxcix", "4000", "0"]
        );
        assert_eq!(ListMarker::Square.number(1), None);
    }

    #[test]
    fn list_builder() {
        let list = List::new("steps")
            .density(ListDensity::Compact)
            .dividers(true)
            .edge(ListEdge::Bleed)
            .header(div())
            .list_style(ListStyle::Decimal)
            .start(3)
            .item(
                ListItem::new("a", "First")
                    .description("The first step")
                    .start_content(div())
                    .end_content(div())
                    .align(ItemAlign::FirstLine)
                    .selected(true),
            )
            .items([ListItem::new("b", "Second")
                .href("https://example.com")
                .on_click(|_, _, _| {})
                .disabled(true)]);
        assert_eq!(list.density, ListDensity::Compact);
        assert!(list.dividers && list.header.is_some());
        assert_eq!(list.edge, ListEdge::Bleed);
        assert_eq!(list.list_style, ListStyle::Decimal);
        assert_eq!(list.start, 3);
        assert_eq!(list.items.len(), 2);
        let [a, b] = &list.items[..] else {
            unreachable!()
        };
        assert_eq!(a.description.as_deref(), Some("The first step"));
        assert!(a.start_content.is_some() && a.end_content.is_some());
        assert_eq!(a.align, ItemAlign::FirstLine);
        assert!(a.selected && b.disabled);
        assert_eq!(b.href.as_deref(), Some("https://example.com"));
        assert!(b.on_click.is_some());
        assert_eq!(
            b.theme_props(ListDensity::Spacious),
            [
                ("density", "spacious"),
                ("align", "center"),
                ("disabled", "disabled")
            ]
        );
    }
}
