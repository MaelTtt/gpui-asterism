use asterism_tokens::TypeStyle;
use gpui::{AbsoluteLength, App, FontFeatures, FontWeight, Styled, TextStyleRefinement, px};

use crate::theme::{ActiveTheme, ColorExt, FontStack, cut_for_size};

/// Digits of equal width (`font-variant-numeric: tabular-nums`).
pub(crate) fn tabular_figures() -> FontFeatures {
    #[cfg(feature = "gpui-fast")]
    {
        FontFeatures::new([(gpui::FontFeatureTag::expect_valid(*b"tnum"), 1)])
    }
    #[cfg(not(feature = "gpui-fast"))]
    {
        FontFeatures(std::sync::Arc::new(vec![("tnum".into(), 1)]))
    }
}

/// Once an element has both a font stack and a size, whichever came last,
/// takes the family drawn for that size.
fn cut_to_size(text: &mut TextStyleRefinement) {
    if let Some(family) = &text.font_family
        && let Some(AbsoluteLength::Pixels(size)) = text.font_size
        && let Some(cut) = cut_for_size(family, size.into())
    {
        text.font_family = Some(cut.into());
    }
}

/// Astryx styling helpers for any GPUI [`Styled`] element.
pub trait AsterismStyled: Styled + Sized {
    /// Apply an Astryx type style: size, line height and weight.
    fn type_style(mut self, style: &TypeStyle) -> Self {
        let text = self.text_style();
        text.font_size = Some(px(style.size).into());
        text.line_height = Some(px(style.line_height()).into());
        text.font_weight = Some(FontWeight(style.weight));
        cut_to_size(text);
        self
    }

    /// Use a font stack: its primary family and fallbacks.
    fn font_stack(mut self, stack: &FontStack) -> Self {
        let text = self.text_style();
        text.font_family = Some(stack.family.clone());
        text.font_fallbacks = Some(stack.fallbacks.clone());
        cut_to_size(text);
        self
    }

    /// Style a page or window root: Astryx's body background, body text
    /// color, body font and body type style. Descendants inherit the text
    /// styles.
    fn asterism_page(self, cx: &App) -> Self {
        let theme = cx.theme();
        let t = cx.tokens();
        self.bg(t.color.background_body.hsla())
            .text_color(t.color.text_primary.hsla())
            .font_stack(theme.body_font())
            .type_style(&t.text.body)
    }
}

impl<T: Styled> AsterismStyled for T {}
