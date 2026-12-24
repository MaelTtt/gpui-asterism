//! Token values as Rust literals.

use std::fmt::Write as _;

use serde_json::Value;

use super::{Result, names::token_variant};

fn float(v: &Value) -> Result<String> {
    let n = v.as_f64().ok_or_else(|| format!("{v} is not a number"))?;
    // f32 has about seven significant digits; more would be noise.
    let n = n as f32;
    let s = format!("{n:?}");
    Ok(if s.contains('.') || s.contains('e') {
        s
    } else {
        format!("{s}.0")
    })
}

fn color(v: &Value) -> Result<String> {
    let hex = v
        .as_str()
        .and_then(|s| s.strip_prefix('#'))
        .filter(|h| h.len() == 8)
        .ok_or_else(|| format!("{v} is not #RRGGBBAA"))?;
    Ok(format!("Color::rgba(0x{})", hex.to_ascii_uppercase()))
}

pub(super) fn value(kind: &str, v: &Value) -> Result<String> {
    Ok(match kind {
        "color" => color(v)?,
        "length" | "weight" | "leading" => float(v)?,
        "families" => {
            let names: Vec<String> = v
                .as_array()
                .ok_or("families is not a list")?
                .iter()
                .map(|n| format!("{:?}", n.as_str().unwrap_or_default()))
                .collect();
            format!("&[{}]", names.join(", "))
        }
        "shadow" => {
            let mut layers = Vec::new();
            for l in v.as_array().ok_or("shadow is not a list")? {
                layers.push(format!(
                    "ShadowLayer {{ x: {}, y: {}, blur: {}, spread: {}, inset: {}, color: {} }}",
                    float(&l["x"])?,
                    float(&l["y"])?,
                    float(&l["blur"])?,
                    float(&l["spread"])?,
                    l["isInset"].as_bool().unwrap_or(false),
                    color(&l["color"])?,
                ));
            }
            format!("&[{}]", layers.join(", "))
        }
        "duration" => {
            let ms = v.as_f64().ok_or("duration is not a number")?;
            if ms.fract() == 0.0 && ms >= 0.0 {
                format!("Duration::from_millis({})", ms as u64)
            } else {
                format!("Duration::from_micros({})", (ms * 1000.0).round() as u64)
            }
        }
        "easing" => {
            let p = v.as_array().ok_or("easing is not a list")?;
            format!(
                "CubicBezier {{ x1: {}, y1: {}, x2: {}, y2: {} }}",
                float(&p[0])?,
                float(&p[1])?,
                float(&p[2])?,
                float(&p[3])?
            )
        }
        other => return Err(format!("unknown token kind {other}")),
    })
}

/// The tokens one of a theme's `Tokens` declares as references, as a Rust
/// `&[Link]`.
pub(super) fn links(links: &Value) -> Result<String> {
    let links = links
        .as_object()
        .ok_or("a theme lists no token links")?
        .iter()
        .map(|(token, link)| {
            let source = link["token"].as_str().map_or_else(
                || "None".to_owned(),
                |source| format!("Some(Token::{})", token_variant(source)),
            );
            let alpha = match &link["alpha"] {
                Value::Null => "1.0".to_owned(),
                alpha => float(alpha)?,
            };
            Ok(format!(
                "Link {{ token: Token::{}, source: {source}, alpha: {alpha} }}",
                token_variant(token)
            ))
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(format!("&[{}]", links.join(", ")))
}

/// A theme's icons as a Rust `Icons` value: each exported icon by its
/// Astryx name and its Rust field.
pub(super) fn render_icons(name: &str, icons: &Value) -> Result<String> {
    let mut out = String::from("Icons { ");
    for (which, field) in [
        ("success", "success"),
        ("error", "error"),
        ("warning", "warning"),
        ("info", "info"),
        ("close", "close"),
        ("chevronDown", "chevron_down"),
        ("chevronLeft", "chevron_left"),
        ("chevronRight", "chevron_right"),
        ("chevronsLeft", "chevrons_left"),
        ("chevronsRight", "chevrons_right"),
        ("numberInput:stepperDown", "stepper_down"),
        ("check", "check"),
        ("search", "search"),
        ("arrowUp", "arrow_up"),
        ("arrowDown", "arrow_down"),
        ("arrowsUpDown", "arrows_up_down"),
        ("funnel", "funnel"),
        ("externalLink", "external_link"),
        ("moreHorizontal", "more_horizontal"),
        ("menu", "menu"),
        ("drag", "drag"),
        ("copy", "copy"),
        ("calendar", "calendar"),
        ("clock", "clock"),
        ("checkDouble", "check_double"),
        ("wrench", "wrench"),
        ("stop", "stop"),
        ("upload", "upload"),
    ] {
        let icon = &icons[which];
        let missing = || format!("{name} has no {which} icon");
        let paint = &icon["paint"];
        let paint = match paint["kind"].as_str() {
            Some("fill") => format!(
                "IconPaint::Fill {{ even_odd: {} }}",
                paint["evenOdd"].as_bool().ok_or_else(missing)?
            ),
            Some("stroke") => {
                let cap = match paint["cap"].as_str() {
                    Some("butt") => "Butt",
                    Some("round") => "Round",
                    Some("square") => "Square",
                    other => return Err(format!("{name} {which} icon: stroke cap {other:?}")),
                };
                let join = match paint["join"].as_str() {
                    Some("miter") => "Miter",
                    Some("round") => "Round",
                    Some("bevel") => "Bevel",
                    other => return Err(format!("{name} {which} icon: stroke join {other:?}")),
                };
                format!(
                    "IconPaint::Stroke {{ width: {}, cap: StrokeCap::{cap}, join: StrokeJoin::{join} }}",
                    float(&paint["width"])?
                )
            }
            other => return Err(format!("{name} {which} icon: paint {other:?}")),
        };
        let paths = icon["paths"]
            .as_array()
            .ok_or_else(missing)?
            .iter()
            .map(|p| p.as_str().map(|p| format!("{p:?}")).ok_or_else(missing))
            .collect::<Result<Vec<_>>>()?;
        write!(
            out,
            "{field}: Icon {{ view_box: {}, paint: {paint}, paths: &[{}] }}, ",
            float(&icon["viewBox"])?,
            paths.join(", ")
        )
        .unwrap();
    }
    out.push('}');
    Ok(out)
}

/// A component rule declaration's value as a Rust `StyleValue`.
pub(super) fn style_value(d: &Value) -> Result<String> {
    if let Some(token) = d["token"].as_str() {
        let alpha = match &d["alpha"] {
            Value::Null => "1.0".to_owned(),
            alpha => float(alpha)?,
        };
        return Ok(format!(
            "StyleValue::Token(Token::{}, {alpha})",
            token_variant(token)
        ));
    }
    let v = &d["value"];
    Ok(match d["kind"].as_str().unwrap_or_default() {
        "color" => format!("StyleValue::Color({})", color(v)?),
        "currentColor" => format!("StyleValue::CurrentColor({})", float(v)?),
        "length" => format!("StyleValue::Length({})", float(v)?),
        "number" => format!("StyleValue::Number({})", float(v)?),
        "lengths" => format!(
            "StyleValue::Lengths(&[{}])",
            v.as_array()
                .ok_or("lengths are not a list")?
                .iter()
                .map(float)
                .collect::<Result<Vec<_>>>()?
                .join(", ")
        ),
        "keyword" => format!("StyleValue::Keyword({:?})", v.as_str().unwrap_or_default()),
        "families" => format!("StyleValue::Families({})", value("families", v)?),
        "shadow" => format!("StyleValue::Shadow({})", value("shadow", v)?),
        other => return Err(format!("unknown component value kind {other}")),
    })
}
