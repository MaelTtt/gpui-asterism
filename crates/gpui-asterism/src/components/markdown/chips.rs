//! Text with chips between its words, for components outside Markdown.

use gpui::{
    AnyElement, ElementId, IntoElement, ParentElement as _, SharedString, Styled as _, Window, div,
    px,
};

use super::{
    flow::{BoxAlign, BoxContent, BoxPiece, Flow, Piece, TextPiece},
    render::Prose,
};

/// A part of a text with chips.
pub(in crate::components) enum ChipText {
    Text(SharedString),
    /// An element centered in a box one line tall, and what it copies as.
    Chip(AnyElement, SharedString),
}

/// `parts` in the text style around them, wrapped as one text.
pub(in crate::components) fn text_with_chips(
    id: ElementId,
    parts: impl IntoIterator<Item = ChipText>,
    window: &Window,
) -> impl IntoElement {
    let prose = Prose::around(window);
    let pieces = parts
        .into_iter()
        .map(|part| match part {
            ChipText::Text(text) => Piece::Text(TextPiece {
                text,
                shades: Vec::new(),
                font: prose.font.clone(),
                color: prose.color,
                decorations: Vec::new(),
                link: None,
                fill: None,
            }),
            ChipText::Chip(element, text) => Piece::Box(BoxPiece {
                content: BoxContent::Element(
                    div()
                        .flex()
                        .items_center()
                        .h(px(prose.font.line_height))
                        .child(element)
                        .into_any_element(),
                ),
                align: BoxAlign::Line,
                link: None,
                text,
                fitted: None,
            }),
        })
        .collect();
    Flow::new(id, prose.font.clone(), pieces, Vec::new()).align(prose.align)
}
