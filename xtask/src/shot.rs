//! `cargo xtask shot`: the gallery rendered headless, per theme and mode.

use std::process::Command;

use lexopt::{Arg, Parser, ValueExt as _};

use crate::util::{self, Combos, Result, list, repo_root};

/// `shot [--theme a,b] [--mode light,dark] [--size WxH] [--locale tag] [--page name]`
pub(crate) struct Args {
    combos: Combos,
    size: Option<String>,
    locale: Option<String>,
    page: Option<String>,
}

impl Args {
    pub(crate) fn parse(parser: &mut Parser) -> Result<Self> {
        let mut combos = Combos::default();
        let mut size = None;
        let mut locale = None;
        let mut page = None;
        while let Some(arg) = parser.next()? {
            match arg {
                Arg::Long("theme") => combos.themes = Some(list(parser)?),
                Arg::Long("mode") => combos.modes = Some(list(parser)?),
                Arg::Long("size") => {
                    let value = parser.value()?.string()?;
                    let valid = value.split_once('x').is_some_and(|(w, h)| {
                        [w, h].iter().all(|n| n.parse::<u32>().is_ok_and(|n| n > 0))
                    });
                    if !valid {
                        return Err(format!(
                            "--size {value}: expected WIDTHxHEIGHT, such as 1400x2400"
                        )
                        .into());
                    }
                    size = Some(value);
                }
                Arg::Long("locale") => locale = Some(parser.value()?.string()?),
                Arg::Long("page") => page = Some(parser.value()?.string()?),
                _ => return Err(arg.unexpected().into()),
            }
        }
        Ok(Self {
            combos,
            size,
            locale,
            page,
        })
    }
}

/// `cargo xtask shot [--theme a,b] [--mode light,dark] [--size WxH] [--locale tag] [--page name]`
///
/// Renders the gallery headless and saves `target/shots/gallery-<theme>-<mode>.png`
/// for each theme and mode (every one by default): a way to look at the
/// components without a display. `--locale` shows the built-in text in one
/// of Astryx's locales (`i18n::set_locale`). `--page` opens another page
/// than the components overview (`components/<title>`, `templates`,
/// `templates/<name>`) and names the file
/// `gallery-<page>-<theme>-<mode>.png`.
pub(crate) fn run(args: &Args) -> Result<()> {
    let root = repo_root();
    let combos = args.combos.resolve(&root)?;
    util::run(
        Command::new(env!("CARGO"))
            .args([
                "build",
                "--quiet",
                "--package",
                "asterism-parity",
                "--bin",
                "gallery-shot",
            ])
            .current_dir(&root),
    )?;
    let binary = crate::parity::parity_binary(&root)
        .with_file_name(format!("gallery-shot{}", std::env::consts::EXE_SUFFIX));
    let mut command = Command::new(binary);
    command
        .arg(root.join("target/shots"))
        .arg(combos.join(","))
        .current_dir(&root);
    if let Some(size) = &args.size {
        command.args(["--size", size]);
    }
    if let Some(locale) = &args.locale {
        command.args(["--locale", locale]);
    }
    if let Some(page) = &args.page {
        command.args(["--page", page]);
    }
    util::run(&mut command)
}
