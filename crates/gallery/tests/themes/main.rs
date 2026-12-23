//! The Themes page: its controls change the theme the window is drawn with,
//! and its exports make the same theme.

// GPUI's test macro expands to `gpui::` paths.
extern crate gpui_kit as gpui;

/// The Rust the page exports for `theme.json`, compiled.
#[expect(unreachable_pub)]
mod theme;

use gallery::{Gallery, Page};
use gpui_asterism::{
    ActiveTheme as _, AppContext as _, Entity, Modifiers, MouseButton, Pixels, Point,
    TestAppContext, Theme, ThemeSource, VisualTestContext, point, px, size,
    test::TestQueryExt as _,
    tokens::{Color, Tokens, custom::ThemeFile, themes},
};
use gpui_kit::base::Root;

fn mount<'a>(
    cx: &'a mut TestAppContext,
    page: Page,
    file: Option<&'static str>,
) -> (Entity<Gallery>, &'a mut VisualTestContext) {
    cx.update(gpui_asterism::init);
    cx.update(|cx| Theme::set_mode(gpui_asterism::Mode::Light, cx));
    let mut gallery = None;
    let (_, cx) = cx.add_window_view(|window, cx| {
        let view = cx.new(|cx| {
            let gallery = Gallery::new().with_page(page);
            match file {
                Some(path) => gallery.with_theme_file(path, cx, |loaded| loaded.unwrap()),
                None => gallery,
            }
        });
        gallery = Some(view.clone());
        Root::new(view, window, cx)
    });
    let gallery = gallery.unwrap();
    cx.simulate_resize(size(px(1280.0), px(1600.0)));
    draw(cx);
    (gallery, cx)
}

fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn bounds(cx: &mut VisualTestContext, label: &str) -> gpui::Bounds<Pixels> {
    cx.update(|window, _| {
        let found = window.find_all_by_label(label);
        assert_eq!(found.len(), 1, "one element named {label:?}");
        found[0].bounds()
    })
}

fn click(cx: &mut VisualTestContext, label: &str) {
    let center = bounds(cx, label).center();
    cx.simulate_click(center, Modifiers::default());
    draw(cx);
}

/// Replaces the text of the field named `label`.
fn fill(cx: &mut VisualTestContext, label: &str, text: &str) {
    click(cx, label);
    cx.simulate_keystrokes("secondary-a");
    cx.simulate_input(text);
    draw(cx);
}

/// Picks a theme from the top bar by typing its name in the open list.
fn pick_theme(cx: &mut VisualTestContext, name: &str) {
    click(cx, "Theme");
    for letter in name.chars() {
        cx.simulate_keystrokes(&letter.to_string());
        draw(cx);
    }
    cx.simulate_keystrokes("enter");
    draw(cx);
}

fn tokens(cx: &mut VisualTestContext) -> std::rc::Rc<Tokens> {
    cx.update(|_, cx| cx.tokens())
}

/// What the export on the `tab` tab copies.
fn exported(cx: &mut VisualTestContext, tab: &str) -> String {
    click(cx, tab);
    click(cx, "Copy code");
    let code = cx.update(|_, cx| cx.read_from_clipboard().unwrap().text().unwrap());
    click(cx, "Preview");
    code
}

fn file(cx: &mut VisualTestContext) -> ThemeFile {
    exported(cx, "JSON").parse().unwrap()
}

#[gpui::test]
fn dragging_the_hue_recolors_the_window_at_each_step(cx: &mut TestAppContext) {
    let (_gallery, cx) = mount(cx, Page::Themes, None);
    let accent = |cx: &mut VisualTestContext| tokens(cx).color.accent;
    assert_eq!(accent(cx), themes::DEFAULT.light.color.accent);

    // The track, whose thumb has its name too.
    let slider = cx.update(|window, _| {
        window
            .find_all_by_label("Hue")
            .into_iter()
            .map(|element| element.bounds())
            .max_by_key(|bounds| bounds.size.width)
            .unwrap()
    });
    let at = |part: f32| -> Point<Pixels> {
        point(slider.left() + slider.size.width * part, slider.center().y)
    };
    cx.simulate_mouse_down(at(0.1), MouseButton::Left, Modifiers::default());
    draw(cx);
    let mut seen = vec![accent(cx)];
    // The first move after a press only starts the drag.
    cx.simulate_mouse_move(at(0.11), MouseButton::Left, Modifiers::default());
    draw(cx);
    for part in [0.3, 0.5, 0.8] {
        cx.simulate_mouse_move(at(part), MouseButton::Left, Modifiers::default());
        draw(cx);
        seen.push(accent(cx));
    }
    cx.simulate_mouse_up(at(0.8), MouseButton::Left, Modifiers::default());
    draw(cx);
    let before = seen.len();
    seen.dedup();
    assert_eq!(seen.len(), before, "each step has its accent: {seen:?}");

    let made = file(cx).build().unwrap();
    assert_eq!(made.light.color.accent, accent(cx));
    assert_eq!(tokens(cx).focus.outline_color, accent(cx), "the ring too");
}

#[gpui::test]
fn a_mistaken_value_leaves_the_theme_as_it_is(cx: &mut TestAppContext) {
    let (_gallery, cx) = mount(cx, Page::Themes, None);
    fill(cx, "Accent", "#7C3AED");
    let violet = tokens(cx).color.accent;
    assert_ne!(violet, themes::DEFAULT.light.color.accent);
    fill(cx, "Accent", "violet");
    assert_eq!(tokens(cx).color.accent, violet);

    click(cx, "Set --color-error");
    let error = "--color-error in light mode";
    fill(cx, error, "#112233");
    assert_eq!(tokens(cx).color.error, Color::rgba(0x1122_33FF));
    fill(cx, error, "12px");
    assert_eq!(tokens(cx).color.error, Color::rgba(0x1122_33FF));
    let exported = file(cx).build().unwrap();
    assert_eq!(exported.light.color.error, Color::rgba(0x1122_33FF));

    // A name typed halfway is no font, and does not become one.
    let body = tokens(cx).font.family.body;
    fill(cx, "Body font", "No such fo");
    assert_eq!(tokens(cx).font.family.body, body);
    assert_eq!(file(cx).typography.body, None);
}

#[gpui::test]
fn a_token_is_set_and_taken_back(cx: &mut TestAppContext) {
    let (_gallery, cx) = mount(cx, Page::Themes, None);
    fill(cx, "Add a token", "radius cont");
    click(cx, "--radius-container");
    assert_eq!(tokens(cx).radius.container, 12.0, "at the value it had");
    fill(cx, "--radius-container in light mode", "3px");
    assert_eq!(tokens(cx).radius.container, 3.0);
    fill(cx, "--radius-container in dark mode", "5px");
    assert_eq!(tokens(cx).radius.container, 3.0);
    assert_eq!(file(cx).build().unwrap().dark.radius.container, 5.0);
    click(cx, "Remove --radius-container");
    assert_eq!(tokens(cx).radius.container, 12.0);
    assert!(
        !cx.update(|_, cx| matches!(cx.theme().source(), ThemeSource::Shared(_))),
        "with nothing changed, the bundled theme is back"
    );
}

#[gpui::test]
fn a_theme_stays_across_pages(cx: &mut TestAppContext) {
    let (gallery, cx) = mount(cx, Page::Themes, None);
    fill(cx, "Name", "acme");
    click(cx, "High");
    let edited = tokens(cx).color.text_primary;
    assert_ne!(edited, themes::DEFAULT.light.color.text_primary);

    click(cx, "Templates");
    assert_eq!(tokens(cx).color.text_primary, edited, "drawn everywhere");
    // Compared with a bundled theme from the top bar, and back.
    pick_theme(cx, "matcha");
    assert_eq!(tokens(cx).color, themes::MATCHA.light.color);
    pick_theme(cx, "acme");
    assert_eq!(tokens(cx).color.text_primary, edited);
    pick_theme(cx, "matcha");
    click(cx, "Themes");
    assert_eq!(
        tokens(cx).color.text_primary,
        edited,
        "the page shows its own"
    );

    click(cx, "Reset all");
    assert_eq!(tokens(cx).color, themes::DEFAULT.light.color);
    click(cx, "Templates");
    pick_theme(cx, "matcha");
    click(cx, "Themes");
    assert_eq!(
        file(cx).extends,
        "matcha",
        "with nothing to lose, it starts from the theme in use"
    );
    assert_eq!(
        gallery.read_with(cx, |gallery, _| gallery.page().clone()),
        Page::Themes
    );
}

#[gpui::test]
fn a_file_opens_on_the_page_and_exports_make_its_theme(cx: &mut TestAppContext) {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/themes/theme.json");
    let (_gallery, cx) = mount(cx, Page::Themes, Some(path));
    let expected = ThemeFile::read(path).unwrap();
    let made = expected.build().unwrap();
    assert_eq!(*tokens(cx), made.light);
    assert_eq!(file(cx), expected);

    let rust = exported(cx, "Rust");
    if std::env::var_os("UPDATE_THEME").is_some() {
        std::fs::write(path.replace(".json", ".rs"), &rust).unwrap();
    }
    assert_eq!(
        rust,
        include_str!("theme.rs").replace("\r\n", "\n"),
        "set UPDATE_THEME=1 to accept it"
    );
    let compiled = theme::acme_theme();
    assert_eq!(compiled.name, made.name);
    assert_eq!(compiled.light, made.light);
    assert_eq!(compiled.dark, made.dark);
    assert_eq!(compiled.on_dark, made.on_dark);
    assert_eq!(compiled.on_light, made.on_light);

    // Editing goes on from the file.
    let accent = tokens(cx).color.accent;
    click(cx, "Gray");
    assert_eq!(tokens(cx).color.accent, accent);
    assert_eq!(file(cx).tokens, expected.tokens);
}
