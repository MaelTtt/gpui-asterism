use gpui::{
    AnyElement, App, FontWeight, IntoElement, ParentElement, Refineable as _, RenderOnce,
    StyleRefinement, Styled, Window, prelude::FluentBuilder as _, px,
};

use crate::mirror::div;

use super::wrapped_text::read_content;
use crate::{
    AsterismStyled as _,
    theme::{ActiveTheme as _, ColorExt as _},
};

/// A quotation set off from the text around it, as Astryx's `Blockquote`:
/// secondary text inset beside an emphasized rule, with an optional
/// attribution under it.
///
/// ```no_run
/// # use gpui_asterism::*;
/// Blockquote::new()
///     .child("Simplicity is prerequisite for reliability.")
///     .cite("Edsger W. Dijkstra");
/// ```
#[derive(IntoElement)]
pub struct Blockquote {
    children: Vec<AnyElement>,
    cite: Option<AnyElement>,
    style: StyleRefinement,
}

impl Blockquote {
    pub fn new() -> Self {
        Self {
            children: Vec::new(),
            cite: None,
            style: StyleRefinement::default(),
        }
    }

    /// Who or what the quote is from, in smaller text under it.
    #[must_use]
    pub fn cite(mut self, cite: impl IntoElement) -> Self {
        self.cite = Some(cite.into_any_element());
        self
    }
}

impl Default for Blockquote {
    fn default() -> Self {
        Self::new()
    }
}

impl Styled for Blockquote {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for Blockquote {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Blockquote {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        let supporting = t.text.supporting;
        let children = self.children.into_iter();
        let children: Vec<_> = children
            .map(|child| read_content(child, window, cx))
            .collect();
        let mut root = div()
            .flex()
            .flex_col()
            .border_l(px(t.space.s0_5))
            .border_color(t.color.border_emphasized.hsla())
            .pl(px(t.space.s4))
            .font_stack(cx.theme().body_font())
            .type_style(&t.text.body)
            .font_weight(FontWeight(t.font.weight.normal))
            .text_color(t.color.text_secondary.hsla())
            .children(children)
            .when_some(self.cite, |this, cite| {
                this.child(
                    div()
                        .flex()
                        .mt(px(t.space.s2))
                        .text_size(px(supporting.size))
                        .line_height(px(supporting.line_height()))
                        .child(read_content(cite, window, cx)),
                )
            });
        root.style().refine(&self.style);
        root
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blockquote_builder() {
        let quote = Blockquote::new().child("Quote").cite("Someone");
        assert_eq!(quote.children.len(), 1);
        assert!(quote.cite.is_some());
    }
}
