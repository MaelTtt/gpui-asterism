//! Renders the gallery headless, as `cargo run` shows it, and saves one
//! screenshot per theme and mode: a way to look at every component without
//! a display. `cargo xtask shot` drives it.
//!
//! ```text
//! gallery-shot <out-dir> <theme:mode,...> [--size <width>x<height>] [--locale <tag>]
//!              [--page <page>]
//! ```

// A command-line tool reports on stdout.
#![allow(clippy::print_stdout)]

use std::{path::Path, process::ExitCode, sync::Arc};

#[path = "../combos.rs"]
mod combos;

use gpui_asterism::{
    AppContext as _, Bounds, HeadlessAppContext, Point, Theme, WindowBounds, WindowOptions, px,
    size, test::TestWindowExt as _,
};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let usage = "usage: gallery-shot <out-dir> <theme:mode,...> [--size <width>x<height>] \
                 [--locale <tag>] [--page <page>]";
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [out, combos, flags @ ..] = args.as_slice() else {
        return Err(usage.into());
    };
    let (mut window, mut locale, mut page) = ("1440x2000", None, None);
    for pair in flags.chunks(2) {
        match pair {
            [flag, size] if flag == "--size" => window = size,
            [flag, tag] if flag == "--locale" => locale = Some(tag.clone()),
            [flag, name] if flag == "--page" => {
                page = Some((
                    name.replace('/', "-"),
                    gallery::Page::parse(name).ok_or_else(|| format!("unknown page {name:?}"))?,
                ));
            }
            _ => return Err(usage.into()),
        }
    }
    let (width, height) = window
        .split_once('x')
        .and_then(|(w, h)| Some((w.parse::<f32>().ok()?, h.parse::<f32>().ok()?)))
        .ok_or(usage)?;
    let out = Path::new(out);
    std::fs::create_dir_all(out).map_err(|e| format!("{}: {e}", out.display()))?;

    let mut cx = HeadlessAppContext::with_platform(
        gpui_asterism::platform::current_platform(true).text_system(),
        Arc::new(()),
        gpui_asterism::platform::current_headless_renderer,
    );
    cx.update(gpui_asterism::init);
    if let Some(locale) = locale {
        cx.update(|cx| gpui_asterism::i18n::set_locale(cx, locale));
    }
    let start_page = page
        .as_ref()
        .map(|(_, page)| page.clone())
        .unwrap_or_default();
    let opening = cx.update(|cx| {
        gpui_asterism::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds {
                    origin: Point::default(),
                    size: size(px(width), px(height)),
                })),
                focus: true,
                show: false,
                ..Default::default()
            },
            cx,
            |_, cx| cx.new(|_| gallery::Gallery::new().with_page(start_page)),
        )
    });
    let (handle, _) = cx
        .foreground_executor()
        .block_test(opening)
        .map_err(|e| format!("could not open a headless window: {e}"))?;

    for (theme, mode) in combos::parse(combos)? {
        cx.update(|cx| {
            Theme::set_theme(theme, cx);
            Theme::set_mode(mode, cx);
        });
        // A popup shows its content from the frame after it measures its
        // trigger, then runs its entrance on the app's clock.
        cx.update_window(handle, |_, window, cx| window.render_frame(cx))
            .map_err(|e| e.to_string())?;
        cx.advance_clock(std::time::Duration::from_secs(1));
        // Twice: a popup reads where its trigger was in the frame before,
        // and the clock just finished animations that move triggers.
        for _ in 0..2 {
            cx.update_window(handle, |_, window, cx| window.render_frame(cx))
                .map_err(|e| e.to_string())?;
        }
        let shot = cx
            .capture_screenshot(handle)
            .map_err(|e| format!("GPUI's offscreen renderer is unavailable: {e}"))?;
        let prefix = page.as_ref().map_or_else(
            || "gallery".to_owned(),
            |(name, _)| format!("gallery-{name}"),
        );
        let path = out.join(format!("{prefix}-{}.png", combos::stem(theme, mode)));
        shot.save(&path)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        println!("{}", path.display());
    }
    Ok(())
}
