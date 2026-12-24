//! The gpui-asterism gallery: every component in every bundled theme.
//!
//! `cargo run` (the gallery is the default member), optionally with
//! `-- --theme <name> --mode <light|dark> --locale <tag> --page <page>` (`components`,
//! `components/<title>`, `templates`, `templates/<name>` or `themes`).
//! `--theme-file <path>` draws it with a JSON theme, again at each save, which
//! the Themes page then edits. `cargo xtask shot` saves screenshots of it
//! without a display.

use gallery::{Gallery, Page};
use gpui_asterism::{
    tokens::{Mode, themes},
    *,
};

#[cfg(feature = "profiler")]
mod smoothness;

const TITLE: &str = "gpui-asterism gallery";

/// The gallery under its window's title bar, which screenshots do without.
struct Framed {
    gallery: Entity<Gallery>,
}

impl Render for Framed {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .asterism_page(cx)
            .child(TitleBar::new("title-bar").title(TITLE))
            .child(div().flex_1().min_h_0().child(self.gallery.clone()))
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let mut theme = None;
    let mut theme_file = None;
    let mut mode = None;
    let mut locale = None;
    let mut page = Page::default();
    let mut smoothness = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--theme" => theme = args.next(),
            "--theme-file" => theme_file = args.next(),
            "--mode" => mode = args.next(),
            "--locale" => locale = args.next(),
            "--page" => match args.next().as_deref().map(Page::parse) {
                Some(Some(parsed)) => page = parsed,
                _ => eprintln!(
                    "unknown page; use components[/<title>], templates[/<name>] or themes"
                ),
            },
            "--smoothness" => smoothness = true,
            _ => {}
        }
    }
    if smoothness && !cfg!(feature = "profiler") {
        eprintln!("--smoothness needs `cargo run --release --features profiler`");
        return;
    }

    gpui_asterism::application().run(move |cx| {
        gpui_asterism::init(cx);
        if let Some(name) = theme {
            match themes::by_name(&name) {
                Some(theme) => Theme::set_theme(theme, cx),
                None => eprintln!("unknown theme {name:?}; bundled themes: {}", theme_names()),
            }
        }
        if let Some(tag) = locale {
            if !i18n::locales().any(|bundled| bundled.eq_ignore_ascii_case(&tag)) {
                eprintln!(
                    "no catalog for {tag:?}; bundled locales: {}",
                    i18n::locales().collect::<Vec<_>>().join(", ")
                );
            }
            i18n::set_locale(cx, tag);
        }
        if let Some(name) = mode {
            match Mode::from_name(&name) {
                Some(mode) => Theme::set_mode(mode, cx),
                None => eprintln!("unknown mode {name:?}; use light or dark"),
            }
        }

        let bounds = Bounds::centered(None, size(px(1280.0), px(860.0)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            app_id: Some("gpui-asterism-gallery".into()),
            ..TitleBar::window_options(TITLE)
        };
        gpui_asterism::open_window(options, cx, move |_window, cx| {
            let gallery = cx.new(|cx| {
                let gallery = Gallery::new().with_page(page);
                let Some(path) = theme_file else {
                    return gallery;
                };
                gallery.with_theme_file(path.clone(), cx, move |loaded| match loaded {
                    Ok(()) => eprintln!("{path}: loaded"),
                    Err(error) => eprintln!("{path}: {error}"),
                })
            });
            #[cfg(feature = "profiler")]
            if smoothness {
                smoothness::measure(gallery.read(cx).scroll().clone(), _window);
            }
            cx.new(|_| Framed { gallery })
        })
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}

fn theme_names() -> String {
    themes::ALL
        .iter()
        .map(|t| &*t.name)
        .collect::<Vec<_>>()
        .join(", ")
}
