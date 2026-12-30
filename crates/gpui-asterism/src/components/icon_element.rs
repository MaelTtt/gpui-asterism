//! Astryx's `Icon`: one of the theme's icons, or an app's own SVG.

use std::borrow::Cow;

use asterism_tokens::{Color, Tokens};
use gpui::{
    App, ElementId, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce, Role,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window,
    prelude::FluentBuilder as _, px, svg,
};

use crate::mirror::div;

use super::{
    astryx_values,
    icon::{Glyph, current_color_icon},
};
use crate::theme::{ActiveTheme as _, ColorExt};

/// The size of an [`Icon`], which grows with the window's root font size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum IconSize {
    /// 12px at a 16px root.
    Xsm,
    /// 16px at a 16px root.
    Sm,
    /// 20px at a 16px root.
    #[default]
    Md,
    /// 24px at a 16px root.
    Lg,
}

astryx_values!(IconSize { Xsm => "xsm", Sm => "sm", Md => "md", Lg => "lg" });

impl IconSize {
    /// Its side in rems (`iconSizeValues` in Astryx's `IconSize.stylex.ts`).
    fn rems(self) -> f32 {
        match self {
            Self::Xsm => 0.75,
            Self::Sm => 1.0,
            Self::Md => 1.25,
            Self::Lg => 1.5,
        }
    }
}

/// The color of an [`Icon`]: a role, or one of the theme's hues.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum IconColor {
    /// The color of the text around it.
    #[default]
    Inherit,
    Primary,
    Secondary,
    /// Astryx draws it in the secondary icon color.
    Tertiary,
    Disabled,
    Accent,
    Info,
    Success,
    Error,
    Warning,
    Blue,
    Red,
    Green,
    Gray,
    Cyan,
    Teal,
    Yellow,
    Orange,
    Pink,
    Purple,
}

astryx_values!(IconColor {
    Inherit => "inherit",
    Primary => "primary",
    Secondary => "secondary",
    Tertiary => "tertiary",
    Disabled => "disabled",
    Accent => "accent",
    Info => "info",
    Success => "success",
    Error => "error",
    Warning => "warning",
    Blue => "blue",
    Red => "red",
    Green => "green",
    Gray => "gray",
    Cyan => "cyan",
    Teal => "teal",
    Yellow => "yellow",
    Orange => "orange",
    Pink => "pink",
    Purple => "purple",
});

impl IconColor {
    /// The token it draws in; `None` keeps the text's color.
    fn of(self, t: &Tokens) -> Option<Color> {
        let c = &t.color;
        Some(match self {
            Self::Inherit => return None,
            Self::Primary => c.icon_primary,
            Self::Secondary | Self::Tertiary => c.icon_secondary,
            Self::Disabled => c.icon_disabled,
            Self::Accent => c.accent,
            Self::Info => c.icon_info,
            Self::Success => c.icon_success,
            Self::Error => c.icon_error,
            Self::Warning => c.icon_warning,
            Self::Blue => c.icon_blue,
            Self::Red => c.icon_red,
            Self::Green => c.icon_green,
            Self::Gray => c.icon_gray,
            Self::Cyan => c.icon_cyan,
            Self::Teal => c.icon_teal,
            Self::Yellow => c.icon_yellow,
            Self::Orange => c.icon_orange,
            Self::Pink => c.icon_pink,
            Self::Purple => c.icon_purple,
        })
    }
}

#[derive(Clone)]
enum Source {
    Theme(Glyph),
    Svg(Cow<'static, [u8]>),
}

/// An icon, as Astryx's `Icon`: one the theme draws, by its meaning, or an
/// SVG of the app's own. It takes the color of the text around it unless
/// given one.
///
/// ```no_run
/// # use gpui_asterism::*;
/// Icon::new(IconName::Search).size(IconSize::Sm);
///
/// const HEART: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">
///   <path d="M12 21 3 12a5.5 5.5 0 0 1 9-6 5.5 5.5 0 0 1 9 6z"/>
/// </svg>"#;
/// Icon::svg(HEART).color(IconColor::Red); // or `include_bytes!("heart.svg")`
/// ```
#[derive(Clone, IntoElement)]
pub struct Icon {
    source: Source,
    size: IconSize,
    color: IconColor,
    label: Option<(ElementId, SharedString)>,
}

impl Icon {
    /// The theme's icon for a meaning: each theme brings its own drawings.
    #[must_use]
    pub fn new(name: Glyph) -> Self {
        Self::from_source(Source::Theme(name))
    }

    /// An SVG file's contents, from an icon library for instance. It draws
    /// in one color, the icon's or else that of the text around it, whichever
    /// ones the file has: a logo in several colors needs GPUI's `img`.
    pub fn svg(data: impl Into<Cow<'static, [u8]>>) -> Self {
        Self::from_source(Source::Svg(data.into()))
    }

    fn from_source(source: Source) -> Self {
        Self {
            source,
            size: IconSize::default(),
            color: IconColor::default(),
            label: None,
        }
    }

    #[must_use]
    pub fn size(mut self, size: IconSize) -> Self {
        self.size = size;
        self
    }

    #[must_use]
    pub fn color(mut self, color: IconColor) -> Self {
        self.color = color;
        self
    }

    /// Names an icon that means something on its own, for a screen reader.
    /// Leave it out beside a text that says the same, or in a control that
    /// has a name.
    #[must_use]
    pub fn label(mut self, id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        self.label = Some((id.into(), label.into())).filter(|(_, label)| !label.is_empty());
        self
    }
}

impl RenderOnce for Icon {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let side = self.size.rems() * f32::from(window.rem_size());
        let color = self.color.of(&cx.tokens()).map(ColorExt::hsla);
        let drawing = match self.source {
            Source::Theme(name) => {
                let shape = name.of(cx.theme().astryx().icons);
                current_color_icon(shape, side, 0.0).into_any_element()
            }
            // GPUI draws an SVG only in a color set on the element itself.
            Source::Svg(data) => svg()
                .data(&data)
                .size(px(side))
                .text_color(color.unwrap_or_else(|| window.text_style().color))
                .into_any_element(),
        };
        let icon = div()
            .flex_none()
            .size(px(side))
            .when_some(color, |this, color| this.text_color(color))
            .child(drawing);
        match self.label {
            Some((id, label)) => icon
                .id(id)
                .role(Role::Image)
                .aria_label(label)
                .into_any_element(),
            None => icon.into_any_element(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder_sets_size_color_and_label() {
        let icon = Icon::new(Glyph::Search)
            .size(IconSize::Lg)
            .color(IconColor::Accent)
            .label("icon", "Search");
        assert_eq!((icon.size, icon.color), (IconSize::Lg, IconColor::Accent));
        assert!(icon.label.is_some());
        assert!(Icon::svg(b"<svg/>").label("icon", "").label.is_none());
    }
}
