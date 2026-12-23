//! Drawing with a theme file, and following its changes.

use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use asterism_tokens::custom::{ThemeFile, ThemeFileError};
use gpui::{App, Task};

use crate::Theme;

/// How often a followed file is looked at. Asking for its time costs a few
/// microseconds on a background thread, and unlike the system's notifications
/// works for editors that replace the file and on network drives.
const INTERVAL: Duration = Duration::from_millis(200);

/// What tells one version of a file from the next; `None` for no file.
type Stamp = Option<(SystemTime, u64)>;

fn stamp(path: &Path) -> Stamp {
    let file = fs::metadata(path).ok()?;
    Some((file.modified().ok()?, file.len()))
}

fn load(path: &Path) -> Result<asterism_tokens::Theme, ThemeFileError> {
    ThemeFile::read(path)?.build()
}

impl Theme {
    /// Draw with the theme in a JSON file ([`ThemeFile`]), and with each
    /// version of it saved from then on, until the task is dropped
    /// ([`detach`](Task::detach) it to follow the file for good).
    ///
    /// The file is read now, so that the first frame has its theme.
    /// `on_load` hears of this first read and of every later one. When one
    /// fails, the theme in use stays.
    ///
    /// ```no_run
    /// # fn f(cx: &mut gpui_asterism::App) {
    /// use gpui_asterism::Theme;
    ///
    /// Theme::watch_file("theme.json", cx, |loaded, _| {
    ///     if let Err(error) = loaded {
    ///         eprintln!("theme.json: {error}");
    ///     }
    /// })
    /// .detach();
    /// # }
    /// ```
    #[must_use = "the file is followed until the task is dropped"]
    pub fn watch_file(
        path: impl Into<PathBuf>,
        cx: &mut App,
        on_load: impl Fn(Result<(), ThemeFileError>, &mut App) + 'static,
    ) -> Task<()> {
        let path = path.into();
        let settle = move |loaded: Result<asterism_tokens::Theme, _>, cx: &mut App| {
            let loaded = loaded.map(|theme| Self::set_theme(theme, cx));
            on_load(loaded, cx);
        };
        let mut seen = stamp(&path);
        settle(load(&path), cx);
        cx.spawn(async move |cx| {
            // A failure waits for the file to stay as it is once: an editor
            // may still be writing it.
            let mut failed = None;
            loop {
                cx.background_executor().timer(INTERVAL).await;
                let path = path.clone();
                let (now, loaded) = cx
                    .background_executor()
                    .spawn(async move {
                        let now = stamp(&path);
                        (now, (now != seen).then(|| load(&path)))
                    })
                    .await;
                seen = now;
                let done = match loaded {
                    Some(Err(error)) => {
                        failed = Some(error);
                        None
                    }
                    Some(loaded) => {
                        failed = None;
                        Some(loaded)
                    }
                    None => failed.take().map(Err),
                };
                if let Some(done) = done {
                    cx.update(|cx| settle(done, cx));
                }
            }
        })
    }

    /// Draw with the theme in a JSON file, read once.
    ///
    /// # Errors
    ///
    /// If the file cannot be read or is not a theme; the theme in use stays.
    pub fn load_file(path: impl AsRef<Path>, cx: &mut App) -> Result<(), ThemeFileError> {
        Self::set_theme(load(path.as_ref())?, cx);
        Ok(())
    }
}
