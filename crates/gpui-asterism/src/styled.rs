use asterism_tokens::{Tokens, TypeStyle};
use gpui::{
    AbsoluteLength, App, FontFeatures, FontStyle, FontWeight, StrikethroughStyle, Styled,
    TextStyleRefinement, UnderlineStyle, WhiteSpace, Window, px, transparent_black,
};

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

/// The text of a layer over the page.
pub(crate) trait LayerText: Styled + Sized {
    /// Body text whatever is around the trigger, as Astryx's
    /// `layerTextReset`: GPUI lays a deferred element out in the text style of
    /// the place it is written in. Goes before the layer's own text styles.
    fn layer_text(mut self, t: &Tokens, window: &Window, cx: &App) -> Self {
        let around = window.text_style();
        let text = self.text_style();
        text.font_style = Some(FontStyle::Normal);
        text.white_space = Some(WhiteSpace::Normal);
        // A refinement cannot take these away, only replace them.
        if around.underline.is_some() {
            text.underline = Some(UnderlineStyle::default());
        }
        if around.strikethrough.is_some() {
            text.strikethrough = Some(StrikethroughStyle::default());
        }
        if around.background_color.is_some() {
            text.background_color = Some(transparent_black());
        }
        if around.text_overflow.is_some() || around.line_clamp.is_some() {
            text.line_clamp = Some(usize::MAX);
        }
        self.text_color(t.color.text_primary.hsla())
            .font_stack(cx.theme().body_font())
            .type_style(&t.text.body)
    }
}

impl<T: Styled> LayerText for T {}
