use asterism_tokens::Component;
use gpui::{
    App, IntoElement, ParentElement as _, Refineable as _, RenderOnce, SharedString,
    StyleRefinement, Styled, Window, prelude::FluentBuilder as _, px,
};

use crate::mirror::{div, left_to_right};

use super::wrapped_text::wrapped_text;
use crate::{
    AsterismStyled as _,
    components::{AstryxValue as _, astryx_values},
    scope::{scope, scoped_tokens},
    theme::{ActiveTheme as _, ColorExt as _},
};

/// The text color of a [`Code`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CodeColor {
    #[default]
    Primary,
    Secondary,
    /// The surrounding text's color.
    Inherit,
}

astryx_values!(CodeColor { Primary => "primary", Secondary => "secondary", Inherit => "inherit" });

/// The type size of a [`Code`]: Astryx's code size unless set.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CodeSize {
    /// The surrounding text's size and line height.
    Inherit,
}

astryx_values!(CodeSize { Inherit => "inherit" });

/// A short piece of code in running text, as Astryx's `Code`: the code font
/// on a muted background with rounded corners.
///
/// ```no_run
/// # use gpui_asterism::*;
/// Code::new("cargo run").color(CodeColor::Secondary);
/// ```
#[derive(IntoElement)]
pub struct Code {
    text: SharedString,
    color: CodeColor,
    size: Option<CodeSize>,
    style: StyleRefinement,
}

impl Code {
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            color: CodeColor::default(),
            size: None,
            style: StyleRefinement::default(),
        }
    }

    /// The text color (primary by default).
    #[must_use]
    pub fn color(mut self, color: CodeColor) -> Self {
        self.color = color;
        self
    }

    /// Takes the surrounding text's size and line height.
    #[must_use]
    pub fn size(mut self, size: CodeSize) -> Self {
        self.size = Some(size);
        self
    }
}

impl Styled for Code {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Code {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let base = cx.tokens();
        let color = ("color", self.color.astryx_name());
        let props: Vec<(&str, &str)> = match self.size {
            Some(size) => vec![color, ("size", size.astryx_name())],
            None => vec![color],
        };
        // Some themes give `code` its own text colors.
        let scoped = scoped_tokens(&base, Component::Code, &props, cx);
        let t = scoped.clone().unwrap_or(base);
        let c = &t.color;
        let mut root = div()
            .flex_none()
            .font_stack(cx.theme().code_font())
            .bg(c.background_muted.hsla())
            .px(px(t.space.s1))
            .py(px(t.space.s0))
            .rounded(px(t.radius.inner))
            .when(self.size.is_none(), |this| {
                this.text_size(px(t.text.code.size))
            })
            .map(|this| match self.color {
                CodeColor::Primary => this.text_color(c.text_primary.hsla()),
                CodeColor::Secondary => this.text_color(c.text_secondary.hsla()),
                CodeColor::Inherit => this,
            })
            // Astryx's `dir="ltr"`: code reads left to right in every page.
            .child(left_to_right(|| wrapped_text(self.text).read(window, cx)));
        root.style().refine(&self.style);
        scope(scoped, root)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_builder() {
        let code = Code::new("x")
            .color(CodeColor::Inherit)
            .size(CodeSize::Inherit);
        assert_eq!(code.color, CodeColor::Inherit);
        assert_eq!(code.size, Some(CodeSize::Inherit));
    }
}
