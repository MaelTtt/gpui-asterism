//! Theme component rules and the `Component` and `Property` enums.

use std::fmt::Write as _;

use serde_json::Value;

use super::{Result, names::pascal, shared::Shared, values};

fn variant(kebab: &str) -> String {
    pascal(&kebab.replace('-', "_"))
}

/// `Component` (the ported theme targets) and `Property` (what the token
/// exporter converts).
pub(super) fn render_enums(ported: &[String], properties: &[&str], out: &mut String) {
    out.push_str(
        "/// A part of a ported component that themes restyle: an Astryx theme\n\
         /// target, such as `button`. Look its rules up with [`Tokens::component`].\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]\n\
         pub enum Component {\n",
    );
    for target in ported {
        let _ = writeln!(out, "    /// `{target}`\n    {},", variant(target));
    }
    let all: Vec<String> = ported
        .iter()
        .map(|t| format!("Self::{}", variant(t)))
        .collect();
    let _ = writeln!(
        out,
        "}}\n\nimpl Component {{\n\
         \x20   /// How many components there are.\n\
         \x20   pub const COUNT: usize = {};\n\n\
         \x20   /// Every component, in declaration order.\n\
         \x20   pub const ALL: [Self; Self::COUNT] = [{}];\n\n\
         \x20   /// The Astryx theme target name, such as `\"button\"`.\n\
         \x20   #[must_use]\n\
         \x20   pub const fn name(self) -> &'static str {{\n\
         \x20       match self {{",
        ported.len(),
        all.join(", ")
    );
    for target in ported {
        let _ = writeln!(out, "Self::{} => {target:?},", variant(target));
    }
    out.push_str("}\n}\n}\n\n");

    out.push_str(
        "/// What a theme rule sets: a CSS property the token exporter converts, or\n\
         /// a color token it scopes to the component's subtree.\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]\n\
         pub enum Property {\n",
    );
    for property in properties {
        let _ = writeln!(out, "    /// `{property}`\n    {},", variant(property));
    }
    out.push_str(
        "    /// A color token by its CSS name, such as `\"--color-text-primary\"`.\n\
         \x20   Token(&'static str),\n}\n\n\
         impl Property {\n\
         \x20   /// The CSS name, such as `\"background-color\"`.\n\
         \x20   #[must_use]\n\
         \x20   pub const fn name(self) -> &'static str {\n\
         \x20       match self {\n",
    );
    for property in properties {
        let _ = writeln!(out, "Self::{} => {property:?},", variant(property));
    }
    out.push_str("Self::Token(name) => name,\n}\n}\n}\n\n");
}

/// One theme's rules for every ported target, light and dark: the literal
/// (or const) of `Tokens::components` for each mode.
pub(super) fn components(
    rules: &[&Vec<Value>],
    ported: &[String],
    properties: &[&str],
    theme: &str,
    shared: &mut Shared,
) -> Result<Vec<String>> {
    let mut per_mode = vec![Vec::new(); rules.len()];
    for target in ported {
        let mut lists = Vec::new();
        for mode_rules in rules {
            let mine: Vec<&Value> = mode_rules
                .iter()
                .filter(|rule| rule["component"].as_str() == Some(target))
                .collect();
            lists.push(rule_list(&mine, target, properties, shared)?);
        }
        let names = if lists.iter().all(|l| l == "&[]") {
            vec!["&[]".to_owned(); lists.len()]
        } else {
            let slot = format!("{}_RULES", target.replace('-', "_").to_ascii_uppercase());
            shared.intern_modes("&[ComponentRule]", &lists, theme, &slot)?
        };
        for (m, name) in names.into_iter().enumerate() {
            per_mode[m].push(name);
        }
    }
    let literals: Vec<String> = per_mode
        .iter()
        .map(|entries| format!("&[{}]", entries.join(", ")))
        .collect();
    shared.intern_modes(
        "&[&[ComponentRule]; Component::COUNT]",
        &literals,
        theme,
        "COMPONENTS",
    )
}

/// One target's rules in cascade order, each declaration block a const.
fn rule_list(
    rules: &[&Value],
    target: &str,
    properties: &[&str],
    shared: &mut Shared,
) -> Result<String> {
    // `ComponentStyle::applying` keeps one bit for each.
    if rules.len() > 64 {
        return Err(format!(
            "{target} has {} rules in one mode; at most 64 fit",
            rules.len()
        ));
    }
    let mut out = String::from("&[");
    for rule in rules {
        let when = rule["when"]
            .as_array()
            .ok_or("rule conditions are not a list")?
            .iter()
            .map(|c| {
                format!(
                    "({:?}, {:?})",
                    c[0].as_str().unwrap_or_default(),
                    c[1].as_str().unwrap_or_default()
                )
            })
            .collect::<Vec<_>>();
        let state = rule["state"]
            .as_str()
            .map_or_else(|| "None".to_owned(), |s| format!("Some({s:?})"));
        let mut declarations = Vec::new();
        for d in rule["declarations"]
            .as_array()
            .ok_or("declarations are not a list")?
        {
            let property = d["property"].as_str().unwrap_or_default();
            let property = if property.starts_with("--") {
                format!("Property::Token({property:?})")
            } else if properties.contains(&property) {
                format!("Property::{}", variant(property))
            } else {
                return Err(format!(
                    "{target}: {property} is not in tokens.json's properties"
                ));
            };
            declarations.push(format!(
                "Declaration {{ property: {property}, value: {} }}",
                values::style_value(d)?
            ));
        }
        let block = shared.intern_numbered(
            "&[Declaration]",
            &format!("&[{}]", declarations.join(", ")),
            &target.replace('-', "_").to_ascii_uppercase(),
        )?;
        let _ = write!(
            out,
            "ComponentRule {{ when: &[{}], state: {state}, declarations: {block} }}, ",
            when.join(", ")
        );
    }
    out.push(']');
    Ok(if out == "&[]" {
        out
    } else {
        out.replace(", ]", "]")
    })
}
