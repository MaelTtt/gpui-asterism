//! The token tree: CSS token names as nested Rust structs.

use std::{collections::BTreeMap, fmt::Write as _};

use serde_json::Value;

use super::{
    Result,
    names::{pascal, rust_path, token_variant},
    values,
};

/// A struct of fields: either nested structs or typed leaves.
#[derive(Default)]
pub(super) struct Node {
    pub(super) children: BTreeMap<String, Node>,
    leaf: Option<Leaf>,
}

pub(super) struct Leaf {
    token: String,
    kind: String,
}

impl Node {
    fn insert(&mut self, path: &[String], leaf: Leaf) -> Result<()> {
        let (head, rest) = path
            .split_first()
            .ok_or_else(|| format!("{} has an empty Rust path", leaf.token))?;
        let child = self.children.entry(head.clone()).or_default();
        if rest.is_empty() {
            if child.leaf.is_some() || !child.children.is_empty() {
                return Err(format!("{} collides with another token", leaf.token));
            }
            child.leaf = Some(leaf);
            Ok(())
        } else {
            child.insert(rest, leaf)
        }
    }
}

const GROUP_DOCS: &[(&str, &str)] = &[
    ("color", "Color roles: `--color-*`."),
    ("space", "The spacing scale in pixels: `--spacing-*`."),
    ("radius", "Corner radii in pixels: `--radius-*`."),
    ("size", "Control heights and the border width in pixels."),
    ("focus", "The focus outline: `--focus-outline-*`."),
    (
        "font",
        "Font families and the size and weight scales: `--font-*`.",
    ),
    (
        "text",
        "Type styles, each a size, weight and line height: `--text-*`.",
    ),
    ("shadow", "Elevation and inset-ring shadows: `--shadow-*`."),
    (
        "motion",
        "Durations and easing curves: `--duration-*`, `--ease-*`.",
    ),
];

fn leaf_type(kind: &str) -> Result<&'static str> {
    Ok(match kind {
        "color" => "Color",
        "length" | "weight" | "leading" => "f32",
        "families" => "&'static [&'static str]",
        "shadow" => "&'static [ShadowLayer]",
        "duration" => "Duration",
        "easing" => "CubicBezier",
        other => return Err(format!("unknown token kind {other}")),
    })
}

/// The struct name for a node at `path`. Type styles share `TypeStyle`.
pub(super) fn struct_name(path: &[String]) -> Result<String> {
    Ok(match path {
        [group] => format!("{}Tokens", pascal(group)),
        [group, _style] if group == "text" => "TypeStyle".into(),
        [group, sub] => format!("{}{}Tokens", pascal(group), pascal(sub)),
        _ => return Err(format!("{} nests deeper than tokens do", path.join("."))),
    })
}

/// The structs a `Tokens` value is made of, for a file outside the crate to
/// import.
pub(super) fn struct_names(
    node: &Node,
    path: &mut Vec<String>,
    out: &mut Vec<String>,
) -> Result<()> {
    if !path.is_empty() {
        let name = struct_name(path)?;
        if !out.contains(&name) {
            out.push(name);
        }
    }
    for (name, child) in &node.children {
        if child.leaf.is_none() {
            path.push(name.clone());
            struct_names(child, path, out)?;
            path.pop();
        }
    }
    Ok(())
}

fn is_type_style(node: &Node) -> bool {
    let keys: Vec<&str> = node.children.keys().map(String::as_str).collect();
    keys == ["leading", "size", "weight"]
}

pub(super) fn render_structs(node: &Node, path: &mut Vec<String>, out: &mut String) -> Result<()> {
    for (name, child) in &node.children {
        if child.leaf.is_none() {
            path.push(name.clone());
            render_structs(child, path, out)?;
            path.pop();
        }
    }
    if path.is_empty() || (path.len() == 2 && path[0] == "text") {
        return Ok(());
    }
    let doc = GROUP_DOCS
        .iter()
        .find(|(g, _)| path.len() == 1 && *g == path[0])
        .map_or_else(
            || format!("`{}` tokens.", path.join(".")),
            |(_, d)| (*d).to_string(),
        );
    writeln!(out, "/// {doc}").unwrap();
    writeln!(out, "#[derive(Clone, Copy, Debug, PartialEq)]").unwrap();
    writeln!(out, "pub struct {} {{", struct_name(path)?).unwrap();
    for (name, child) in &node.children {
        if let Some(leaf) = &child.leaf {
            writeln!(out, "    /// `{}`", leaf.token).unwrap();
            writeln!(out, "    pub {name}: {},", leaf_type(&leaf.kind)?).unwrap();
        } else {
            path.push(name.clone());
            let ty = struct_name(path)?;
            path.pop();
            writeln!(out, "    pub {name}: {ty},").unwrap();
        }
    }
    writeln!(out, "}}\n").unwrap();
    Ok(())
}

pub(super) fn render_tokens_struct(root: &Node, out: &mut String) -> Result<()> {
    out.push_str("/// Every Astryx token of one theme in one mode, as typed fields.\n");
    out.push_str("#[derive(Clone, Copy, Debug, PartialEq)]\npub struct Tokens {\n");
    out.push_str(
        "    /// The theme's component restyling: each component's rules in cascade\n    /// order, indexed by [`Component`]. See [`Tokens::component`].\n    pub components: &'static [&'static [ComponentRule]; Component::COUNT],\n",
    );
    for name in root.children.keys() {
        let doc = GROUP_DOCS
            .iter()
            .find(|(g, _)| g == name)
            .map_or("", |(_, d)| d);
        writeln!(out, "    /// {doc}").unwrap();
        writeln!(
            out,
            "    pub {name}: {},",
            struct_name(std::slice::from_ref(name))?
        )
        .unwrap();
    }
    out.push_str("}\n\n");
    Ok(())
}

/// `Tokens::color_mut`: color tokens by CSS name, so a component can apply
/// the token overrides a theme scopes to it (Astryx sets `--color-*` custom
/// properties on the component's element).
pub(super) fn render_color_lookup(
    reference: &serde_json::Map<String, Value>,
    out: &mut String,
) -> Result<()> {
    out.push_str(
        "impl Tokens {\n\
         \x20   /// The color token with the CSS name `name`, such as `\"--color-text-primary\"`.\n\
         \x20   #[must_use]\n\
         \x20   pub fn color_mut(&mut self, name: &str) -> Option<&mut Color> {\n\
         \x20       Some(match name {\n",
    );
    for (token, entry) in reference {
        if entry["kind"].as_str() == Some("color") {
            writeln!(
                out,
                "{token:?} => &mut self.{},",
                rust_path(token)?.join(".")
            )
            .unwrap();
        }
    }
    out.push_str("_ => return None,\n})\n}\n}\n\n");
    Ok(())
}

/// The `Token` enum: every token by name, and how `Tokens` reads and sets
/// one.
pub(super) fn render_token_enum(
    reference: &serde_json::Map<String, Value>,
    out: &mut String,
) -> Result<()> {
    let mut variants = String::new();
    let mut all = String::new();
    let mut names = String::new();
    let mut get = String::new();
    let mut set = String::new();
    for (token, entry) in reference {
        let variant = token_variant(token);
        let field = rust_path(token)?.join(".");
        let kind = match entry["kind"].as_str().unwrap_or_default() {
            "color" => "Color",
            "length" => "Length",
            "weight" | "leading" => "Number",
            "families" => "Families",
            "shadow" => "Shadow",
            "duration" => "Duration",
            "easing" => "Easing",
            other => return Err(format!("unknown token kind {other}")),
        };
        let _ = writeln!(variants, "/// `{token}`\n{variant},");
        let _ = write!(all, "Self::{variant}, ");
        let _ = writeln!(names, "Self::{variant} => {token:?},");
        let _ = writeln!(get, "Token::{variant} => TokenValue::{kind}(self.{field}),");
        let _ = writeln!(
            set,
            "(Token::{variant}, TokenValue::{kind}(value)) => self.{field} = value,"
        );
    }
    let _ = writeln!(
        out,
        "/// Every token, by name: for code that is told which one at runtime. A\n\
         /// component reads the fields of [`Tokens`].\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]\n\
         pub enum Token {{\n{variants}}}\n\n\
         impl Token {{\n\
         /// How many tokens there are.\n\
         pub const COUNT: usize = {};\n\n\
         /// Every token, in declaration order.\n\
         pub const ALL: [Self; Self::COUNT] = [{all}];\n\n\
         /// The CSS name, such as `\"--color-accent\"`.\n\
         #[must_use]\n\
         pub const fn name(self) -> &'static str {{\nmatch self {{\n{names}}}\n}}\n}}\n\n\
         impl Tokens {{\n\
         /// The value of one token.\n\
         #[must_use]\n\
         pub const fn get(&self, token: Token) -> TokenValue {{\nmatch token {{\n{get}}}\n}}\n\n\
         /// Sets one token. Returns whether it takes that kind of value.\n\
         pub fn set(&mut self, token: Token, value: TokenValue) -> bool {{\n\
         match (token, value) {{\n{set}_ => return false,\n}}\ntrue\n}}\n}}\n",
        reference.len()
    );
    Ok(())
}

/// The struct literal of the token values under `node` (at `path`) in one
/// mode.
pub(super) fn render_value(
    node: &Node,
    path: &mut Vec<String>,
    mode: &serde_json::Map<String, Value>,
    out: &mut String,
) -> Result<()> {
    let ty = if is_type_style(node) && path.len() == 2 && path[0] == "text" {
        "TypeStyle".to_owned()
    } else {
        struct_name(path)?
    };
    out.push_str(&ty);
    out.push_str(" { ");
    for (name, child) in &node.children {
        out.push_str(name);
        out.push_str(": ");
        if let Some(leaf) = &child.leaf {
            let entry = mode
                .get(&leaf.token)
                .ok_or_else(|| format!("no value for {}", leaf.token))?;
            out.push_str(&values::value(&leaf.kind, &entry["value"])?);
        } else {
            path.push(name.clone());
            render_value(child, path, mode, out)?;
            path.pop();
        }
        out.push_str(", ");
    }
    out.push('}');
    Ok(())
}

/// The token tree of one mode's token names.
pub(super) fn build(reference: &serde_json::Map<String, Value>) -> Result<Node> {
    let mut root = Node::default();
    for (token, entry) in reference {
        let kind = entry["kind"].as_str().ok_or("no kind")?.to_owned();
        root.insert(
            &rust_path(token)?,
            Leaf {
                token: token.clone(),
                kind,
            },
        )?;
    }
    let text = root.children.get("text").ok_or("no type style tokens")?;
    if !text.children.values().all(is_type_style) {
        return Err("every type style needs a size, weight and leading".into());
    }
    Ok(root)
}
