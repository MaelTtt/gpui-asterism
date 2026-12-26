//! Values several components take: elements, lengths, icons, statuses.

use serde::{Deserialize, Deserializer, de::Error as _};

use gpui_asterism::{
    AnyElement, AstryxValue, ElementId, InputStatus, InputStatusType, IntoElement,
    ParentElement as _, SpacingStep, Styled as _, div, px,
};

use super::{Astryx, ElementProp};

/// The height a page gives a layout that scrolls.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct HeightStyle {
    pub(super) height: f32,
}

/// Tells a prop given as `null` from one left out.
pub(super) fn given<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    deserializer: D,
) -> Result<Option<Option<T>>, D::Error> {
    Option::deserialize(deserializer).map(Some)
}

/// A `ReactNode` prop: text, or one element.
#[derive(Deserialize)]
#[serde(untagged)]
pub(super) enum NodeProp {
    Text(String),
    Element(ElementProp),
}

impl NodeProp {
    pub(super) fn build(self, parent: &ElementId, name: &str) -> Result<AnyElement, String> {
        match self {
            Self::Text(text) => Ok(text.into_any_element()),
            Self::Element(element) => element.build(parent, name),
        }
    }
}

/// A slot of several elements, or of one.
#[derive(Deserialize)]
#[serde(untagged)]
pub(super) enum NodesProp {
    Many(Vec<NodeProp>),
    One(NodeProp),
}

impl Default for NodesProp {
    fn default() -> Self {
        Self::Many(Vec::new())
    }
}

impl NodesProp {
    pub(super) fn build(self, parent: &ElementId, name: &str) -> Result<Vec<AnyElement>, String> {
        let nodes = match self {
            Self::Many(nodes) => nodes,
            Self::One(node) => vec![node],
        };
        nodes
            .into_iter()
            .enumerate()
            .map(|(ix, node)| node.build(parent, &format!("{name}-{ix}")))
            .collect()
    }
}

/// One element or a list of them, as a slot prop takes (a Toolbar's
/// `startContent`).
#[derive(Deserialize)]
#[serde(untagged)]
pub(super) enum ElementProps {
    One(ElementProp),
    Many(Vec<ElementProp>),
}

impl ElementProps {
    pub(super) fn into_vec(self) -> Vec<ElementProp> {
        match self {
            Self::One(element) => vec![element],
            Self::Many(elements) => elements,
        }
    }
}

/// The time the web harness's clock reads while it draws Calendar, Timer and
/// Timestamp cases (`PARITY_NOW` in `tools/parity-web/harness.jsx`), which
/// the GPUI side pins with `gpui_asterism::clock::set_now`.
pub(crate) const PARITY_NOW: i64 = 1_767_225_600_000;

/// The instant `ms` milliseconds from the epoch.
pub(crate) fn epoch_millis(ms: i64) -> std::time::SystemTime {
    let offset = std::time::Duration::from_millis(ms.unsigned_abs());
    if ms >= 0 {
        std::time::UNIX_EPOCH + offset
    } else {
        std::time::UNIX_EPOCH - offset
    }
}

/// The heading an `as` prop makes of a text, if it does.
pub(super) fn heading_level(tag: Option<&str>) -> Result<Option<u8>, String> {
    match tag {
        None | Some("span" | "div" | "p") => Ok(None),
        Some(tag) => match tag.strip_prefix('h').and_then(|level| level.parse().ok()) {
            Some(level) => Ok(Some(level)),
            None => Err(format!(
                "`as` is a heading, a span, a div or a p, got {tag}"
            )),
        },
    }
}

/// An Astryx `status` object.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StatusProps {
    #[serde(rename = "type")]
    kind: Astryx<InputStatusType>,
    message: Option<String>,
}

impl StatusProps {
    pub(super) fn status(self) -> InputStatus {
        let status = InputStatus::new(self.kind.0);
        match self.message {
            Some(message) => status.message(message),
            None => status,
        }
    }
}

/// A CSS length as Astryx takes one: a number of pixels or a CSS string.
#[derive(Deserialize)]
#[serde(untagged)]
pub(super) enum CssLength {
    Pixels(f32),
    Css(String),
}

impl CssLength {
    pub(super) fn length(self, rem: f32) -> Result<gpui_asterism::Length, String> {
        let css = match self {
            Self::Pixels(pixels) => return Ok(px(pixels).into()),
            Self::Css(css) => css,
        };
        let number = |unit: &str| css.strip_suffix(unit)?.trim().parse::<f32>().ok();
        if let Some(percent) = number("%") {
            Ok(gpui_asterism::relative(percent / 100.0).into())
        } else if let Some(pixels) = number("px") {
            Ok(px(pixels).into())
        } else if let Some(rems) = number("rem") {
            Ok(px(rems * rem).into())
        } else {
            Err(format!("length `{css}` has no GPUI equivalent"))
        }
    }
}

/// A step of the spacing scale, which Astryx's props take as a number.
pub(super) struct Step(pub(super) SpacingStep);

impl<'de> Deserialize<'de> for Step {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let step = f32::deserialize(deserializer)?;
        SpacingStep::from_astryx_name(&step.to_string())
            .map(Self)
            .ok_or_else(|| D::Error::custom(format!("{step}: not a step of the spacing scale")))
    }
}

/// A width a case gives a full-width component, as a page's column would.
pub(super) fn sized(element: impl IntoElement, width: Option<f32>) -> AnyElement {
    match width {
        Some(width) => div().w(px(width)).child(element).into_any_element(),
        None => element.into_any_element(),
    }
}

/// Astryx takes one value or a list.
#[derive(Deserialize)]
#[serde(untagged)]
pub(super) enum OneOrMany {
    One(String),
    Many(Vec<String>),
}

impl OneOrMany {
    pub(super) fn values(self) -> Vec<String> {
        match self {
            Self::One(value) if value.is_empty() => Vec::new(),
            Self::One(value) => vec![value],
            Self::Many(values) => values,
        }
    }
}

/// A component that fills its parent (a List, a Banner), which a case
/// shrinks to fit; `style` gives it a width, as a page would.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct WidthStyle {
    pub(super) width: f32,
}

#[derive(Deserialize)]
#[serde(untagged)]
pub(super) enum ElementOrListProp {
    One(ElementProp),
    Many(Vec<ElementProp>),
}

impl ElementOrListProp {
    pub(super) fn build(&self, parent: &ElementId, name: &str) -> Result<Vec<AnyElement>, String> {
        match self {
            Self::One(one) => Ok(vec![one.build(parent, name)?]),
            Self::Many(many) => many
                .iter()
                .enumerate()
                .map(|(i, el)| el.build(parent, &format!("{name}-{i}")))
                .collect(),
        }
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
pub(super) enum IconProp {
    Name(String),
    Element(ElementProp),
}
