//! `cargo xtask astryx [Component]`: what Astryx documents for a component.

use std::{collections::BTreeMap, fmt::Write as _, path::Path};

use serde_json::Value;

use crate::util::{Result, repo_root};
/// `cargo xtask astryx <Component>`
///
/// What Astryx documents for a component (props with type and default, theme
/// targets, from `parity/contracts.json`) and which props its parity cases
/// exercise. A starting point for porting or extending a component.
pub(crate) fn run(component: Option<&str>) -> Result<()> {
    let root = repo_root();
    let contracts: Value = serde_json::from_str(
        &std::fs::read_to_string(root.join("parity/contracts.json"))
            .map_err(|e| format!("parity/contracts.json: {e}"))?,
    )
    .map_err(|e| format!("parity/contracts.json: {e}"))?;
    let components = contracts["components"]
        .as_object()
        .ok_or("parity/contracts.json has no components")?;
    let Some(query) = component else {
        let names: Vec<&str> = components.keys().map(String::as_str).collect();
        println!("{} Astryx components: {}", names.len(), names.join(", "));
        return Ok(());
    };
    let (name, contract) = components
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(query))
        .ok_or_else(|| format!("Astryx documents no component `{query}`"))?;

    let cases_path = root
        .join("parity/cases")
        .join(format!("{}.json", name.to_lowercase()));
    let mut exercised = BTreeMap::<String, usize>::new();
    let mut case_count = 0;
    if let Ok(text) = std::fs::read_to_string(&cases_path) {
        let cases: Value = serde_json::from_str(&text).map_err(|e| format!("{e}"))?;
        for case in cases["cases"].as_array().into_iter().flatten() {
            case_count += 1;
            for key in case["props"].as_object().into_iter().flat_map(|p| p.keys()) {
                *exercised.entry(key.clone()).or_default() += 1;
            }
        }
    }

    println!(
        "{name} (Astryx {}, packages/core/src/{})",
        contracts["astryx"].as_str().unwrap_or("?"),
        contract["source"].as_str().unwrap_or("?")
    );
    println!("\nprops:");
    for prop in contract["props"].as_array().into_iter().flatten() {
        let prop_name = prop["name"].as_str().unwrap_or("?");
        let mut line = format!("  {prop_name}: {}", prop["type"].as_str().unwrap_or("?"));
        if let Some(default) = prop["default"].as_str() {
            let _ = write!(line, " = {default}");
        }
        if prop["required"] == true {
            line.push_str(" (required)");
        }
        if let Some(cases) = exercised.get(prop_name) {
            let _ = write!(line, "  [{cases} cases]");
        }
        println!("{line}");
        if let Some(description) = prop["description"].as_str().filter(|d| !d.is_empty()) {
            println!("      {description}");
        }
    }
    let targets: Vec<String> = contract["themeTargets"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|t| {
            let props: Vec<&str> = t["props"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            let target = t["name"].as_str().unwrap_or("?");
            if props.is_empty() {
                target.to_owned()
            } else {
                format!("{target} ({})", props.join(", "))
            }
        })
        .collect();
    if !targets.is_empty() {
        println!("\ntheme targets: {}", targets.join(", "));
    }
    print_theme_reads(&root, contract)?;
    if case_count == 0 {
        println!("\nno parity cases yet ({})", cases_path.display());
    } else {
        println!(
            "\nparity: {case_count} cases in {}",
            cases_path
                .strip_prefix(&root)
                .unwrap_or(&cases_path)
                .display()
        );
    }
    Ok(())
}
/// What gpui-asterism reads of each theme target's rules, from
/// `parity/theme-reads.json` (kept current by the parity crate's
/// `every_theme_rule_is_read` test). Silent for unported components.
fn print_theme_reads(root: &Path, contract: &Value) -> Result<()> {
    let reads: Value = serde_json::from_str(
        &std::fs::read_to_string(root.join("parity/theme-reads.json"))
            .map_err(|e| format!("parity/theme-reads.json: {e}"))?,
    )
    .map_err(|e| format!("parity/theme-reads.json: {e}"))?;
    for target in contract["themeTargets"].as_array().into_iter().flatten() {
        let name = target["name"].as_str().unwrap_or("?");
        let Some(entry) = reads["targets"].get(name) else {
            continue;
        };
        let read: Vec<&str> = entry["reads"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        let read = if read.is_empty() {
            "nothing".to_owned()
        } else {
            read.join(", ")
        };
        println!("  {name} reads: {read}");
        for (property, reason) in entry["unread"].as_object().into_iter().flatten() {
            println!(
                "  {name} leaves {property} unread: {}",
                reason.as_str().unwrap_or("?")
            );
        }
    }
    Ok(())
}
