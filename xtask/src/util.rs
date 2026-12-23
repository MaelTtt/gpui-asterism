//! What the commands share: paths, processes and arguments.

use std::{
    path::{Path, PathBuf},
    process::Command,
};

use lexopt::{Parser, ValueExt as _};
use serde_json::Value;

pub(crate) type Result<T, E = Box<dyn std::error::Error>> = std::result::Result<T, E>;

pub(crate) fn repo_root() -> PathBuf {
    // xtask's manifest is in the repository root's `xtask` directory.
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map_or_else(|| PathBuf::from(".."), Path::to_path_buf)
}

pub(crate) fn read_json(path: &Path) -> Result<Value> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?)
}
pub(crate) fn run(command: &mut Command) -> Result<()> {
    let status = command
        .status()
        .map_err(|e| format!("could not run {command:?}: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{command:?} failed with {status}").into())
    }
}

/// Every exported theme, read from the token data so that xtask builds even
/// when the generated Rust is stale.
pub(crate) fn theme_names(root: &Path) -> Result<Vec<String>> {
    let path = root.join("crates/asterism-tokens/data/tokens.json");
    let json: Value = serde_json::from_str(
        &std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?,
    )
    .map_err(|e| format!("{}: {e}", path.display()))?;
    json["themes"]
        .as_array()
        .ok_or("tokens.json has no themes")?
        .iter()
        .map(|t| {
            t["name"]
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| "a theme has no name".into())
        })
        .collect()
}

/// Installs the Node tools' locked packages. Every run, not only when
/// `node_modules` is missing: after a lockfile change, packages left over
/// from the old one would produce results (and cached web captures keyed by
/// the new lockfile) that the lockfile does not describe. An up-to-date
/// install takes about a second.
pub(crate) fn install_node_tools(root: &Path) -> Result<()> {
    run(Command::new("pnpm")
        .args(["install", "--frozen-lockfile", "--ignore-scripts"])
        .current_dir(root.join("tools")))
}

/// A flag's comma-separated value.
pub(crate) fn list(parser: &mut Parser) -> Result<Vec<String>> {
    Ok(parser
        .value()?
        .string()?
        .split(',')
        .map(str::to_owned)
        .collect())
}

/// `--theme a,b` and `--mode light,dark`: every theme and both modes unless
/// narrowed.
#[derive(Default)]
pub(crate) struct Combos {
    pub(crate) themes: Option<Vec<String>>,
    pub(crate) modes: Option<Vec<String>>,
}

impl Combos {
    /// Each chosen `theme:mode`, after checking the names.
    pub(crate) fn resolve(&self, root: &Path) -> Result<Vec<String>> {
        let known = theme_names(root)?;
        let themes = self.themes.clone().unwrap_or_else(|| known.clone());
        if let Some(unknown) = themes.iter().find(|t| !known.contains(t)) {
            return Err(format!("unknown theme `{unknown}`; themes: {}", known.join(", ")).into());
        }
        let modes = self
            .modes
            .clone()
            .unwrap_or_else(|| vec!["light".into(), "dark".into()]);
        if let Some(unknown) = modes.iter().find(|m| *m != "light" && *m != "dark") {
            return Err(format!("unknown mode `{unknown}`; modes: light, dark").into());
        }
        Ok(themes
            .iter()
            .flat_map(|t| modes.iter().map(move |m| format!("{t}:{m}")))
            .collect())
    }
}
