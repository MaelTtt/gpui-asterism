//! An app's own theme, as `cargo xtask theme` generates it from the
//! `custom_theme` example's `acmeTheme.ts`.

use gpui_astryx::{
    ActiveTheme as _, AstryxStyled as _, Button, ButtonVariant, ColorExt as _, Context,
    IntoElement, ParentElement as _, Render, Styled as _, TestAppContext, Theme, Window, div, px,
    tokens::{Color, Component, Mode, Property, themes},
};

#[path = "../examples/custom_theme/acme_theme.rs"]
mod acme_theme;

use acme_theme::ACME;

/// The expected values are what Chrome computes for `acmeTheme.ts` in
/// Astryx web's `<Theme>`.
#[test]
fn a_custom_theme_has_the_values_astryx_web_paints() {
    for (mode, accent, muted, body, border) in [
        (
            Mode::Light,
            0x7131_E3FF,
            0x7131_E333,
            0xFAF7_FFFF,
            0x958E_9BFF,
        ),
        (
            Mode::Dark,
            0xDAB8_FFFF,
            0xDAB8_FF40,
            0x120C_1DFF,
            0x6C66_72FF,
        ),
    ] {
        let t = ACME.tokens(mode);
        // The one accent the theme sets reaches every token made from it,
        // over the values neutral gives them.
        assert_eq!(t.color.accent, Color::rgba(accent));
        assert_eq!(t.color.text_accent, Color::rgba(accent));
        assert_eq!(t.color.icon_accent, Color::rgba(accent));
        assert_eq!(t.focus.outline_color, Color::rgba(accent));
        assert_eq!(t.color.accent_muted, Color::rgba(muted));
        // A pair of values, and a reference to another token.
        assert_eq!(t.color.background_body, Color::rgba(body));
        assert_eq!(t.color.border_control, Color::rgba(border));
        assert_eq!((t.radius.inner, t.radius.container), (6.0, 18.0));
        // What the theme leaves alone is neutral's.
        let neutral = themes::NEUTRAL.tokens(mode);
        assert_eq!(t.font.family.body, neutral.font.family.body);
        assert_eq!(t.space, neutral.space);

        let secondary = t.component(Component::Button, &[("variant", "secondary")]);
        assert_eq!(
            secondary
                .state(":hover")
                .color(Property::BackgroundColor, Color::rgba(0)),
            Some(Color::rgba(muted))
        );
        let card = t
            .component(Component::Card, &[("variant", "muted")])
            .scoped_tokens(t)
            .expect("the theme colors text in muted cards");
        assert_eq!(card.color.text_primary, Color::rgba(accent));
    }
    assert_eq!(ACME.icons, themes::NEUTRAL.icons);
}

struct Save;

impl Render for Save {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        div()
            .size(px(300.0))
            .astryx_page(cx)
            // Away from the pointer, which starts in the corner.
            .p(px(50.0))
            .child(Button::new("save", "Save").variant(ButtonVariant::Primary))
    }
}

#[gpui_kit::test]
fn components_draw_with_a_custom_theme(cx: &mut TestAppContext) {
    cx.update(gpui_astryx::init);
    let (_, cx) = cx.add_window_view(|_, _| Save);
    cx.update(|window, cx| {
        Theme::set_theme(&ACME, cx);
        for mode in Mode::ALL {
            Theme::set_mode(mode, cx);
            window.draw(cx).clear(cx);
            let scale = window.scale_factor();
            let accent = cx.tokens().color.accent;
            assert_eq!(accent, ACME.tokens(mode).color.accent);
            let radius = window
                .rendered_scene()
                .quads
                .iter()
                .filter(|q| q.background == accent.hsla().into())
                .map(|q| q.corner_radii.top_left.0 / scale)
                .reduce(f32::max)
                .expect("a button filled with the accent");
            // Neutral's buttons are not pills; this theme's are.
            assert_eq!(radius, cx.tokens().size.element_md / 2.0);
        }
    });
}
