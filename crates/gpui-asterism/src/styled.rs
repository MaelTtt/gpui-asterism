use asterism_tokens::TypeStyle;
use gpui::{App, FontFeatures, FontWeight, Styled, px};

use crate::theme::{ActiveTheme, ColorExt, FontStack};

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

/// Astryx styling helpers for any GPUI [`Styled`] element.
pub trait AsterismStyled: Styled + Sized {
    /// Apply an Astryx type style: size, line height and weight.
    fn type_style(mut self, style: &TypeStyle) -> Self {
        let text = self.text_style();
        text.font_size = Some(px(style.size).into());
        text.line_height = Some(px(style.line_height()).into());
        text.font_weight = Some(FontWeight(style.weight));
        self
    }

    /// Use a font stack: its primary family and fallbacks.
    fn font_stack(mut self, stack: &FontStack) -> Self {
        let text = self.text_style();
        text.font_family = Some(stack.family.clone());
        text.font_fallbacks = Some(stack.fallbacks.clone());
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
