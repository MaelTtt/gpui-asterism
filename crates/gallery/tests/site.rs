//! Headless navigation through the gallery's pages.

// GPUI's test macro expands to `gpui::` paths.
extern crate gpui_kit as gpui;

use gallery::{Gallery, Page, Template};
use gpui_asterism::{
    Entity, Modifiers, MouseButton, Pixels, Point, Role, ScrollDelta, ScrollEvent, TestAppContext,
    VisualTestContext, point, px, size, test::TestQueryExt as _,
};

fn mount(cx: &mut TestAppContext) -> (Entity<Gallery>, &mut VisualTestContext) {
    cx.update(gpui_asterism::init);
    let (gallery, cx) = cx.add_window_view(|_, _| Gallery::new());
    cx.simulate_resize(size(px(1280.0), px(860.0)));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    (gallery, cx)
}

/// Clicks the one element named `label` whose center passes `filter`.
fn click_label(cx: &mut VisualTestContext, label: &str, filter: impl Fn(f32) -> bool) {
    let center = cx.update(|window, _| {
        let matches: Vec<_> = window
            .find_all_by_label(label)
            .into_iter()
            .map(|element| element.bounds().center())
            .filter(|center| filter(f32::from(center.x)))
            .collect();
        assert_eq!(matches.len(), 1, "one element named {label:?}: {matches:?}");
        matches[0]
    });
    cx.simulate_click(center, Modifiers::default());
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

/// The center of the one element named `label`.
fn center_of(cx: &mut VisualTestContext, label: &str) -> Point<Pixels> {
    cx.update(|window, _| window.find_by_label(label).bounds().center())
}

fn page(gallery: &Entity<Gallery>, cx: &mut VisualTestContext) -> Page {
    gallery.read_with(cx, |gallery, _| gallery.page().clone())
}

#[gpui::test]
fn the_gallery_navigates_between_its_pages(cx: &mut TestAppContext) {
    let (gallery, cx) = mount(cx);
    assert_eq!(
        page(&gallery, cx),
        Page::Components(None),
        "opens on the library"
    );

    click_label(cx, "Open Button", |_| true);
    assert_eq!(
        page(&gallery, cx),
        Page::Components(Some("Button".into())),
        "a tile opens its component's page"
    );

    // The sidebar is the 220px column on the left.
    click_label(cx, "Avatar", |x| x < 220.0);
    assert_eq!(page(&gallery, cx), Page::Components(Some("Avatar".into())));
    click_label(cx, "Overview", |x| x < 220.0);
    assert_eq!(page(&gallery, cx), Page::Components(None));

    click_label(cx, "Templates", |_| true);
    assert_eq!(page(&gallery, cx), Page::Templates(None));
    // The filter is above the login pages' own buttons.
    let filter = cx.update(|window, _| {
        let named = window.find_all_by_label("Login").into_iter();
        named
            .map(|element| element.bounds().center())
            .min_by(|a, b| f32::from(a.y).total_cmp(&f32::from(b.y)))
            .expect("a Login filter")
    });
    cx.simulate_click(filter, Modifiers::default());
    cx.update(|window, cx| window.draw(cx).clear(cx));
    let dashboard = cx.update(|window, _| {
        window
            .try_find_by_label("Open the Dashboard template")
            .is_some()
    });
    assert!(!dashboard, "the Login filter hides the Dashboard card");
    click_label(cx, "Open the Login template", |_| true);
    assert_eq!(page(&gallery, cx), Page::Templates(Some(Template::Login)));

    click_label(cx, "← Templates", |_| true);
    assert_eq!(page(&gallery, cx), Page::Templates(None));
    click_label(cx, "Components", |_| true);
    assert_eq!(page(&gallery, cx), Page::Components(None));
}

/// Turns the wheel by `dy` pixels at `at`.
fn wheel(cx: &mut VisualTestContext, at: Point<Pixels>, dy: f32) {
    cx.simulate_event(ScrollEvent {
        position: at,
        delta: ScrollDelta::Pixels(point(px(0.0), px(dy))),
        ..Default::default()
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

#[gpui::test]
fn the_wheel_scrolls_the_overview_over_a_preview(cx: &mut TestAppContext) {
    let (_gallery, cx) = mount(cx);
    let at = center_of(cx, "Open Button");
    wheel(cx, at, -120.0);
    assert_eq!(
        center_of(cx, "Open Button").y,
        at.y - px(120.0),
        "the overview scrolls under the pointer over a preview"
    );

    // The Table preview, the last one, holds a scroll container of its own;
    // the page scrolls over it all the same.
    for _ in 0..100 {
        if center_of(cx, "Open Table").y < px(700.0) {
            break;
        }
        wheel(cx, at, -400.0);
    }
    let table = center_of(cx, "Open Table");
    assert!(
        table.y < px(700.0),
        "the wheel reaches the end of the overview"
    );
    wheel(cx, table, 120.0);
    assert_eq!(center_of(cx, "Open Table").y, table.y + px(120.0));
}

#[gpui::test]
fn a_tile_has_its_example_in_the_frame_it_scrolls_into_view(cx: &mut TestAppContext) {
    let (gallery, cx) = mount(cx);
    // Whether the Table tile holds anything but its link.
    let example = |cx: &mut VisualTestContext| {
        cx.update(|window, _| {
            let link = window.find_by_label("Open Table");
            window.elements().iter().any(|element| {
                element.path() != link.path() && link.bounds().contains(&element.bounds().center())
            })
        })
    };
    // A frame to place the tiles, and one that knows where they are.
    for _ in 0..2 {
        gallery.update(cx, |_, cx| cx.notify());
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
    assert!(!example(cx), "a tile out of view is its link alone");

    let at = center_of(cx, "Open Button");
    let (view, table) = (
        gallery.read_with(cx, |gallery, _| gallery.scroll().bounds()),
        center_of(cx, "Open Table"),
    );
    // The tile's preview is 220px high, centered on its link.
    let to_edge = f32::from(table.y - px(110.0) - view.bottom());
    wheel(cx, at, -(to_edge - 1.0));
    assert!(!example(cx), "a pixel below the view");
    wheel(cx, at, -2.0);
    assert!(example(cx), "a pixel inside it, without a blank frame");

    // The search moves it up the page without a scroll.
    wheel(cx, at, 9000.0);
    assert!(!example(cx), "out of view again");
    click_label(cx, "Search components", |x| x < 220.0);
    cx.simulate_input("table");
    assert!(example(cx), "found, without a blank frame");
}

#[gpui::test]
fn a_wheel_step_over_a_preview_glides_the_overview(cx: &mut TestAppContext) {
    let (_gallery, cx) = mount(cx);
    let at = center_of(cx, "Open Button");
    cx.simulate_event(ScrollEvent {
        position: at,
        delta: ScrollDelta::Lines(point(0.0, -1.0)),
        ..Default::default()
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
    assert_eq!(
        center_of(cx, "Open Button").y,
        at.y,
        "a wheel step does not jump"
    );
    let frame_after = |cx: &mut VisualTestContext, ms: u64| {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(ms));
        cx.update(|window, cx| {
            window.simulate_next_frame(cx);
            window.draw(cx).clear(cx);
        });
    };
    frame_after(cx, 50);
    let partway = center_of(cx, "Open Button").y;
    assert!(partway < at.y, "it glides");
    for _ in 0..10 {
        frame_after(cx, 20);
    }
    let landed = center_of(cx, "Open Button").y;
    assert!(landed < partway, "and lands further on");
    frame_after(cx, 20);
    assert_eq!(center_of(cx, "Open Button").y, landed, "then rests");
}

#[gpui::test]
fn the_overview_left_alone_is_not_redrawn(cx: &mut TestAppContext) {
    let (gallery, cx) = mount(cx);
    let frame = |cx: &mut VisualTestContext| {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(16));
        cx.update(|window, cx| window.simulate_next_frame(cx));
        cx.run_until_parked();
    };
    // The first frames place the tiles.
    for _ in 0..5 {
        frame(cx);
    }
    let redraws = std::rc::Rc::new(std::cell::Cell::new(0));
    let _counting = cx.update(|_, cx| {
        let redraws = redraws.clone();
        cx.observe(&gallery, move |_, _| redraws.set(redraws.get() + 1))
    });
    for _ in 0..20 {
        frame(cx);
    }
    assert_eq!(redraws.get(), 0, "no animation asks for the page again");
}

#[gpui::test]
fn the_component_search_stays_above_the_scrolled_sidebar(cx: &mut TestAppContext) {
    let (_gallery, cx) = mount(cx);
    let sidebar_item = |cx: &mut VisualTestContext| {
        cx.update(|window, _| {
            window
                .find_all_by_label("Avatar")
                .into_iter()
                .map(|element| element.bounds().center())
                .find(|center| center.x < px(220.0))
                .expect("Avatar in the sidebar")
        })
    };
    let search = center_of(cx, "Search components");
    let item = sidebar_item(cx);
    wheel(cx, item, -200.0);
    assert!(sidebar_item(cx).y < item.y, "the sidebar scrolls");
    assert_eq!(
        center_of(cx, "Search components"),
        search,
        "the search does not scroll with it"
    );
}

#[gpui::test]
fn the_sidebar_follows_the_search_and_the_page(cx: &mut TestAppContext) {
    let (gallery, cx) = mount(cx);
    let links = |cx: &mut VisualTestContext, label: &str| {
        cx.update(|window, _| {
            window
                .find_all_by_label(label)
                .into_iter()
                .filter(|element| element.bounds().center().x < px(220.0))
                .count()
        })
    };
    // Frames in which only the page beside the sidebar changed.
    let draw_page = |cx: &mut VisualTestContext| {
        for _ in 0..3 {
            gallery.update(cx, |_, cx| cx.notify());
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }
    };
    draw_page(cx);
    assert_eq!(links(cx, "Avatar"), 1, "the sidebar stays across frames");

    click_label(cx, "Search components", |x| x < 220.0);
    cx.simulate_input("table");
    cx.update(|window, cx| window.draw(cx).clear(cx));
    draw_page(cx);
    assert_eq!(links(cx, "Avatar"), 0, "the search filters the links");
    assert_eq!(links(cx, "Table"), 1);

    click_label(cx, "Table", |x| x < 220.0);
    assert_eq!(page(&gallery, cx), Page::Components(Some("Table".into())));
    draw_page(cx);
    click_label(cx, "Overview", |x| x < 220.0);
    assert_eq!(page(&gallery, cx), Page::Components(None));
}

#[gpui::test]
fn a_narrow_window_has_its_links_in_a_menu(cx: &mut TestAppContext) {
    let (gallery, cx) = mount(cx);
    assert!(!shows(cx, "Open navigation"));
    cx.simulate_resize(size(px(480.0), px(860.0)));
    frames(cx);
    assert!(!shows(cx, "Templates") && !shows(cx, "Avatar"));

    click_label(cx, "Open navigation", |_| true);
    frames(cx);
    click_label(cx, "Avatar", |_| true);
    frames(cx);
    assert_eq!(
        page(&gallery, cx),
        Page::Components(Some("Avatar".into())),
        "the library's sidebar is in the menu"
    );
    assert!(!shows(cx, "Templates"), "a choice closes the menu");

    click_label(cx, "Open navigation", |_| true);
    frames(cx);
    click_label(cx, "Themes", |_| true);
    assert_eq!(page(&gallery, cx), Page::Themes);
}

/// Mounts the AI Chat template in a window `width` pixels wide.
fn mount_chat(cx: &mut TestAppContext, width: f32) -> &mut VisualTestContext {
    mount_template(cx, Template::AiChat, width)
}

#[gpui::test]
fn a_setting_changes_only_when_it_is_saved(cx: &mut TestAppContext) {
    let cx = mount_template(cx, Template::SettingsPanels, 1280.0);
    // The first row, the legal name.
    let open = |cx: &mut VisualTestContext| {
        let edit = cx.update(|window, _| window.find_all_by_label("Edit")[0].bounds().center());
        cx.simulate_click(edit, Modifiers::default());
        frames(cx);
        click_label(cx, "Legal name", |_| true);
        frames(cx);
    };
    let edit = |cx: &mut VisualTestContext, typed: &str| {
        open(cx);
        cx.simulate_input(typed);
        frames(cx);
    };
    let unchanged = |cx: &mut VisualTestContext| {
        open(cx);
        cx.simulate_keystrokes("secondary-a secondary-c");
        let value = cx.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()));
        click_label(cx, "Cancel", |_| true);
        frames(cx);
        value.expect("the field's text is copied") == "Alex Johnson"
    };
    assert!(unchanged(cx));
    edit(cx, "x");
    click_label(cx, "Cancel", |_| true);
    frames(cx);
    assert!(unchanged(cx), "Cancel drops what was typed");
    edit(cx, "x");
    click_label(cx, "Privacy", |_| true);
    frames(cx);
    click_label(cx, "Personal information", |_| true);
    frames(cx);
    assert!(unchanged(cx), "so does leaving the section");
    edit(cx, "x");
    click_label(cx, "Save", |_| true);
    frames(cx);
    assert!(!shows(cx, "Save"), "the row closes");
    assert!(!unchanged(cx), "Save keeps what was typed");
}

#[gpui::test]
fn narrow_settings_show_their_list_or_a_section(cx: &mut TestAppContext) {
    const BACK: &str = "Back to Account settings";
    let cx = mount_template(cx, Template::SettingsPanels, 600.0);
    let row = center_of(cx, "Travel for work");
    assert_eq!(row.x, px(300.0), "the list is as wide as the window");
    assert!(!shows(cx, BACK));
    click_label(cx, "Languages & currency", |_| true);
    frames(cx);
    assert!(!shows(cx, "Travel for work"));
    // The toolbar around the button is named after it.
    click_label(cx, BACK, |x| x < 100.0);
    frames(cx);
    assert!(shows(cx, "Travel for work"));
}

#[gpui::test]
fn folders_open_in_columns_side_by_side(cx: &mut TestAppContext) {
    let cx = mount_template(cx, Template::FileExplorer, 1440.0);
    assert!(shows(cx, "Workchat.app"), "open at first");
    click_label(cx, "Desktop", |_| true);
    frames(cx);
    assert!(!shows(cx, "Workchat.app") && !shows(cx, "Figma.app"));
    click_label(cx, "Projects", |_| true);
    frames(cx);
    assert!(shows(cx, "meeting-notes.txt") && shows(cx, "README.md"));
    click_label(cx, "Go back", |_| true);
    frames(cx);
    assert!(shows(cx, "Projects") && !shows(cx, "README.md"));
}

#[gpui::test]
fn a_folder_opened_past_the_window_s_edge_scrolls_into_view(cx: &mut TestAppContext) {
    let cx = mount_template(cx, Template::FileExplorer, 600.0);
    click_label(cx, "Desktop", |_| true);
    frames(cx);
    let projects = center_of(cx, "Projects").x;
    click_label(cx, "Projects", |_| true);
    frames(cx);
    assert!(center_of(cx, "Projects").x < projects, "the page scrolls");
    let readme = center_of(cx, "README.md").x;
    assert_eq!(readme, px(600.0 - 120.0), "the whole column shows");
}

/// Fills the form of a login template and waits for its pretend sign-in.
fn sign_in(cx: &mut VisualTestContext) {
    for (field, typed) in [("Email", "a@b.c"), ("Password", "secret")] {
        click_label(cx, field, |_| true);
        frames(cx);
        cx.simulate_input(typed);
        frames(cx);
    }
    click_label(cx, "Login", |_| true);
    for _ in 0..4 {
        frames(cx);
    }
}

#[gpui::test]
fn a_failed_login_offers_a_way_back_in(cx: &mut TestAppContext) {
    const FORGOT: &str = "Forgot password?";
    let cx = mount_template(cx, Template::LoginCard, 1440.0);
    assert!(!shows(cx, FORGOT));
    click_label(cx, "Login", |_| true);
    frames(cx);
    assert!(shows(cx, FORGOT), "without an email or a password");
    click_label(cx, "Password", |_| true);
    cx.simulate_input("x");
    frames(cx);
    assert!(!shows(cx, FORGOT), "typing clears the error");
    sign_in(cx);
    assert!(shows(cx, FORGOT), "the template finds any password wrong");
}

#[gpui::test]
fn the_split_login_signs_in(cx: &mut TestAppContext) {
    let cx = mount_template(cx, Template::LoginSplit, 1440.0);
    let beside = center_of(cx, "Email");
    assert!(beside.x < px(720.0), "the form is beside the cover");
    cx.simulate_resize(size(px(500.0), px(860.0)));
    frames(cx);
    assert!(
        center_of(cx, "Email").y > beside.y + px(200.0),
        "or under it"
    );
    cx.simulate_resize(size(px(1440.0), px(860.0)));
    frames(cx);
    sign_in(cx);
    assert!(!shows(cx, "Login") && !shows(cx, "Sign up"));
}

#[gpui::test]
fn a_contact_form_sent_empty_says_what_is_missing(cx: &mut TestAppContext) {
    let cx = mount_template(cx, Template::ContactForm, 1440.0);
    // Tall enough for the whole form.
    cx.simulate_resize(size(px(1440.0), px(1600.0)));
    frames(cx);
    // Each error takes room above what follows it.
    let goals = |cx: &mut VisualTestContext| center_of(cx, "Trade Show").y;
    let below_goals = |cx: &mut VisualTestContext| center_of(cx, "Social media").y - goals(cx);
    let (goals_at, below) = (goals(cx), below_goals(cx));
    click_label(cx, "Submit", |_| true);
    frames(cx);
    assert!(goals(cx) > goals_at, "the details are missing");
    let all_missing = below_goals(cx);
    assert!(all_missing > below, "so are the goals, launch and budget");

    click_label(cx, "Trade Show", |_| true);
    frames(cx);
    let goal_chosen = below_goals(cx);
    assert!(goal_chosen < all_missing, "a chosen goal clears its error");
    assert!(goal_chosen > below, "but not the others'");
    for field in ["Full Name", "Email", "Company", "Phone"] {
        click_label(cx, field, |_| true);
        frames(cx);
        cx.simulate_input("x");
        frames(cx);
    }
    assert_eq!(goals(cx), goals_at, "a filled field clears its own");
}

/// The menu buttons of the Kanban Board's cards, from left to right and top
/// to bottom: one in each card's top right corner.
fn cards(cx: &mut VisualTestContext) -> Vec<(f32, f32)> {
    let mut cards: Vec<_> = cx.update(|window, _| {
        window
            .find_all_by_label("Work item actions")
            .into_iter()
            .map(|menu| menu.bounds().center())
            .map(|at| (f32::from(at.x).round(), f32::from(at.y).round()))
            .collect()
    });
    cards.sort_by(|a, b| a.partial_cmp(b).expect("numbers"));
    cards
}

/// How many cards each of the board's columns holds.
fn columns(cx: &mut VisualTestContext) -> [usize; 4] {
    let mut counts = [0; 4];
    for (x, _) in cards(cx) {
        counts[((x - 16.0) / 316.0) as usize] += 1;
    }
    counts
}

fn drag_card(cx: &mut VisualTestContext, from: (f32, f32), to: (f32, f32)) {
    let at = |(x, y): (f32, f32)| point(px(x), px(y));
    let left = Some(MouseButton::Left);
    cx.simulate_mouse_move(at(from), None, Modifiers::default());
    cx.simulate_mouse_down(at(from), MouseButton::Left, Modifiers::default());
    let near = (from.0 + 10.0, from.1 + 10.0);
    for step in [near, to, to] {
        cx.simulate_mouse_move(at(step), left, Modifiers::default());
        frames(cx);
    }
}

fn let_go(cx: &mut VisualTestContext, at: (f32, f32)) {
    let at = point(px(at.0), px(at.1));
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
    frames(cx);
}

#[gpui::test]
fn a_card_is_dragged_to_another_column(cx: &mut TestAppContext) {
    let cx = mount_template(cx, Template::KanbanBoard, 1440.0);
    assert_eq!(columns(cx), [2, 2, 0, 3]);
    let first = cards(cx)[0];
    // Off its menu, on its text.
    let grip = (first.0 - 150.0, first.1 + 60.0);
    let review = (first.0 + 2.0 * 316.0 - 150.0, first.1 + 60.0);

    drag_card(cx, grip, review);
    let_go(cx, review);
    assert_eq!(columns(cx), [1, 2, 1, 3]);

    // Let go off the board, a card goes back to where it was.
    let board = cards(cx);
    drag_card(cx, grip, (600.0, 10.0));
    let_go(cx, (600.0, 10.0));
    assert_eq!(cards(cx), board);

    // A press on the menu opens it, and does not pick the card up.
    let menu = cards(cx)[0];
    cx.simulate_click(point(px(menu.0), px(menu.1)), Modifiers::default());
    frames(cx);
    click_label(cx, "Move to Done", |_| true);
    frames(cx);
    assert_eq!(columns(cx), [0, 2, 1, 4]);
}

fn mount_template(
    cx: &mut TestAppContext,
    template: Template,
    width: f32,
) -> &mut VisualTestContext {
    cx.update(gpui_asterism::init);
    let (_, cx) =
        cx.add_window_view(|_, _| Gallery::new().with_page(Page::Templates(Some(template))));
    cx.simulate_resize(size(px(width), px(860.0)));
    frames(cx);
    cx
}

/// Draws enough frames for what a click opened or closed to settle.
fn frames(cx: &mut VisualTestContext) {
    draw_every(16, 40, cx);
}

/// Draws `count` frames, `millis` apart.
fn draw_every(millis: u64, count: usize, cx: &mut VisualTestContext) {
    for _ in 0..count {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(millis));
        cx.update(|window, cx| {
            window.simulate_next_frame(cx);
            window.draw(cx).clear(cx);
        });
        cx.run_until_parked();
    }
}

fn shows(cx: &mut VisualTestContext, label: &str) -> bool {
    cx.update(|window, _| window.try_find_by_label(label).is_some())
}

const OPEN_DOCUMENT: &str = "Open JWT Token Refresh: Design & Rollout";

#[gpui::test]
fn the_chat_opens_its_document_beside_it(cx: &mut TestAppContext) {
    let cx = mount_chat(cx, 1280.0);
    assert!(shows(cx, "Close document"), "open at first");
    click_label(cx, "Close document", |_| true);
    frames(cx);
    assert!(!shows(cx, "Close document"));
    click_label(cx, OPEN_DOCUMENT, |_| true);
    frames(cx);
    assert!(shows(cx, "Close document"));
}

#[gpui::test]
fn the_chat_opens_its_document_over_a_narrow_window(cx: &mut TestAppContext) {
    let cx = mount_chat(cx, 700.0);
    assert!(!shows(cx, "Close document"), "no room beside the chat");
    assert!(!shows(cx, "Document actions"));
    click_label(cx, OPEN_DOCUMENT, |_| true);
    frames(cx);
    assert!(shows(cx, "Document actions"));
    click_label(cx, "Close", |_| true);
    frames(cx);
    assert!(!shows(cx, "Document actions"));

    // The document takes its place beside the chat once there is room.
    cx.simulate_resize(size(px(1280.0), px(860.0)));
    frames(cx);
    assert!(shows(cx, "Close document"));
}

/// What screen readers get of each element the window shows.
fn accessibility(cx: &mut VisualTestContext) -> Vec<serde_json::Value> {
    let mut tree = accessibility_tree(cx);
    let nodes = tree["nodes"].as_object_mut().unwrap();
    nodes.values_mut().map(serde_json::Value::take).collect()
}

fn accessibility_tree(cx: &mut VisualTestContext) -> serde_json::Value {
    cx.simulate_accessibility_activation();
    cx.update(|window, cx| {
        window.refresh();
        window.draw(cx).clear(cx);
    });
    let json = cx.update(|window, _| window.debug_a11y_tree_json());
    serde_json::from_str(&json.expect("a tree")).unwrap()
}

/// Every page: the components', from the tiles that open them, and the
/// templates'.
fn pages(cx: &mut VisualTestContext) -> Vec<Page> {
    let mut titles: Vec<String> = accessibility(cx)
        .iter()
        .filter_map(|node| node["aria"]["label"].as_str()?.strip_prefix("Open "))
        .map(str::to_owned)
        .collect();
    titles.sort();
    titles.dedup();
    assert!(titles.len() > 80, "{titles:?}");
    let components = titles
        .into_iter()
        .map(|title| Page::Components(Some(title.into())));
    let templates = Template::ALL.map(|template| Page::Templates(Some(template)));
    components.chain(templates).collect()
}

fn open(gallery: &Entity<Gallery>, page: &Page, cx: &mut VisualTestContext) {
    set_page(gallery, page, cx);
    frames(cx);
}

fn set_page(gallery: &Entity<Gallery>, page: &Page, cx: &mut VisualTestContext) {
    gallery.update(cx, |gallery, cx| {
        *gallery = Gallery::new().with_page(page.clone());
        cx.notify();
    });
}

/// The elements shown that say nothing to screen readers.
fn unnamed(cx: &mut VisualTestContext) -> Vec<String> {
    let mut unnamed = Vec::new();
    for node in accessibility(cx) {
        let aria = &node["aria"];
        let named = !aria["label"].is_null() || !aria["value"].is_null();
        let holds = node["children"].as_array().is_some_and(|c| !c.is_empty());
        let role = aria["role"].as_str().unwrap_or_default();
        // What a control holds does not name it.
        let control = CONTROLS.contains(&role) && aria["label"].is_null();
        if control || !(named || holds || MAY_BE_EMPTY.contains(&role)) {
            unnamed.push(format!("{role} {}", node["element_id"]));
        }
    }
    unnamed
}

#[gpui::test]
fn every_control_has_a_name(cx: &mut TestAppContext) {
    let (gallery, cx) = mount(cx);
    let mut silent = Vec::new();
    for page in pages(cx) {
        open(&gallery, &page, cx);
        let found = unnamed(cx).into_iter();
        silent.extend(found.map(|node| format!("{page:?}: {node}")));
    }
    assert!(silent.is_empty(), "{silent:#?}");
}

/// The texts drawn that no element tells screen readers.
fn unread_texts(cx: &mut VisualTestContext) -> Vec<String> {
    let drawn = cx.update(|window, cx| {
        window.refresh();
        gpui_asterism::aria::texts_drawn(|| window.draw(cx).clear(cx))
    });
    let mut read = String::new();
    for node in accessibility(cx) {
        for part in ["label", "value", "description", "placeholder"] {
            read.extend(node["aria"][part].as_str());
            read.push('\n');
        }
    }
    let drawn = drawn.iter().map(|text| text.trim());
    let unread = drawn.filter(|text| !read.contains(text));
    unread.map(str::to_owned).collect()
}

#[gpui::test]
fn every_text_reaches_screen_readers(cx: &mut TestAppContext) {
    let (gallery, cx) = mount(cx);
    let mut unread = Vec::new();
    for page in pages(cx) {
        open(&gallery, &page, cx);
        let texts = unread_texts(cx).into_iter();
        unread.extend(texts.map(|text| format!("{page:?}: {text}")));
    }
    unread.dedup();
    assert!(unread.is_empty(), "{unread:#?}");
}

/// What a press on each closed menu, selector and disclosure opens.
#[gpui::test]
fn what_opens_is_named_and_read(cx: &mut TestAppContext) {
    let (gallery, cx) = mount(cx);
    let pages = pages(cx);
    // Tall enough to hold a page.
    cx.simulate_resize(size(px(1280.0), px(5000.0)));
    let (mut opened, mut silent) = (0, Vec::new());
    for page in pages {
        open(&gallery, &page, cx);
        let openers: Vec<_> = cx.update(|window, _| {
            [Role::Button, Role::ComboBox]
                .into_iter()
                .flat_map(|role| window.find_all_by_role(role))
                .filter(|control| control.expanded() == Some(false))
                .map(|control| (control.label().map(String::from), control.bounds().center()))
                // Not the gallery's own bar and list of pages.
                .filter(|(_, at)| {
                    let beside = matches!(page, Page::Components(_)) && at.x < px(232.0);
                    at.y > px(102.0) && !beside
                })
                .collect()
        });
        opened += openers.len();
        for (name, center) in openers {
            // Another page in between forgets what the last press opened.
            set_page(&gallery, &Page::Templates(None), cx);
            draw_every(100, 1, cx);
            set_page(&gallery, &page, cx);
            draw_every(100, 2, cx);
            cx.simulate_click(center, Modifiers::default());
            draw_every(100, 5, cx);
            let texts = unread_texts(cx).into_iter();
            let found = texts.chain(unnamed(cx));
            silent.extend(found.map(|text| format!("{page:?}, {name:?}: {text}")));
        }
    }
    silent.dedup();
    assert!(opened > 50, "{opened}");
    assert!(silent.is_empty(), "{silent:#?}");
}

#[gpui::test]
fn every_tab_stop_is_seen_by_screen_readers(cx: &mut TestAppContext) {
    let (gallery, cx) = mount(cx);
    let mut silent = Vec::new();
    for page in pages(cx) {
        open(&gallery, &page, cx);
        cx.update(|window, cx| window.blur(cx));
        let mut first = None;
        let mut last = String::new();
        // Backwards from the page's end, up to the side navigation or, on a
        // page without one, until it starts again.
        for stop in 0..200 {
            cx.update(|window, cx| window.focus_prev(cx));
            let tree = accessibility_tree(cx);
            let focus = tree["gpui_focus"].as_str();
            let Some(node) = focus.map(|id| &tree["nodes"][id]) else {
                silent.push(format!("{page:?}: the stop before {last}"));
                continue;
            };
            let id = node["accesskit_id"].to_string();
            if first.get_or_insert_with(|| id.clone()) == &id && stop > 0 {
                break;
            }
            let aria = &node["aria"];
            last = format!("{} {}", aria["role"], aria["label"]);
            // Astryx names neither the page's main region nor a chat's log.
            let region = aria["role"] == "Main" || aria["role"] == "Log";
            if aria["label"].is_null() && !region {
                silent.push(format!("{page:?}: {}", node["element_id"]));
            }
            // The first stops are the links to the pages around this one.
            if stop > 1 && aria["label"] == "Typography" {
                break;
            }
            assert!(stop < 199, "{page:?} keeps the focus at {last}");
        }
    }
    assert!(silent.is_empty(), "{silent:#?}");
}

/// The roles a screen reader announces with a name.
const CONTROLS: &[&str] = &[
    "Button",
    "CheckBox",
    "ComboBox",
    "Link",
    "ListBoxOption",
    "MenuItem",
    "RadioButton",
    "Slider",
    "SpinButton",
    "Switch",
    "Tab",
    "TextInput",
];

/// Roles that have a place of their own without anything to say, such as the
/// body of a table whose virtual rows are all out of view.
const MAY_BE_EMPTY: &[&str] = &["Window", "TextRun", "RowGroup"];

#[test]
fn pages_parse_from_their_names() {
    assert_eq!(Page::parse("components"), Some(Page::Components(None)));
    assert_eq!(
        Page::parse("components/Button"),
        Some(Page::Components(Some("Button".into())))
    );
    assert_eq!(Page::parse("templates"), Some(Page::Templates(None)));
    assert_eq!(
        Page::parse("templates/dashboard"),
        Some(Page::Templates(Some(Template::Dashboard)))
    );
    assert_eq!(Page::parse("templates/unknown"), None);
    assert_eq!(Page::parse("themes"), Some(Page::Themes));
    assert_eq!(Page::parse("home"), None);
}
