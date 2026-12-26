//! `cargo xtask check`: everything to run before a commit. `cargo xtask
//! refresh`: the files made from others, made again.

use std::{
    fs::{self, File},
    path::Path,
    process::Command,
    thread,
    time::Instant,
};

use lexopt::{Arg, Parser};

use crate::util::{self, Result, repo_root};

const CUSTOM_THEME: &str = "crates/gpui-asterism/examples/custom_theme";
const LOGS: &str = "target/check";
/// How much of a failed step's log is shown.
const SHOWN_LINES: usize = 25;

/// `check [--full]`
pub(crate) struct Args {
    is_full: bool,
}

impl Args {
    pub(crate) fn parse(parser: &mut Parser) -> Result<Self> {
        let mut is_full = false;
        while let Some(arg) = parser.next()? {
            match arg {
                Arg::Long("full") => is_full = true,
                _ => return Err(arg.unexpected().into()),
            }
        }
        Ok(Self { is_full })
    }
}

struct Step {
    name: &'static str,
    command: Command,
}

impl Step {
    fn cargo(name: &'static str, args: &str) -> Self {
        let mut command = Command::new(env!("CARGO"));
        command.args(args.split(' '));
        Self { name, command }
    }

    /// Another of these commands, without building xtask again.
    fn xtask(name: &'static str, args: &str) -> Result<Self> {
        let mut command = Command::new(std::env::current_exe()?);
        command.args(args.split(' '));
        Ok(Self { name, command })
    }

    /// Runs it, says how it went, and returns whether it passed.
    fn run(mut self, root: &Path) -> Result<bool> {
        let log = root.join(LOGS).join(format!("{}.txt", self.name));
        let output = File::create(&log)?;
        let started = Instant::now();
        let status = self
            .command
            .current_dir(root)
            .stdout(output.try_clone()?)
            .stderr(output)
            .status()
            .map_err(|e| format!("could not run {:?}: {e}", self.command))?;
        let seconds = started.elapsed().as_secs();
        if status.success() {
            println!("ok    {:<9}{seconds:>4} s", self.name);
            return Ok(true);
        }
        let text = String::from_utf8_lossy(&fs::read(&log)?).into_owned();
        let lines: Vec<_> = text.lines().collect();
        let end = lines[lines.len().saturating_sub(SHOWN_LINES)..].join("\n      ");
        // In one call, so that no other step writes in the middle.
        println!(
            "FAIL  {:<9}{seconds:>4} s  {}\n      {end}",
            self.name,
            log.display()
        );
        Ok(false)
    }
}

/// `cargo xtask check [--full]`
///
/// Formats the code, then runs what CI does, except the slowest steps: the
/// tokens' comparison with Astryx's packages and, without `--full`, the docs
/// and the comparison with Astryx web. Each step's output is in
/// `target/check/<step>.txt`.
pub(crate) fn run(args: &Args) -> Result<()> {
    let root = repo_root();
    fs::create_dir_all(root.join(LOGS))?;
    util::run(
        Command::new(env!("CARGO"))
            .args(["fmt", "--all"])
            .current_dir(&root),
    )?;
    let mut diff = Command::new("git");
    diff.args(["diff", "HEAD", "--check"]);
    let theme = format!("theme {CUSTOM_THEME}/acmeTheme.ts --out {CUSTOM_THEME}/acme_theme.rs");
    // Cargo builds for one at a time; their tests and frames run together.
    let mut steps = vec![
        Step::cargo(
            "clippy",
            "clippy --workspace --all-targets -- --deny warnings",
        ),
        Step::cargo("test", "test --workspace"),
        Step::cargo(
            "nofonts",
            "test -p gpui-asterism --no-default-features --lib",
        ),
        Step::cargo("gpui-fast", "check -p gpui-asterism --features gpui-fast"),
        Step::cargo("deny", "deny check"),
        Step::xtask("tokens", "tokens --check")?,
        Step::xtask("theme", &format!("{theme} --check"))?,
        Step::xtask("bench", "bench --check")?,
        Step {
            name: "diff",
            command: diff,
        },
    ];
    if args.is_full {
        let mut doc = Step::cargo("doc", "doc --workspace --no-deps");
        doc.command.env("RUSTDOCFLAGS", "--deny warnings");
        steps.push(doc);
    }
    let mut failed = thread::scope(|scope| {
        let running: Vec<_> = steps
            .into_iter()
            .map(|step| {
                let (name, root) = (step.name, &root);
                (
                    name,
                    scope.spawn(move || step.run(root).map_err(|e| e.to_string())),
                )
            })
            .collect();
        let mut failed = Vec::new();
        for (name, step) in running {
            match step.join().map_err(|_| "it panicked".to_owned()).flatten() {
                Ok(true) => {}
                Ok(false) => failed.push(name),
                Err(error) => {
                    println!("FAIL  {name}: {error}");
                    failed.push(name);
                }
            }
        }
        failed
    });
    // It keeps every core busy by itself.
    if args.is_full {
        let mut web = Command::new("pnpm");
        web.args(["--dir", "tools/parity-web", "test"]);
        let steps = [
            Step {
                name: "web",
                command: web,
            },
            Step::xtask("parity", "parity all")?,
        ];
        for step in steps {
            let name = step.name;
            if !step.run(&root)? {
                failed.push(name);
            }
        }
    }
    if failed.is_empty() {
        Ok(())
    } else {
        Err(format!("failed: {}", failed.join(", ")).into())
    }
}

/// `cargo xtask refresh`
///
/// Makes the files that follow from the ported components and the tokens
/// again: `generated.rs`, the example's theme, `docs/coverage.md` with the
/// README's count, and `parity/theme-reads.json`.
pub(crate) fn refresh() -> Result<()> {
    let root = repo_root();
    let xtask = std::env::current_exe()?;
    util::run(Command::new(&xtask).arg("tokens").current_dir(&root))?;
    util::run(
        Command::new(&xtask)
            .args(["theme", "acmeTheme.ts", "--out", "acme_theme.rs"])
            .current_dir(root.join(CUSTOM_THEME)),
    )?;
    util::run(
        Command::new(env!("CARGO"))
            .args(["test", "--quiet", "-p", "asterism-parity", "--"])
            .args(["coverage_is_current", "every_theme_rule_is_read"])
            .env("UPDATE_COVERAGE", "1")
            .env("UPDATE_THEME_READS", "1")
            .current_dir(&root),
    )
}
