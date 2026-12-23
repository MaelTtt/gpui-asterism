use std::time::Duration;

use gpui_asterism::tokens::{
    Color, CubicBezier, ShadowLayer, Theme, Token, TokenValue,
    custom::{Contrast, MotionScale, NeutralStyle, ThemeBuilder},
    themes,
};

// Theme::set_theme(acme_theme(), cx);
pub fn acme_theme() -> Theme {
    ThemeBuilder::new("acme", &themes::NEUTRAL)
        .accents(Color::rgba(0x7C3A_EDFF), Color::rgba(0xA78B_FAFF))
        .neutral_style(NeutralStyle::Warm)
        .contrast(Contrast::High)
        .radius(4.0, 1.3)
        .type_scale(15.0, 1.2)
        .body_font(["Inter", "Segoe UI", "sans-serif"])
        .code_font(["Fira Code"])
        .motion(MotionScale {
            fast: 100.0,
            medium: 250.0,
            slow: None,
            ratio: 0.75,
        })
        .set_modes(
            Token::ColorBackgroundBody,
            TokenValue::Color(Color::rgba(0xFAFA_F9FF)),
            TokenValue::Color(Color::rgba(0x0C0A_09FF)),
        )
        .set(
            Token::ColorError,
            TokenValue::Color(Color::rgba(0xB91C_1CFF)),
        )
        .set_modes(
            Token::ColorSuccess,
            TokenValue::Color(Color::rgba(0x7131_E3FF)),
            TokenValue::Color(Color::rgba(0x16A3_4A80)),
        )
        .follow(Token::ColorTextAccent, Token::ColorTextPrimary)
        .set(
            Token::DurationFast,
            TokenValue::Duration(Duration::from_nanos(250000)),
        )
        .set(
            Token::DurationMedium,
            TokenValue::Duration(Duration::from_millis(300)),
        )
        .set(
            Token::EaseStandard,
            TokenValue::Easing(CubicBezier {
                x1: 0.2,
                y1: 0.0,
                x2: 0.0,
                y2: 1.0,
            }),
        )
        .set(Token::FontWeightBold, TokenValue::Number(650.0))
        .set(Token::RadiusInner, TokenValue::Length(8.0))
        .set_modes(
            Token::ShadowLow,
            TokenValue::Shadow(&[
                ShadowLayer {
                    x: 0.0,
                    y: 2.0,
                    blur: 4.0,
                    spread: 0.0,
                    inset: false,
                    color: Color {
                        r: 0,
                        g: 0,
                        b: 0,
                        a: 13,
                    },
                },
                ShadowLayer {
                    x: 0.0,
                    y: 4.0,
                    blur: 12.0,
                    spread: 0.0,
                    inset: false,
                    color: Color {
                        r: 0,
                        g: 0,
                        b: 0,
                        a: 26,
                    },
                },
                ShadowLayer {
                    x: 0.0,
                    y: 0.0,
                    blur: 0.0,
                    spread: 1.0,
                    inset: true,
                    color: Color {
                        r: 0,
                        g: 0,
                        b: 0,
                        a: 0,
                    },
                },
            ]),
            TokenValue::Shadow(&[
                ShadowLayer {
                    x: 0.0,
                    y: 4.0,
                    blur: 6.0,
                    spread: 0.0,
                    inset: false,
                    color: Color {
                        r: 0,
                        g: 0,
                        b: 0,
                        a: 128,
                    },
                },
                ShadowLayer {
                    x: 0.0,
                    y: 12.0,
                    blur: 24.0,
                    spread: 0.0,
                    inset: false,
                    color: Color {
                        r: 0,
                        g: 0,
                        b: 0,
                        a: 179,
                    },
                },
                ShadowLayer {
                    x: 0.0,
                    y: 0.0,
                    blur: 0.0,
                    spread: 1.0,
                    inset: true,
                    color: Color {
                        r: 255,
                        g: 255,
                        b: 255,
                        a: 38,
                    },
                },
            ]),
        )
        .build()
}
