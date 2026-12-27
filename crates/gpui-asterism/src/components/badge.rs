use asterism_tokens::{Color, Component, Property, TypeStyle};
use gpui::{
    AnyElement, App, IntoElement, ParentElement as _, Refineable as _, RenderOnce, SharedString,
    StyleRefinement, Styled, Window, prelude::FluentBuilder as _, px,
};

use crate::mirror::div;

use super::{PopoverPlacement, ThemedBox, themed_padding_inline};
use crate::{
    AsterismStyled as _,
    components::{AstryxValue as _, astryx_values, truncate::truncated_line},
    fade::Fade,
    theme::{ActiveTheme as _, ColorExt as _},
};

/// The color of a [`Badge`]: a status or a decorative hue.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BadgeVariant {
    #[default]
    Neutral,
    Info,
    Success,
    Warning,
    Error,
    Blue,
    Cyan,
    Green,
    Orange,
    Pink,
    Purple,
    Red,
    Teal,
    Yellow,
}

astryx_values!(BadgeVariant { Neutral => "neutral", Info => "info", Success => "success", Warning => "warning", Error => "error", Blue => "blue", Cyan => "cyan", Green => "green", Orange => "orange", Pink => "pink", Purple => "purple", Red => "red", Teal => "teal", Yellow => "yellow" });

/// A small pill that labels status or a count.
///
/// ```no_run
/// # use gpui_asterism::*;
/// Badge::new("Active").variant(BadgeVariant::Success);
/// ```
#[derive(IntoElement)]
pub struct Badge {
    label: SharedString,
    variant: BadgeVariant,
    icon: Option<AnyElement>,
    fade: Option<(Fade, Color)>,
    style: StyleRefinement,
}

impl Badge {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            variant: BadgeVariant::default(),
            icon: None,
            fade: None,
            style: StyleRefinement::default(),
        }
    }

    #[must_use]
    pub fn variant(mut self, variant: BadgeVariant) -> Self {
        self.variant = variant;
        self
    }

    /// Drawn before the label, a spacing-1 gap away, in the badge's text
    /// color (a [`Spinner`](crate::Spinner) with an inherited shade, an
    /// icon that paints in the current color).
    #[must_use]
    pub fn icon(mut self, icon: impl IntoElement) -> Self {
        self.icon = Some(icon.into_any_element());
        self
    }

    /// Paints what the badge shows in a faded group, over the group's fill.
    pub(crate) fn faded(mut self, fade: Option<(Fade, Color)>) -> Self {
        self.fade = fade;
        self
    }
}

impl Styled for Badge {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Badge {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let label = truncated_line(self.label)
            .own_direction()
            .full_text(Some(PopoverPlacement::Above))
            .read(window, cx);
        let theme = cx.theme();
        let t = cx.tokens();
        let c = &t.color;
        let (bg, fg) = match self.variant {
            BadgeVariant::Neutral => (c.neutral, c.text_primary),
            BadgeVariant::Info => (c.info, c.on_info),
            BadgeVariant::Success => (c.success, c.on_success),
            BadgeVariant::Warning => (c.warning, c.on_warning),
            BadgeVariant::Error => (c.error, c.on_error),
            BadgeVariant::Blue => (c.background_blue, c.text_blue),
            BadgeVariant::Cyan => (c.background_cyan, c.text_cyan),
            BadgeVariant::Green => (c.background_green, c.text_green),
            BadgeVariant::Orange => (c.background_orange, c.text_orange),
            BadgeVariant::Pink => (c.background_pink, c.text_pink),
            BadgeVariant::Purple => (c.background_purple, c.text_purple),
            BadgeVariant::Red => (c.background_red, c.text_red),
            BadgeVariant::Teal => (c.background_teal, c.text_teal),
            BadgeVariant::Yellow => (c.background_yellow, c.text_yellow),
        };
        let props = [("variant", self.variant.astryx_name())];
        let themed = t.component(Component::Badge, &props);
        let fg = themed.color(Property::Color, fg).unwrap_or(fg);
        let bg = themed.color(Property::BackgroundColor, fg).unwrap_or(bg);
        let mut frame = ThemedBox::new(&themed, t.radius.full, fg, window);
        let [pad_start, pad_end] = themed_padding_inline(&themed).unwrap_or([t.space.s2; 2]);
        let [pad_top, pad_bottom] = themed.pair(Property::PaddingBlock).unwrap_or([0.0; 2]);
        let height = themed.length(Property::Height).unwrap_or(t.space.s5);
        let weight = themed
            .number(Property::FontWeight)
            .unwrap_or(t.font.weight.medium);
        let style = self.style;
        let (bg, fg) = match self.fade {
            Some((fade, under)) => {
                let shown = bg.over(under);
                frame.border.1 = fade.over(frame.border.1, shown);
                (fade.over(bg, under), fade.over(fg, shown))
            }
            None => (bg, fg),
        };
        div()
            .flex()
            .min_w_0()
            .max_w_full()
            .items_center()
            .justify_center()
            .h(px(height))
            .pl(px(pad_start))
            .pr(px(pad_end))
            .pt(px(pad_top))
            .pb(px(pad_bottom))
            .gap(px(t.space.s1))
            .map(|this| frame.apply(this))
            .bg(bg.hsla())
            .text_color(fg.hsla())
            .font_stack(theme.body_font())
            .type_style(&TypeStyle {
                weight,
                ..t.text.supporting
            })
            .children(self.icon)
            .child(
                div()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(label),
            )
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
    fn badge_builder() {
        let badge = Badge::new("New").variant(BadgeVariant::Teal);
        assert_eq!(badge.label.as_ref(), "New");
        assert_eq!(badge.variant, BadgeVariant::Teal);
        assert!(badge.icon.is_none());
        assert!(
            Badge::new("Syncing")
                .icon(crate::mirror::div())
                .icon
                .is_some()
        );
    }
}
