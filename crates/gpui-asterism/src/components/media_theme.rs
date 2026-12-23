//! Astryx's `MediaTheme`: content drawn for a dark or light surface.

use asterism_tokens::Mode;
use gpui::{AnyElement, App, IntoElement, RenderOnce, Window};

use super::astryx_values;
use crate::{
    scope::scope_with_color,
    theme::{ActiveTheme as _, ColorExt as _},
};

/// Which surface a [`MediaTheme`]'s content sits on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MediaThemeMode {
    /// A dark surface: light text and icons, white-tinted interactions.
    #[default]
    Dark,
    /// A light surface: dark text and icons, black-tinted interactions.
    Light,
    /// Astryx measures the painted surface and picks a side; GPUI cannot
    /// read what is painted behind an element, so this takes the
    /// [`fallback`](MediaTheme::fallback) side, as Astryx does while the
    /// surface cannot be measured.
    Auto,
    /// The ambient theme, unchanged.
    Off,
}

astryx_values!(MediaThemeMode { Dark => "dark", Light => "light", Auto => "auto", Off => "off" });

/// Content drawn for a surface of another luminance than the page, as
/// Astryx's `MediaTheme`: on a dark surface its components read the theme's
/// dark tokens with the theme's on-dark overrides (a defined theme's primary
/// text, icons and accent in its on-dark color; core's own theme has none),
/// and text takes the primary text color. It adds no layout node.
///
/// ```no_run
/// # use gpui_asterism::*;
/// MediaTheme::new(MediaThemeMode::Dark, Button::new("undo", "Undo").variant(ButtonVariant::Ghost));
/// ```
#[derive(IntoElement)]
pub struct MediaTheme {
    mode: MediaThemeMode,
    fallback: Mode,
    child: AnyElement,
}

impl MediaTheme {
    pub fn new(mode: MediaThemeMode, child: impl IntoElement) -> Self {
        Self {
            mode,
            fallback: Mode::Dark,
            child: child.into_any_element(),
        }
    }

    /// The side [`MediaThemeMode::Auto`] takes (dark by default).
    #[must_use]
    pub fn fallback(mut self, fallback: Mode) -> Self {
        self.fallback = fallback;
        self
    }
}

impl RenderOnce for MediaTheme {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let side = match self.mode {
            MediaThemeMode::Dark => Some(Mode::Dark),
            MediaThemeMode::Light => Some(Mode::Light),
            MediaThemeMode::Auto => Some(self.fallback),
            MediaThemeMode::Off => None,
        };
        match side {
            Some(side) => {
                let tokens = cx.theme().surface_tokens(side);
                let color = tokens.color.text_primary.hsla();
                scope_with_color(tokens, color, self.child)
            }
            None => self.child,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder_takes_a_mode_and_a_fallback() {
        let _ = MediaTheme::new(MediaThemeMode::Auto, "text").fallback(Mode::Light);
        let _ = MediaTheme::new(MediaThemeMode::Off, "text");
    }
}
