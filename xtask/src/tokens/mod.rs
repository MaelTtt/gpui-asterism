//! `cargo xtask tokens` and `export-tokens`: Astryx's packages to
//! `data/tokens.json` (the Node exporter), and that to `generated.rs`.
//! `cargo xtask theme` (`custom`) takes an app's own theme the same way.

pub(crate) mod custom;
mod dates;
mod names;
mod rules;
mod shared;
mod tree;
mod values;

use std::{
    collections::BTreeSet,
    fmt::Write as _,
    io::Write as _,
    path::Path,
    process::{Command, Stdio},
};

use serde_json::Value;

use self::shared::Shared;
use crate::util::{self, install_node_tools, read_json, repo_root};

/// The generator's own errors: a message.
type Result<T, E = String> = std::result::Result<T, E>;

/// Astryx components a ported component renders inside, whose theme
/// targets count as ported: TextInput and TextArea sit in a Field.
const COMPOSED: &[&str] = &["Field", "FieldStatus", "EmptyState"];

/// Astryx's shared hooks whose built-in text a ported component shows or
/// announces: the keyboard hint (SegmentedControl, TabList) and the scroll
/// region's name (Layout).
const PORTED_HOOKS: &[&str] = &["hooks/useKeyboardHint", "hooks/useScrollRegionProps"];

/// Theme targets a ported component renders that no contract lists:
/// RadioList's rows are Astryx `Item`s, which carry the radio's props.
const UNLISTED_TARGETS: &[&str] = &["item"];

pub(crate) fn export(check: bool) -> util::Result<()> {
    let root = repo_root();
    install_node_tools(&root)?;
    let mut node = Command::new("node");
    node.arg("export.mjs")
        .current_dir(root.join("tools/token-export"));
    if check {
        node.arg("--check");
    }
    util::run(&mut node)
}

pub(crate) fn run(check: bool) -> util::Result<()> {
    let root = repo_root();
    let json = read_json(&root.join("crates/asterism-tokens/data/tokens.json"))?;
    let components = ported_components(&root)?;
    let mut source = generate(&json, &ported_targets(&root, &components)?)?;
    render_messages(&json, &message_sources(&root, &components)?, &mut source)?;
    dates::render(&json, &mut source)?;
    let output = root.join("crates/asterism-tokens/src/generated.rs");
    let relative = output.strip_prefix(&root).unwrap_or(&output);
    write_source(&output, relative, &source, check, "cargo xtask tokens")
}

/// Formats and writes generated Rust, or with `check` fails when the file,
/// named `shown`, differs from it.
fn write_source(
    output: &Path,
    shown: &Path,
    source: &str,
    check: bool,
    command: &str,
) -> util::Result<()> {
    let source = rustfmt(source)?;
    let current = std::fs::read_to_string(output).unwrap_or_default();
    let shown = shown.display();
    if current == source {
        println!("{shown} is up to date");
    } else if check {
        return Err(format!("{shown} is out of date; run `{command}`").into());
    } else {
        std::fs::write(output, source).map_err(|e| format!("{shown}: {e}"))?;
        println!("wrote {shown}");
    }
    Ok(())
}

/// The components gpui-asterism ports: those with parity cases, and what they
/// render inside (`COMPOSED`).
fn ported_components(root: &Path) -> util::Result<Vec<String>> {
    let mut components: Vec<String> = COMPOSED.iter().map(|c| (*c).to_owned()).collect();
    let dir = root.join("parity/cases");
    for entry in std::fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let path = entry.map_err(|e| format!("{}: {e}", dir.display()))?.path();
        if path.extension().is_some_and(|e| e == "json") {
            let component = read_json(&path)?["component"]
                .as_str()
                .ok_or_else(|| format!("{}: no component", path.display()))?
                .to_owned();
            components.push(component);
        }
    }
    components.sort();
    components.dedup();
    Ok(components)
}

/// The theme targets of the ported `components`, from
/// `parity/contracts.json`, and `UNLISTED_TARGETS`. Only their rules are
/// generated; `tokens.json` keeps every rule.
fn ported_targets(root: &Path, components: &[String]) -> util::Result<Vec<String>> {
    let contracts = read_json(&root.join("parity/contracts.json"))?;
    let mut targets: BTreeSet<String> = UNLISTED_TARGETS.iter().map(|t| (*t).to_owned()).collect();
    for component in components {
        let list = contracts["components"][component]["themeTargets"]
            .as_array()
            .ok_or_else(|| format!("parity/contracts.json: no theme targets for {component}"))?;
        for target in list {
            let name = target["name"]
                .as_str()
                .ok_or("a theme target without a name")?;
            targets.insert(name.to_owned());
        }
    }
    Ok(targets.into_iter().collect())
}

/// The ported `components` and the Astryx folders their contracts come
/// from, where their messages are listed: ResizeHandle's are Resizable's.
fn message_sources(root: &Path, components: &[String]) -> util::Result<Vec<String>> {
    let contracts = read_json(&root.join("parity/contracts.json"))?;
    let mut sources = components.to_vec();
    for component in components {
        if let Some(source) = contracts["components"][component]["source"].as_str() {
            sources.push(source.to_owned());
        }
    }
    sources.sort();
    sources.dedup();
    Ok(sources)
}

/// Astryx's English for the message keys the ported `components` name,
/// sorted by key so it can be searched, and each translated catalog's
/// messages for those keys, sorted by tag then key. `tokens.json` keeps
/// the whole catalogs.
fn render_messages(json: &Value, components: &[String], out: &mut String) -> Result<()> {
    let messages = &json["messages"];
    let english = messages["english"]
        .as_object()
        .ok_or("tokens.json has no English messages")?;
    let mut keys = BTreeSet::new();
    for component in components
        .iter()
        .map(String::as_str)
        .chain(PORTED_HOOKS.iter().copied())
    {
        // A component without built-in text has no list.
        if let Some(list) = messages["components"][component].as_array() {
            for key in list {
                keys.insert(key.as_str().ok_or("a message key is not a string")?);
            }
        }
    }
    out.push_str(
        "\n/// Astryx's English (`locales/en.json`, ICU MessageFormat) for the message \
         keys the ported components name, sorted by key.\n\
         pub static ENGLISH_MESSAGES: &[(&str, &str)] = &[\n",
    );
    for key in &keys {
        let message = english[*key]
            .as_str()
            .ok_or_else(|| format!("no English for {key}"))?;
        writeln!(out, "    ({key:?}, {message:?}),").map_err(|e| e.to_string())?;
    }
    out.push_str("];\n");

    let locales = messages["locales"]
        .as_object()
        .ok_or("tokens.json has no translated catalogs")?;
    out.push_str(
        "\n/// Astryx's translated catalogs (`locales/<tag>.json`) for the same keys, \
         sorted by tag, each sorted by key: only the messages a catalog translates; \
         the others fall back to the English.\n\
         pub static LOCALE_MESSAGES: &[(&str, &[(&str, &str)])] = &[\n",
    );
    for (tag, catalog) in locales {
        writeln!(out, "    ({tag:?}, &[").map_err(|e| e.to_string())?;
        for key in &keys {
            if let Some(message) = catalog[*key].as_str() {
                writeln!(out, "        ({key:?}, {message:?}),").map_err(|e| e.to_string())?;
            }
        }
        out.push_str("    ]),\n");
    }
    out.push_str("];\n");
    Ok(())
}

fn rustfmt(source: &str) -> util::Result<String> {
    let mut child = Command::new("rustfmt")
        .args(["--edition", "2024", "--emit", "stdout"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("could not run rustfmt: {e}"))?;
    child
        .stdin
        .take()
        .ok_or("rustfmt has no stdin")?
        .write_all(source.as_bytes())?;
    let out = child.wait_with_output()?;
    if !out.status.success() {
        return Err("rustfmt rejected the generated source".into());
    }
    Ok(String::from_utf8(out.stdout)?)
}

/// What the generated `Tokens` holds, which every theme fills in.
struct Shape<'a> {
    root: &'a tree::Node,
    /// One mode's tokens, for their names.
    reference: &'a serde_json::Map<String, Value>,
    ported: &'a [String],
    properties: &'a [&'a str],
}

impl Shape<'_> {
    /// One exported theme as the static `ident`, after the consts it uses.
    fn render_theme(
        &self,
        theme: &Value,
        ident: &str,
        doc: &str,
        shared: &mut Shared,
        out: &mut String,
    ) -> Result<()> {
        let name = theme["name"].as_str().ok_or("a theme without a name")?;
        let package = theme["package"].as_str().unwrap_or_default();
        let version = theme["version"].as_str().unwrap_or_default();
        let icons = shared.intern(
            "&Icons",
            &format!("&{}", values::render_icons(name, &theme["icons"])?),
            format!("{ident}_ICONS"),
        )?;
        let mut tokens = Vec::new();
        let mut rules = Vec::new();
        for mode in ["light", "dark"] {
            let values = theme[mode]
                .as_object()
                .ok_or_else(|| format!("{name} has no {mode} tokens"))?;
            if values.len() != self.reference.len() {
                return Err(format!("{name} {mode} has a different token set"));
            }
            tokens.push(values.clone());
            rules.push(
                theme["components"][mode]
                    .as_array()
                    .ok_or_else(|| format!("{name} has no {mode} component rules"))?,
            );
        }
        // A surface lists what differs from its side's mode.
        for (surface, side) in [("onDark", 1), ("onLight", 0)] {
            let overrides = theme[surface]
                .as_object()
                .ok_or_else(|| format!("{name} has no {surface} tokens"))?;
            let mut values = tokens[side].clone();
            for (token, value) in overrides {
                if values.insert(token.clone(), value.clone()).is_none() {
                    return Err(format!("{name} {surface}: {token} is not a token"));
                }
            }
            tokens.push(values);
            rules.push(match theme["components"][surface].as_array() {
                Some(own) => own,
                None => rules[side],
            });
        }
        let components = rules::components(&rules, self.ported, self.properties, ident, shared)?;
        let mut fields = vec![("components".to_owned(), components)];
        for (group, node) in &self.root.children {
            let mut both = Vec::new();
            for values in &tokens {
                let mut literal = String::new();
                tree::render_value(node, &mut vec![group.clone()], values, &mut literal)?;
                both.push(literal);
            }
            let ty = tree::struct_name(std::slice::from_ref(group))?;
            let slot = group.to_ascii_uppercase();
            fields.push((
                group.clone(),
                shared.intern_modes(&ty, &both, ident, &slot)?,
            ));
        }
        let modes = ["light", "dark", "onDark", "onLight"];
        let links = modes
            .iter()
            .map(|mode| values::links(&theme["links"][mode]))
            .collect::<Result<Vec<_>>>()?;
        let links = shared
            .intern_modes("&[Link]", &links, ident, "LINKS")?
            .into_iter()
            .zip(["light", "dark", "on_dark", "on_light"])
            .map(|(links, field)| format!("{field}: Cow::Borrowed({links})"))
            .collect::<Vec<_>>()
            .join(", ");
        let authored = theme["links"]["authored"]
            .as_array()
            .ok_or_else(|| format!("{name} lists no status colors it sets"))?
            .iter()
            .map(|token| {
                let token = token.as_str().ok_or("a token is not a string")?;
                Ok(format!("Token::{}", names::token_variant(token)))
            })
            .collect::<Result<Vec<_>>>()?;
        let authored = shared.intern(
            "&[Token]",
            &format!("&[{}]", authored.join(", ")),
            format!("{ident}_AUTHORED"),
        )?;
        out.push_str(&shared.take_consts());
        let mode_value = |m: usize| {
            let fields: Vec<String> = fields
                .iter()
                .map(|(field, values)| format!("{field}: {}", values[m]))
                .collect();
            format!("Tokens {{ {} }}", fields.join(", "))
        };
        writeln!(
            out,
            "/// {doc}\n\
             pub static {ident}: Theme = Theme {{ name: Cow::Borrowed({name:?}), package: {package:?}, \
             version: {version:?}, icons: {icons}, light: {}, dark: {}, \
             on_dark: {}, on_light: {}, \
             links: Links {{ {links}, authored: Cow::Borrowed({authored}) }} }};\n",
            mode_value(0),
            mode_value(1),
            mode_value(2),
            mode_value(3)
        )
        .map_err(|e| e.to_string())
    }
}

/// The properties a rule can set besides scoped color tokens.
fn properties(json: &Value) -> Result<Vec<&str>> {
    json["properties"]
        .as_array()
        .ok_or("tokens.json lists no properties")?
        .iter()
        .map(|p| {
            p.as_str()
                .ok_or_else(|| "a property is not a string".into())
        })
        .collect()
}

fn generate(json: &Value, ported: &[String]) -> Result<String> {
    let version = json["astryx"]
        .as_str()
        .ok_or("tokens.json has no Astryx version")?;
    let themes = json["themes"]
        .as_array()
        .ok_or("tokens.json has no themes")?;
    let reference = themes
        .first()
        .and_then(|theme| theme["light"].as_object())
        .ok_or("tokens.json has no light tokens")?;
    let properties = properties(json)?;
    let root = tree::build(reference)?;

    let mut out = format!(
        "// @generated by `cargo xtask tokens` from data/tokens.json (Astryx {version}).\n\
         // Do not edit. Run `cargo xtask export-tokens` after an Astryx version bump.\n\n\
         use alloc::borrow::Cow;\nuse core::time::Duration;\n\n\
         use crate::{{Color, ComponentRule, CubicBezier, DateField, DateLexicon, DateLocale, \
         DatePatterns, DateRangePatterns, DateWord, DateWordMeaning, Declaration, Icon, IconPaint, Icons, Link, Links, RelativePatterns, RelativeUnits, ShadowLayer, \
         StrokeCap, StrokeJoin, StyleValue, Theme, TimeLexicon, TokenValue, TypeStyle, ZoneOffsets}};\n\n\
         /// The `@astryxdesign/core` version these tokens were resolved from.\n\
         pub const ASTRYX_VERSION: &str = {version:?};\n\n"
    );
    rules::render_enums(ported, &properties, &mut out);
    tree::render_tokens_struct(&root, &mut out)?;
    tree::render_structs(&root, &mut Vec::new(), &mut out)?;
    tree::render_color_lookup(reference, &mut out)?;
    tree::render_token_enum(reference, &mut out)?;

    // Each distinct value is one const named after its first user, so what
    // both modes or several themes share is written once.
    let mut shared = Shared::default();
    let mut idents = Vec::new();
    let shape = Shape {
        root: &root,
        reference,
        ported,
        properties: &properties,
    };
    for theme in themes {
        let name = theme["name"].as_str().ok_or("a theme without a name")?;
        let ident = names::theme_const(name);
        let doc = format!(
            "The `{name}` theme from `{}` {}, in light and dark.",
            theme["package"].as_str().unwrap_or_default(),
            theme["version"].as_str().unwrap_or_default()
        );
        shape.render_theme(theme, &ident, &doc, &mut shared, &mut out)?;
        idents.push(ident);
    }
    let all: Vec<String> = idents.iter().map(|n| format!("&{n}")).collect();
    writeln!(
        out,
        "/// Every bundled theme: core's default first, then the published theme packages.\n\
         pub static ALL: &[&Theme] = &[{}];\n\n\
         /// The bundled themes, re-exported as `crate::themes`.\n\
         pub(crate) mod bundled {{\n    pub use super::{{ALL, {}}};\n}}",
        all.join(", "),
        idents.join(", ")
    )
    .map_err(|e| e.to_string())?;
    Ok(out)
}
