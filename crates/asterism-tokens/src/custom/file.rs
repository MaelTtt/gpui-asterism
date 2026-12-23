//! Themes written as JSON (the `file` feature), with the fields of Astryx's
//! `defineTheme`.

use alloc::{
    borrow::ToOwned,
    collections::BTreeMap,
    format,
    string::{String, ToString},
    vec::Vec,
};
use core::{fmt, str::FromStr, time::Duration};
use std::{io, path::Path};

use serde::{Deserialize, Serialize};

use super::{Contrast, Declared, MotionScale, NeutralStyle, ThemeBuilder};
use crate::{Color, CubicBezier, Theme, Token, TokenValue, themes};

/// A theme as JSON describes it: the options of Astryx's `defineTheme`, for
/// the parts [`ThemeBuilder`] makes at runtime.
///
/// ```
/// use asterism_tokens::custom::ThemeFile;
///
/// let file: ThemeFile = r##"{
///     "name": "acme",
///     "extends": "neutral",
///     "color": {"accent": ["#7C3AED", "#A78BFA"], "neutralStyle": "warm"},
///     "radius": {"base": 4, "multiplier": 1.5},
///     "typography": {"body": {"family": "Inter", "fallbacks": "sans-serif"}},
///     "tokens": {
///         "--color-background-body": ["#FAFAF9", "#0C0A09"],
///         "--color-text-accent": "var(--color-text-primary)"
///     }
/// }"##
/// .parse()?;
/// let theme = file.build()?;
/// assert_eq!(theme.light.radius.element, 12.0);
/// # Ok::<(), asterism_tokens::custom::ThemeFileError>(())
/// ```
///
/// Every field but `name` can be left out. One that is not here is an error,
/// rather than a setting that silently does nothing.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThemeFile {
    pub name: String,
    /// The bundled theme this one starts as: `"astryx"`, core's own, unless
    /// set.
    #[serde(default = "core_theme")]
    pub extends: String,
    #[serde(default, skip_serializing_if = "is_default")]
    pub color: ColorScale,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radius: Option<RadiusScale>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub typography: Typography,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub motion: Option<MotionScale>,
    /// Single tokens by CSS name. A value is what CSS takes (`"#7C3AED"`,
    /// `"12px"`, `"150ms"`, `"Inter, sans-serif"`), a number of pixels or
    /// milliseconds, or another token to follow (`"var(--color-accent)"`),
    /// which is all a shadow can be.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub tokens: BTreeMap<String, Modes<CssValue>>,
}

/// See [`ThemeBuilder::accent`], [`neutral_style`](ThemeBuilder::neutral_style)
/// and [`contrast`](ThemeBuilder::contrast).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ColorScale {
    /// A hex color.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent: Option<Modes<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub neutral_style: Option<NeutralStyle>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub contrast: Option<Contrast>,
}

/// See [`ThemeBuilder::radius`].
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RadiusScale {
    pub base: f32,
    pub multiplier: f32,
}

/// The type scale and the font families.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Typography {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<TypeScale>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<FontRole>,
    /// The body's families unless set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heading: Option<FontRole>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<FontRole>,
}

/// See [`ThemeBuilder::type_scale`].
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TypeScale {
    pub base: f32,
    pub ratio: f32,
}

/// A font family and the ones to fall back to.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FontRole {
    pub family: String,
    /// A CSS list, such as `"\"Segoe UI\", sans-serif"`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallbacks: Option<String>,
}

/// One value for both modes, or `[light, dark]`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    untagged,
    expecting = "expected a value, or a [light, dark] pair of values"
)]
pub enum Modes<T> {
    Both(T),
    Each([T; 2]),
}

impl<T> Modes<T> {
    /// The light and the dark value.
    pub fn each(&self) -> [&T; 2] {
        match self {
            Self::Both(value) => [value, value],
            Self::Each([light, dark]) => [light, dark],
        }
    }
}

/// A token's value: CSS text, or a bare number.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged, expecting = "expected a string or a number")]
pub enum CssValue {
    Number(f32),
    Text(String),
}

/// Why a theme file gives no theme.
#[derive(Debug)]
pub enum ThemeFileError {
    Read(io::Error),
    /// Not JSON, or not a theme's; the message has the line and column.
    Json(serde_json::Error),
    /// A value that does not fit its field.
    Value {
        /// The field, such as `"tokens.--color-accent"`.
        field: String,
        reason: String,
    },
}

impl fmt::Display for ThemeFileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read(error) => write!(f, "cannot read the theme: {error}"),
            Self::Json(error) => write!(f, "{error}"),
            Self::Value { field, reason } => write!(f, "{field}: {reason}"),
        }
    }
}

impl core::error::Error for ThemeFileError {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        match self {
            Self::Read(error) => Some(error),
            Self::Json(error) => Some(error),
            Self::Value { .. } => None,
        }
    }
}

impl From<serde_json::Error> for ThemeFileError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

impl From<io::Error> for ThemeFileError {
    fn from(error: io::Error) -> Self {
        Self::Read(error)
    }
}

impl FromStr for ThemeFile {
    type Err = ThemeFileError;

    fn from_str(json: &str) -> Result<Self, Self::Err> {
        Ok(serde_json::from_str(json)?)
    }
}

impl ThemeFile {
    /// A theme that is `extends`, a bundled theme, until its fields are set.
    #[must_use]
    pub fn new(name: impl Into<String>, extends: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            extends: extends.into(),
            color: ColorScale::default(),
            radius: None,
            typography: Typography::default(),
            motion: None,
            tokens: BTreeMap::new(),
        }
    }

    /// Reads a JSON file.
    ///
    /// # Errors
    ///
    /// If it cannot be read or is not a theme.
    pub fn read(path: impl AsRef<Path>) -> Result<Self, ThemeFileError> {
        std::fs::read_to_string(path)?.parse()
    }

    /// The JSON this parses from, indented.
    #[must_use]
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("strings and numbers are JSON")
    }

    /// Makes the theme.
    ///
    /// # Errors
    ///
    /// If `extends` is not a bundled theme, or a value does not fit its
    /// field.
    pub fn build(&self) -> Result<Theme, ThemeFileError> {
        let base = themes::by_name(&self.extends).ok_or_else(|| {
            let names: Vec<&str> = themes::ALL.iter().map(|theme| &*theme.name).collect();
            wrong(
                "extends",
                format!(
                    "no bundled theme is named {:?}; there are {}",
                    self.extends,
                    names.join(", ")
                ),
            )
        })?;
        self.build_on(base)
    }

    /// Makes the theme from `base`, such as an app's own, whatever
    /// `extends` says.
    ///
    /// # Errors
    ///
    /// If a value does not fit its field.
    pub fn build_on(&self, base: &Theme) -> Result<Theme, ThemeFileError> {
        let mut theme = ThemeBuilder::new(self.name.clone(), base);
        if let Some(accent) = &self.color.accent {
            let [light, dark] = accent.each().map(|hex| {
                color(hex).ok_or_else(|| wrong("color.accent", format!("{hex:?} is no hex color")))
            });
            theme = theme.accents(light?, dark?);
        }
        if let Some(style) = self.color.neutral_style {
            theme = theme.neutral_style(style);
        }
        if let Some(contrast) = self.color.contrast {
            theme = theme.contrast(contrast);
        }
        if let Some(RadiusScale { base, multiplier }) = self.radius {
            at_least_zero("radius.base", base)?;
            at_least_zero("radius.multiplier", multiplier)?;
            theme = theme.radius(base, multiplier);
        }
        if let Some(TypeScale { base, ratio }) = self.typography.scale {
            above_zero("typography.scale.base", base)?;
            above_zero("typography.scale.ratio", ratio)?;
            theme = theme.type_scale(base, ratio);
        }
        if let Some(role) = &self.typography.body {
            theme = theme.body_font(role.families("typography.body")?);
        }
        if let Some(role) = &self.typography.heading {
            theme = theme.heading_font(role.families("typography.heading")?);
        }
        if let Some(role) = &self.typography.code {
            theme = theme.code_font(role.families("typography.code")?);
        }
        if let Some(scale) = self.motion {
            at_least_zero("motion.fast", scale.fast)?;
            at_least_zero("motion.medium", scale.medium)?;
            at_least_zero("motion.slow", scale.slow.unwrap_or_default())?;
            above_zero("motion.ratio", scale.ratio)?;
            theme = theme.motion(scale);
        }
        for (name, values) in &self.tokens {
            let of = |reason| wrong(&format!("tokens.{name}"), reason);
            let token = Token::from_name(name)
                .ok_or_else(|| of("Astryx has no token of that name".to_owned()))?;
            let [light, dark] = values
                .each()
                .map(|value| declared(value, &base.light.get(token), base).map_err(of));
            theme.tokens.push((token, [light?, dark?]));
        }
        Ok(theme.build())
    }
}

impl FontRole {
    fn families(&self, field: &str) -> Result<Vec<String>, ThemeFileError> {
        let mut all = Vec::from([self.family.trim().to_owned()]);
        all.extend(self.fallbacks.as_deref().map(families).unwrap_or_default());
        if all[0].is_empty() {
            return Err(wrong(field, "the family has no name".to_owned()));
        }
        Ok(all)
    }
}

fn core_theme() -> String {
    "astryx".to_owned()
}

fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

fn wrong(field: &str, reason: String) -> ThemeFileError {
    ThemeFileError::Value {
        field: field.to_owned(),
        reason,
    }
}

fn at_least_zero(field: &str, n: f32) -> Result<(), ThemeFileError> {
    if n.is_finite() && n >= 0.0 {
        Ok(())
    } else {
        Err(wrong(field, format!("{n} is not zero or more")))
    }
}

fn above_zero(field: &str, n: f32) -> Result<(), ThemeFileError> {
    if n.is_finite() && n > 0.0 {
        Ok(())
    } else {
        Err(wrong(field, format!("{n} is not above zero")))
    }
}

/// What a file sets a token to, when the token's values are like `like`.
fn declared(value: &CssValue, like: &TokenValue, base: &Theme) -> Result<Declared, String> {
    if let CssValue::Text(text) = value
        && let Some(name) = call(text, "var")
    {
        let source = Token::from_name(name).ok_or(format!("Astryx has no token {name:?}"))?;
        return if base.light.get(source).same_kind(like) {
            Ok(Declared::Follows(source, 1.0))
        } else {
            Err(format!("{name} is another kind of value"))
        };
    }
    let (expected, parsed) = match like {
        TokenValue::Color(_) => (
            "a hex color",
            match value {
                CssValue::Text(text) => color(text).map(TokenValue::Color),
                CssValue::Number(_) => None,
            },
        ),
        TokenValue::Length(_) => (
            "a length, such as \"12px\"",
            unit(value, &[("px", 1.0), ("rem", 16.0)], 1.0).map(|px| TokenValue::Length(px as f32)),
        ),
        TokenValue::Number(_) => (
            "a number",
            unit(value, &[("", 1.0)], 1.0).map(|n| TokenValue::Number(n as f32)),
        ),
        TokenValue::Duration(_) => (
            "a time, such as \"150ms\"",
            unit(value, &[("ms", 1e-3), ("s", 1.0)], 1e-3)
                .and_then(|s| Duration::try_from_secs_f64(s).ok())
                .map(TokenValue::Duration),
        ),
        TokenValue::Easing(_) => (
            "an easing, such as \"cubic-bezier(0.2, 0, 0, 1)\"",
            match value {
                CssValue::Text(text) => easing(text).map(TokenValue::Easing),
                CssValue::Number(_) => None,
            },
        ),
        TokenValue::Families(_) => (
            "font families, such as \"Inter, sans-serif\"",
            match value {
                CssValue::Text(text) => Some(families(text))
                    .filter(|names| !names.is_empty())
                    .map(|names| TokenValue::Families(super::families_of(names))),
                CssValue::Number(_) => None,
            },
        ),
        TokenValue::Shadow(_) => (
            "another shadow to follow, such as \"var(--shadow-med)\"",
            None,
        ),
    };
    parsed.map(Declared::Value).ok_or_else(|| {
        let value = match value {
            CssValue::Number(n) => n.to_string(),
            CssValue::Text(text) => format!("{text:?}"),
        };
        format!("{value} is not {expected}")
    })
}

fn color(text: &str) -> Option<Color> {
    let text = text.trim();
    if text == "transparent" {
        return Some(Color::rgba(0));
    }
    Color::from_hex(text)
}

/// The arguments of `name(...)`.
fn call<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let rest = text.trim().strip_prefix(name)?;
    Some(rest.strip_prefix('(')?.strip_suffix(')')?.trim())
}

/// A quantity of zero or more, in units of `units`' factors; a bare number
/// takes the factor `bare`.
fn unit(value: &CssValue, units: &[(&str, f64)], bare: f64) -> Option<f64> {
    let number = match value {
        // As written: 1.2 rather than the nearest `f32`.
        CssValue::Number(n) => super::wide(*n) * bare,
        CssValue::Text(text) => {
            let text = text.trim();
            units
                .iter()
                .find_map(|(name, factor)| {
                    let n: f64 = text.strip_suffix(name)?.parse().ok()?;
                    Some(n * factor)
                })
                .or_else(|| text.parse().ok().filter(|n: &f64| *n == 0.0))?
        }
    };
    (number.is_finite() && number >= 0.0).then_some(number)
}

fn easing(text: &str) -> Option<CubicBezier> {
    let curve = |x1, y1, x2, y2| CubicBezier { x1, y1, x2, y2 };
    let named = match text.trim() {
        "linear" => curve(0.0, 0.0, 1.0, 1.0),
        "ease" => curve(0.25, 0.1, 0.25, 1.0),
        "ease-in" => curve(0.42, 0.0, 1.0, 1.0),
        "ease-out" => curve(0.0, 0.0, 0.58, 1.0),
        "ease-in-out" => curve(0.42, 0.0, 0.58, 1.0),
        _ => {
            let points: Vec<f32> = call(text, "cubic-bezier")?
                .split(',')
                .map(|n| n.trim().parse().ok().filter(|n: &f32| n.is_finite()))
                .collect::<Option<_>>()?;
            let &[x1, y1, x2, y2] = points.as_slice() else {
                return None;
            };
            let time = 0.0..=1.0;
            if !time.contains(&x1) || !time.contains(&x2) {
                return None;
            }
            curve(x1, y1, x2, y2)
        }
    };
    Some(named)
}

/// The names in a CSS font family list, without their quotes. A quoted name
/// may hold a comma.
fn families(list: &str) -> Vec<String> {
    let mut names = Vec::from([String::new()]);
    let mut quote = None;
    for c in list.chars() {
        match (c, quote) {
            (c, Some(q)) if c == q => quote = None,
            ('"' | '\'', None) => quote = Some(c),
            (',', None) => names.push(String::new()),
            _ => names.last_mut().expect("starts with one").push(c),
        }
    }
    names
        .into_iter()
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn error(json: &str) -> String {
        json.parse::<ThemeFile>()
            .and_then(|file| file.build())
            .expect_err(json)
            .to_string()
    }

    #[test]
    fn errors_name_the_field() {
        for (json, expected) in [
            (r#"{"name": "a""#, "line 1 column 12"),
            (r#"{}"#, "missing field `name`"),
            (
                r#"{"name": "a", "components": {}}"#,
                "unknown field `components`",
            ),
            (
                r#"{"name": "a", "extends": "acme"}"#,
                "extends: no bundled theme is named \"acme\"; there are astryx",
            ),
            (
                r#"{"name": "a", "color": {"accent": "red"}}"#,
                "color.accent: \"red\" is no hex color",
            ),
            (
                r#"{"name": "a", "color": {"neutralStyle": "hot"}}"#,
                "unknown variant `hot`, expected one of `warm`, `cool`, `neutral`",
            ),
            (
                r#"{"name": "a", "radius": {"base": -4, "multiplier": 1}}"#,
                "radius.base: -4 is not zero or more",
            ),
            (
                r#"{"name": "a", "typography": {"scale": {"base": 14, "ratio": 0}}}"#,
                "typography.scale.ratio: 0 is not above zero",
            ),
            (
                r#"{"name": "a", "tokens": {"--color-acent": "var(--color-accent)"}}"#,
                "tokens.--color-acent: Astryx has no token of that name",
            ),
            (
                r#"{"name": "a", "tokens": {"--color-accent": "12px"}}"#,
                "tokens.--color-accent: \"12px\" is not a hex color",
            ),
            (
                r#"{"name": "a", "tokens": {"--radius-inner": "-2px"}}"#,
                "tokens.--radius-inner: \"-2px\" is not a length",
            ),
            (
                r#"{"name": "a", "tokens": {"--color-accent": "var(--radius-inner)"}}"#,
                "--radius-inner is another kind of value",
            ),
            (
                r#"{"name": "a", "tokens": {"--shadow-low": "none"}}"#,
                "is not another shadow to follow",
            ),
            (
                r#"{"name": "a", "tokens": {"--color-accent": ["red"]}}"#,
                "expected a value, or a [light, dark] pair of values",
            ),
        ] {
            let error = error(json);
            assert!(error.contains(expected), "{json}: {error}");
        }
    }

    #[test]
    fn tokens_take_css_values() {
        let file: ThemeFile = r##"{
            "name": "a",
            "extends": "neutral",
            "tokens": {
                "--color-accent": ["#abc", "#11223344"],
                "--radius-inner": "0.5rem",
                "--radius-element": 7,
                "--radius-container": "0",
                "--duration-fast": "0.25s",
                "--duration-medium": 300,
                "--font-weight-bold": 650,
                "--font-family-code": "'Fira Code', \"A, B\", monospace",
                "--ease-standard": "cubic-bezier(0.1, -0.5, 0.2, 1.5)",
                "--shadow-low": "var(--shadow-high)",
                "--color-error": ["var(--color-accent)", "#000"]
            }
        }"##
        .parse()
        .unwrap();
        let Theme { light, dark, .. } = file.build().unwrap();
        assert_eq!(light.color.accent, Color::rgba(0xAABB_CCFF));
        assert_eq!(dark.color.accent, Color::rgba(0x1122_3344));
        assert_eq!(light.radius.inner, 8.0);
        assert_eq!(light.radius.element, 7.0);
        assert_eq!(light.radius.container, 0.0);
        assert_eq!(light.motion.duration.fast, Duration::from_millis(250));
        assert_eq!(light.motion.duration.medium, Duration::from_millis(300));
        assert_eq!(light.font.weight.bold, 650.0);
        assert_eq!(light.font.family.code, ["Fira Code", "A, B", "monospace"]);
        assert_eq!(light.motion.ease.standard.y1, -0.5);
        assert_eq!(light.shadow.low, light.shadow.high);
        assert_eq!(light.color.error, light.color.accent);
        assert_eq!(dark.color.error, Color::rgba(0xFF));
    }

    #[test]
    fn json_round_trips() {
        let mut file = ThemeFile::new("acme", "matcha");
        assert_eq!(
            file.to_json(),
            "{\n  \"name\": \"acme\",\n  \"extends\": \"matcha\"\n}"
        );
        file.color.accent = Some(Modes::Each(["#111111".to_owned(), "#EEEEEE".to_owned()]));
        file.color.neutral_style = Some(NeutralStyle::Warm);
        file.color.contrast = Some(Contrast::High);
        file.radius = Some(RadiusScale {
            base: 4.0,
            multiplier: 1.3,
        });
        file.motion = Some(MotionScale {
            fast: 100.0,
            medium: 250.0,
            slow: None,
            ratio: 0.75,
        });
        file.tokens.insert(
            "--radius-inner".to_owned(),
            Modes::Both(CssValue::Number(3.0)),
        );
        let json = file.to_json();
        assert!(json.contains("\"multiplier\": 1.3"), "{json}");
        assert_eq!(json.parse::<ThemeFile>().unwrap(), file);
    }
}
