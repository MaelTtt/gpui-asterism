//! A theme file as the `ThemeBuilder` calls that make the same theme.

use std::{fmt::Write as _, time::Duration};

use gpui_asterism::tokens::{
    Color, Theme, Token, TokenValue,
    custom::{CssValue, Modes, RadiusScale, ThemeFile, TypeScale},
};

/// rustfmt's limit on a call's arguments before each takes a line.
const ARGUMENTS_WIDTH: usize = 60;

fn call(calls: &mut String, name: &str, arguments: &[String]) {
    let line = arguments.join(", ");
    if line.len() <= ARGUMENTS_WIDTH && !line.contains('\n') {
        let _ = write!(calls, "\n        .{name}({line})");
    } else {
        let lines = arguments.join(",\n").replace('\n', "\n            ");
        let _ = write!(calls, "\n        .{name}(\n            {lines},\n        )");
    }
}

/// Rust for a function that makes `file`'s theme, which is `theme`.
pub(super) fn source(file: &ThemeFile, theme: &Theme) -> String {
    let mut calls = String::new();
    if let Some(accent) = &file.color.accent {
        let [on_light, on_dark] = accent
            .each()
            .map(|hex| color(Color::from_hex(hex.trim()).unwrap_or(Color::rgba(0))));
        match accent {
            Modes::Both(_) => call(&mut calls, "accent", &[on_light]),
            Modes::Each(_) => call(&mut calls, "accents", &[on_light, on_dark]),
        }
    }
    if let Some(style) = file.color.neutral_style {
        call(
            &mut calls,
            "neutral_style",
            &[format!("NeutralStyle::{style:?}")],
        );
    }
    if let Some(contrast) = file.color.contrast {
        call(&mut calls, "contrast", &[format!("Contrast::{contrast:?}")]);
    }
    if let Some(RadiusScale { base, multiplier }) = file.radius {
        call(
            &mut calls,
            "radius",
            &[format!("{base:?}"), format!("{multiplier:?}")],
        );
    }
    if let Some(TypeScale { base, ratio }) = file.typography.scale {
        call(
            &mut calls,
            "type_scale",
            &[format!("{base:?}"), format!("{ratio:?}")],
        );
    }
    let family = &theme.light.font.family;
    for (name, role, families) in [
        ("body_font", &file.typography.body, family.body),
        ("heading_font", &file.typography.heading, family.heading),
        ("code_font", &file.typography.code, family.code),
    ] {
        if role.is_some() {
            call(&mut calls, name, &[format!("{families:?}")]);
        }
    }
    if let Some(scale) = file.motion {
        let _ = write!(
            calls,
            "\n        .motion(MotionScale {{\n            fast: {:?},\n            \
             medium: {:?},\n            slow: {:?},\n            ratio: {:?},\n        }})",
            scale.fast, scale.medium, scale.slow, scale.ratio
        );
    }
    for (name, values) in &file.tokens {
        let Some(token) = Token::from_name(name) else {
            continue;
        };
        let name = format!("Token::{token:?}");
        let value = |tokens: &gpui_asterism::tokens::Tokens| value(tokens.get(token));
        let source = match values {
            Modes::Both(CssValue::Text(text)) => followed(text),
            _ => None,
        };
        match (source, values) {
            (Some(source), _) => call(&mut calls, "follow", &[name, format!("Token::{source:?}")]),
            (None, Modes::Both(_)) => call(&mut calls, "set", &[name, value(&theme.light)]),
            // A token that follows another in one mode alone has no call of
            // its own; the value it takes is the same.
            (None, Modes::Each(_)) => call(
                &mut calls,
                "set_modes",
                &[name, value(&theme.light), value(&theme.dark)],
            ),
        }
    }

    let base = match file.extends.as_str() {
        "astryx" => "DEFAULT".to_owned(),
        name => name.to_uppercase(),
    };
    let function = function_name(&file.name);
    format!(
        "{}\n\n// Theme::set_theme({function}(), cx);\npub fn {function}() -> Theme {{\n    \
         ThemeBuilder::new({:?}, &themes::{base}){calls}\n        .build()\n}}\n",
        imports(&calls),
        file.name,
    )
}

/// The `use` for what `calls` names.
fn imports(calls: &str) -> String {
    let named = |names: &[&'static str]| {
        names
            .iter()
            .copied()
            .filter(|name| {
                calls.contains(&format!("{name} {{")) || calls.contains(&format!("{name}::"))
            })
            .collect::<Vec<_>>()
    };
    let mut items = named(&["Color", "CubicBezier", "ShadowLayer"]);
    items.push("Theme");
    items.extend(named(&["Token", "TokenValue"]));
    let mut custom = named(&["Contrast", "MotionScale", "NeutralStyle"]);
    custom.push("ThemeBuilder");
    let (items, custom) = (items.join(", "), custom.join(", "));
    let duration = if calls.contains("Duration::from") {
        "use std::time::Duration;\n\n"
    } else {
        ""
    };
    let custom = if custom.contains(',') {
        format!("custom::{{{custom}}}")
    } else {
        format!("custom::{custom}")
    };
    let line = format!("use gpui_asterism::tokens::{{{items}, {custom}, themes}};");
    if line.len() <= 100 && !custom.contains('{') {
        format!("{duration}{line}")
    } else {
        format!(
            "{duration}use gpui_asterism::tokens::{{\n    {items},\n    {custom},\n    themes,\n}};"
        )
    }
}

/// `name` as a function's: `acme_theme` for `Acme`.
fn function_name(name: &str) -> String {
    let mut out: String = name
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    if out.starts_with(|c: char| c.is_ascii_digit()) {
        out.insert_str(0, "theme_");
    }
    // Keeps a name such as `type` from being a keyword.
    if !out.ends_with("theme") {
        out.push_str("_theme");
    }
    out
}

/// The token a CSS value follows.
fn followed(text: &str) -> Option<Token> {
    let name = text.trim().strip_prefix("var(")?.strip_suffix(')')?;
    Token::from_name(name.trim())
}

fn color(color: Color) -> String {
    let n = color.to_rgba();
    format!("Color::rgba(0x{:04X}_{:04X})", n >> 16, n & 0xFFFF)
}

fn value(value: TokenValue) -> String {
    match value {
        TokenValue::Color(value) => format!("TokenValue::Color({})", color(value)),
        TokenValue::Length(px) => format!("TokenValue::Length({px:?})"),
        TokenValue::Number(n) => format!("TokenValue::Number({n:?})"),
        TokenValue::Families(names) => format!("TokenValue::Families(&{names:?})"),
        TokenValue::Duration(time) => {
            let ms = time.as_millis() as u64;
            if time == Duration::from_millis(ms) {
                format!("TokenValue::Duration(Duration::from_millis({ms}))")
            } else {
                format!(
                    "TokenValue::Duration(Duration::from_nanos({}))",
                    time.as_nanos()
                )
            }
        }
        TokenValue::Easing(curve) => format!("TokenValue::Easing({curve:#?})"),
        TokenValue::Shadow(layers) => {
            let layers: Vec<String> = layers
                .iter()
                // Literals, colors too: a slice with a call in it is not
                // `'static`.
                .map(|layer| format!("{layer:#?},\n").replace('\n', "\n    "))
                .collect();
            format!(
                "TokenValue::Shadow(&[\n    {}\n])",
                layers.concat().trim_end()
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn function_names_are_rust_names() {
        for (name, function) in [
            ("my-theme", "my_theme"),
            ("Acme", "acme_theme"),
            ("type", "type_theme"),
            ("2cool", "theme_2cool_theme"),
            ("", "_theme"),
        ] {
            assert_eq!(function_name(name), function);
        }
    }

    #[test]
    fn a_theme_with_no_changes_imports_only_what_it_uses() {
        let file = ThemeFile::new("acme", "astryx");
        assert_eq!(
            source(&file, &file.build().unwrap()),
            "use gpui_asterism::tokens::{Theme, custom::ThemeBuilder, themes};\n\n\
             // Theme::set_theme(acme_theme(), cx);\n\
             pub fn acme_theme() -> Theme {\n    \
             ThemeBuilder::new(\"acme\", &themes::DEFAULT)\n        .build()\n}\n"
        );
    }
}
