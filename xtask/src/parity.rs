//! `cargo xtask parity`: Astryx web against gpui-asterism, per component.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

use lexopt::{Arg, Parser, ValueExt as _};

use crate::util::{self, Combos, Result, install_node_tools, list, repo_root};

/// The time zone both sides run in: the pinned clock reads midnight UTC,
/// which is the day before in zones behind it.
const ZONE: &str = "UTC";

/// `parity <Component|all> [--theme a,b] [--mode light,dark] [--case a,b] [--shard 1/4] [--fresh] [--rtl] [--long] [--width 160]`
pub(crate) struct Args {
    component: String,
    combos: Combos,
    cases: Option<String>,
    shard: Option<Shard>,
    fresh: bool,
    layout: Layout,
}

/// How every case is laid out, where not as its file says.
#[derive(Clone, Copy, Default)]
struct Layout {
    rtl: bool,
    long: bool,
    width: Option<u32>,
}

impl Layout {
    /// The directory its captures and reports are in, under `target`.
    fn dir(self) -> String {
        let mut dir = "parity".to_owned();
        if self.rtl {
            dir.push_str("-rtl");
        }
        if self.long {
            dir.push_str("-long");
        }
        if let Some(width) = self.width {
            dir.push_str(&format!("-{width}"));
        }
        dir
    }
}

impl Args {
    pub(crate) fn parse(parser: &mut Parser) -> Result<Self> {
        let mut component = None;
        let mut combos = Combos::default();
        let mut cases = None;
        let mut shard = None;
        let mut fresh = false;
        let mut layout = Layout::default();
        while let Some(arg) = parser.next()? {
            match arg {
                Arg::Long("theme") => combos.themes = Some(list(parser)?),
                Arg::Long("mode") => combos.modes = Some(list(parser)?),
                Arg::Long("case") => cases = Some(parser.value()?.string()?),
                Arg::Long("shard") => shard = Some(Shard::parse(&parser.value()?.string()?)?),
                Arg::Long("fresh") => fresh = true,
                Arg::Long("rtl") => layout.rtl = true,
                Arg::Long("long") => layout.long = true,
                Arg::Long("width") => layout.width = Some(parser.value()?.parse()?),
                Arg::Value(value) if component.is_none() => component = Some(value.string()?),
                _ => return Err(arg.unexpected().into()),
            }
        }
        let component = component.ok_or("which component? `cargo xtask parity <Component|all>`")?;
        if shard.is_some() && component != "all" {
            return Err("--shard divides `all`, not one component".into());
        }
        Ok(Self {
            component,
            combos,
            cases,
            shard,
            fresh,
            layout,
        })
    }
}

/// One of the parts a job is divided into, to run each on its own machine.
#[derive(Clone, Copy)]
pub(crate) struct Shard {
    /// From 0.
    index: u64,
    count: u64,
}

impl Shard {
    /// `1/4` is the first of four.
    pub(crate) fn parse(text: &str) -> Result<Self> {
        text.split_once('/')
            .and_then(|(number, count)| {
                let (number, count) = (number.parse::<u64>().ok()?, count.parse::<u64>().ok()?);
                (1..=count).contains(&number).then(|| Self {
                    index: number - 1,
                    count,
                })
            })
            .ok_or_else(|| format!("--shard {text}: expected a part such as 1/4").into())
    }

    /// Whether this part takes the item at `place` in a list, dealt out in
    /// turn.
    pub(crate) fn takes(self, place: usize) -> bool {
        place as u64 % self.count == self.index
    }

    /// Whether this part has the component `name`. The name alone decides, so
    /// porting another component moves none of them away from the web
    /// captures its part has cached.
    fn has(self, name: &str) -> bool {
        let mut hash = Hash::new();
        hash.feed(name.as_bytes());
        hash.0 % self.count == self.index
    }
}

/// `cargo xtask parity <Component|all> [--theme a,b] [--mode light,dark]
/// [--case a,b] [--shard 1/4] [--fresh] [--rtl] [--long] [--width 160]`
///
/// Captures `parity/cases/<component>.json` with Astryx web in headless
/// Chrome, then renders the same cases with gpui-asterism headless and compares,
/// all components in one process: starting one costs more than most
/// components take.
/// Exits non-zero unless every case matches. A web capture is reused while
/// nothing it depends on changed (see `web_key`); `--fresh` recaptures.
/// `--case` renders and compares only the named cases. `--rtl` lays every
/// case out right to left, and reports in `target/parity-rtl`; `--long` adds
/// words to its texts, and `--width` gives every case that width.
pub(crate) fn run(args: &Args) -> Result<()> {
    let root = repo_root();
    let parity = root.join("target").join(args.layout.dir());
    let component = args.component.as_str();
    let combos = args.combos.resolve(&root)?;
    let cases = root.join(format!("parity/cases/{}.json", component.to_lowercase()));
    if component != "all" && !cases.exists() {
        return Err(format!("no cases at {}", cases.display()).into());
    }
    util::run(
        Command::new(env!("CARGO"))
            .args([
                "build",
                "--quiet",
                "--package",
                "asterism-parity",
                "--bin",
                "asterism-parity",
            ])
            .current_dir(&root),
    )?;
    install_node_tools(&root)?;
    let names = if component == "all" {
        let dir = root.join("parity/cases");
        let mut names: Vec<String> = fs::read_dir(&dir)
            .map_err(|e| format!("{}: {e}", dir.display()))?
            .filter_map(|entry| {
                let path = entry.ok()?.path();
                (path.extension()? == "json")
                    .then(|| path.file_stem()?.to_str().map(str::to_owned))?
            })
            .collect();
        names.sort();
        if let Some(shard) = args.shard {
            names.retain(|name| shard.has(name));
        }
        names
    } else {
        vec![component.to_lowercase()]
    };
    for name in &names {
        snapshot(&root, &parity, name, args.layout)?;
    }
    let installed = InstalledFonts::collect(&root)?;
    let uncaptured = capture_web(&root, &parity, &names, &combos, args.fresh, &installed)?;

    let captured: Vec<&str> = names
        .iter()
        .filter(|name| !uncaptured.contains(name))
        .map(String::as_str)
        .collect();
    if !captured.is_empty() {
        let mut gpui = Command::new(parity_binary(&root));
        gpui.arg(&parity)
            .arg(combos.join(","))
            .arg(captured.join(","))
            .env("TZ", ZONE)
            .envs(installed.env())
            .current_dir(&root);
        if let Some(list) = &args.cases {
            gpui.args(["--case", list]);
        }
        let status = gpui
            .status()
            .map_err(|e| format!("could not run asterism-parity: {e}"))?;
        match status.code() {
            Some(0) => {}
            Some(1) => return Err("not every case matches Astryx yet".into()),
            _ => return Err(format!("asterism-parity failed with {status}").into()),
        }
    }
    if uncaptured.is_empty() {
        Ok(())
    } else {
        Err(format!("no web capture of {}", uncaptured.join(", ")).into())
    }
}

/// Brings the components' web captures up to date and returns the components
/// it could not capture. Each theme and mode captured counts at once, so a
/// failure costs only its own.
fn capture_web(
    root: &Path,
    parity: &Path,
    names: &[String],
    combos: &[String],
    fresh: bool,
    installed: &InstalledFonts,
) -> Result<Vec<String>> {
    let fonts = [fonts_hash(root)?, installed.hash];
    let mut stale = Vec::new();
    for name in names {
        let out = parity.join(name);
        for combo in combos {
            let key = web_key(root, &out.join("cases.json"), fonts, combo)?;
            let dir = out.join(combo.replace(':', "-"));
            let cached = fs::read_to_string(dir.join("web.key")).is_ok_and(|k| k == key)
                && dir.join("web.json").exists();
            if fresh || !cached {
                if dir.exists() {
                    fs::remove_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
                }
                stale.push((name, combo, dir, key));
            }
        }
    }
    if stale.is_empty() {
        return Ok(Vec::new());
    }
    let mut node = Command::new("node");
    node.arg(root.join("tools/parity-web/run.mjs"))
        .arg("--out")
        .arg(parity)
        .arg("--browsers")
        .arg(browsers().to_string())
        .env("TZ", ZONE)
        .envs(installed.env());
    let components: Vec<_> = stale.chunk_by(|a, b| a.0 == b.0).collect();
    println!(
        "parity: capturing Astryx web for {} of {} components",
        components.len(),
        names.len()
    );
    for component in components {
        let combos: Vec<&str> = component
            .iter()
            .map(|(_, combo, ..)| combo.as_str())
            .collect();
        node.arg(format!("{}={}", component[0].0, combos.join(",")));
    }
    // What it could not capture is missing below.
    node.status()
        .map_err(|e| format!("could not run node: {e}"))?;
    let mut failed = Vec::new();
    for (name, _, dir, key) in stale {
        if dir.join("web.json").exists() {
            fs::write(dir.join("web.key"), key).map_err(|e| format!("{}: {e}", dir.display()))?;
        } else if !failed.contains(name) {
            failed.push(name.clone());
        }
    }
    Ok(failed)
}

/// The installed fonts both sides draw with where the bundled ones do not
/// reach: on Linux, the machine's Liberation and Noto fonts and no others.
/// Which font draws a character its own lacks, and whether an installed
/// font passes for a bundled one of its name, then does not depend on what
/// else a machine has.
struct InstalledFonts {
    /// A fontconfig file, which Chrome and GPUI both read, or none elsewhere.
    config: Option<PathBuf>,
    hash: u64,
}

impl InstalledFonts {
    fn collect(root: &Path) -> Result<Self> {
        if !cfg!(target_os = "linux") {
            return Ok(Self {
                config: None,
                hash: 0,
            });
        }
        let listed = Command::new("fc-list")
            .args(["--format", "%{file}\n"])
            .output()
            .map_err(|e| format!("could not run fc-list (from fontconfig): {e}"))?;
        let mut fonts: BTreeMap<String, PathBuf> = BTreeMap::new();
        for path in String::from_utf8_lossy(&listed.stdout)
            .lines()
            .map(PathBuf::from)
        {
            if let Some(name) = path.file_name().and_then(|name| name.to_str())
                && is_shared_font(name)
            {
                fonts.entry(name.to_owned()).or_insert(path);
            }
        }
        for needed in REQUIRED_FONTS {
            if !fonts
                .keys()
                .any(|name| name.strip_suffix(".ttf") == Some(*needed))
            {
                return Err(format!(
                    "{needed}.ttf is not installed; parity draws with the Liberation and Noto fonts \
                     (fonts-liberation, fonts-noto-core, fonts-noto-extra and fonts-noto-mono on Debian and \
                     Ubuntu; ttf-liberation and noto-fonts on Arch)"
                )
                .into());
            }
        }

        let dir = root.join("target/parity-fonts");
        let error = |e| format!("{}: {e}", dir.display());
        if dir.exists() {
            fs::remove_dir_all(&dir).map_err(error)?;
        }
        fs::create_dir_all(dir.join("fonts")).map_err(error)?;
        let mut hash = Hash::new();
        hash.feed(FONTS_CONF.as_bytes());
        for (name, path) in &fonts {
            link(path, &dir.join("fonts").join(name)).map_err(error)?;
            hash.feed(name.as_bytes());
            hash.feed_file(path)?;
        }
        let config = dir.join("fonts.conf");
        let text = FONTS_CONF.replace("DIR", &dir.display().to_string());
        fs::write(&config, text).map_err(error)?;
        Ok(Self {
            config: Some(config),
            hash: hash.0,
        })
    }

    fn env(&self) -> Option<(&'static str, &Path)> {
        Some(("FONTCONFIG_FILE", self.config.as_deref()?))
    }
}

#[cfg(unix)]
fn link(to: &Path, at: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(to, at)
}

#[cfg(not(unix))]
fn link(to: &Path, at: &Path) -> std::io::Result<()> {
    fs::copy(to, at).map(drop)
}

/// Fonts the cases draw with, which fail without them.
const REQUIRED_FONTS: &[&str] = &[
    "LiberationSans-Regular",
    "LiberationMono-Regular",
    "NotoSans-Regular",
    "NotoSansMono-Regular",
    "NotoSansMono-Medium",
    "NotoSansSymbols-Medium",
    "NotoSansSymbols2-Regular",
];

/// Whether both sides see the installed font of this file name. Noto's CJK
/// fonts are packages of their own, which few cases would need. Its math font
/// has the arrows its symbols font does: Chrome and GPUI choose between such
/// fonts each in its own way, which no component decides.
fn is_shared_font(name: &str) -> bool {
    let is_noto = name.starts_with("NotoSans") || name.starts_with("NotoSerif");
    let is_left_out = name.contains("CJK") || name.contains("Math");
    name.starts_with("Liberation") || is_noto && !is_left_out
}

/// What Chrome asks fontconfig besides the families themselves: the
/// generic ones, and Liberation's for those it is as wide as.
const FONTS_CONF: &str = r#"<?xml version="1.0"?>
<!DOCTYPE fontconfig SYSTEM "urn:fontconfig:fonts.dtd">
<fontconfig>
  <dir>DIR/fonts</dir>
  <cachedir>DIR/cache</cachedir>
  <alias binding="same"><family>Arial</family><accept><family>Liberation Sans</family></accept></alias>
  <alias binding="same"><family>Helvetica</family><accept><family>Liberation Sans</family></accept></alias>
  <alias binding="same"><family>Times New Roman</family><accept><family>Liberation Serif</family></accept></alias>
  <alias binding="same"><family>Times</family><accept><family>Liberation Serif</family></accept></alias>
  <alias binding="same"><family>Courier New</family><accept><family>Liberation Mono</family></accept></alias>
  <alias binding="same"><family>Courier</family><accept><family>Liberation Mono</family></accept></alias>
  <alias><family>sans-serif</family><prefer><family>Noto Sans</family></prefer></alias>
  <alias><family>serif</family><prefer><family>Noto Serif</family></prefer></alias>
  <alias><family>monospace</family><prefer><family>Noto Sans Mono</family></prefer></alias>
  <alias><family>system-ui</family><prefer><family>Noto Sans</family></prefer></alias>
</fontconfig>
"#;

/// Chrome paints in software here, so a browser keeps about a core busy.
fn browsers() -> usize {
    std::thread::available_parallelism().map_or(2, |n| n.get().min(8))
}

/// Copies `parity/cases/<name>.json` to `<parity>/<name>/cases.json`,
/// which both sides read: a case file edited during a run does not reach
/// one side and not the other, or a parity binary built before the edit.
/// `layout` changes every case.
fn snapshot(root: &Path, parity: &Path, name: &str, layout: Layout) -> Result<()> {
    let from = root.join("parity/cases").join(format!("{name}.json"));
    let out = parity.join(name);
    let error = |e: &dyn std::fmt::Display| format!("{}: {e}", from.display());
    fs::create_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    if !layout.rtl && !layout.long && layout.width.is_none() {
        fs::copy(&from, out.join("cases.json")).map_err(|e| error(&e))?;
        return Ok(());
    }
    let text = fs::read_to_string(&from).map_err(|e| error(&e))?;
    let mut file: serde_json::Value = serde_json::from_str(&text).map_err(|e| error(&e))?;
    for case in file["cases"].as_array_mut().into_iter().flatten() {
        if let Some(width) = layout.width {
            case["width"] = width.into();
        }
        if layout.long
            && let Some(props) = case.get_mut("props")
        {
            lengthen(props);
        }
        if !layout.rtl {
            continue;
        }
        case["rtl"] = true.into();
        // Along the line the same way, to reach the state the case is for.
        let keys = case.get_mut("keys").and_then(|keys| keys.as_array_mut());
        for key in keys.into_iter().flatten() {
            let turned = match key.as_str() {
                Some(key) if key.contains("ArrowLeft") => key.replace("ArrowLeft", "ArrowRight"),
                Some(key) => key.replace("ArrowRight", "ArrowLeft"),
                None => continue,
            };
            *key = turned.into();
        }
    }
    fs::write(out.join("cases.json"), file.to_string()).map_err(|e| error(&e))?;
    Ok(())
}

/// The props that hold words a component shows.
const WORDS: [&str; 15] = [
    "actionLabel",
    "body",
    "caption",
    "children",
    "content",
    "description",
    "header",
    "heading",
    "label",
    "message",
    "placeholder",
    "subheading",
    "superheading",
    "title",
    "triggerLabel",
];

/// Adds words to every text in `props`.
fn lengthen(props: &mut serde_json::Value) {
    use serde_json::Value;
    match props {
        Value::Object(props) => {
            for (name, value) in props {
                match value {
                    Value::String(text) if !text.is_empty() && WORDS.contains(&name.as_str()) => {
                        text.push_str(" of the older ships still waiting in the harbor");
                    }
                    value => lengthen(value),
                }
            }
        }
        Value::Array(values) => values.iter_mut().for_each(lengthen),
        _ => {}
    }
}

pub(crate) fn parity_binary(root: &Path) -> PathBuf {
    let target =
        std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| root.join("target"), PathBuf::from);
    target
        .join("debug")
        .join(format!("asterism-parity{}", std::env::consts::EXE_SUFFIX))
}

/// FNV-1a: stable across Rust versions, unlike `DefaultHasher`.
struct Hash(u64);

impl Hash {
    fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }

    fn feed(&mut self, bytes: &[u8]) {
        for b in bytes.iter().chain(&[0xff]) {
            self.0 ^= u64::from(*b);
            self.0 = self.0.wrapping_mul(0x0100_0000_01b3);
        }
    }

    fn feed_file(&mut self, path: &Path) -> Result<()> {
        self.feed(&fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?);
        Ok(())
    }
}

/// The bundled fonts, names and contents: the web side draws with them the
/// characters Astryx's own files leave out.
fn fonts_hash(root: &Path) -> Result<u64> {
    let fonts = root.join("crates/asterism-fonts/fonts");
    let entries = |dir: &Path| -> Result<Vec<PathBuf>> {
        let mut paths = fs::read_dir(dir)
            .and_then(|entries| {
                entries
                    .map(|e| Ok(e?.path()))
                    .collect::<std::io::Result<Vec<_>>>()
            })
            .map_err(|e| format!("{}: {e}", dir.display()))?;
        paths.sort();
        Ok(paths)
    };
    let mut hash = Hash::new();
    for family in entries(&fonts)?.iter().filter(|path| path.is_dir()) {
        for file in entries(family)? {
            if file.extension().is_some_and(|ext| ext == "ttf") {
                let name = file.strip_prefix(&fonts).unwrap_or(&file);
                hash.feed(name.to_string_lossy().as_bytes());
                hash.feed_file(&file)?;
            }
        }
    }
    Ok(hash.0)
}

/// What one web capture depends on: the cases, the capture code, the Chrome
/// it pins and its locked packages (Astryx and the themes' web fonts;
/// `install_node_tools` keeps what is installed to the lockfile), a `$CHROME`
/// override, the bundled fonts (`fonts_hash`), the installed ones both sides
/// see ([`InstalledFonts`]) and the theme and mode.
fn web_key(root: &Path, cases: &Path, fonts: [u64; 2], combo: &str) -> Result<String> {
    let mut hash = Hash::new();
    let web = root.join("tools/parity-web");
    for path in [
        cases.to_path_buf(),
        web.join("run.mjs"),
        web.join("chrome.mjs"),
        web.join("shot.mjs"),
        web.join("extract.js"),
        web.join("harness.jsx"),
        web.join("package.json"),
        root.join("tools/pnpm-workspace.yaml"),
        root.join("tools/pnpm-lock.yaml"),
    ] {
        hash.feed_file(&path)?;
    }
    for fonts in fonts {
        hash.feed(&fonts.to_le_bytes());
    }
    hash.feed(ZONE.as_bytes());
    hash.feed(std::env::var("CHROME").unwrap_or_default().as_bytes());
    hash.feed(combo.as_bytes());
    Ok(format!("{:016x}\n", hash.0))
}

#[cfg(test)]
mod tests {
    use super::Shard;

    #[test]
    fn every_name_is_in_exactly_one_shard() {
        let shards: Vec<Shard> = (1..=4)
            .map(|n| Shard::parse(&format!("{n}/4")).unwrap())
            .collect();
        for name in ["alertdialog", "button", "carousel", "table", "treelist"] {
            let holding = shards.iter().filter(|shard| shard.has(name)).count();
            assert_eq!(holding, 1, "{name}");
        }
        for place in 0..9 {
            let taking = shards.iter().filter(|shard| shard.takes(place)).count();
            assert_eq!(taking, 1, "{place}");
        }
    }

    #[test]
    fn a_shard_that_does_not_exist_is_an_error() {
        for text in ["0/4", "5/4", "1/0", "1", "a/4", ""] {
            assert!(Shard::parse(text).is_err(), "{text}");
        }
    }
}
