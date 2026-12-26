//! `cargo xtask bench`: how long the frames of `crates/bench` take, and
//! whether they do more work than they did.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Mutex,
    thread,
    time::SystemTime,
};

use lexopt::{Arg, Parser, ValueExt as _};
use serde_json::{Value, json};

use crate::{
    parity::Shard,
    util::{self, Result, read_json, repo_root},
};

/// The recorded heap allocations per frame, by scenario.
const RECORDED: &str = "crates/bench/allocations.json";

/// How far a frame's allocations may exceed the recorded ones. Runs differ by
/// about 1%.
const TOLERANCE: f64 = 0.10;

/// Allocations allowed on top for the renderer. CI's makes about 75 more a
/// frame than a desktop GPU's, however little the frame draws.
const RENDERER_ALLOWANCE: f64 = 100.0;

/// `bench [name...] [--check [--shard 1/2] | --save]`
pub(crate) struct Args {
    names: Vec<String>,
    mode: Mode,
    shard: Option<Shard>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Time,
    Check,
    Save,
}

impl Args {
    pub(crate) fn parse(parser: &mut Parser) -> Result<Self> {
        let mut names = Vec::new();
        let mut mode = Mode::Time;
        let mut shard = None;
        while let Some(arg) = parser.next()? {
            let chosen = match arg {
                Arg::Long("check") => Mode::Check,
                Arg::Long("save") => Mode::Save,
                Arg::Long("shard") => {
                    shard = Some(Shard::parse(&parser.value()?.string()?)?);
                    continue;
                }
                Arg::Value(name) => {
                    names.push(name.string()?);
                    continue;
                }
                _ => return Err(arg.unexpected().into()),
            };
            if mode != Mode::Time {
                return Err("--check and --save exclude each other".into());
            }
            mode = chosen;
        }
        if shard.is_some() && mode != Mode::Check {
            return Err("--shard divides --check only".into());
        }
        Ok(Self { names, mode, shard })
    }
}

/// `cargo xtask bench [name...] [--check [--shard 1/2] | --save]`
///
/// Times each scenario's frames in a release build. `--check` instead counts
/// the heap allocations in a frame and fails when a scenario makes over 10%
/// more than `crates/bench/allocations.json` records; `--save` records them.
/// Allocations follow how many elements a frame builds and, unlike times,
/// come out the same on any machine and in a debug build, which compiles
/// faster.
pub(crate) fn run(args: &Args) -> Result<()> {
    let root = repo_root();
    let recorded = recorded(&root)?;
    if args.mode != Mode::Save
        && let Some(unknown) = args.names.iter().find(|n| !recorded.contains_key(*n))
    {
        let known: Vec<_> = recorded.keys().map(String::as_str).collect();
        return Err(format!(
            "unknown scenario `{unknown}`; scenarios: {}",
            known.join(", ")
        )
        .into());
    }
    let started = SystemTime::now();
    let results = match args.mode {
        Mode::Time => root.join("target/criterion"),
        Mode::Check | Mode::Save => root.join("target/criterion-allocations"),
    };
    let mut command = Command::new(env!("CARGO"));
    command
        .args(["bench", "--package", "asterism-bench", "--bench", "frames"])
        .env("CRITERION_HOME", &results)
        .current_dir(&root);
    if args.mode == Mode::Time {
        command.arg("--");
    } else {
        command
            .env("BENCH_MEASUREMENT", "foreground-allocations")
            // Criterion cannot plot samples that are all equal, as these can be.
            .args(["--profile", "dev", "--", "--noplot", "--sample-size", "20"])
            // No time to fill: one frame to warm up and one a sample, however
            // fast the machine is.
            .args(["--warm-up-time", "0.000001"])
            .args(["--measurement-time", "0.000001"]);
    }
    let mut listed = Vec::new();
    if args.mode != Mode::Time {
        listed = list(&args.names)?;
        // Every part looks for these, so that none is missed.
        let gone = recorded.keys().find(|name| !listed.contains(*name));
        if args.mode == Mode::Check
            && args.names.is_empty()
            && let Some(name) = gone
        {
            return Err(format!("{name} is in {RECORDED} but is no scenario").into());
        }
        if let Some(shard) = args.shard {
            let mut place = 0..;
            listed.retain(|_| place.next().is_some_and(|place| shard.takes(place)));
        }
        count_side_by_side(&command, &listed)?;
    } else {
        if !args.names.is_empty() {
            command.arg(filter(&args.names));
        }
        util::run(&mut command)?;
    }

    // One slow frame should not move a time. The frames counted are the same
    // each run, and differ by design: typing then deleting, a place further
    // down the page.
    let estimate = if args.mode == Mode::Time {
        "median"
    } else {
        "mean"
    };
    let measured = estimates(&results, estimate, started)?;
    if measured.is_empty() {
        return Err("no scenario ran".into());
    }
    println!();
    match args.mode {
        Mode::Time => {
            println!("{:<26}{:>12}{:>16}", "frame", "median", "keeps up with");
            for (name, nanos) in &measured {
                let millis = format!("{:.2} ms", nanos / 1e6);
                let rate = format!("{:.0} Hz", (1e9 / nanos).floor());
                println!("{name:<26}{millis:>12}{rate:>16}");
            }
            Ok(())
        }
        Mode::Check => check(&listed, &recorded, &measured),
        Mode::Save => save(&root, recorded, &measured, args.names.is_empty()),
    }
}

fn recorded(root: &Path) -> Result<BTreeMap<String, f64>> {
    let path = root.join(RECORDED);
    if !path.exists() {
        return Ok(BTreeMap::new());
    }
    read_json(&path)?
        .as_object()
        .ok_or_else(|| format!("{RECORDED} is not an object"))?
        .iter()
        .map(|(name, count)| {
            let count = count
                .as_f64()
                .ok_or_else(|| format!("{RECORDED}: {name} is not a number"))?;
            Ok((name.clone(), count))
        })
        .collect()
}

fn filter(names: &[String]) -> String {
    format!("^({})$", names.join("|"))
}

/// The cores a scenario needs to itself. Some pace their frames by the clock,
/// and those that come late have more to do, so allocate more.
const CORES: usize = 4;

/// The scenarios among `names`, or all of them when it is empty.
fn list(names: &[String]) -> Result<Vec<String>> {
    let mut list = Command::new(env!("CARGO"));
    list.args(["bench", "--package", "asterism-bench", "--bench", "frames"])
        .args(["--profile", "dev", "--", "--list"])
        .current_dir(repo_root())
        .stderr(Stdio::inherit());
    if !names.is_empty() {
        list.arg(filter(names));
    }
    let output = list.output()?;
    if !output.status.success() {
        return Err("could not list the scenarios".into());
    }
    Ok(String::from_utf8(output.stdout)?
        .lines()
        .filter_map(|line| line.strip_suffix(": benchmark"))
        .map(str::to_owned)
        .collect())
}

/// Counts each scenario's allocations in a process of its own, as many side
/// by side as there are [`CORES`] for.
fn count_side_by_side(command: &Command, scenarios: &[String]) -> Result<()> {
    let scenarios = Mutex::new(scenarios.iter());
    let next = || scenarios.lock().ok()?.next();
    let count = |name: &String| -> std::result::Result<(), String> {
        let output = Command::new(command.get_program())
            .args(command.get_args())
            .arg(filter(std::slice::from_ref(name)))
            .envs(command.get_envs().filter_map(|(k, v)| Some((k, v?))))
            .current_dir(repo_root())
            .output()
            .map_err(|e| e.to_string())?;
        if output.status.success() {
            return Ok(());
        }
        let log = String::from_utf8_lossy(&output.stderr);
        Err(format!("{name} failed:\n{log}"))
    };
    let workers = thread::available_parallelism().map_or(1, |n| (n.get() / CORES).max(1));
    thread::scope(|scope| {
        let running: Vec<_> = (0..workers)
            .map(|_| scope.spawn(|| std::iter::from_fn(next).try_for_each(count)))
            .collect();
        running.into_iter().try_for_each(|worker| {
            worker
                .join()
                .map_err(|_| "a scenario's thread panicked".to_owned())?
        })
    })?;
    Ok(())
}

/// Criterion's `estimate` for each scenario run since `started`.
fn estimates(results: &Path, estimate: &str, started: SystemTime) -> Result<BTreeMap<String, f64>> {
    let mut estimates = BTreeMap::new();
    for entry in std::fs::read_dir(results)? {
        let entry = entry?;
        let path: PathBuf = entry.path().join("new/estimates.json");
        // Criterion keeps the results of scenarios this run left out.
        let Ok(modified) = path.metadata().and_then(|m| m.modified()) else {
            continue;
        };
        if modified < started {
            continue;
        }
        let value = read_json(&path)?[estimate]["point_estimate"]
            .as_f64()
            .ok_or_else(|| format!("{}: no {estimate}", path.display()))?;
        estimates.insert(entry.file_name().to_string_lossy().into_owned(), value);
    }
    Ok(estimates)
}

fn check(
    listed: &[String],
    recorded: &BTreeMap<String, f64>,
    measured: &BTreeMap<String, f64>,
) -> Result<()> {
    println!(
        "{:<26}{:>10}{:>10}{:>9}",
        "allocations a frame", "recorded", "now", "change"
    );
    let mut failures = Vec::new();
    for (name, &now) in measured {
        let Some(&before) = recorded.get(name) else {
            failures.push(format!("{name} is not in {RECORDED}"));
            continue;
        };
        let change = now / before - 1.0;
        println!(
            "{name:<26}{before:>10.0}{now:>10.0}{:>+8.1}%",
            change * 100.0
        );
        if now > before * (1.0 + TOLERANCE) + RENDERER_ALLOWANCE {
            failures.push(format!("{name} allocates {:.0}% more", change * 100.0));
        }
    }
    for name in listed.iter().filter(|n| !measured.contains_key(*n)) {
        failures.push(format!("{name} did not run"));
    }
    if failures.is_empty() {
        return Ok(());
    }
    Err(format!(
        "{}\nIf that is intended, record it with `cargo xtask bench --save`.",
        failures.join("\n")
    )
    .into())
}

/// Records `measured`, over `recorded` when only some scenarios ran.
fn save(
    root: &Path,
    recorded: BTreeMap<String, f64>,
    measured: &BTreeMap<String, f64>,
    all: bool,
) -> Result<()> {
    let mut counts = if all { BTreeMap::new() } else { recorded };
    counts.extend(measured.iter().map(|(name, count)| (name.clone(), *count)));
    let counts: serde_json::Map<String, Value> = counts
        .into_iter()
        .map(|(name, count)| (name, json!(count.round() as u64)))
        .collect();
    let text = serde_json::to_string_pretty(&counts)?;
    std::fs::write(root.join(RECORDED), text + "\n")?;
    println!("recorded {} scenarios in {RECORDED}", measured.len());
    Ok(())
}
