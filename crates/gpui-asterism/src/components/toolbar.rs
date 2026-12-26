//! Astryx's `Toolbar`: a row of controls in start, center and end lanes,
//! on a [`Section`], whose arrow keys move between its controls.

use std::any::Any;

use gpui::{
    AnyElement, App, Axis, ElementId, IntoElement, ParentElement as _, Refineable as _, RenderOnce,
    SharedString, StatefulInteractiveElement as _, StyleRefinement, Styled, Window,
    prelude::FluentBuilder as _, px,
};

use crate::mirror::{self, Div, div};

use super::{
    Button, ElementSize, IconButton, OverflowList, Section, SectionDivider, SectionVariant,
    SpacingStep, Tab, TabList, one_stop::OneTabStop,
};
use crate::{
    container::{AlignsEdges, publish_scoped, publish_size},
    theme::ActiveTheme as _,
};

/// Whether a control has transparent padding that a container pulls in at
/// its edges (Astryx's `data-astryx-edge-comp`): a ghost button, a tab list
/// or a tab.
pub(crate) fn edge_compensated(element: &dyn Any) -> bool {
    element
        .downcast_ref::<Button>()
        .is_some_and(Button::is_ghost)
        || element
            .downcast_ref::<IconButton>()
            .is_some_and(IconButton::is_ghost)
        || element.is::<TabList>()
        || element.is::<Tab>()
}

/// One control in a lane, whether it is edge compensated and whether it is a
/// list that folds.
struct LaneItem {
    element: AnyElement,
    edge: bool,
    folds: bool,
}

impl LaneItem {
    fn new(element: impl IntoElement + 'static) -> Self {
        Self {
            edge: edge_compensated(&element),
            folds: (&element as &dyn Any).is::<OverflowList>(),
            element: element.into_any_element(),
        }
    }
}

/// A row of controls: a start lane, an optional center lane and an end
/// lane, on a transparent [`Section`] that reaches the edges of the
/// container it sits in.
///
/// Without center content, the start and end lanes sit at either end and
/// the end lane moves to a line of its own when both do not fit. With it,
/// the center content sits at the toolbar's middle while each side lane
/// takes half of the width it leaves. A ghost [`Button`] or a [`TabList`]
/// at a lane's outer edge is pulled toward the toolbar's edge by the
/// section's inline padding less spacing step 2, so its label lines up with
/// the content around the toolbar.
///
/// An [`OverflowList`] in the start lane folds to the width the end lane
/// leaves, rather than moving it to another line. With center content it
/// does not, as in Astryx.
///
/// The toolbar's size is the default size of the buttons in it. Left and
/// Right (Up and Down when vertical) move focus between its controls.
///
/// ```no_run
/// # use gpui_asterism::*;
/// Toolbar::new("document", "Document")
///     .start(Button::new("undo", "Undo").variant(ButtonVariant::Ghost))
///     .end(Button::new("share", "Share"));
/// ```
#[derive(IntoElement)]
pub struct Toolbar {
    id: ElementId,
    label: SharedString,
    start: Vec<LaneItem>,
    center: Vec<LaneItem>,
    end: Vec<LaneItem>,
    size: ElementSize,
    gap: Option<SpacingStep>,
    orientation: Axis,
    variant: SectionVariant,
    dividers: Vec<SectionDivider>,
    style: StyleRefinement,
}

impl Toolbar {
    /// A toolbar that assistive technology names `label`.
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            start: Vec::new(),
            center: Vec::new(),
            end: Vec::new(),
            size: ElementSize::default(),
            gap: None,
            orientation: Axis::Horizontal,
            variant: SectionVariant::Transparent,
            dividers: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// The same toolbar named `label`, for a composed toolbar whose
    /// default name is translated as it renders.
    pub(crate) fn labelled(mut self, label: SharedString) -> Self {
        self.label = label;
        self
    }

    /// Adds a control to the start lane.
    #[must_use]
    pub fn start(mut self, child: impl IntoElement + 'static) -> Self {
        self.start.push(LaneItem::new(child));
        self
    }

    /// Adds content to the center lane, which switches the toolbar to three
    /// lanes.
    #[must_use]
    pub fn center(mut self, child: impl IntoElement + 'static) -> Self {
        self.center.push(LaneItem::new(child));
        self
    }

    /// Adds a control to the end lane.
    #[must_use]
    pub fn end(mut self, child: impl IntoElement + 'static) -> Self {
        self.end.push(LaneItem::new(child));
        self
    }

    /// The toolbar's height and the default size of the buttons in it.
    #[must_use]
    pub fn size(mut self, size: ElementSize) -> Self {
        self.size = size;
        self
    }

    /// The gap between controls. Defaults to spacing step 1.
    #[must_use]
    pub fn gap(mut self, gap: SpacingStep) -> Self {
        self.gap = Some(gap);
        self
    }

    /// Vertical stacks the lanes and moves focus with Up and Down.
    #[must_use]
    pub fn orientation(mut self, orientation: Axis) -> Self {
        self.orientation = orientation;
        self
    }

    /// The section's background. Defaults to transparent.
    #[must_use]
    pub fn variant(mut self, variant: SectionVariant) -> Self {
        self.variant = variant;
        self
    }

    /// The sides that draw a divider.
    #[must_use]
    pub fn dividers(mut self, dividers: impl IntoIterator<Item = SectionDivider>) -> Self {
        self.dividers.extend(dividers);
        self
    }
}

impl Styled for Toolbar {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// A lane holding `items`, pulled out by `inset` on the side whose edge
/// control is edge compensated. Also returns how far it is pulled out.
fn lane(items: Vec<LaneItem>, gap: f32, inset: f32) -> (Div, f32) {
    let first = items.first().is_some_and(|item| item.edge);
    let last = items.last().is_some_and(|item| item.edge);
    let pulled = inset * (f32::from(u8::from(first)) + f32::from(u8::from(last)));
    let lane = div()
        .flex()
        .items_center()
        .gap(px(gap))
        .when(first, |this| this.ml(px(-inset)))
        .when(last, |this| this.mr(px(-inset)))
        .children(items.into_iter().map(|item| item.element));
    (lane, pulled)
}

impl RenderOnce for Toolbar {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        let gap = self.gap.unwrap_or(SpacingStep::S1).px(&t);
        let vertical = self.orientation == Axis::Vertical;
        // Astryx sets the block padding to spacing step 2 at every size; the
        // inline padding is the section's.
        let mut section = Section::new()
            .variant(self.variant)
            .padding_block(SpacingStep::S2)
            .dividers(self.dividers);
        let inset = section.resolved_padding(cx)[3] - t.space.s2;
        let three_lane = !self.center.is_empty();
        let (has_start, has_end) = (!self.start.is_empty(), !self.end.is_empty());
        let folds = !vertical && self.start.iter().any(|item| item.folds);

        let mut lanes: Vec<AnyElement> = Vec::new();
        if three_lane {
            // Each side lane grows from nothing, so the two share what the
            // center leaves equally and the center stays at the middle. A
            // lane pulled out by edge compensation starts from that width,
            // which gives the pull back. A side lane keeps its controls on one
            // line, so the row wraps before it would.
            let (start, pulled) = lane(self.start, gap, inset);
            lanes.push(
                start
                    .flex_grow(1.0)
                    .flex_shrink(1.0)
                    .flex_basis(px(pulled))
                    .into_any_element(),
            );
            lanes.push(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(gap))
                    .min_w(px(0.0))
                    .children(self.center.into_iter().map(|item| item.element))
                    .into_any_element(),
            );
            let (end, pulled) = lane(self.end, gap, inset);
            lanes.push(
                end.justify_end()
                    .flex_grow(1.0)
                    .flex_shrink(1.0)
                    .flex_basis(px(pulled))
                    .into_any_element(),
            );
        } else {
            // A lane keeps its controls on one line up to the toolbar's width
            // (CSS `min-width: fit-content`), so the row wraps first. CSS caps
            // it at the width its margins leave, which edge compensation
            // widens by the pull; a holder capped at the toolbar's width gives
            // the lane inside it that pull back.
            let two_lane = has_start && has_end && !vertical;
            let fit = |lane: Div, grow: bool| {
                div()
                    .flex()
                    .flex_shrink_0()
                    .max_w_full()
                    .when(grow, |this| this.flex_grow(1.0))
                    .child(lane.flex_wrap().when(grow, |this| this.flex_grow(1.0)))
                    .into_any_element()
            };
            if has_start {
                let (start, _) = lane(self.start, gap, inset);
                let start = start.when(folds, |this| this.min_w_0());
                lanes.push(if two_lane && folds {
                    // It takes all the room the end lane leaves, and the
                    // list in it folds to that.
                    start
                        .flex_grow(1_000_000.0)
                        .flex_basis(px(0.0))
                        .into_any_element()
                } else if two_lane {
                    fit(start, false)
                } else {
                    start
                        .when(!has_end, |this| this.flex_1())
                        .into_any_element()
                });
            }
            if has_end {
                let (end, _) = lane(self.end, gap, inset);
                // Astryx's end-only rule (`margin-inline-start: auto`) is
                // undone by the edge compensation applied after it, whose
                // unmatched margin is `null`: an end lane alone sits at
                // the start, as there.
                let end = end.justify_end();
                lanes.push(if two_lane {
                    fit(end, true)
                } else {
                    end.into_any_element()
                });
            }
        }

        let row = mirror::Toolbar::new(self.id.clone())
            .axis(self.orientation)
            .aria_label(self.label)
            .flex()
            .flex_wrap()
            .items_center()
            .min_h(px(t.size.element_sm))
            .gap(px(gap))
            .when(!three_lane, |this| this.justify_between())
            .when(vertical && three_lane, |this| this.items_stretch())
            .when(vertical && !three_lane, |this| {
                this.flex_col().flex_nowrap().items_stretch()
            })
            .children(lanes);
        section.style().refine(&self.style);
        publish_scoped(
            AlignsEdges(true),
            publish_size(
                self.size,
                section.child(OneTabStop::new(self.id, row).hint(self.orientation)),
            ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toolbar_builder() {
        let toolbar = Toolbar::new("tools", "Editing")
            .start(Button::new("cut", "Cut").variant(super::super::ButtonVariant::Ghost))
            .start(Button::new("copy", "Copy"))
            .end("Status")
            .size(ElementSize::Sm)
            .gap(SpacingStep::S2)
            .orientation(Axis::Vertical)
            .variant(SectionVariant::Muted)
            .dividers([SectionDivider::Bottom]);
        assert_eq!(toolbar.label.as_ref(), "Editing");
        let edges: Vec<bool> = toolbar.start.iter().map(|item| item.edge).collect();
        assert_eq!(edges, [true, false]);
        assert!(!toolbar.end[0].edge);
        assert!(toolbar.center.is_empty());
        assert_eq!(toolbar.size, ElementSize::Sm);
        assert_eq!(toolbar.gap, Some(SpacingStep::S2));
        assert_eq!(toolbar.orientation, Axis::Vertical);
        assert_eq!(toolbar.variant, SectionVariant::Muted);
        assert_eq!(toolbar.dividers, [SectionDivider::Bottom]);
    }
}
