//! Runtime themes against what Astryx core makes of the same inputs
//! (`parity/scales.json`, written by `cargo xtask export-tokens`).

use std::{collections::BTreeSet, time::Duration};

use astryx_tokens::{
    Color, Component, CubicBezier, Property, StyleValue, Theme, Token, TokenValue, Tokens,
    custom::{Contrast, MotionScale, NeutralStyle, ThemeBuilder},
    themes,
};
use serde_json::Value;

fn number(v: &Value) -> f32 {
    v.as_f64().unwrap_or_else(|| panic!("{v} is no number")) as f32
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_else(|| panic!("{v} is no string"))
}

/// `#RRGGBB` or `#RRGGBBAA`.
fn color(v: &Value) -> Color {
    let hex = text(v).trim_start_matches('#');
    let n = u32::from_str_radix(hex, 16).expect("a hex color");
    Color::rgba(if hex.len() == 6 { n << 8 | 0xFF } else { n })
}

/// Both halves of a value that may be a light and dark pair.
fn pair(v: &Value) -> [&Value; 2] {
    v.as_array().map_or([v, v], |pair| [&pair[0], &pair[1]])
}

fn families(font: &Value) -> Vec<String> {
    let fallbacks = font["fallbacks"].as_str().into_iter();
    std::iter::once(text(&font["family"]))
        .chain(fallbacks.flat_map(|list| list.split(", ")))
        .map(str::to_owned)
        .collect()
}

/// The theme a sample's input describes, made in Rust.
fn build(input: &Value, base: &Theme) -> Theme {
    let mut theme = ThemeBuilder::new("sample", base);
    let given = |v: &Value| !v.is_null();
    let scale = &input["color"];
    if given(&scale["accent"]) {
        let [light, dark] = pair(&scale["accent"]).map(color);
        theme = theme.accents(light, dark);
    }
    if given(&scale["neutralStyle"]) {
        theme = theme.neutral_style(match text(&scale["neutralStyle"]) {
            "warm" => NeutralStyle::Warm,
            "cool" => NeutralStyle::Cool,
            _ => NeutralStyle::Neutral,
        });
    }
    if given(&scale["contrast"]) {
        theme = theme.contrast(match text(&scale["contrast"]) {
            "high" => Contrast::High,
            _ => Contrast::Standard,
        });
    }
    let radius = &input["radius"];
    if given(radius) {
        theme = theme.radius(number(&radius["base"]), number(&radius["multiplier"]));
    }
    let typography = &input["typography"];
    if given(&typography["scale"]) {
        let scale = &typography["scale"];
        theme = theme.type_scale(number(&scale["base"]), number(&scale["ratio"]));
    }
    if given(&typography["body"]) {
        theme = theme.body_font(families(&typography["body"]));
    }
    if given(&typography["heading"]) {
        theme = theme.heading_font(families(&typography["heading"]));
    }
    if given(&typography["code"]) {
        theme = theme.code_font(families(&typography["code"]));
    }
    let motion = &input["motion"];
    if given(motion) {
        theme = theme.motion(MotionScale {
            fast: number(&motion["fast"]),
            medium: number(&motion["medium"]),
            slow: motion["slow"].as_f64().map(|ms| ms as f32),
            ratio: number(&motion["ratio"]),
        });
    }
    for (name, value) in input["tokens"].as_object().into_iter().flatten() {
        let token = Token::from_name(name).expect("a token");
        let [light, dark] = pair(value).map(|v| match base.light.get(token) {
            TokenValue::Color(_) => TokenValue::Color(color(v)),
            _ => TokenValue::Length(text(v).trim_end_matches("px").parse().expect("pixels")),
        });
        theme = theme.set_modes(token, light, dark);
    }
    theme.build()
}

/// Whether a token has the exported value.
fn matches(actual: TokenValue, expected: &Value) -> bool {
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    match actual {
        TokenValue::Color(c) => c == color(expected),
        TokenValue::Length(n) | TokenValue::Number(n) => n == number(expected),
        TokenValue::Families(names) => list(expected).iter().map(text).eq(names.iter().copied()),
        TokenValue::Duration(time) => {
            time == Duration::from_secs_f64(expected.as_f64().unwrap() / 1e3)
        }
        TokenValue::Easing(CubicBezier { x1, y1, x2, y2 }) => {
            list(expected).iter().map(number).eq([x1, y1, x2, y2])
        }
        TokenValue::Shadow(_) => panic!("no scale makes a shadow"),
    }
}

#[test]
fn runtime_themes_match_astryx() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../parity/scales.json");
    let samples: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let samples = samples.as_array().unwrap();
    assert!(samples.len() > 40);
    let mut wrong = Vec::new();
    let mut compared = [0_usize; 2];
    for sample in samples {
        let input = &sample["input"];
        let base = themes::by_name(text(&input["base"])).expect("a bundled theme");
        let theme = build(input, base);
        for (surface, base, actual) in [
            ("light", &base.light, &theme.light),
            ("dark", &base.dark, &theme.dark),
            ("onDark", &base.on_dark, &theme.on_dark),
            ("onLight", &base.on_light, &theme.on_light),
        ] {
            let changed = &sample["tokens"][surface];
            for token in Token::ALL {
                let value = actual.get(token);
                let expected = &changed[token.name()];
                compared[0] += 1;
                let right = if expected.is_null() {
                    value == base.get(token)
                } else {
                    matches(value, expected)
                };
                if !right {
                    wrong.push(format!(
                        "{input} {surface} {}: {value:?}, not {expected}",
                        token.name()
                    ));
                }
            }
            for rule in sample["rules"][surface].as_array().unwrap() {
                compared[1] += usize::from(check_rule(input, surface, actual, rule, &mut wrong));
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} differ:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
    assert!(compared[0] > 40_000 && compared[1] > 1_000, "{compared:?}");
}

/// Checks a component rule's value the derived theme changes, if Rust has
/// the component.
fn check_rule(
    input: &Value,
    surface: &str,
    tokens: &Tokens,
    rule: &Value,
    wrong: &mut Vec<String>,
) -> bool {
    let name = text(&rule[0]);
    let Some(component) = Component::ALL.into_iter().find(|c| c.name() == name) else {
        return false;
    };
    let when: Vec<(&str, &str)> = rule[1]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| (text(&c[0]), text(&c[1])))
        .collect();
    let state = rule[2].as_str();
    // The rule itself, not what wins over it for those props.
    let own = tokens.components[component as usize]
        .iter()
        .find(|r| r.when == when && r.state == state)
        .and_then(|r| {
            r.declarations
                .iter()
                .find(|d| d.property.name() == text(&rule[3]))
        });
    let value = match own.map(|d| d.value) {
        Some(StyleValue::Token(token, 1.0)) => Some(tokens.get(token)),
        Some(StyleValue::Color(c)) => Some(TokenValue::Color(c)),
        Some(StyleValue::Length(n)) => Some(TokenValue::Length(n)),
        Some(StyleValue::Number(n)) => Some(TokenValue::Number(n)),
        _ => None,
    };
    let expected = match &rule[4]["value"] {
        Value::Array(one) if rule[4]["kind"] == "lengths" && one.len() == 1 => &one[0],
        value => value,
    };
    let property = text(&rule[3]);
    if own.is_none() && name != "badge" {
        // Core writes a type scale out as rules for headings and text too.
        // Its own theme has none here: those components draw these tokens
        // without a rule.
        assert_eq!(input["base"], "astryx", "{rule}");
        let style = match when[0] {
            ("level", level) => format!("heading-{level}"),
            (_, style) => style.to_owned(),
        };
        let token = match property {
            "font-size" => format!("--text-{style}-size"),
            "font-weight" => format!("--text-{style}-weight"),
            "line-height" => format!("--text-{style}-leading"),
            _ if style == "code" => "--font-family-code".to_owned(),
            _ if style.starts_with("heading") || style.starts_with("display") => {
                "--font-family-heading".to_owned()
            }
            _ => "--font-family-body".to_owned(),
        };
        let token = Token::from_name(&token).expect("a token");
        assert!(matches(tokens.get(token), expected), "{input} {rule}");
        return true;
    }
    // Core's type scale also takes back the typeface these themes set for
    // display text. Here every rule of the base theme stays
    // (`ThemeBuilder::type_scale`).
    let own_display_font = ["butter", "gothic", "y2k"].map(Value::from);
    if own_display_font.contains(&input["base"])
        && name == "text"
        && property == "font-family"
        && matches!(when[..], [("type", style)] if style.starts_with("display-"))
    {
        return false;
    }
    if !value.is_some_and(|value| matches(value, expected)) {
        wrong.push(format!("{input} {surface} rule {rule}: {own:?} {value:?}"));
    }
    true
}

/// A component reads its rules' references from the theme it is in.
#[test]
fn component_rules_follow_a_runtime_theme() {
    let accent = TokenValue::Color(Color::rgba(0x1234_56FF));
    let mut references = BTreeSet::new();
    for base in themes::ALL {
        for rules in base.light.components {
            for declaration in rules.iter().flat_map(|rule| rule.declarations) {
                if let StyleValue::Token(token, _) = declaration.value {
                    references.insert(token);
                }
            }
        }
    }
    assert!(references.contains(&Token::ColorErrorMuted));
    let theme = ThemeBuilder::new("red", &themes::NEUTRAL)
        .set(Token::ColorErrorMuted, accent)
        .build();
    let button = theme
        .light
        .component(Component::Button, &[("variant", "destructive")]);
    assert_eq!(
        button.color(Property::BackgroundColor, Color::rgba(0)),
        Some(Color::rgba(0x1234_56FF))
    );
}
