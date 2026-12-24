use gpui::{AnyElement, App, IntoElement, ParentElement, RenderOnce, Styled, Window, px};

use crate::mirror::div;

use crate::theme::{ActiveTheme as _, ColorExt as _};

/// A circular accent-colored container for an icon, as Astryx's `NavIcon`:
/// the logo of a navigation header (a `SideNavHeading`'s icon, for one).
/// The icon draws in the on-accent color when it inherits its color (a
/// text glyph, a `Spinner` with `SpinnerShade::Inherit`). It is display
/// only, not a button.
///
/// Its circle comes from Astryx's `border-radius: 50%`, not the theme's
/// full radius, so it stays round in every theme.
///
/// ```no_run
/// # use gpui_asterism::*;
/// NavIcon::new("✦");
/// ```
#[derive(IntoElement)]
pub struct NavIcon {
    icon: AnyElement,
}

impl NavIcon {
    pub fn new(icon: impl IntoElement) -> Self {
        Self {
            icon: icon.into_any_element(),
        }
    }
}

impl RenderOnce for NavIcon {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = cx.tokens();
        let side = t.size.element_md;
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(side))
            .rounded(px(side / 2.0))
            .bg(t.color.accent.hsla())
            .text_color(t.color.on_accent.hsla())
            .child(self.icon)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder_takes_any_element() {
        let _ = NavIcon::new("✦");
        let _ = NavIcon::new(div().size(px(16.0)));
    }
}
