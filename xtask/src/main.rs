//! Repository automation: `cargo xtask <command>`.
//!
//! - `tokens [--check]`: generate `crates/asterism-tokens/src/generated.rs` from
//!   `crates/asterism-tokens/data/tokens.json`. `--check` fails when the
//!   committed file differs.
//! - `export-tokens [--check]`: re-run the Node exporter against the pinned
//!   Astryx packages in `tools/token-export`, then regenerate the Rust.
//! - `theme <file>[#export] --out <file.rs> [--check]`: generate Rust from an
//!   app's own theme, a file calling Astryx's `defineTheme`.
//! - `parity <Component|all> [--theme a,b] [--mode light,dark] [--case a,b]
//!   [--shard 1/4] [--fresh] [--rtl] [--long] [--width 140]`: check that a
//!   component, or every component with cases, paints what Astryx web paints
//!   (see `parity/README.md`).
//! - `shot [--theme a,b] [--mode light,dark] [--size WxH] [--locale tag] [--page name]`: screenshots of
//!   the gallery in each theme and mode, rendered headless.
//! - `bench [name...] [--check [--shard 1/2] | --save]`: how long the
//!   gallery's frames take; `--check` fails when a frame makes over 10% more
//!   heap allocations than `crates/bench/allocations.json` records, which
//!   `--save` rewrites.
//! - `check [--full]`: format, then run what CI runs, side by side.
//! - `refresh`: make the generated Rust, the coverage page and the list of
//!   theme rules read again, after porting a component.
//! - `astryx [Component]`: what Astryx documents for a component (props,
//!   theme targets) and which props its parity cases exercise.
//!
//! An unknown command, flag or theme is an error.

// A command-line tool reports on stdout.
#![allow(clippy::print_stdout)]

mod astryx;
mod bench;
mod check;
mod parity;
mod shot;
mod tokens;
mod util;

use std::process::ExitCode;

use lexopt::{Arg, Parser, ValueExt as _};

use crate::util::Result;

const USAGE: &str = "usage: cargo xtask <command>

  tokens [--check]                 tokens.json -> generated.rs
  export-tokens [--check]          Astryx packages -> tokens.json -> generated.rs
  theme <file>[#export] --out <file.rs> [--check]
                                   an app's own defineTheme file -> Rust
  parity <Component|all> [--theme a,b] [--mode light,dark] [--case a,b] [--shard 1/4] [--fresh] [--rtl] [--long] [--width 140]
  shot [--theme a,b] [--mode light,dark] [--size WxH] [--locale tag] [--page name]
  bench [name...] [--check [--shard 1/2] | --save]
  check [--full]                   what CI runs, before a commit
  refresh                          the files that follow from the ported components
  astryx [Component]";

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<()> {
    let mut parser = Parser::from_env();
    let command = match parser.next()? {
        Some(Arg::Value(command)) => command.string()?,
        Some(Arg::Long("help") | Arg::Short('h')) => {
            println!("{USAGE}");
            return Ok(());
        }
        Some(arg) => return Err(format!("{}\n\n{USAGE}", arg.unexpected()).into()),
        None => return Err(USAGE.into()),
    };
    match command.as_str() {
        "tokens" => tokens::run(check_flag(&mut parser)?),
        "export-tokens" => {
            let check = check_flag(&mut parser)?;
            tokens::export(check)?;
            tokens::run(check)
        }
        "theme" => tokens::custom::run(&tokens::custom::Args::parse(&mut parser)?),
        "parity" => parity::run(&parity::Args::parse(&mut parser)?),
        "shot" => shot::run(&shot::Args::parse(&mut parser)?),
        "check" => check::run(&check::Args::parse(&mut parser)?),
        "refresh" => match parser.next()? {
            Some(arg) => Err(arg.unexpected().into()),
            None => check::refresh(),
        },
        "bench" => bench::run(&bench::Args::parse(&mut parser)?),
        "astryx" => {
            let component = match parser.next()? {
                Some(Arg::Value(value)) => Some(value.string()?),
                Some(arg) => return Err(arg.unexpected().into()),
                None => None,
            };
            if let Some(arg) = parser.next()? {
                return Err(arg.unexpected().into());
            }
            astryx::run(component.as_deref())
        }
        other => Err(format!("unknown command `{other}`\n\n{USAGE}").into()),
    }
}

/// The only flag `tokens` and `export-tokens` take.
fn check_flag(parser: &mut Parser) -> Result<bool> {
    let mut check = false;
    while let Some(arg) = parser.next()? {
        match arg {
            Arg::Long("check") => check = true,
            _ => return Err(arg.unexpected().into()),
        }
    }
    Ok(check)
}
