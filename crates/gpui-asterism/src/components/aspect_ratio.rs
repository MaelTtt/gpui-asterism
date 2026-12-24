use gpui::{
    AnyElement, App, IntoElement, ParentElement, Refineable as _, RenderOnce, StyleRefinement,
    Styled, Window, prelude::FluentBuilder as _,
};

use crate::mirror::div;

use super::astryx_values;

/// How an [`AspectRatio`] places its content.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AspectRatioFit {
    /// Children fill the box; an image crops to fill it (set the image's
    /// object fit).
    Cover,
    /// Children fill the box; an image fits inside it.
    Contain,
    /// Children centered in the box at their own size.
    Center,
}

astryx_values!(AspectRatioFit { Cover => "cover", Contain => "contain", Center => "center" });

/// A box as wide as its container and as tall as a ratio makes it, as
/// Astryx's `AspectRatio`, clipping what it holds. Children sit at its top
/// left unless [`fit`](Self::fit) says otherwise.
///
/// ```no_run
/// # use gpui_asterism::*;
/// AspectRatio::new(16.0 / 9.0).fit(AspectRatioFit::Center);
/// ```
#[derive(IntoElement)]
pub struct AspectRatio {
    ratio: f32,
    fit: Option<AspectRatioFit>,
    children: Vec<AnyElement>,
    style: StyleRefinement,
}

impl AspectRatio {
    /// A box `ratio` (width over height) in shape.
    pub fn new(ratio: f32) -> Self {
        Self {
            ratio,
            fit: None,
            children: Vec::new(),
            style: StyleRefinement::default(),
        }
    }

    /// How the children are placed.
    #[must_use]
    pub fn fit(mut self, fit: AspectRatioFit) -> Self {
        self.fit = Some(fit);
        self
    }
}

impl Styled for AspectRatio {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for AspectRatio {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for AspectRatio {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let fill = matches!(
            self.fit,
            Some(AspectRatioFit::Cover | AspectRatioFit::Contain)
        );
        let mut root = div()
            .relative()
            .w_full()
            .min_h_0()
            .flex_shrink_0()
            .overflow_hidden()
            .aspect_ratio(self.ratio)
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .when(self.fit == Some(AspectRatioFit::Center), |this| {
                        this.flex().items_center().justify_center()
                    })
                    // Astryx sizes each child to the box; here a child without
                    // its own size stretches to it.
                    .when(fill, |this| this.flex().items_stretch())
                    .children(self.children.into_iter().map(|child| {
                        if fill {
                            div().flex().flex_1().child(child).into_any_element()
                        } else {
                            child
                        }
                    })),
            );
        root.style().refine(&self.style);
        root
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aspect_ratio_builder() {
        let ratio = AspectRatio::new(2.0)
            .fit(AspectRatioFit::Center)
            .child(div());
        assert_eq!(ratio.fit, Some(AspectRatioFit::Center));
        assert_eq!(ratio.children.len(), 1);
    }
}
