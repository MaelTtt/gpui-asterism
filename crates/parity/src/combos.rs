//! `theme:mode,...` lists, as `cargo xtask` passes them to the parity and
//! gallery-shot binaries.

use gpui_asterism::tokens::{Mode, Theme, themes};

/// Parses `neutral:light,y2k:dark` into bundled themes and modes.
pub(crate) fn parse(list: &str) -> Result<Vec<(&'static Theme, Mode)>, String> {
    list.split(',')
        .map(|combo| {
            let (theme, mode) = combo
                .split_once(':')
                .ok_or_else(|| format!("`{combo}`: combos are theme:mode"))?;
            Ok((
                themes::by_name(theme).ok_or_else(|| format!("unknown theme `{theme}`"))?,
                Mode::from_name(mode).ok_or_else(|| format!("unknown mode `{mode}`"))?,
            ))
        })
        .collect()
}

/// The directory and file stem of one theme and mode, as `neutral-light`.
pub(crate) fn stem(theme: &Theme, mode: Mode) -> String {
    format!("{}-{}", theme.name, mode.name())
}
