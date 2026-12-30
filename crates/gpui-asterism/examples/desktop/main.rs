//! A small desktop app: a title bar with menus, keyboard shortcuts, several
//! windows, and a window that opens where it was left.
//!
//! `cargo run -p gpui-asterism --example desktop`

mod window_placement;

use std::path::PathBuf;

use gpui_asterism::{prelude::FluentBuilder as _, tokens::Mode, *};
use window_placement::WindowPlacement;

actions!(notes, [NewWindow, CloseWindow, Clear, ToggleDarkMode, Quit]);

struct Notes {
    text: SharedString,
    focus: FocusHandle,
}

impl Render for Notes {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let words = self.text.split_whitespace().count();
        div()
            .size_full()
            .flex()
            .flex_col()
            .asterism_page(cx)
            .track_focus(&self.focus)
            // Handled here, so each acts on the window it is chosen in, and the
            // menus disable Clear while there is nothing to clear.
            .on_action(|_: &CloseWindow, window, _| window.remove_window())
            .when(!self.text.is_empty(), |this| {
                this.on_action(cx.listener(|this, _: &Clear, _, cx| {
                    this.text = SharedString::default();
                    cx.notify();
                }))
            })
            .child(
                TitleBar::new("title-bar")
                    .title("Notes")
                    .child(MenuBar::new("menu-bar")),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .gap_4()
                    .p_6()
                    .child(
                        TextArea::new("note", "Note")
                            .rows(12)
                            .value(self.text.clone())
                            .on_change(cx.listener(|this, text: &SharedString, _, cx| {
                                this.text = text.clone();
                                cx.notify();
                            })),
                    )
                    .child(Text::new(format!("{words} words")).color(TextColor::Secondary)),
            )
    }
}

/// Where the window's place is kept between runs. An app would use its
/// configuration directory.
fn placement_file() -> PathBuf {
    std::env::temp_dir().join("gpui-asterism-notes-window.txt")
}

fn open_notes(cx: &mut App) {
    let mut options = WindowOptions {
        window_bounds: Some(WindowBounds::centered(None, size(px(720.0), px(520.0)), cx)),
        window_min_size: Some(size(px(420.0), px(320.0))),
        ..TitleBar::window_options("Notes")
    };
    // Only the first window takes the saved place; GPUI offsets the others.
    let first = cx.windows().is_empty();
    if first
        && let Some(placement) = std::fs::read_to_string(placement_file())
            .ok()
            .and_then(|text| text.parse::<WindowPlacement>().ok())
    {
        options = placement.apply(options, cx);
    } else if !first {
        options.window_bounds = None;
    }
    gpui_asterism::open_window(options, cx, |window, cx| {
        WindowPlacement::observe(window, cx, |placement, _| {
            if let Err(error) = std::fs::write(placement_file(), placement.to_string()) {
                eprintln!("the window's place was not saved: {error}");
            }
        });
        cx.new(|cx| {
            // The view's actions only run while focus is inside it.
            let focus = cx.focus_handle();
            window.focus(&focus, cx);
            Notes {
                text: SharedString::default(),
                focus,
            }
        })
    })
    .detach_and_log_err(cx);
}

/// macOS shows these at the top of the screen, and names the first after the
/// app; [`MenuBar`] draws them in the window elsewhere.
fn set_menus(cx: &mut App) {
    let dark = cx.theme().mode() == Mode::Dark;
    cx.set_menus([
        Menu::new("Notes").items([
            MenuItem::action("New window", NewWindow),
            MenuItem::action("Close window", CloseWindow),
            MenuItem::separator(),
            MenuItem::action("Quit", Quit),
        ]),
        Menu::new("Edit").items([MenuItem::action("Clear", Clear)]),
        Menu::new("View").items([MenuItem::action("Dark mode", ToggleDarkMode).checked(dark)]),
    ]);
}

fn main() {
    gpui_asterism::application().run(|cx| {
        gpui_asterism::init(cx);
        // `mod` is Command on macOS and Control elsewhere.
        cx.bind_keys([
            shortcut("mod+n", NewWindow, cx),
            shortcut("mod+w", CloseWindow, cx),
            shortcut("mod+shift+backspace", Clear, cx),
            shortcut("mod+shift+d", ToggleDarkMode, cx),
            shortcut("mod+q", Quit, cx),
        ]);
        cx.on_action(|_: &NewWindow, cx| open_notes(cx));
        cx.on_action(|_: &Quit, cx| cx.quit());
        cx.on_action(|_: &ToggleDarkMode, cx| {
            let mode = match cx.theme().mode() {
                Mode::Dark => Mode::Light,
                Mode::Light => Mode::Dark,
            };
            Theme::set_mode(mode, cx);
        });
        // The check mark follows the mode, the system's changes included.
        cx.observe_global::<Theme>(set_menus).detach();
        set_menus(cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() && !cfg!(target_os = "macos") {
                cx.quit();
            }
        })
        .detach();
        open_notes(cx);
        cx.activate(true);
    });
}
