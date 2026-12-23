use gpui::{
    AnyElement, App, Axis, IntoElement, ParentElement, RenderOnce, StyleRefinement, Styled, Window,
};

use super::{SpacingStep, Stack, StackAlign, astryx_values};

/// Which axes a [`Center`] centers its content on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CenterAxis {
    #[default]
    Both,
    Horizontal,
    Vertical,
}

astryx_values!(CenterAxis { Both => "both", Horizontal => "horizontal", Vertical => "vertical" });

/// A box that centers its content, as Astryx's `Center`: a row centered
/// horizontally, vertically or both. Size it with GPUI's `Styled` methods
/// (`w`, `h`, `max_w`, `min_h`) and pad it with Astryx's spacing steps.
///
/// ```no_run
/// # use gpui_asterism::*;
/// Center::new().h(px(200.0)).child(Spinner::new("loading"));
/// ```
#[derive(IntoElement)]
pub struct Center {
    axis: CenterAxis,
    stack: Stack,
}

impl Default for Center {
    fn default() -> Self {
        Self::new()
    }
}

impl Center {
    pub fn new() -> Self {
        Self {
            axis: CenterAxis::default(),
            stack: Stack::new().direction(Axis::Horizontal),
        }
    }

    /// The axes to center on (both by default).
    #[must_use]
    pub fn axis(mut self, axis: CenterAxis) -> Self {
        self.axis = axis;
        self
    }

    /// Padding on every edge.
    #[must_use]
    pub fn padding(mut self, padding: SpacingStep) -> Self {
        self.stack = self.stack.padding(padding);
        self
    }

    /// Padding on the left and right edges, over [`padding`](Self::padding).
    #[must_use]
    pub fn padding_inline(mut self, padding: SpacingStep) -> Self {
        self.stack = self.stack.padding_inline(padding);
        self
    }

    /// Padding on the left edge, over [`padding_inline`](Self::padding_inline).
    #[must_use]
    pub fn padding_inline_start(mut self, padding: SpacingStep) -> Self {
        self.stack = self.stack.padding_inline_start(padding);
        self
    }

    /// Padding on the right edge, over [`padding_inline`](Self::padding_inline).
    #[must_use]
    pub fn padding_inline_end(mut self, padding: SpacingStep) -> Self {
        self.stack = self.stack.padding_inline_end(padding);
        self
    }

    /// Padding on the top and bottom edges, over [`padding`](Self::padding).
    #[must_use]
    pub fn padding_block(mut self, padding: SpacingStep) -> Self {
        self.stack = self.stack.padding_block(padding);
        self
    }

    /// Padding on the top edge, over [`padding_block`](Self::padding_block).
    #[must_use]
    pub fn padding_block_start(mut self, padding: SpacingStep) -> Self {
        self.stack = self.stack.padding_block_start(padding);
        self
    }

    /// Padding on the bottom edge, over [`padding_block`](Self::padding_block).
    #[must_use]
    pub fn padding_block_end(mut self, padding: SpacingStep) -> Self {
        self.stack = self.stack.padding_block_end(padding);
        self
    }
}

impl Styled for Center {
    fn style(&mut self) -> &mut StyleRefinement {
        self.stack.style()
    }
}

impl ParentElement for Center {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.stack.extend(elements);
    }
}

impl RenderOnce for Center {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let (h, v) = match self.axis {
            CenterAxis::Both => (true, true),
            CenterAxis::Horizontal => (true, false),
            CenterAxis::Vertical => (false, true),
        };
        let stack = self.stack;
        let stack = if h {
            stack.h_align(StackAlign::Center)
        } else {
            stack
        };
        if v {
            stack.v_align(StackAlign::Center)
        } else {
            stack
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn center_builder() {
        let center = Center::new()
            .axis(CenterAxis::Vertical)
            .padding(SpacingStep::S2);
        assert_eq!(center.axis, CenterAxis::Vertical);
    }
}
