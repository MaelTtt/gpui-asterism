//! Astryx's `Stack`, `HStack`, `VStack` and `StackItem`: flex layout on the
//! spacing scale.

use asterism_tokens::{SpaceTokens, Tokens};
use gpui::{
    AnyElement, App, Axis, ElementId, InteractiveElement as _, IntoElement, ParentElement,
    Refineable as _, RenderOnce, ScrollHandle, StatefulInteractiveElement as _, StyleRefinement,
    Styled, Window, prelude::FluentBuilder as _, px,
};

use crate::mirror::{Div, div};

use super::{
    astryx_values,
    scroll_chain::{ContainScroll as _, scroll_handle},
};
use crate::{container, theme::ActiveTheme as _};

/// A step of Astryx's spacing scale, as its `gap` and `padding` take one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SpacingStep {
    S0,
    S0_5,
    S1,
    S1_5,
    S2,
    S3,
    S4,
    S5,
    S6,
    S8,
    S10,
}

astryx_values!(SpacingStep {
    S0 => "0",
    S0_5 => "0.5",
    S1 => "1",
    S1_5 => "1.5",
    S2 => "2",
    S3 => "3",
    S4 => "4",
    S5 => "5",
    S6 => "6",
    S8 => "8",
    S10 => "10",
});

impl SpacingStep {
    /// The step's `--spacing-*` length in the theme.
    pub fn px(self, t: &Tokens) -> f32 {
        let s: &SpaceTokens = &t.space;
        match self {
            Self::S0 => s.s0,
            Self::S0_5 => s.s0_5,
            Self::S1 => s.s1,
            Self::S1_5 => s.s1_5,
            Self::S2 => s.s2,
            Self::S3 => s.s3,
            Self::S4 => s.s4,
            Self::S5 => s.s5,
            Self::S6 => s.s6,
            Self::S8 => s.s8,
            Self::S10 => s.s10,
        }
    }
}

/// How a [`Stack`] places its children along an axis: the main axis takes
/// the first six, the cross axis start, center, end and stretch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StackAlign {
    Start,
    Center,
    End,
    /// Main axis: the space between the children.
    Between,
    /// Main axis: the space around each child.
    Around,
    /// Main axis: the space spread evenly, the edges included.
    Evenly,
    /// Cross axis: the children fill it.
    Stretch,
}

astryx_values!(StackAlign {
    Start => "start",
    Center => "center",
    End => "end",
    Between => "between",
    Around => "around",
    Evenly => "evenly",
    Stretch => "stretch",
});

/// Whether a [`Stack`]'s children wrap onto more lines.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum StackWrap {
    #[default]
    NoWrap,
    Wrap,
    /// Wrap, with the lines in reverse order.
    WrapReverse,
}

astryx_values!(StackWrap { NoWrap => "nowrap", Wrap => "wrap", WrapReverse => "wrap-reverse" });

/// A flex container, as Astryx's `Stack`: its children in a column (by
/// default) or a row, a [`gap`](Self::gap) and padding on the spacing scale
/// apart, aligned with [`h_align`](Self::h_align) and
/// [`v_align`](Self::v_align) in screen terms or [`justify`](Self::justify)
/// and [`align`](Self::align) along its axes. [`HStack`] and [`VStack`] fix
/// the direction. Size it with GPUI's `Styled` methods (`w`, `h`, `max_w`,
/// `min_h`).
///
/// ```no_run
/// # use gpui_asterism::*;
/// HStack::new()
///     .gap(SpacingStep::S2)
///     .v_align(StackAlign::Center)
///     .child(StackItem::new().size(StackItemSize::Fill).child(Text::new("report.pdf")))
///     .child(Button::new("open", "Open"));
/// ```
#[derive(IntoElement)]
pub struct Stack {
    direction: Axis,
    gap: Option<SpacingStep>,
    /// Top, right, bottom and left, each the most specific of an edge's,
    /// its axis's and the overall padding.
    padding: Option<SpacingStep>,
    padding_inline: Option<SpacingStep>,
    padding_block: Option<SpacingStep>,
    edges: [Option<SpacingStep>; 4],
    h_align: Option<StackAlign>,
    v_align: Option<StackAlign>,
    justify: Option<StackAlign>,
    align: Option<StackAlign>,
    wrap: StackWrap,
    id: Option<ElementId>,
    scrolls: bool,
    scroll_handle: Option<ScrollHandle>,
    style: StyleRefinement,
    children: Vec<AnyElement>,
}

impl Default for Stack {
    fn default() -> Self {
        Self::new()
    }
}

impl Stack {
    /// A vertical stack.
    pub fn new() -> Self {
        Self {
            direction: Axis::Vertical,
            gap: None,
            padding: None,
            padding_inline: None,
            padding_block: None,
            edges: [None; 4],
            h_align: None,
            v_align: None,
            justify: None,
            align: None,
            wrap: StackWrap::NoWrap,
            id: None,
            scrolls: false,
            scroll_handle: None,
            style: StyleRefinement::default(),
            children: Vec::new(),
        }
    }

    /// Its children in a column (vertical, the default) or a row.
    #[must_use]
    pub fn direction(mut self, direction: Axis) -> Self {
        self.direction = direction;
        self
    }

    /// The space between its children, rows and columns alike.
    #[must_use]
    pub fn gap(mut self, gap: SpacingStep) -> Self {
        self.gap = Some(gap);
        self
    }

    /// Padding on every edge.
    #[must_use]
    pub fn padding(mut self, padding: SpacingStep) -> Self {
        self.padding = Some(padding);
        self
    }

    /// Padding on the left and right edges, over [`padding`](Self::padding).
    #[must_use]
    pub fn padding_inline(mut self, padding: SpacingStep) -> Self {
        self.padding_inline = Some(padding);
        self
    }

    /// Padding on the left edge, over the inline padding.
    #[must_use]
    pub fn padding_inline_start(mut self, padding: SpacingStep) -> Self {
        self.edges[3] = Some(padding);
        self
    }

    /// Padding on the right edge, over the inline padding.
    #[must_use]
    pub fn padding_inline_end(mut self, padding: SpacingStep) -> Self {
        self.edges[1] = Some(padding);
        self
    }

    /// Padding on the top and bottom edges, over [`padding`](Self::padding).
    #[must_use]
    pub fn padding_block(mut self, padding: SpacingStep) -> Self {
        self.padding_block = Some(padding);
        self
    }

    /// Padding on the top edge, over the block padding.
    #[must_use]
    pub fn padding_block_start(mut self, padding: SpacingStep) -> Self {
        self.edges[0] = Some(padding);
        self
    }

    /// Padding on the bottom edge, over the block padding.
    #[must_use]
    pub fn padding_block_end(mut self, padding: SpacingStep) -> Self {
        self.edges[2] = Some(padding);
        self
    }

    /// Where its children sit across the screen, whichever its direction:
    /// over [`justify`](Self::justify) in a row and [`align`](Self::align)
    /// in a column. A value that does not apply to the axis (stretch along
    /// the main axis, between across) leaves it as it is.
    #[must_use]
    pub fn h_align(mut self, align: StackAlign) -> Self {
        self.h_align = Some(align);
        self
    }

    /// Where its children sit down the screen: over [`align`](Self::align)
    /// in a row and [`justify`](Self::justify) in a column.
    #[must_use]
    pub fn v_align(mut self, align: StackAlign) -> Self {
        self.v_align = Some(align);
        self
    }

    /// Where its children sit along its direction.
    #[must_use]
    pub fn justify(mut self, justify: StackAlign) -> Self {
        self.justify = Some(justify);
        self
    }

    /// Where its children sit across its direction.
    #[must_use]
    pub fn align(mut self, align: StackAlign) -> Self {
        self.align = Some(align);
        self
    }

    /// Whether its children wrap onto more lines.
    #[must_use]
    pub fn wrap(mut self, wrap: StackWrap) -> Self {
        self.wrap = wrap;
        self
    }

    /// Tells it from its siblings, so that rows which repeat may hold
    /// controls with the same ids.
    #[must_use]
    pub fn id(mut self, id: impl Into<ElementId>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// Scrolls content that overflows it (`isScrollable`); `id` is its
    /// [`id`](Self::id), which keeps its scroll offset across frames.
    #[must_use]
    pub fn scrollable(mut self, id: impl Into<ElementId>) -> Self {
        self.scrolls = true;
        self.id = Some(id.into());
        self
    }

    /// Scrolls with `handle` once it is [`scrollable`](Self::scrollable), so
    /// that the app can read and set how far.
    #[must_use]
    pub fn scroll_handle(mut self, handle: &ScrollHandle) -> Self {
        self.scroll_handle = Some(handle.clone());
        self
    }

    /// The main- and cross-axis alignment, resolved as Astryx resolves its
    /// screen-term and axis-term props.
    fn alignment(&self) -> (Option<StackAlign>, Option<StackAlign>) {
        let horizontal = self.direction == Axis::Horizontal;
        let h = self
            .h_align
            .or(if horizontal { self.justify } else { self.align });
        let v = self
            .v_align
            .or(if horizontal { self.align } else { self.justify });
        if horizontal { (h, v) } else { (v, h) }
    }

    /// Top, right, bottom and left padding.
    fn resolved_padding(&self) -> [Option<SpacingStep>; 4] {
        let block = self.padding_block.or(self.padding);
        let inline = self.padding_inline.or(self.padding);
        [
            self.edges[0].or(block),
            self.edges[1].or(inline),
            self.edges[2].or(block),
            self.edges[3].or(inline),
        ]
    }
}

/// A row: a [`Stack`] in the horizontal direction, as Astryx's `HStack`.
pub struct HStack;

impl HStack {
    #[allow(clippy::new_ret_no_self)]
    pub fn new() -> Stack {
        Stack::new().direction(Axis::Horizontal)
    }
}

/// A column: a [`Stack`] in the vertical direction, as Astryx's `VStack`.
pub struct VStack;

impl VStack {
    #[allow(clippy::new_ret_no_self)]
    pub fn new() -> Stack {
        Stack::new()
    }
}

impl Styled for Stack {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for Stack {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Stack {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        let (main, cross) = self.alignment();
        let [top, right, bottom, left] = self.resolved_padding().map(|p| p.map(|p| p.px(&t)));
        // The container around it is still what its children reach out to,
        // by their own place here.
        let children = match container::current(cx) {
            Some(around) => {
                let count = self.children.len();
                let placed = self.children.into_iter().enumerate();
                placed
                    .map(|(ix, child)| container::publish(around.at(ix, count), child))
                    .collect()
            }
            None => self.children,
        };
        let mut stack = div()
            .flex()
            .when(self.direction == Axis::Vertical, Div::flex_col)
            .when_some(self.gap, |this, gap| this.gap(px(gap.px(&t))))
            .when_some(top, |this, p| this.pt(px(p)))
            .when_some(right, |this, p| this.pr(px(p)))
            .when_some(bottom, |this, p| this.pb(px(p)))
            .when_some(left, |this, p| this.pl(px(p)))
            .map(|this| match main {
                Some(StackAlign::Start) => this.justify_start(),
                Some(StackAlign::Center) => this.justify_center(),
                Some(StackAlign::End) => this.justify_end(),
                Some(StackAlign::Between) => this.justify_between(),
                Some(StackAlign::Around) => this.justify_around(),
                Some(StackAlign::Evenly) => this.justify_evenly(),
                Some(StackAlign::Stretch) | None => this,
            })
            .map(|this| match cross {
                Some(StackAlign::Start) => this.items_start(),
                Some(StackAlign::Center) => this.items_center(),
                Some(StackAlign::End) => this.items_end(),
                Some(StackAlign::Stretch) => this.items_stretch(),
                _ => this,
            })
            .map(|this| match self.wrap {
                StackWrap::NoWrap => this.flex_nowrap(),
                StackWrap::Wrap => this.flex_wrap(),
                StackWrap::WrapReverse => this.flex_wrap_reverse(),
            })
            .children(children);
        stack.style().refine(&self.style);
        match self.id {
            Some(id) if self.scrolls => {
                let handle = self
                    .scroll_handle
                    .unwrap_or_else(|| scroll_handle(&id, window, cx));
                stack
                    .id(id)
                    .overflow_scroll()
                    .track_scroll(&handle)
                    .contain_scroll(&handle)
                    .show_scrollbar(&handle)
                    .into_any_element()
            }
            Some(id) => stack.id(id).into_any_element(),
            None => stack.into_any_element(),
        }
    }
}

/// How a [`StackItem`] takes up a [`Stack`]'s room along its direction.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum StackItemSize {
    /// Its own size: it neither grows nor shrinks.
    #[default]
    Static,
    /// The room left over.
    Fill,
}

astryx_values!(StackItemSize { Static => "static", Fill => "fill" });

/// A child of a [`Stack`] with its own sizing, as Astryx's `StackItem`: by
/// default it keeps its size; [`Fill`](StackItemSize::Fill) takes the room
/// left over. It may shrink below its content, so content can scroll or
/// truncate inside it.
#[derive(IntoElement)]
pub struct StackItem {
    size: StackItemSize,
    cross_align_self: Option<StackAlign>,
    scroll: Option<ElementId>,
    scroll_handle: Option<ScrollHandle>,
    style: StyleRefinement,
    children: Vec<AnyElement>,
}

impl Default for StackItem {
    fn default() -> Self {
        Self::new()
    }
}

impl StackItem {
    pub fn new() -> Self {
        Self {
            size: StackItemSize::Static,
            cross_align_self: None,
            scroll: None,
            scroll_handle: None,
            style: StyleRefinement::default(),
            children: Vec::new(),
        }
    }

    /// How it takes up the stack's room.
    #[must_use]
    pub fn size(mut self, size: StackItemSize) -> Self {
        self.size = size;
        self
    }

    /// Where it sits across the stack's direction, over the stack's own
    /// alignment: start, center, end or stretch.
    #[must_use]
    pub fn cross_align_self(mut self, align: StackAlign) -> Self {
        self.cross_align_self = Some(align);
        self
    }

    /// Scrolls content that overflows it; `id` keeps its scroll offset.
    #[must_use]
    pub fn scrollable(mut self, id: impl Into<ElementId>) -> Self {
        self.scroll = Some(id.into());
        self
    }

    /// Scrolls with `handle` once it is [`scrollable`](Self::scrollable), so
    /// that the app can read and set how far.
    #[must_use]
    pub fn scroll_handle(mut self, handle: &ScrollHandle) -> Self {
        self.scroll_handle = Some(handle.clone());
        self
    }
}

impl Styled for StackItem {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for StackItem {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for StackItem {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let mut item = div()
            .min_w_0()
            .min_h_0()
            .map(|this| match self.size {
                StackItemSize::Static => this.flex_grow_0().flex_shrink_0(),
                StackItemSize::Fill => this.flex_grow(1.0),
            })
            .map(|this| match self.cross_align_self {
                Some(StackAlign::Start) => this.self_start(),
                Some(StackAlign::Center) => this.self_center(),
                Some(StackAlign::End) => this.self_end(),
                Some(StackAlign::Stretch) => this.self_stretch(),
                _ => this,
            })
            .children(self.children);
        item.style().refine(&self.style);
        match self.scroll {
            Some(id) => {
                let handle = self
                    .scroll_handle
                    .unwrap_or_else(|| scroll_handle(&id, window, cx));
                item.id(id)
                    .overflow_scroll()
                    .track_scroll(&handle)
                    .contain_scroll(&handle)
                    .show_scrollbar(&handle)
                    .into_any_element()
            }
            None => item.into_any_element(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alignment_follows_the_direction_as_astryx_resolves_it() {
        let row = HStack::new()
            .justify(StackAlign::Between)
            .align(StackAlign::Center);
        assert_eq!(
            row.alignment(),
            (Some(StackAlign::Between), Some(StackAlign::Center))
        );
        let row = row.h_align(StackAlign::End);
        assert_eq!(
            row.alignment(),
            (Some(StackAlign::End), Some(StackAlign::Center))
        );
        let column = VStack::new()
            .h_align(StackAlign::Stretch)
            .justify(StackAlign::End);
        assert_eq!(
            column.alignment(),
            (Some(StackAlign::End), Some(StackAlign::Stretch))
        );
        let column = column.v_align(StackAlign::Center);
        assert_eq!(
            column.alignment(),
            (Some(StackAlign::Center), Some(StackAlign::Stretch))
        );
    }

    #[test]
    fn the_most_specific_padding_wins_per_edge() {
        let stack = Stack::new()
            .padding(SpacingStep::S1)
            .padding_inline(SpacingStep::S6)
            .padding_block_end(SpacingStep::S0);
        assert_eq!(
            stack.resolved_padding(),
            [
                Some(SpacingStep::S1),
                Some(SpacingStep::S6),
                Some(SpacingStep::S0),
                Some(SpacingStep::S6)
            ]
        );
        assert_eq!(Stack::new().resolved_padding(), [None; 4]);
    }

    #[test]
    fn builders_set_each_option() {
        let stack = Stack::new()
            .direction(Axis::Horizontal)
            .gap(SpacingStep::S2)
            .wrap(StackWrap::Wrap)
            .scrollable("list");
        assert_eq!(stack.direction, Axis::Horizontal);
        assert_eq!(stack.gap, Some(SpacingStep::S2));
        assert_eq!(stack.wrap, StackWrap::Wrap);
        assert!(stack.scrolls && stack.id.is_some());
        let item = StackItem::new()
            .size(StackItemSize::Fill)
            .cross_align_self(StackAlign::Center)
            .scrollable("item")
            .scroll_handle(&ScrollHandle::new());
        assert_eq!(item.size, StackItemSize::Fill);
        assert_eq!(item.cross_align_self, Some(StackAlign::Center));
        assert!(item.scroll.is_some() && item.scroll_handle.is_some());
    }
}
