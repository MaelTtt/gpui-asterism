//! `cargo xtask theme`: an app's own theme, a file calling Astryx's
//! `defineTheme`, as a Rust file for the app to compile.

use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    fmt::Write as _,
    path::PathBuf,
    process::Command,
};

use lexopt::{Arg, Parser, ValueExt as _};
use serde_json::Value;

use super::{
    Result, Shape, UNLISTED_TARGETS, names, ported_components, ported_targets, properties,
    shared::Shared, tree, write_source,
};
use crate::util::{self, install_node_tools, read_json, repo_root};

/// What a generated file can name from `gpui_asterism::tokens`, besides the
/// token structs, which it always does.
const IMPORTS: &[&str] = &[
    "Color",
    "Component",
    "ComponentRule",
    "CubicBezier",
    "Declaration",
    "Icon",
    "IconPaint",
    "Icons",
    "Link",
    "Links",
    "Property",
    "ShadowLayer",
    "StrokeCap",
    "StrokeJoin",
    "StyleValue",
    "Theme",
    "Token",
    "Tokens",
];

pub(crate) struct Args {
    /// The theme file, with `#export` when it exports several themes.
    source: String,
    out: PathBuf,
    check: bool,
}

impl Args {
    pub(crate) fn parse(parser: &mut Parser) -> util::Result<Self> {
        let (mut source, mut out, mut check) = (None, None, false);
        while let Some(arg) = parser.next()? {
            match arg {
                Arg::Value(value) if source.is_none() => source = Some(value.string()?),
                Arg::Long("out") => out = Some(PathBuf::from(parser.value()?)),
                Arg::Long("check") => check = true,
                _ => return Err(arg.unexpected().into()),
            }
        }
        Ok(Self {
            source: source
                .ok_or("name a theme file: `cargo xtask theme <file> --out <file.rs>`")?,
            out: out.ok_or("name the Rust file to write: `--out <file.rs>`")?,
            check,
        })
    }
}

pub(crate) fn run(args: &Args) -> util::Result<()> {
    let root = repo_root();
    install_node_tools(&root)?;
    let target = root.join("target");
    std::fs::create_dir_all(&target)?;
    // Named by process, so that two runs at once do not share it.
    let exported = target.join(format!("theme-{}.json", std::process::id()));
    let result = util::run(
        Command::new("node")
            .arg("export.mjs")
            .arg("--theme")
            .arg(std::path::absolute(&args.source)?)
            .arg("--out")
            .arg(&exported)
            .current_dir(root.join("tools/token-export")),
    )
    .and_then(|()| read_json(&exported));
    // Missing when the exporter failed.
    let _ = std::fs::remove_file(&exported);
    let json = result?;

    let catalog = read_json(&root.join("crates/asterism-tokens/data/tokens.json"))?;
    if json["astryx"] != catalog["astryx"] {
        return Err(format!(
            "the installed Astryx is {}, and the Rust tokens come from {}; run `cargo xtask export-tokens`",
            json["astryx"], catalog["astryx"]
        )
        .into());
    }
    let ported = ported_targets(&root, &ported_components(&root)?)?;
    let contracts = read_json(&root.join("parity/contracts.json"))?;
    let bundled = catalog["themes"]
        .as_array()
        .ok_or("tokens.json has no themes")?;
    for warning in unmatched_rules(&json["theme"], bundled, &contracts, &ported) {
        eprintln!("warning: {warning}");
    }
    let source = generate(&json["theme"], &catalog, &ported)?;
    write_source(
        &args.out,
        &args.out,
        &source,
        args.check,
        &format!(
            "cargo xtask theme {} --out {}",
            args.source,
            args.out.display()
        ),
    )
}

/// The Rust file of one exported theme.
fn generate(theme: &Value, catalog: &Value, ported: &[String]) -> Result<String> {
    let reference = catalog["themes"][0]["light"]
        .as_object()
        .ok_or("tokens.json has no light tokens")?;
    let properties = properties(catalog)?;
    let root = tree::build(reference)?;
    let shape = Shape {
        root: &root,
        reference,
        ported,
        properties: &properties,
    };
    let text = |key: &str| {
        theme[key]
            .as_str()
            .ok_or_else(|| format!("the theme's {key} is not a string"))
    };
    let (name, file, version) = (text("name")?, text("package")?, text("version")?);
    let ident = names::custom_theme_const(name)?;
    // A name or a file name is any text; a doc comment ends with its line.
    let line = |s: &str| s.replace(['\n', '\r'], " ");
    // The app decides how visible the module is, and which lints it runs.
    let doc = format!(
        "The `{}` theme from `{}`, resolved by Astryx {version}, in light and dark.\n\
         #[allow(unreachable_pub)]",
        line(name),
        line(file)
    );
    let mut body = String::new();
    shape.render_theme(theme, &ident, &doc, &mut Shared::default(), &mut body)?;

    // Rules are listed by `Component`'s order, which another version of the
    // crate may change without a type error.
    let mut guard = format!(
        "const _: () = {{\n    const OUTDATED: &str =\n        \
         \"generated for another version of gpui-asterism; run `cargo xtask theme` again\";\n    \
         assert!(Component::COUNT == {}, \"{{}}\", OUTDATED);\n",
        ported.len()
    );
    for (i, target) in ported.iter().enumerate() {
        if rules_of(theme, target).next().is_some() {
            let variant = names::pascal(&target.replace('-', "_"));
            writeln!(
                guard,
                "    assert!(Component::{variant} as usize == {i}, \"{{}}\", OUTDATED);"
            )
            .map_err(|e| e.to_string())?;
        }
    }
    guard.push_str("};\n\n");

    let words: HashSet<&str> = body
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .collect();
    let mut imports = Vec::new();
    tree::struct_names(&root, &mut Vec::new(), &mut imports)?;
    imports.extend(
        IMPORTS
            .iter()
            .filter(|name| **name == "Component" || words.contains(*name))
            .map(|name| (*name).to_owned()),
    );
    let duration = if words.contains("Duration") {
        "use core::time::Duration;\n"
    } else {
        ""
    };
    Ok(format!(
        "// @generated by `cargo xtask theme` from {} (Astryx {version}).\n\
         // Do not edit: change the theme and generate it again.\n\n\
         {duration}use std::borrow::Cow;\n\nuse gpui_asterism::tokens::{{{}}};\n\n{guard}{body}",
        line(file),
        imports.join(", ")
    ))
}

/// The theme's rules for one target, in every mode and surface.
fn rules_of<'a>(theme: &'a Value, target: &'a str) -> impl Iterator<Item = &'a Value> {
    all_rules(theme).filter(move |rule| rule["component"].as_str() == Some(target))
}

fn all_rules(theme: &Value) -> impl Iterator<Item = &Value> {
    theme["components"]
        .as_object()
        .into_iter()
        .flat_map(|modes| modes.values())
        .filter_map(Value::as_array)
        .flatten()
}

/// Each condition of a rule: its prop and value.
fn conditions(rule: &Value) -> impl Iterator<Item = (&str, &str)> {
    rule["when"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|c| Some((c[0].as_str()?, c[1].as_str()?)))
}

/// Rules a component here reads never, or likely never: a target Astryx does
/// not have or this port does not, or a prop or value Astryx does not
/// document (a variant of the app's own, which Astryx web allows). Astryx's
/// documentation leaves out some it draws, such as a disabled progress bar's
/// variant, so a condition a `bundled` theme has is taken as known.
fn unmatched_rules(
    theme: &Value,
    bundled: &[Value],
    contracts: &Value,
    ported: &[String],
) -> Vec<String> {
    let known: HashSet<(Option<&str>, &str, &str)> = bundled
        .iter()
        .flat_map(all_rules)
        .flat_map(|rule| {
            conditions(rule).map(move |(prop, value)| (rule["component"].as_str(), prop, value))
        })
        .collect();
    let mut targets: BTreeMap<&str, Vec<(&Value, &Value)>> = BTreeMap::new();
    for component in contracts["components"]
        .as_object()
        .into_iter()
        .flat_map(|components| components.values())
    {
        for target in component["themeTargets"].as_array().into_iter().flatten() {
            if let Some(name) = target["name"].as_str() {
                targets.entry(name).or_default().push((component, target));
            }
        }
    }

    let mut unported = BTreeSet::new();
    let mut warnings = BTreeSet::new();
    for rule in all_rules(theme) {
        let name = rule["component"].as_str().unwrap_or_default();
        if UNLISTED_TARGETS.contains(&name) {
            continue;
        }
        let Some(owners) = targets.get(name) else {
            warnings.insert(format!(
                "components.{name}: Astryx has no such theme target"
            ));
            continue;
        };
        if !ported.iter().any(|target| target == name) {
            unported.insert(name);
            continue;
        }
        for (prop, value) in conditions(rule) {
            let documented = owners.iter().any(|(component, target)| {
                let lists = |key: &str| {
                    target[key]
                        .as_array()
                        .is_some_and(|names| names.iter().any(|n| n.as_str() == Some(prop)))
                };
                // Astryx documents a state's name, not its values.
                lists("states") || (lists("props") && takes(component, prop, value))
            });
            if !documented && !known.contains(&(Some(name), prop, value)) {
                warnings.insert(format!(
                    "components.{name}: Astryx documents no {prop} {value:?} for it, so the rule \
                     likely never applies"
                ));
            }
        }
    }
    let mut warnings: Vec<String> = warnings.into_iter().collect();
    if !unported.is_empty() {
        let unported: Vec<&str> = unported.into_iter().collect();
        warnings.push(format!(
            "rules for components gpui-asterism has not ported are left out: {}",
            unported.join(", ")
        ));
    }
    warnings
}

/// Whether the component's `prop` can be `value`: only a union of literals,
/// such as `'sm' | 'md'`, rules one out.
fn takes(component: &Value, prop: &str, value: &str) -> bool {
    let ty = component["props"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|p| p["name"].as_str() == Some(prop))
        .and_then(|p| p["type"].as_str());
    let Some(ty) = ty else { return true };
    let literals: Option<Vec<&str>> = ty
        .split('|')
        .map(|part| {
            part.trim()
                .strip_prefix('\'')
                .and_then(|p| p.strip_suffix('\''))
        })
        .collect();
    literals.is_none_or(|literals| literals.contains(&value))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn rules_nothing_reads_are_reported() {
        let root = repo_root();
        let catalog = read_json(&root.join("crates/asterism-tokens/data/tokens.json")).unwrap();
        let contracts = read_json(&root.join("parity/contracts.json")).unwrap();
        let ported = ported_targets(&root, &ported_components(&root).unwrap()).unwrap();
        let rule = |component: &str, when: Value| json!({"component": component, "when": when, "state": null, "declarations": []});
        let theme = json!({"components": {"light": [
            rule("button", json!([["variant", "primary"]])),
            rule("button", json!([["variant", "primary-muted"]])),
            rule("button", json!([["tone", "loud"]])),
            rule("buton", json!([])),
            // Undocumented, but drawn and in the bundled themes.
            rule("progress-bar-fill", json!([["variant", "disabled"]])),
            rule("tree-list-item", json!([["selected", "selected"]])),
        ]}});
        let bundled = catalog["themes"].as_array().unwrap();
        assert_eq!(
            unmatched_rules(&theme, bundled, &contracts, &ported),
            [
                "components.buton: Astryx has no such theme target",
                "components.button: Astryx documents no tone \"loud\" for it, so the rule likely never applies",
                "components.button: Astryx documents no variant \"primary-muted\" for it, so the rule likely never applies",
            ]
        );
    }
}
