//! Visual parity between gpui-asterism and Astryx web.
//!
//! `cargo xtask parity <Component>` drives this: the web side
//! (`tools/parity-web`) captures first, then this binary renders the same
//! cases with GPUI and compares.
//!
//! ```text
//! asterism-parity <parity-dir> <theme:mode,...> <component,...> [--case name,...]
//! ```
//!
//! `<parity-dir>/<component>` holds the component's `cases.json` and web
//! captures, and gets its results.

// A command-line tool reports on stdout.
#![allow(clippy::print_stdout)]

// GPUI's test macro expands to `gpui::` paths.
#[cfg(test)]
extern crate gpui_kit as gpui;

#[cfg(test)]
mod audit;
mod cases;
mod combos;
mod compare;
#[cfg(test)]
mod coverage;
mod expected;
mod fonts;
mod format;
mod render;

use std::{
    any::Any,
    fs,
    panic::{AssertUnwindSafe, catch_unwind},
    path::{Path, PathBuf},
    process::ExitCode,
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
};

use gpui_asterism::tokens::{Mode, Theme};

use crate::{
    compare::{CaseResult, WebShots},
    expected::ExpectedFailure,
    format::{Capture, CaseFile},
    render::Renderer,
};

/// Finding groups printed before the summary points to the report.
const PRINTED_GROUPS: usize = 30;
/// A worker's stack: as large as a main thread's, which the element trees
/// of a debug build need.
const STACK: usize = 16 << 20;

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::from(2)
        }
    }
}

type Combo = (&'static Theme, Mode);

/// One component's cases, and the results of the themes and modes done.
struct Component {
    out: PathBuf,
    file: CaseFile,
    selected: Vec<usize>,
    results: Mutex<Vec<Option<Result<Vec<CaseResult>, String>>>>,
}

fn run() -> Result<ExitCode, String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (dir, combos, names, only) = match args.as_slice() {
        [dir, combos, names] => (dir, combos, names, None),
        [dir, combos, names, flag, only] if flag == "--case" => (dir, combos, names, Some(only)),
        _ => {
            return Err(
                "usage: asterism-parity <parity-dir> <theme:mode,...> <component,...> [--case name,...]"
                    .into(),
            );
        }
    };
    let combos = combos::parse(combos)?;
    let expected = expected::read()?;
    // 0, 1 or 2: the worst of the components' exit codes.
    let worst = AtomicUsize::new(0);
    let without = Mutex::new(Vec::new());
    let fail = |name: &str, code: usize| {
        worst.fetch_max(code, Ordering::Relaxed);
        without
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(name.to_owned());
    };
    let failed = |name: &str, e: &str| {
        eprintln!("error: parity {name}: {e}");
        fail(name, 2);
    };
    let components: Vec<Component> = names
        .split(',')
        .filter_map(|name| {
            let out = Path::new(dir).join(name);
            Component::read(&out, only.map(String::as_str), &combos)
                .map_err(|e| failed(name, &e))
                .ok()
        })
        .collect();

    let jobs: Vec<(&Component, usize)> = components
        .iter()
        .flat_map(|component| (0..combos.len()).map(move |n| (component, n)))
        .collect();
    let workers = thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(jobs.len());
    let next = AtomicUsize::new(0);
    thread::scope(|scope| {
        let work = || {
            let mut renderer = None;
            while let Some(&(component, n)) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                let result = catch_unwind(AssertUnwindSafe(|| {
                    if renderer.is_none() {
                        renderer = Some(Renderer::new()?);
                    }
                    let renderer = renderer.as_ref().expect("made above");
                    component.check(renderer, combos[n], &expected)
                }))
                .unwrap_or_else(|panic| {
                    renderer = None;
                    Err(panic_message(panic.as_ref()))
                });
                if let Some(results) = component.finish(n, result) {
                    match component.report(results) {
                        Ok(true) => {}
                        Ok(false) => fail(&component.file.component, 1),
                        Err(e) => failed(&component.file.component, &e),
                    }
                }
            }
        };
        let spawned: Result<Vec<_>, _> = (0..workers)
            .map(|_| {
                thread::Builder::new()
                    .stack_size(STACK)
                    .spawn_scoped(scope, work)
            })
            .collect();
        spawned
            .map(drop)
            .map_err(|e| format!("could not start a thread: {e}"))
    })?;
    let mut without = without.into_inner().unwrap_or_else(PoisonError::into_inner);
    if components.len() > 1 && !without.is_empty() {
        without.sort();
        eprintln!("no parity for {}", without.join(", "));
    }
    Ok(match worst.into_inner() {
        0 => ExitCode::SUCCESS,
        1 => ExitCode::FAILURE,
        _ => ExitCode::from(2),
    })
}

fn panic_message(panic: &(dyn Any + Send)) -> String {
    let message = panic
        .downcast_ref::<String>()
        .map(String::as_str)
        .or_else(|| panic.downcast_ref::<&str>().copied());
    format!("panicked: {}", message.unwrap_or("no message"))
}

impl Component {
    fn read(out: &Path, only: Option<&str>, combos: &[Combo]) -> Result<Self, String> {
        let cases = out.join("cases.json");
        let file: CaseFile = read_json(&cases)?;
        let selected: Vec<usize> = match only {
            None => (0..file.cases.len()).collect(),
            Some(names) => names
                .split(',')
                .map(|name| {
                    file.cases
                        .iter()
                        .position(|c| c.name == name)
                        .ok_or_else(|| format!("{} has no case `{name}`", cases.display()))
                })
                .collect::<Result<_, _>>()?,
        };
        render::validate(&file, &selected)?;
        Ok(Self {
            out: out.to_owned(),
            file,
            selected,
            results: Mutex::new(combos.iter().map(|_| None).collect()),
        })
    }

    /// Renders and compares the selected cases in one theme and mode.
    fn check(
        &self,
        renderer: &Renderer,
        (theme, mode): Combo,
        expected: &[ExpectedFailure],
    ) -> Result<Vec<CaseResult>, String> {
        let dir = self.out.join(combos::stem(theme, mode));
        let web: Capture = read_json(&dir.join("web.json"))?;
        if web.cases.len() != self.file.cases.len() {
            return Err(format!(
                "{}: web captured {} cases, the case file has {}",
                dir.display(),
                web.cases.len(),
                self.file.cases.len()
            ));
        }
        // A web capture from an older case file can have the same count.
        if let Some((w, c)) = web
            .cases
            .iter()
            .zip(&self.file.cases)
            .find(|(w, c)| w.name != c.name)
        {
            return Err(format!(
                "{}: web captured case `{}` where the case file has `{}`; recapture with --fresh",
                dir.display(),
                w.name,
                c.name
            ));
        }
        let mut shots = WebShots::new(&dir);
        let mut results: Vec<Option<CaseResult>> = self.file.cases.iter().map(|_| None).collect();
        render::render(
            renderer,
            &self.file,
            &self.selected,
            &dir,
            theme,
            mode,
            |i, paint, shot| {
                let case = &self.file.cases[i];
                let mut result = compare::compare(case, &web, i, paint, shot, &mut shots)?;
                expected::apply(expected, &self.file.component, &mut result);
                results[i] = Some(result);
                Ok(())
            },
        )?;
        Ok(self
            .selected
            .iter()
            .filter_map(|&i| results[i].take())
            .collect())
    }

    /// Stores one theme and mode's results; all of them once it is the last.
    fn finish(
        &self,
        n: usize,
        result: Result<Vec<CaseResult>, String>,
    ) -> Option<Result<Vec<CaseResult>, String>> {
        let mut results = self.results.lock().unwrap_or_else(PoisonError::into_inner);
        results[n] = Some(result);
        if results.iter().any(Option::is_none) {
            return None;
        }
        let all: Result<Vec<_>, _> = results.drain(..).flatten().collect();
        Some(all.map(|all| all.into_iter().flatten().collect()))
    }

    /// Writes and prints the component's results; whether every case passes
    /// or fails as expected.
    fn report(&self, results: Result<Vec<CaseResult>, String>) -> Result<bool, String> {
        let results = results?;
        compare::write_summary(&self.out, &self.file.component, &results)?;
        let pass = results.iter().all(|r| r.pass || r.expected.is_some());
        // One print: components finish on several threads.
        let mut lines = compare::grouped(&results);
        let more = lines.len().saturating_sub(PRINTED_GROUPS);
        lines.truncate(PRINTED_GROUPS);
        if more > 0 {
            lines.push(format!("... {more} more kinds of finding"));
        }
        lines.push(format!(
            "parity {}: {} ({}; report {})",
            self.file.component,
            if pass { "PASS" } else { "FAIL" },
            compare::tally(&results),
            self.out.join("report.md").display()
        ));
        println!("{}", lines.join("\n"));
        Ok(pass)
    }
}

fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}
