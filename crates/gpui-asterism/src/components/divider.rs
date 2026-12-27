use gpui::{
    App, IntoElement, ParentElement as _, Refineable as _, RenderOnce, SharedString,
    StyleRefinement, Styled, Window, prelude::FluentBuilder as _, px,
};

use crate::mirror::{Div, div};

use super::wrapped_text::wrapped_text;
use crate::{
    AsterismStyled as _,
    components::astryx_values,
    container,
    theme::{ActiveTheme as _, ColorExt as _},
};

/// The contrast of a [`Divider`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DividerVariant {
    #[default]
    Subtle,
    Strong,
}

astryx_values!(DividerVariant { Subtle => "subtle", Strong => "strong" });

/// A rule that separates content, optionally labelled.
///
/// ```no_run
/// # use gpui_asterism::*;
/// Divider::horizontal().label("or");
/// ```
#[derive(IntoElement)]
pub struct Divider {
    vertical: bool,
    variant: DividerVariant,
    label: Option<SharedString>,
    full_bleed: bool,
    style: StyleRefinement,
}

impl Divider {
    pub fn horizontal() -> Self {
        Self {
            vertical: false,
            variant: DividerVariant::default(),
            label: None,
            full_bleed: false,
            style: StyleRefinement::default(),
        }
    }

    pub fn vertical() -> Self {
        Self {
            vertical: true,
            ..Self::horizontal()
        }
    }

    #[must_use]
    pub fn variant(mut self, variant: DividerVariant) -> Self {
        self.variant = variant;
        self
    }

    #[must_use]
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Reach out through the enclosing container's padding (a [`Card`]'s,
    /// a [`Dialog`]'s) to its edges: inline for a horizontal divider, block
    /// for a vertical one. The divider fills its parent's cross axis there,
    /// as in a card's column of children.
    ///
    /// [`Card`]: crate::Card
    /// [`Dialog`]: crate::Dialog
    #[must_use]
    pub fn full_bleed(mut self, full_bleed: bool) -> Self {
        self.full_bleed = full_bleed;
        self
    }
}

impl Styled for Divider {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Divider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let label = self.label.map(|label| wrapped_text(label).read(window, cx));
        let theme = cx.theme();
        let t = cx.tokens();
        let color = match self.variant {
            DividerVariant::Subtle => t.color.border,
            DividerVariant::Strong => t.color.border_emphasized,
        }
        .hsla();
        let width = px(t.size.border_width);
        let vertical = self.vertical;
        let rule = move || -> Div {
            div()
                .flex_1()
                .bg(color)
                .when(vertical, |this| this.w(width))
                .when(!vertical, |this| this.h(width))
        };
        let style = self.style;
        // Astryx's full-bleed margins come from the container's padding
        // variables, so they are zero outside a container.
        let reach = self
            .full_bleed
            .then(|| container::current(cx))
            .flatten()
            .map(|c| c.padding);
        div()
            .flex()
            .items_center()
            .when(vertical, |this| this.flex_col())
            .map(|this| match (reach, vertical) {
                // Astryx sizes it 100% plus the padding; GPUI has no calc,
                // so it stretches across its parent with negative margins.
                (Some([top, _, bottom, _]), true) => this.mt(px(-top)).mb(px(-bottom)),
                (Some([_, right, _, left]), false) => this.ml(px(-left)).mr(px(-right)),
                (None, true) => this.h_full(),
                (None, false) => this.w_full(),
            })
            .child(rule())
            .when_some(label, |this, label| {
                this.child(
                    div()
                        .flex_none()
                        .when(vertical, |this| this.py(px(t.space.s3)))
                        .when(!vertical, |this| this.px(px(t.space.s3)))
                        .font_stack(theme.body_font())
                        .type_style(&t.text.supporting)
                        .text_color(t.color.text_secondary.hsla())
                        .child(label),
                )
                .child(rule())
            })
            .map(|mut this| {
                this.style().refine(&style);
                this
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn divider_builder() {
        let divider = Divider::vertical()
            .variant(DividerVariant::Strong)
            .label("or");
        assert!(divider.vertical);
        assert_eq!(divider.variant, DividerVariant::Strong);
        assert_eq!(divider.label.as_deref(), Some("or"));
        assert!(!Divider::horizontal().vertical);
        assert!(Divider::horizontal().full_bleed(true).full_bleed);
    }
}
