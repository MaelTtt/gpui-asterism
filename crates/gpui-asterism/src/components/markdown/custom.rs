//! Elements an app draws in place of a [`Markdown`](super::Markdown)'s own
//! (Astryx's `components`).

use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, SharedString, Styled as _, Window, prelude::FluentBuilder as _,
};

use crate::mirror::div;

/// A fenced or indented block of code in a [`Markdown`](super::Markdown).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarkdownCode {
    pub(super) code: SharedString,
    pub(super) language: Option<SharedString>,
    pub(super) is_diff: bool,
}

impl MarkdownCode {
    pub fn code(&self) -> &SharedString {
        &self.code
    }

    /// The language its fence names; for a diff, the one of the lines in it.
    pub fn language(&self) -> Option<&SharedString> {
        self.language.as_ref()
    }

    /// Whether its fence is a `diff` one.
    pub fn is_diff(&self) -> bool {
        self.is_diff
    }
}

/// Math in a [`Markdown`](super::Markdown): `$…$` in a line, or a `$$…$$`
/// block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarkdownMath {
    pub(super) value: SharedString,
    pub(super) is_block: bool,
}

impl MarkdownMath {
    /// The expression, without its dollar signs.
    pub fn value(&self) -> &SharedString {
        &self.value
    }

    /// Whether it stands on its own rather than in a line of text.
    pub fn is_block(&self) -> bool {
        self.is_block
    }
}

/// An image in a [`Markdown`](super::Markdown).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarkdownImage {
    pub(super) src: SharedString,
    pub(super) alt: SharedString,
}

impl MarkdownImage {
    pub fn src(&self) -> &SharedString {
        &self.src
    }

    pub fn alt(&self) -> &SharedString {
        &self.alt
    }
}

/// Draws a `T`, or leaves it to the document.
pub(super) type Render<T> = Rc<dyn Fn(&T, &mut Window, &mut App) -> Option<AnyElement>>;

/// `node` as the app draws it, under an id of its own so that what it keeps
/// between frames is apart from another's.
#[derive(IntoElement)]
pub(super) struct Custom<T: 'static> {
    pub(super) id: ElementId,
    pub(super) node: T,
    pub(super) render: Render<T>,
    /// Drawn for one the app leaves to the document.
    pub(super) fallback: Option<AnyElement>,
    /// Whether it takes the width there is.
    pub(super) is_block: bool,
}

impl<T: 'static> RenderOnce for Custom<T> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let content = (self.render)(&self.node, window, cx).or(self.fallback);
        div()
            .id(self.id)
            .when(self.is_block, |this| this.w_full().min_w_0())
            .children(content)
    }
}
